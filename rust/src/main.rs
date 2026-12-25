//! Advanced Profile Switcher - plugin backend for OpenDeck.
//!
//!   opendeck-advanced-profile-switcher -port <n> -pluginUUID <id> -registerEvent <name> -info <json>
//!
//! OpenDeck starts this program with the options above. The openaction library handles the
//! connection, and calls the functions below when something happens to a key.
//!
//!   groups.rs     the groups, and which profile comes next
//!   opendeck.rs   reading OpenDeck's profiles, and switching

mod groups;
mod opendeck;

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use openaction::global_events::*;
use openaction::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use groups::{Direction, Group, History};
use opendeck::OpenDeck;

/// The settings of one Profile Step button, as saved by the settings panel (ui/step.js).
/// Renaming a field loses that setting on buttons people already set up.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct StepSettings {
    direction: Direction,
    /// The device to switch. Empty: the one the button is on.
    device: String,
    /// The group's ID. Empty: automatic.
    group: String,
}

struct State {
    opendeck: OpenDeck,
    groups: Mutex<Vec<Group>>,
    history: Mutex<History>,
    history_file: Option<PathBuf>,
}

static STATE: LazyLock<State> = LazyLock::new(|| {
    let config = opendeck::config_dir();
    let program = opendeck::find_program();
    log::info!("OpenDeck's settings folder: {config:?}, program: {program:?}");
    let history_file = opendeck::data_dir().map(|dir| dir.join("history.json"));
    let history = history_file.as_ref().and_then(|file| std::fs::read(file).ok());
    State {
        opendeck: OpenDeck::new(config, program),
        groups: Mutex::default(),
        history: Mutex::new(history.and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()),
        history_file,
    }
});

impl State {
    /// Changes the history, and saves it if that made a difference.
    fn update_history(&self, change: impl FnOnce(&mut History)) {
        let mut history = self.history.lock().unwrap();
        let before = history.clone();
        change(&mut history);
        if *history == before {
            return;
        }
        let Some(file) = &self.history_file else { return };
        let save = || -> std::io::Result<()> {
            std::fs::create_dir_all(file.parent().unwrap())?;
            let new = file.with_extension("json.new");
            std::fs::write(&new, serde_json::to_vec(&*history)?)?;
            std::fs::rename(new, file)
        };
        if let Err(error) = save() {
            log::warn!("Could not save {}: {error}", file.display());
        }
    }

    /// Notes which profile a device is on, however it got there.
    fn look_at(&self, device: &str) {
        if let Some(profile) = self.opendeck.current_profile(device) {
            let groups = self.groups.lock().unwrap().clone();
            self.update_history(|history| history.visit(&groups, device, &profile));
        }
    }

    /// Works out where a press goes: (device, profile).
    fn target(&self, settings: &StepSettings, own_device: &str) -> Result<(String, String), &'static str> {
        let groups = self.groups.lock().unwrap().clone();
        let device = if settings.device.is_empty() { own_device } else { &settings.device };
        let group = if settings.group.is_empty() {
            self.look_at(device);
            let current = self.opendeck.current_profile(device);
            groups::automatic_group(&groups, &self.history.lock().unwrap(), device, current.as_deref())
                .ok_or("the device has no groups")?
        } else {
            let group = groups.iter().find(|group| group.id == settings.group).ok_or("the button's group was deleted")?;
            self.look_at(&group.device);
            group
        };
        let current = self.opendeck.current_profile(&group.device);
        let existing = self.opendeck.profiles(&group.device);
        let profile = groups::step(group, &self.history.lock().unwrap(), current.as_deref(), &existing, settings.direction)
            .ok_or("the group has no other profile to go to")?;
        self.update_history(|history| history.use_group(group));
        Ok((group.device.clone(), profile))
    }

    /// What the settings panel needs to know about the devices.
    async fn devices(&self) -> Value {
        let connected = get_connected_devices().await;
        let mut ids: BTreeSet<String> = connected.keys().cloned().collect();
        ids.extend(self.groups.lock().unwrap().iter().map(|group| group.device.clone()));
        let list = ids.iter().map(|id| {
            json!({
                "id": id,
                "name": connected.get(id).map(|device| &device.name),
                "connected": connected.contains_key(id),
                "profiles": self.opendeck.profiles(id),
            })
        });
        json!({ "event": "devices", "devices": list.collect::<Vec<_>>() })
    }
}

/// Goes to the next or previous profile in a group.
#[derive(Default)]
struct StepAction {
    /// Button -> the direction its picture shows.
    directions: Mutex<HashMap<InstanceId, Direction>>,
}

#[async_trait]
impl Action for StepAction {
    const UUID: ActionUuid = "com.github.timsandtoms.opendeck-advanced-profile-switcher.step";
    type Settings = StepSettings;

    async fn will_appear(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
        self.directions.lock().unwrap().insert(instance.instance_id.clone(), settings.direction);
        Ok(())
    }

    async fn will_disappear(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
        self.directions.lock().unwrap().remove(&instance.instance_id);
        Ok(())
    }

    async fn did_receive_settings(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
        // OpenDeck remembers the picture. Only setting it when the direction changes leaves a
        // picture that someone chose for the button alone.
        let before = self.directions.lock().unwrap().insert(instance.instance_id.clone(), settings.direction);
        if before.unwrap_or_default() == settings.direction {
            return Ok(());
        }
        let image = match settings.direction {
            Direction::Next => None,
            Direction::Previous => Some("imgs/previous-key"),
        };
        instance.set_image(image, None).await
    }

    async fn key_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
        let (device, profile) = match STATE.target(settings, &instance.device_id) {
            Ok(target) => target,
            Err(reason) => {
                log::warn!("Nothing to switch to: {reason}");
                return instance.show_alert().await;
            }
        };
        STATE.opendeck.expect(&device, &profile);
        // Don't hold up other buttons while OpenDeck switches.
        let button = instance.instance_id.clone();
        tokio::spawn(async move {
            if let Err(error) = STATE.opendeck.switch(&device, &profile).await {
                log::error!("Could not switch: {error}");
                if let Some(instance) = get_instance(button).await {
                    let _ = instance.show_alert().await;
                }
            }
        });
        Ok(())
    }

    async fn send_to_plugin(&self, instance: &Instance, _settings: &Self::Settings, payload: &Value) -> OpenActionResult<()> {
        if payload.get("event").and_then(Value::as_str) == Some("getDevices") {
            instance.send_to_property_inspector(STATE.devices().await).await?;
        }
        Ok(())
    }
}

struct GlobalEvents;

#[async_trait]
impl GlobalEventHandler for GlobalEvents {
    async fn plugin_ready(&self) -> OpenActionResult<()> {
        get_global_settings().await
    }

    async fn did_receive_global_settings(&self, event: DidReceiveGlobalSettingsEvent) -> OpenActionResult<()> {
        let settings = event.payload.settings;
        *STATE.groups.lock().unwrap() = groups::read_groups(&settings);
        // OpenDeck keeps the panels of all buttons open in the background and doesn't tell them
        // about changes. Without this, one of them could save an old copy of the groups.
        let message = json!({ "event": "globalSettings", "settings": settings });
        for instance in visible_instances(StepAction::UUID).await {
            instance.send_to_property_inspector(message.clone()).await?;
        }
        Ok(())
    }
}

/// Checks every second where the devices with groups are, so that "next" can continue from the
/// right place after someone switched in another way. It reads one tiny file per device.
async fn follow_devices() {
    let mut timer = tokio::time::interval(Duration::from_secs(1));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        timer.tick().await;
        let devices: BTreeSet<String> = STATE.groups.lock().unwrap().iter().map(|group| group.device.clone()).collect();
        for device in devices {
            STATE.look_at(&device);
        }
    }
}

#[tokio::main]
async fn main() -> OpenActionResult<()> {
    {
        use simplelog::*;
        if let Err(error) = TermLogger::init(
            LevelFilter::Info,
            Config::default(),
            TerminalMode::Stdout,
            ColorChoice::Never,
        ) {
            eprintln!("Logger initialization failed: {error}");
        }
    }
    log::info!("Advanced Profile Switcher {} starting", env!("CARGO_PKG_VERSION"));

    LazyLock::force(&STATE);
    set_global_event_handler(&GlobalEvents);
    register_action(StepAction::default()).await;
    tokio::spawn(follow_devices());
    run(std::env::args().collect()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_have_defaults() {
        let settings: StepSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings, StepSettings { direction: Direction::Next, device: String::new(), group: String::new() });
        let settings: StepSettings = serde_json::from_str(r#"{"direction":"previous","device":"d","group":"g"}"#).unwrap();
        assert_eq!(settings, StepSettings { direction: Direction::Previous, device: "d".into(), group: "g".into() });
    }

    /// OpenDeck only connects an action to this program if both use the same UUID.
    #[test]
    fn manifest_lists_the_action() {
        let manifest: Value = serde_json::from_str(include_str!(
            "../../com.github.timsandtoms.opendeck-advanced-profile-switcher.sdPlugin/manifest.json"
        ))
        .unwrap();
        let uuids: Vec<_> = manifest["Actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| action["UUID"].as_str().unwrap())
            .collect();
        assert_eq!(uuids, [StepAction::UUID]);
    }
}
