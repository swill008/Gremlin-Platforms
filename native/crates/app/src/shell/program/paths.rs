// SPDX-License-Identifier: GPL-3.0-only

//! Where the program lives and what it reads first: the program folder, `version.json`, the
//! saved scale, the settings over their file, the folder the program works in.

use super::MAIN_QML;
use crate::context::Mode;
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The program folder: the one that holds `qml/Main.qml` (the install folder; from a build
/// folder, the nearest parent that has it, or the `res` folder beside the exe's folder (13 S136:
/// a test copy starts from a deploy folder), or `GREMLIN_RESOURCE_DIR`).
pub(crate) fn resource_root(exe: &Path) -> Option<PathBuf> {
    find_root(
        exe,
        std::env::var_os("GREMLIN_RESOURCE_DIR").map(PathBuf::from),
    )
}

/// [`resource_root`] with the environment's folder handed in.
fn find_root(exe: &Path, chosen: Option<PathBuf>) -> Option<PathBuf> {
    find_root_where(exe, chosen, &|path| path.is_file())
}

/// [`find_root`] with the file check handed in.
fn find_root_where(
    exe: &Path,
    chosen: Option<PathBuf>,
    is_file: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if let Some(folder) = chosen {
        return is_file(&folder.join(MAIN_QML)).then_some(folder);
    }
    let mut folder = exe.parent();
    for _ in 0..8 {
        // Past the drive's root: on to `..\res` (a shallow folder such as `E:\deploy\bin`
        // has fewer than eight above it).
        let Some(here) = folder else { break };
        if is_file(&here.join(MAIN_QML)) {
            return Some(here.to_path_buf());
        }
        folder = here.parent();
    }
    let res = exe.parent()?.join("..").join("res");
    is_file(&res.join(MAIN_QML)).then(|| std::path::absolute(&res).unwrap_or(res))
}

/// The line the program logs when [`resource_root`] found nothing: where it looked and how to
/// point it at the folder (13 S136).
pub(crate) fn resource_missing_line(exe: &Path) -> String {
    format!(
        "Could not start: {MAIN_QML} was not found in the folder of {} or any folder above it, \
         or in ..\\res beside it. Set GREMLIN_RESOURCE_DIR to the folder that holds \
         qml\\Main.qml.",
        exe.display()
    )
}

/// The code version: `version.json`'s version, "0.0.0" when unreadable.
pub(crate) fn code_version(root: &Path) -> String {
    std::fs::read(root.join("version.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("version").and_then(|s| s.as_str()).map(str::to_owned))
        .unwrap_or_else(|| "0.0.0".to_owned())
}

/// The release line from `version.json`'s "name" ("Gremlin-Platforms R2" gives "R2"); the
/// whole name when it has no such prefix, "" when unreadable. About shows it before the version.
pub(crate) fn release_name(root: &Path) -> String {
    std::fs::read(root.join("version.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("name").and_then(|s| s.as_str()).map(str::to_owned))
        .map(|name| {
            name.strip_prefix("Gremlin-Platforms ")
                .unwrap_or(&name)
                .trim()
                .to_owned()
        })
        .unwrap_or_default()
}

/// Gives pixels at the active UI scale (the saved scale only when
/// Windows scaling is off).
pub(crate) fn dp(pixels: f64, scaling_off: bool, config: Option<&Config>) -> i32 {
    let scale = if scaling_off {
        config
            .and_then(|c| c.value("ui", "general", "ui-scale").ok())
            .and_then(|v| match v {
                gremlin_core::config::Value::Int(i) => Some(i),
                _ => None,
            })
            .map_or(100, |s| s.clamp(70, 200))
    } else {
        100
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a font size in pixels"
    )]
    let pixels = (pixels * scale as f64 / 100.0 + 0.5).floor() as i32;
    pixels
}

/// The settings over their file, saving the usual way: one write
/// about a second after the last change (`deferred_write.schedule`, 1000 ms), and always at
/// quit (`flush_deferred_writes`, S17).
pub(crate) fn open_config(path: PathBuf, clock: Arc<dyn Clock>) -> Arc<Config> {
    let config = Arc::new(Config::open(path, clock));
    config.defer_saves(Some(SAVE_DELAY));
    config
}

/// `deferred_write.schedule(.., delay_ms=1000)`.
const SAVE_DELAY: Duration = Duration::from_secs(1);

/// The folder the program works in: its own, wherever it was started from (upstream's
/// `os.chdir(install_path)`). dill.dll writes its log to the current folder and does not
/// load where it may not write, such as the Windows folder Start with Windows starts in.
/// Test mode loads no driver and stays where it is.
pub(super) fn start_folder(mode: Mode, exe: &Path) -> Option<PathBuf> {
    (mode == Mode::Normal)
        .then(|| exe.parent())
        .flatten()
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(Path::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::SystemClock;
    use gremlin_core::data_folder::DataFolders;

    /// Started by Windows at sign-in the current folder is Windows' own, where dill.dll may not
    /// write its log and did not load: the program works in its own folder instead.
    #[test]
    fn the_program_works_in_its_own_folder_wherever_it_was_started() {
        let exe = Path::new(r"C:\Programs\Gremlin\gremlin_platforms.exe");
        assert_eq!(
            start_folder(Mode::Normal, exe),
            Some(PathBuf::from(r"C:\Programs\Gremlin"))
        );
        assert_eq!(start_folder(Mode::Test, exe), None);
        assert_eq!(start_folder(Mode::Normal, Path::new("")), None);
    }

    #[test]
    fn dp_follows_the_saved_scale_only_with_windows_scaling_off() {
        assert_eq!(dp(15.0, false, None), 15);
        assert_eq!(dp(15.0, true, None), 15);
    }

    /// A setting set in test mode is in the file after the quit's flush, and the next start
    /// over the same folder reads it back (nothing wrote `configuration.json` before the save
    /// was deferred).
    #[test]
    fn a_setting_survives_a_stop_and_a_start_on_the_same_folder() {
        use gremlin_core::config::Value;
        let dir = std::env::temp_dir().join(format!("j3-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("configuration.json");
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let folders =
            |config: &Arc<Config>| DataFolders::new(dir.clone(), Some(Arc::clone(config)));
        let first = open_config(file.clone(), Arc::clone(&clock));
        gremlin_core::settings_registry::register_all(&first, &folders(&first)).unwrap();
        first
            .set("ui", "general", "ui-scale", Value::Int(130))
            .unwrap();
        // The write waits for its delay; the quit's flush (S17) writes it at once.
        assert!(first.save_pending());
        first.flush();
        assert!(!first.save_pending());
        assert!(file.is_file());
        // The next start reads it.
        let second = open_config(file, clock);
        gremlin_core::settings_registry::register_all(&second, &folders(&second)).unwrap();
        assert_eq!(
            second.value("ui", "general", "ui-scale").unwrap(),
            Value::Int(130)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_version_is_read_from_version_json_or_is_zero() {
        let dir = std::env::temp_dir().join(format!("j3-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(code_version(&dir), "0.0.0");
        std::fs::write(dir.join("version.json"), br#"{"version": "1.0.30"}"#).unwrap();
        assert_eq!(code_version(&dir), "1.0.30");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_release_is_the_name_in_version_json_without_the_program_name() {
        let dir = std::env::temp_dir().join(format!("j3-release-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(release_name(&dir), "");
        std::fs::write(
            dir.join("version.json"),
            br#"{"name": "Gremlin-Platforms R2", "version": "2.0.1"}"#,
        )
        .unwrap();
        assert_eq!(release_name(&dir), "R2");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn deploy(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gremlin-paths-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 13 S136: an exe in `bin` finds the program folder in `..\res`; fails on the old code,
    /// which looked only in the exe's folder and above.
    #[test]
    fn the_resource_search_also_tries_the_res_folder_beside_the_exe_folder() {
        let dir = deploy("res");
        std::fs::create_dir_all(dir.join("res").join("qml")).unwrap();
        std::fs::write(dir.join("res").join(MAIN_QML), "").unwrap();
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let exe = dir.join("bin").join("gremlin_platforms.exe");
        let found = find_root(&exe, None).expect("found");
        assert!(found.ends_with("res") && !found.to_string_lossy().contains(".."));
        // The folder the environment names wins, and a wrong one is not searched around.
        assert_eq!(
            find_root(&exe, Some(dir.join("res"))),
            Some(dir.join("res"))
        );
        assert_eq!(find_root(&exe, Some(dir.join("nope"))), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 13 S136, a shallow deploy folder: `E:\deploy\bin` has fewer than eight folders above
    /// it. Fails on the old code, which gave up at the drive's root before it tried `..\res`
    /// (the test above passed only where the temporary folder was deep enough).
    #[test]
    fn a_shallow_deploy_folder_finds_its_res_folder_too() {
        let exe = Path::new(r"E:\deploy\bin\gremlin_platforms.exe");
        let main = Path::new(r"E:\deploy\res").join(MAIN_QML);
        let only_res = |path: &Path| std::path::absolute(path).is_ok_and(|p| p == main);
        assert_eq!(
            find_root_where(exe, None, &only_res),
            Some(PathBuf::from(r"E:\deploy\res"))
        );
    }

    /// 13 S136: the missing-resources line names the variable, the exe and `..\res`.
    #[test]
    fn the_missing_resources_line_names_the_variable() {
        let line = resource_missing_line(Path::new(r"E:\x\gremlin_platforms.exe"));
        assert!(line.contains("GREMLIN_RESOURCE_DIR"), "{line}");
        assert!(line.contains(r"E:\x\gremlin_platforms.exe"), "{line}");
        assert!(line.contains(r"..\res"), "{line}");
    }
}
