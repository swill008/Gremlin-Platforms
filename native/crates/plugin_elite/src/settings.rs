// SPDX-License-Identifier: GPL-3.0-only
//! The plugin's settings: Elite's Bindings folder (S14), kept in `<data folder>/settings.json`.
//!
//! In test mode a folder is accepted only under `GREMLIN_TEST_PLUGINS_DIR`; the real standard
//! folder is refused there, so a test never reads the user's own Elite files.

use crate::util::{read_text_limited, write_atomic};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "settings.json";

/// The stored settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// Elite's `Options\Bindings` folder; None = the standard folder.
    pub elite_folder: Option<PathBuf>,
    /// The game's `ControlSchemes` folder (holds the game's own presets); None = look in the usual places.
    pub schemes_folder: Option<PathBuf>,
}

/// `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings`.
pub fn standard_folder() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    base.join("Frontier Developments")
        .join("Elite Dangerous")
        .join("Options")
        .join("Bindings")
}

/// Where the game keeps its own presets, in the usual install places (not used in test mode).
pub fn usual_schemes_folders() -> Vec<PathBuf> {
    let tail = ["Products", "elite-dangerous-odyssey-64", "ControlSchemes"];
    let roots = [
        r"C:\Program Files (x86)\Steam\steamapps\common\Elite Dangerous",
        r"C:\Program Files (x86)\Frontier\EDLaunch",
        r"C:\Program Files\Epic Games\EliteDangerous",
    ];
    roots
        .iter()
        .map(|r| tail.iter().fold(PathBuf::from(r), |p, t| p.join(t)))
        .collect()
}

impl Settings {
    /// Reads the settings file; none or a damaged one is the default.
    pub fn load(data: &Path) -> Settings {
        let Ok(text) = read_text_limited(&data.join(FILE_NAME), 64 * 1024) else {
            return Settings::default();
        };
        let Ok(root) = serde_json::from_str::<Value>(&text) else {
            return Settings::default();
        };
        let path_of = |k: &str| {
            root.get(k)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
        };
        Settings {
            elite_folder: path_of("eliteFolder"),
            schemes_folder: path_of("schemesFolder"),
        }
    }

    /// Keeps the settings.
    pub fn save(&self, data: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&json!({
            "eliteFolder": self.elite_folder.as_ref().map(|p| p.to_string_lossy().to_string()),
            "schemesFolder": self.schemes_folder.as_ref().map(|p| p.to_string_lossy().to_string()),
        }))
        .map_err(|e| e.to_string())?;
        write_atomic(&data.join(FILE_NAME), &text)
    }
}

/// True when `path` is inside `root` (both resolved, so `..` and links don't fool it).
pub fn is_under(root: &Path, path: &Path) -> bool {
    match (root.canonicalize(), path.canonicalize()) {
        (Ok(r), Ok(p)) => p.starts_with(r),
        _ => false,
    }
}

/// May the plugin read this folder? Outside test mode always. In test mode only a folder under the
/// test folder, never the real standard folder.
pub fn folder_allowed(path: &Path, test_mode: bool, test_dir: Option<&Path>) -> bool {
    if !test_mode {
        return true;
    }
    let Some(root) = test_dir else {
        return false;
    };
    if let (Ok(a), Ok(b)) = (path.canonicalize(), standard_folder().canonicalize()) {
        if a == b {
            return false;
        }
    }
    is_under(root, path)
}
