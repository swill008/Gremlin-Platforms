// SPDX-License-Identifier: GPL-3.0-only

//! Where the user's data lives (Python `gremlin/util.py`: `userprofile_path`, `data_folder`,
//! `modules_dir`, `logs_dir`, `profiles_dir`, `scripts_dir`, `export_dir`, `history_dir`,
//! `ensure_data_folders`, `freeze_start_folders`, `announce_folder_fallbacks`) and the updates
//! folder (Python `gremlin/updater.py: updates_dir`).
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

/// The folder below `%USERPROFILE%` for `configuration.json` and the default user data (Python
/// `USER_DATA_FOLDER`).
pub const USER_DATA_FOLDER: &str = "Gremlin Platforms";

#[derive(Default)]
struct State {
    /// Folders fixed for the session (Python `_start_folders`).
    start: HashMap<&'static str, PathBuf>,
    /// Chosen folders that could not be made or reached, by the chosen path, in the order they
    /// were met: the default folder used instead (Python `_fallbacks`).
    fallbacks: Vec<(String, String)>,
    told: HashSet<String>,
}

/// The folder lookups of one program run.
pub struct DataFolders {
    profile: PathBuf,
    config: Option<Arc<Config>>,
    state: Mutex<State>,
}

/// Python `Path.resolve()` for a folder that exists, without the `\\?\` form `canonicalize`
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
        }
    }

    /// `%USERPROFILE%\Gremlin Platforms` (Python `userprofile_path`).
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
    /// layer above to show (Python `announce_folder_fallbacks`).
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

    /// The folder that holds user files (Python `data_folder`): the one chosen in Options when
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
                if std::fs::create_dir_all(&path).is_ok() && path.is_dir() {
                    return resolved(&path).display().to_string();
                }
                self.note_fallback(&chosen, &root);
            }
        }
        // Never an error: a profile folder that cannot be made is still the answer.
        let _ = std::fs::create_dir_all(&root);
        root.display().to_string()
    }

    /// The folder for one kind of file (Python `_configured_child`): the one chosen in Options,
    /// else `name` in the data folder, else (a data folder that cannot be written) `name` in the
    /// user's profile folder (01 S126).
    fn configured_child(&self, key: &str, name: &str) -> PathBuf {
        let raw = self.files_setting(key);
        if !raw.is_empty() && raw != "." {
            let path = PathBuf::from(&raw);
            if path.is_absolute() {
                if std::fs::create_dir_all(&path).is_ok() && path.is_dir() {
                    return resolved(&path);
                }
                self.note_fallback(&raw, &Path::new(&self.data_folder()).join(name));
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

    /// The Device Library's folder (`device_library.folder()`): saved setups and autosaves.
    pub fn library_dir(&self) -> PathBuf {
        self.configured_child("device-library-folder", "device library")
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

    /// Where downloaded updates are kept: `updates` in the data folder (Python
    /// `updater.updates_dir`; the folder is made by the download, not here).
    pub fn updates_dir(&self) -> PathBuf {
        Path::new(&self.data_folder()).join("updates")
    }

    /// Creates the data folder and the folders inside it (Python `ensure_data_folders`).
    pub fn ensure_data_folders(&self) {
        self.modules_dir();
        self.logs_dir();
        self.profiles_dir();
        self.scripts_dir();
        self.export_dir();
        self.history_dir();
        self.plugins_dir();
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

    /// Python `test_user_data_lives_in_gremlin_platforms` (test_user_data_folder.py).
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

    /// Python `test_a_missing_data_folder_uses_the_default_and_says_so_once` (test_batch2_B1.py).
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

    /// Python `test_a_data_folder_that_cannot_be_written_never_stops_folder_lookups`.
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

    /// Python `test_the_logs_folder_stays_until_the_next_start`.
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
}
