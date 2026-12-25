//! Advanced Profile Switcher - plugin backend for OpenDeck.
//!
//!   opendeck-advanced-profile-switcher -port <n> -pluginUUID <id> -registerEvent <name> -info <json>
//!
//! OpenDeck starts this program with the options above. The openaction library handles the
//! connection, and calls the functions below when something happens to a key.

use openaction::*;
use serde::{Deserialize, Serialize};

/// The settings of one key, as saved by the settings page (ui/example.js).
/// Renaming a field loses that setting on keys people already set up.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct ExampleSettings {
    text: String,
}

/// What the key shows for these settings.
fn key_text(settings: &ExampleSettings) -> String {
    match settings.text.trim() {
        "" => "Hello".to_string(),
        text => text.to_string(),
    }
}

/// An example action that shows some text. Replace it with the plugin's first real action.
/// Its UUID must be the same here and in manifest.json.
struct ExampleAction;

#[async_trait]
impl Action for ExampleAction {
    const UUID: ActionUuid = "com.github.timsandtoms.opendeck-advanced-profile-switcher.example";
    type Settings = ExampleSettings;

    async fn will_appear(
        &self,
        instance: &Instance,
        settings: &Self::Settings,
    ) -> OpenActionResult<()> {
        instance.set_title(Some(key_text(settings)), None).await
    }

    async fn did_receive_settings(
        &self,
        instance: &Instance,
        settings: &Self::Settings,
    ) -> OpenActionResult<()> {
        instance.set_title(Some(key_text(settings)), None).await
    }

    async fn key_up(
        &self,
        instance: &Instance,
        _settings: &Self::Settings,
    ) -> OpenActionResult<()> {
        log::info!("Key pressed");
        instance.show_ok().await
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

    register_action(ExampleAction).await;
    run(std::env::args().collect()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_settings_show_the_default_text() {
        let settings: ExampleSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(key_text(&settings), "Hello");
    }

    #[test]
    fn saved_text_is_shown() {
        let settings: ExampleSettings = serde_json::from_str(r#"{"text":" Hi "}"#).unwrap();
        assert_eq!(key_text(&settings), "Hi");
    }

    /// OpenDeck only connects an action to this program if both use the same UUID.
    #[test]
    fn manifest_lists_the_action() {
        let manifest: serde_json::Value = serde_json::from_str(include_str!(
            "../../com.github.timsandtoms.opendeck-advanced-profile-switcher.sdPlugin/manifest.json"
        ))
        .unwrap();
        let uuids: Vec<_> = manifest["Actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|action| action["UUID"].as_str().unwrap())
            .collect();
        assert_eq!(uuids, [ExampleAction::UUID]);
    }
}
