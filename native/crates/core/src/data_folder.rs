// SPDX-License-Identifier: GPL-3.0-only

//! Where the user's data lives (`userprofile_path`, `data_folder`,
//! `modules_dir`, `logs_dir`, `profiles_dir`, `scripts_dir`, `export_dir`, `history_dir`,
//! `ensure_data_folders`, `freeze_start_folders`, `announce_folder_fallbacks`) and the updates
//! folder.
//!
//! The default data folder is `%USERPROFILE%\Gremlin Platforms`; Options can choose another
//! (`global/files/data-folder`) and a folder for each kind (`global/files/<name>-folder`). A
//! chosen folder that cannot be made or reached falls back to the default one, said once
//! ([`DataFolders::announce_folder_fallbacks`]). A lookup never fails: callers only need a path.
//! The data and logs folders are fixed for the session by [`DataFolders::freeze_start_folders`]
//! (a change in Options takes effect on the next start). No Windows calls: the caller hands in
//! the user's profile folder.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::config::{Config, Notice, Value};
use crate::sync::lock;

/// The folder below `%USERPROFILE%` for `configuration.json` and the default user data.
pub const USER_DATA_FOLDER: &str = "Gremlin Platforms";

/// Where the Action Library's folder is (10 S84, 01 S124): named `action library` (see
/// [`crate::action_library::FOLDER_NAME`]) in the parent of the Device Library's folder, so it
/// follows that folder's Move... With the Device Library at a drive's root (no parent), the
/// data folder holds it. The one rule of where the folder is: the program's install and the
/// Move... step both ask here.
pub fn action_library_dir(device_library: &Path, data_folder: &Path) -> PathBuf {
    device_library
        .parent()
        .unwrap_or(data_folder)
        .join(crate::action_library::FOLDER_NAME)
}

#[derive(Default)]
struct State {
    /// Folders fixed for the session.
    start: HashMap<&'static str, PathBuf>,
    /// Chosen folders that could not be made or reached, by the chosen path, in the order they
    /// were met: the default folder used instead.
    fallbacks: Vec<(String, String)>,
    told: HashSet<String>,
    /// Paths the test-home fence refused, each said once.
    told_fence: HashSet<String>,
}

/// The folder lookups of one program run.
pub struct DataFolders {
    profile: PathBuf,
    config: Option<Arc<Config>>,
    state: Mutex<State>,
    /// Test mode (13 S137): the marked test home; nothing chosen outside it is used.
    test_home: Option<PathBuf>,
}

/// `path` with `.` and `..` worked out, without touching the disk.
fn lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// True when `path` is `home` or below it (letter case ignored, as on Windows).
fn inside(home: &Path, path: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(lexical(&resolved(p)).to_string_lossy().to_lowercase());
    lower(path).starts_with(lower(home))
}

/// The resolved path of a folder that exists, without the `\\?\` form `canonicalize`
/// gives on Windows.
fn resolved(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

impl DataFolders {
    /// `user_profile` is `%USERPROFILE%`; `config` supplies the folders chosen in Options (none:
    /// every folder is the default).
    pub fn new(user_profile: impl Into<PathBuf>, config: Option<Arc<Config>>) -> Self {
        Self {
            profile: user_profile.into(),
            config,
            state: Mutex::new(State::default()),
            test_home: None,
        }
    }

    /// Fences these lookups to the test home `home` (13 S137): a folder setting outside it falls
    /// back to the default inside it, said once in `system.log`.
    #[must_use]
    pub fn with_test_home(mut self, home: PathBuf) -> Self {
        self.test_home = Some(lexical(&resolved(&home)));
        self
    }

    /// The test home the lookups are fenced to; none outside test mode.
    pub fn test_home(&self) -> Option<&Path> {
        self.test_home.as_deref()
    }

    /// True when `path` may be used: always without a fence, else only inside the test home.
    pub fn allows(&self, path: &Path) -> bool {
        self.test_home
            .as_deref()
            .is_none_or(|home| inside(home, path))
    }

    /// The paths that sit inside the test home (all of them without a fence); each one left out
    /// is said once in `system.log` (a Recent profile or the last profile outside the home is
    /// not opened).
    pub fn keep_inside(&self, paths: Vec<String>) -> Vec<String> {
        paths
            .into_iter()
            .filter(|path| {
                let keep = self.allows(Path::new(path));
                if !keep {
                    self.note_fence(path, "a profile");
                }
                keep
            })
            .collect()
    }

    /// The folders chosen in Options that were not used, with the folder used instead, in the
    /// order they were met (`test.paths` answers them).
    pub fn fallbacks(&self) -> Vec<(String, String)> {
        lock(&self.state).fallbacks.clone()
    }

    /// Said once per path: the test home's fence refused it.
    fn note_fence(&self, chosen: &str, what: &str) {
        let mut state = lock(&self.state);
        if !state.told_fence.insert(chosen.to_owned()) {
            return;
        }
        log::warn!(
            target: "system",
            "Test mode: {what} {chosen} is outside the test home and is not used."
        );
    }

    /// `%USERPROFILE%\Gremlin Platforms`.
    pub fn userprofile_path(&self) -> PathBuf {
        resolved(&self.profile.join(USER_DATA_FOLDER))
    }

    /// A text setting below `global/files`, trimmed; empty when it is missing or unreadable.
    fn files_setting(&self, key: &str) -> String {
        let Some(config) = &self.config else {
            return String::new();
        };
        if !config.exists("global", "files", key) {
            return String::new();
        }
        match config.value("global", "files", key) {
            Ok(Value::Text(text) | Value::Path(text)) => text.trim().to_owned(),
            _ => String::new(),
        }
    }

    fn note_fallback(&self, chosen: &str, used: &Path) {
        let mut state = lock(&self.state);
        if state.fallbacks.iter().any(|(c, _)| c == chosen) {
            return;
        }
        let used = used.display().to_string();
        log::warn!(
            target: "system",
            "The folder {chosen} could not be made or reached; {used} is used instead."
        );
        state.fallbacks.push((chosen.to_owned(), used));
    }

    /// Tells the user once per session, once the main window is up, that a folder chosen in
    /// Options could not be reached and the default is used (01 Q5, S126). The notice is for the
    /// layer above to show.
    pub fn announce_folder_fallbacks(&self) -> Option<Notice> {
        let mut state = lock(&self.state);
        let new: Vec<(String, String)> = state
            .fallbacks
            .iter()
            .filter(|(chosen, _)| !state.told.contains(chosen))
            .cloned()
            .collect();
        if new.is_empty() {
            return None;
        }
        for (chosen, _) in &new {
            state.told.insert(chosen.clone());
        }
        let lines: Vec<String> = new
            .iter()
            .map(|(chosen, used)| format!("{chosen}\n  -> {used}"))
            .collect();
        Some(Notice {
            title: "Folder Not Found".to_owned(),
            message: format!(
                "A folder chosen in Options could not be made or reached, so the default \
                 folder is used until it is back:\n{}",
                lines.join("\n")
            ),
        })
    }

    /// At start: the data folder and the logs folder are fixed until the next start (01 S125,
    /// Q4).
    pub fn freeze_start_folders(&self) {
        lock(&self.state).start.clear();
        let data = PathBuf::from(self.data_folder());
        let logs = self.logs_dir();
        let mut state = lock(&self.state);
        state.start.insert("data", data);
        state.start.insert("logs", logs);
    }

    /// The folder that holds user files: the one chosen in Options when
    /// it can be made, else the Gremlin Platforms folder in the user's profile.
    /// `configuration.json` stays in the profile folder so the setting can be found.
    pub fn data_folder(&self) -> String {
        if let Some(path) = lock(&self.state).start.get("data") {
            return path.display().to_string();
        }
        let chosen = self.files_setting("data-folder");
        let chosen = if chosen == "." { String::new() } else { chosen };
        let root = self.userprofile_path();
        if !chosen.is_empty() {
            let path = PathBuf::from(&chosen);
            if path.is_absolute() {
                if !self.allows(&path) {
                    self.note_fence(&chosen, "the folder");
                    self.note_fallback(&chosen, &root);
                } else if std::fs::create_dir_all(&path).is_ok() && path.is_dir() {
                    return resolved(&path).display().to_string();
                } else {
                    self.note_fallback(&chosen, &root);
                }
            }
        }
        // Never an error: a profile folder that cannot be made is still the answer.
        let _ = std::fs::create_dir_all(&root);
        root.display().to_string()
    }

    /// The folder for one kind of file: the one chosen in Options,
    /// else `name` in the data folder, else (a data folder that cannot be written) `name` in the
    /// user's profile folder (01 S126).
    fn configured_child(&self, key: &str, name: &str) -> PathBuf {
        let raw = self.files_setting(key);
        if !raw.is_empty() && raw != "." {
            let path = PathBuf::from(&raw);
            if path.is_absolute() {
                if !self.allows(&path) {
                    self.note_fence(&raw, "the folder");
                    self.note_fallback(&raw, &Path::new(&self.data_folder()).join(name));
                } else if std::fs::create_dir_all(&path).is_ok() && path.is_dir() {
                    return resolved(&path);
                } else {
                    self.note_fallback(&raw, &Path::new(&self.data_folder()).join(name));
                }
            }
        }
        let path = Path::new(&self.data_folder()).join(name);
        if std::fs::create_dir_all(&path).is_ok() {
            return path;
        }
        let fallback = self.userprofile_path().join(name);
        if fallback != path {
            self.note_fallback(&path.display().to_string(), &fallback);
            let _ = std::fs::create_dir_all(&fallback);
            return fallback;
        }
        path
    }

    fn child_dir(&self, name: &str) -> PathBuf {
        self.configured_child(&format!("{name}-folder"), name)
    }

    /// The Device Library's folder (the Library's folder): saved setups and autosaves.
    pub fn library_dir(&self) -> PathBuf {
        self.configured_child("device-library-folder", "device library")
    }

    /// The Action Library's folder (10 S84, 01 S124): beside the Device Library's, moving with it
    /// ([`action_library_dir`]). No setting, and not in [`Self::kinds`]: Options does not name it
    /// and nothing makes it here (the store makes it at its first write).
    pub fn action_library_dir(&self) -> PathBuf {
        action_library_dir(&self.library_dir(), Path::new(&self.data_folder()))
    }

    /// Device files, pictures and imported copies.
    pub fn modules_dir(&self) -> PathBuf {
        self.child_dir("modules")
    }

    /// The live log and the diagnostic logs (fixed at start: [`Self::freeze_start_folders`]).
    pub fn logs_dir(&self) -> PathBuf {
        if let Some(path) = lock(&self.state).start.get("logs") {
            return path.clone();
        }
        self.child_dir("logs")
    }

    /// The folder the profile dialogs open in.
    pub fn profiles_dir(&self) -> PathBuf {
        self.child_dir("profiles")
    }

    /// User scripts.
    pub fn scripts_dir(&self) -> PathBuf {
        self.child_dir("scripts")
    }

    /// Device packs saved from the program.
    pub fn export_dir(&self) -> PathBuf {
        self.child_dir("export")
    }

    /// The program's history: every saved change.
    pub fn history_dir(&self) -> PathBuf {
        self.child_dir("history")
    }

    /// Program plugins the user added: one folder per plugin, and the plugins' state file
    /// (15 S2). Shipped plugins are in the program folder, not here.
    pub fn plugins_dir(&self) -> PathBuf {
        self.child_dir("plugins")
    }

    /// Where downloaded updates are kept: `updates` in the data folder
    /// (the folder is made by the download, not here).
    pub fn updates_dir(&self) -> PathBuf {
        Path::new(&self.data_folder()).join("updates")
    }

    /// The profiles' recovery copies (04 S94): `recovery` in the data folder, not set in Options
    /// and not made here (the first copy saved makes it). The one place it is named: the open
    /// profile's recovery and the update window's scan (16 S277) both ask here.
    pub fn recovery_dir(&self) -> PathBuf {
        Path::new(&self.data_folder()).join("recovery")
    }

    /// Each kind of folder with its Options name and where this start keeps it (01 S236).
    /// The one list of the kinds: [`Self::ensure_data_folders`] and the doctor use it. The
    /// `program.folders` answer keeps its own keys.
    pub fn kinds(&self) -> Vec<(&'static str, PathBuf)> {
        vec![
            ("profiles", self.profiles_dir()),
            ("modules", self.modules_dir()),
            ("scripts", self.scripts_dir()),
            ("export", self.export_dir()),
            ("logs", self.logs_dir()),
            ("history", self.history_dir()),
            ("plugins", self.plugins_dir()),
            ("device library", self.library_dir()),
        ]
    }

    /// Creates the data folder and the folders inside it (each lookup makes its folder).
    pub fn ensure_data_folders(&self) {
        self.kinds();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SystemClock;
    use crate::config::PropertyType;
    use serde_json::Map;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A fresh temporary folder, removed at the end of the test.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("gremlin-data-folder-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap_or_default();
            Self(path)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The program's profile folder `home` below the test folder, and settings the test sets.
    fn folders(dir: &Dir) -> (DataFolders, Arc<Config>) {
        let config = Arc::new(Config::open(dir.0.join("c.json"), Arc::new(SystemClock)));
        for key in [
            "data-folder",
            "modules-folder",
            "logs-folder",
            "profiles-folder",
            "scripts-folder",
            "export-folder",
            "history-folder",
            "plugins-folder",
        ] {
            config
                .register(
                    "global",
                    "files",
                    key,
                    PropertyType::String,
                    Value::Text(String::new()),
                    "",
                    Map::new(),
                    false,
                )
                .unwrap();
        }
        (
            DataFolders::new(dir.0.join("home"), Some(Arc::clone(&config))),
            config,
        )
    }

    fn choose(config: &Config, key: &str, value: &Path) {
        config
            .set(
                "global",
                "files",
                key,
                Value::Text(value.display().to_string()),
            )
            .unwrap();
    }

    fn home(dir: &Dir) -> PathBuf {
        dir.0.join("home").join(USER_DATA_FOLDER)
    }

    /// User data lives in the Gremlin Platforms folder.
    #[test]
    fn user_data_lives_in_gremlin_platforms() {
        assert_eq!(USER_DATA_FOLDER, "Gremlin Platforms");
        let dir = Dir::new();
        let (f, _) = folders(&dir);
        assert_eq!(f.userprofile_path(), resolved(&home(&dir)));
        assert!(f.data_folder().ends_with("Gremlin Platforms"));
    }

    /// Every default folder is a child of the data folder, made on the first lookup, and the
    /// updates folder is `updates` there (not made).
    #[test]
    fn default_folders_are_children_of_the_data_folder() {
        let dir = Dir::new();
        let (f, _) = folders(&dir);
        let data = PathBuf::from(f.data_folder());
        assert_eq!(f.modules_dir(), data.join("modules"));
        assert_eq!(f.logs_dir(), data.join("logs"));
        assert_eq!(f.profiles_dir(), data.join("profiles"));
        assert_eq!(f.scripts_dir(), data.join("scripts"));
        assert_eq!(f.export_dir(), data.join("export"));
        assert_eq!(f.history_dir(), data.join("history"));
        assert_eq!(f.plugins_dir(), data.join("plugins"));
        f.ensure_data_folders();
        for name in [
            "modules", "logs", "profiles", "scripts", "export", "history", "plugins",
        ] {
            assert!(data.join(name).is_dir(), "{name}");
        }
        assert_eq!(f.updates_dir(), data.join("updates"));
        assert!(!data.join("updates").exists());
        assert!(f.announce_folder_fallbacks().is_none());
    }

    /// 04 S94, 16 S277: the recovery copies' folder is `recovery` in the data folder, the chosen
    /// one too, and asking for it makes nothing. Fails on the old code: there was no
    /// `recovery_dir` (the open profile's recovery and the converter's scan each joined the name).
    #[test]
    fn recovery_dir_is_the_data_folders_recovery() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let data = PathBuf::from(f.data_folder());
        assert_eq!(f.recovery_dir(), data.join("recovery"));
        assert!(!data.join("recovery").exists());
        let chosen = dir.0.join("elsewhere");
        choose(&config, "data-folder", &chosen);
        assert_eq!(f.recovery_dir(), resolved(&chosen).join("recovery"));
    }

    /// Fails on the old code: no `kinds` list existed (each caller kept its own).
    #[test]
    fn kinds_lists_every_folder_with_its_options_name() {
        let dir = Dir::new();
        let (f, _) = folders(&dir);
        let names: Vec<&str> = f.kinds().iter().map(|(k, _)| *k).collect();
        assert_eq!(
            names,
            [
                "profiles",
                "modules",
                "scripts",
                "export",
                "logs",
                "history",
                "plugins",
                "device library"
            ]
        );
        let data = PathBuf::from(f.data_folder());
        assert_eq!(f.kinds()[0].1, data.join("profiles"));
    }

    /// 10 S84, 01 S124: the Action Library's folder sits beside the Device Library's: the
    /// default, a chosen Device Library folder, and one at a drive's root. Fails on the old
    /// code: there was no `action_library_dir`.
    #[test]
    fn the_action_library_sits_beside_the_device_library() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let data = PathBuf::from(f.data_folder());
        assert_eq!(f.action_library_dir(), data.join("action library"));
        config
            .register(
                "global",
                "files",
                "device-library-folder",
                PropertyType::String,
                Value::Text(String::new()),
                "",
                Map::new(),
                false,
            )
            .unwrap();
        let chosen = dir.0.join("Games").join("Libs").join("Mine");
        choose(&config, "device-library-folder", &chosen);
        assert_eq!(
            f.action_library_dir(),
            resolved(&dir.0.join("Games").join("Libs")).join("action library")
        );
        // A Device Library at a drive's root has no parent: the data folder holds it.
        let root = Path::new(if cfg!(windows) { "D:\\" } else { "/" });
        assert_eq!(
            action_library_dir(root, Path::new("C:\\data")),
            Path::new("C:\\data").join("action library")
        );
        assert_eq!(
            action_library_dir(Path::new("D:\\Libs\\Mine"), Path::new("C:\\data")),
            Path::new("D:\\Libs").join("action library")
        );
    }

    /// 10 S84: no setting holds the Action Library's folder and Options' folder list does not
    /// name it. Passes on the old code by design: a guard.
    #[test]
    fn the_action_library_has_no_setting_and_no_folders_row() {
        let dir = Dir::new();
        let (f, _) = folders(&dir);
        assert!(f.kinds().iter().all(|(k, _)| !k.contains("action")));
        let keys: Vec<&str> = crate::settings_registry::SPECS
            .iter()
            .map(|s| s.name)
            .collect();
        assert!(
            keys.iter().all(|k| !k.contains("action-library")),
            "{keys:?}"
        );
        f.ensure_data_folders();
        assert!(!PathBuf::from(f.data_folder())
            .join("action library")
            .exists());
    }

    /// A missing data folder uses the default and says so once.
    #[test]
    fn a_missing_data_folder_uses_the_default_and_says_so_once() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let blocker = dir.0.join("a file");
        std::fs::write(&blocker, "x").unwrap();
        let wanted = blocker.join("data"); // like an unplugged drive
        choose(&config, "data-folder", &wanted);
        assert_eq!(PathBuf::from(f.data_folder()), resolved(&home(&dir)));
        let notice = f.announce_folder_fallbacks().expect("told");
        f.data_folder();
        assert!(f.announce_folder_fallbacks().is_none(), "once per session");
        assert_eq!(notice.title, "Folder Not Found");
        assert!(notice.message.contains(&wanted.display().to_string()));
        assert!(notice
            .message
            .contains(&resolved(&home(&dir)).display().to_string()));
    }

    /// A data folder that cannot be written never stops folder lookups.
    #[test]
    fn a_folder_that_cannot_be_made_falls_back_to_the_profile_one() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let data = dir.0.join("data");
        std::fs::create_dir_all(&data).unwrap();
        choose(&config, "data-folder", &data);
        // The data folder is there, but its logs folder can't be made (a file).
        std::fs::write(data.join("logs"), "x").unwrap();
        assert_eq!(f.logs_dir(), f.userprofile_path().join("logs"));
        assert!(f.announce_folder_fallbacks().is_some());
    }

    /// A folder chosen for one kind is used and made; "." and a relative path mean the default.
    #[test]
    fn a_chosen_folder_is_made_and_used() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let mine = dir.0.join("my").join("scripts");
        choose(&config, "scripts-folder", &mine);
        assert_eq!(f.scripts_dir(), resolved(&mine));
        assert!(mine.is_dir());
        config
            .set(
                "global",
                "files",
                "profiles-folder",
                Value::Text(".".into()),
            )
            .unwrap();
        config
            .set(
                "global",
                "files",
                "export-folder",
                Value::Text("rel".into()),
            )
            .unwrap();
        let data = PathBuf::from(f.data_folder());
        assert_eq!(f.profiles_dir(), data.join("profiles"));
        assert_eq!(f.export_dir(), data.join("export"));
        assert!(f.announce_folder_fallbacks().is_none());
    }

    /// The logs folder stays until the next start.
    #[test]
    fn the_logs_folder_stays_until_the_next_start() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let first = dir.0.join("first logs");
        choose(&config, "logs-folder", &first);
        f.freeze_start_folders();
        choose(&config, "logs-folder", &dir.0.join("second logs"));
        choose(&config, "data-folder", &dir.0.join("second data"));
        assert_eq!(f.logs_dir(), resolved(&first));
        assert_eq!(PathBuf::from(f.data_folder()), resolved(&home(&dir)));
    }

    /// No settings at all: every folder is the default one.
    #[test]
    fn without_settings_every_folder_is_the_default() {
        let dir = Dir::new();
        let f = DataFolders::new(dir.0.join("home"), None);
        assert_eq!(
            f.profiles_dir(),
            PathBuf::from(f.data_folder()).join("profiles")
        );
    }

    /// 13 S137: a copied configuration that points at folders outside the test home resolves
    /// inside it (it fails on the old code: the folders were used as chosen).
    #[test]
    fn a_fenced_home_replaces_every_folder_outside_it() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let f = f.with_test_home(dir.0.join("home"));
        let outside = dir.0.join("outside");
        for key in [
            "data-folder",
            "modules-folder",
            "logs-folder",
            "profiles-folder",
            "scripts-folder",
            "export-folder",
            "history-folder",
            "plugins-folder",
        ] {
            choose(&config, key, &outside.join(key));
        }
        let data = PathBuf::from(f.data_folder());
        assert_eq!(data, resolved(&home(&dir)));
        assert_eq!(f.modules_dir(), data.join("modules"));
        assert_eq!(f.logs_dir(), data.join("logs"));
        assert_eq!(f.profiles_dir(), data.join("profiles"));
        assert_eq!(f.scripts_dir(), data.join("scripts"));
        assert_eq!(f.export_dir(), data.join("export"));
        assert_eq!(f.history_dir(), data.join("history"));
        assert_eq!(f.plugins_dir(), data.join("plugins"));
        assert!(!outside.exists(), "nothing was made outside the home");
        assert_eq!(f.fallbacks().len(), 8);
    }

    /// A folder inside the home is kept; `..` and letter case do not get around the fence.
    #[test]
    fn the_fence_keeps_folders_inside_and_sees_through_dots_and_case() {
        let dir = Dir::new();
        let (f, config) = folders(&dir);
        let f = f.with_test_home(dir.0.join("home"));
        let mine = dir.0.join("home").join("mine");
        choose(&config, "scripts-folder", &mine);
        assert_eq!(f.scripts_dir(), resolved(&mine));
        assert!(f.allows(&mine));
        assert!(!f.allows(&dir.0.join("home").join("..").join("other")));
        let upper = PathBuf::from(
            dir.0
                .join("home")
                .join("X")
                .to_string_lossy()
                .to_uppercase(),
        );
        assert!(f.allows(&upper));
        assert!(f.fallbacks().is_empty());
    }

    /// Without a fence everything is allowed; the Recent list outside the home is dropped
    /// with one log line per path.
    #[test]
    fn without_a_fence_all_is_allowed_and_with_one_recent_profiles_outside_drop() {
        let dir = Dir::new();
        let (f, _) = folders(&dir);
        assert!(f.test_home().is_none());
        assert!(f.allows(Path::new(r"C:\anywhere")));
        let inside_one = dir.0.join("home").join("a.xml").display().to_string();
        let outside_one = dir.0.join("elsewhere").join("b.xml").display().to_string();
        let list = vec![inside_one.clone(), outside_one.clone()];
        assert_eq!(f.keep_inside(list.clone()), list);
        let f = f.with_test_home(dir.0.join("home"));
        assert_eq!(
            f.test_home(),
            Some(lexical(&resolved(&dir.0.join("home"))).as_path())
        );
        assert_eq!(f.keep_inside(list), vec![inside_one]);
    }
}
