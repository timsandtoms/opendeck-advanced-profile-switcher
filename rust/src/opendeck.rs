//! Everything that depends on how OpenDeck itself works: reading which profiles exist, and
//! switching to one. DEVELOPMENT.md ("How it works with OpenDeck") explains why it's done this way.
//!
//! OpenDeck's files are only ever read here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// How long OpenDeck's program may take to hand over a message. It normally takes well under a second.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a switch counts as "on its way" before its result is no longer expected.
const PENDING: Duration = Duration::from_secs(2);

/// OpenDeck's settings folder. Plugins run in <settings folder>/plugins/<plugin>.
pub fn config_dir() -> Option<PathBuf> {
    let from_plugin = std::env::current_dir().ok().and_then(|dir| Some(dir.parent()?.parent()?.to_path_buf()));
    let usual = user_dir("XDG_CONFIG_HOME", ".config").map(|dir| dir.join("opendeck"));
    from_plugin.into_iter().chain(usual).find(|dir| dir.join("profiles").is_dir())
}

/// Where this plugin keeps its own files.
pub fn data_dir() -> Option<PathBuf> {
    user_dir("XDG_DATA_HOME", ".local/share").map(|dir| dir.join("opendeck-advanced-profile-switcher"))
}

fn user_dir(linux_variable: &str, linux_default: &str) -> Option<PathBuf> {
    let variable = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        variable("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(variable("HOME")?.join("Library/Application Support"))
    } else {
        variable(linux_variable).or_else(|| Some(variable("HOME")?.join(linux_default)))
    }
}

/// OpenDeck's program: the one that started this plugin.
pub fn find_program() -> Option<PathBuf> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let me = sysinfo::get_current_pid().ok()?;
    let mut system = System::new().ok()?;
    let mut look_up = |pid| {
        let what = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, what);
        system.process(pid).map(|process| (process.parent(), process.exe().map(Path::to_path_buf)))
    };
    let parent = look_up(me)?.0?;
    // Never run some other program that happened to start this one.
    look_up(parent)?.1.filter(|exe| is_opendeck(exe))
}

fn is_opendeck(exe: &Path) -> bool {
    exe.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().contains("opendeck"))
}

pub struct OpenDeck {
    profiles_dir: Option<PathBuf>,
    program: Option<PathBuf>,
    /// Device ID -> the profile it was last told to switch to.
    pending: Mutex<HashMap<String, (String, Instant)>>,
    /// Switches run one at a time, so that they arrive in order.
    turn: tokio::sync::Mutex<()>,
}

impl OpenDeck {
    pub fn new(config_dir: Option<PathBuf>, program: Option<PathBuf>) -> Self {
        OpenDeck {
            profiles_dir: config_dir.map(|dir| dir.join("profiles")),
            program,
            pending: Mutex::default(),
            turn: Default::default(),
        }
    }

    /// The path of a device's folder or file, unless its ID could lead somewhere else.
    fn device_path(&self, name: &str) -> Option<PathBuf> {
        let safe = !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.');
        Some(self.profiles_dir.as_ref()?.join(safe.then_some(name)?))
    }

    /// A device's profiles, sorted by name. A profile in a folder is called "folder/name".
    pub fn profiles(&self, device: &str) -> Vec<String> {
        let mut found = Vec::new();
        let Some(dir) = self.device_path(device) else { return found };
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() {
                for inner in std::fs::read_dir(entry.path()).into_iter().flatten().flatten() {
                    found.extend(profile_name(&inner.file_name().to_string_lossy()).map(|inner| format!("{name}/{inner}")));
                }
            } else {
                found.extend(profile_name(&name));
            }
        }
        found.sort_by_key(|name| (name.to_lowercase(), name.clone()));
        found.dedup();
        found
    }

    /// The profile a device is on, according to OpenDeck.
    fn saved_profile(&self, device: &str) -> Option<String> {
        // While OpenDeck saves the file, it is briefly only there under one of the other names.
        ["json", "json.temp", "json.bak", "json"].iter().find_map(|extension| {
            let text = std::fs::read(self.device_path(&format!("{device}.{extension}"))?).ok()?;
            Some(serde_json::from_slice::<Value>(&text).ok()?.get("selected_profile")?.as_str()?.to_string())
        })
    }

    /// The profile a device is on, or is just switching to. Without the second part, pressing
    /// "next" twice quickly would only move one profile.
    pub fn current_profile(&self, device: &str) -> Option<String> {
        let saved = self.saved_profile(device);
        let mut pending = self.pending.lock().unwrap();
        if let Some((profile, since)) = pending.get(device) {
            if saved.as_ref() != Some(profile) && since.elapsed() < PENDING {
                return Some(profile.clone());
            }
            pending.remove(device);
        }
        saved
    }

    /// Notes where a device is going. Call it before `switch`.
    pub fn expect(&self, device: &str, profile: &str) {
        self.pending.lock().unwrap().insert(device.to_string(), (profile.to_string(), Instant::now()));
    }

    /// Asks OpenDeck to switch a device to the profile given to `expect`. The profile must exist, because OpenDeck
    /// makes a new, empty one for a name it doesn't know.
    pub async fn switch(&self, device: &str, profile: &str) -> Result<(), String> {
        let _turn = self.turn.lock().await;
        if !self.is_expecting(device, profile) {
            return Ok(()); // The button was pressed again in the meantime: go straight to the newest one.
        }
        let result = self.send(device, profile).await;
        if result.is_err() {
            self.pending.lock().unwrap().remove(device);
        }
        // The program only hands the message over, so give OpenDeck a moment to act on it.
        // `current_profile` stops expecting the switch as soon as it sees that it happened.
        let started = Instant::now();
        while result.is_ok() && started.elapsed() < PENDING && self.is_expecting(device, profile) {
            self.current_profile(device);
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        result
    }

    fn is_expecting(&self, device: &str, profile: &str) -> bool {
        self.pending.lock().unwrap().get(device).is_some_and(|(newest, _)| newest == profile)
    }

    async fn send(&self, device: &str, profile: &str) -> Result<(), String> {
        let program = self.program.as_ref().ok_or("OpenDeck's program was not found")?;
        if !self.profiles(device).iter().any(|name| name == profile) {
            return Err(format!("the profile \"{profile}\" does not exist"));
        }
        let mut child = tokio::process::Command::new(program)
            .args(["--process-message", &switch_message(device, profile)])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("could not start {}: {error}", program.display()))?;
        match tokio::time::timeout(COMMAND_TIMEOUT, child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(format!("OpenDeck's program ended with {status}")),
            Ok(Err(error)) => Err(format!("OpenDeck's program failed: {error}")),
            Err(_) => Err("OpenDeck's program did not answer".to_string()),
        }
    }
}

fn profile_name(file: &str) -> Option<String> {
    [".json", ".json.bak", ".json.temp"].iter().find_map(|end| file.strip_suffix(end)).map(str::to_string)
}

fn switch_message(device: &str, profile: &str) -> String {
    // On Windows, "|" separates the arguments that OpenDeck's program passes on. It can only be
    // inside a text here, where JSON allows writing it differently.
    json!({ "event": "switchProfile", "device": device, "profile": profile }).to_string().replace('|', "\\u007c")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up settings folder, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("aps-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("profiles/dev-1/Games")).unwrap();
            let folder = Folder(dir);
            for file in ["dev-1/work.json", "dev-1/Default.json", "dev-1/Games/Chess.json", "dev-1/Saving.json.bak", "dev-1/notes.txt"] {
                folder.write(file, "{}");
            }
            folder
        }

        fn write(&self, file: &str, text: &str) {
            std::fs::write(self.0.join("profiles").join(file), text).unwrap();
        }

        fn opendeck(&self) -> OpenDeck {
            OpenDeck::new(Some(self.0.clone()), None)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn profiles_are_listed_with_their_folder() {
        let folder = Folder::new("list");
        assert_eq!(folder.opendeck().profiles("dev-1"), ["Default", "Games/Chess", "Saving", "work"]);
        assert!(folder.opendeck().profiles("unknown").is_empty());
        assert!(folder.opendeck().profiles("../profiles/dev-1").is_empty());
        assert!(OpenDeck::new(None, None).profiles("dev-1").is_empty());
    }

    #[test]
    fn the_current_profile_is_found_even_while_opendeck_saves() {
        let folder = Folder::new("current");
        assert_eq!(folder.opendeck().current_profile("dev-1"), None);
        folder.write("dev-1.json.bak", r#"{"selected_profile":"work"}"#);
        assert_eq!(folder.opendeck().current_profile("dev-1").unwrap(), "work");
        folder.write("dev-1.json", r#"{"selected_profile":"Games/Chess"}"#);
        assert_eq!(folder.opendeck().current_profile("dev-1").unwrap(), "Games/Chess");
    }

    #[test]
    fn a_switch_on_its_way_counts_as_the_current_profile() {
        let folder = Folder::new("pending");
        let deck = folder.opendeck();
        folder.write("dev-1.json", r#"{"selected_profile":"Default"}"#);
        deck.expect("dev-1", "work");
        assert_eq!(deck.current_profile("dev-1").unwrap(), "work");
        folder.write("dev-1.json", r#"{"selected_profile":"work"}"#);
        assert_eq!(deck.current_profile("dev-1").unwrap(), "work");
        // It arrived, so from now on the file is right again.
        folder.write("dev-1.json", r#"{"selected_profile":"Default"}"#);
        assert_eq!(deck.current_profile("dev-1").unwrap(), "Default");
    }

    #[tokio::test]
    async fn a_failed_switch_is_forgotten() {
        let folder = Folder::new("failed");
        let deck = folder.opendeck();
        folder.write("dev-1.json", r#"{"selected_profile":"Default"}"#);
        deck.expect("dev-1", "work");
        assert!(deck.switch("dev-1", "work").await.is_err());
        assert_eq!(deck.current_profile("dev-1").unwrap(), "Default");
    }

    #[test]
    fn messages_survive_the_way_windows_passes_them_on() {
        let message = switch_message("dev-1", "a|\"b\"");
        assert!(!message.contains('|'));
        let read: Value = serde_json::from_str(&message).unwrap();
        assert_eq!(read, json!({ "event": "switchProfile", "device": "dev-1", "profile": "a|\"b\"" }));
    }

    #[test]
    fn only_opendeck_is_run() {
        assert!(is_opendeck(Path::new("/usr/bin/opendeck")));
        assert!(is_opendeck(Path::new("/opt/OpenDeck.exe")));
        assert!(!is_opendeck(Path::new("/home/opendeck/bash")));
        // The tests aren't started by OpenDeck.
        assert_eq!(find_program(), None);
    }
}
