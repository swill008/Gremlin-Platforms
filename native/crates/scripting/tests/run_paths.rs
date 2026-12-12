// SPDX-License-Identifier: GPL-3.0-only

//! The per-Run script-folder `sys.path` (`CodeRunner._setup_user_scripts` and
//! `_end_scripts`). Its own test binary: it changes the process's `sys.path`.

use std::path::PathBuf;

use gremlin_scripting::{begin_run_paths, end_run_paths, ScriptHost};

fn normal(path: &std::path::Path) -> String {
    // abspath + normcase on Windows: absolute, backslashes, lower case.
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let text = absolute.to_string_lossy().into_owned();
    if cfg!(windows) {
        text.replace('/', "\\").to_lowercase()
    } else {
        text
    }
}

#[test]
fn a_run_adds_its_script_folders_to_sys_path_and_stop_puts_it_back() {
    let base = std::env::temp_dir().join(format!("gremlin_runpaths_{}", std::process::id()));
    let folder = base.join("Scripts");
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join("main.py");
    std::fs::write(&script, "x = 1\n").unwrap();
    let host = ScriptHost::load(&script, &[]).unwrap();
    drop(host);
    let before = ScriptHost::sys_path().unwrap();
    let folder_entry = normal(&folder);
    assert!(!before
        .iter()
        .any(|p| normal(&PathBuf::from(p)) == folder_entry));

    // Begun twice (a second load before Stop): the folder is there once, and the path kept
    // for Stop is still the one from before the first.
    begin_run_paths(std::slice::from_ref(&folder)).unwrap();
    begin_run_paths(std::slice::from_ref(&folder)).unwrap();
    let during = ScriptHost::sys_path().unwrap();
    assert_eq!(
        during.iter().filter(|p| **p == folder_entry).count(),
        1,
        "{during:?}"
    );
    // Every entry is as `normcase(abspath(..))` makes it, the folder last.
    assert_eq!(during.last().unwrap(), &folder_entry);
    assert_eq!(during.len(), before.len() + 1, "{during:?}");

    end_run_paths().unwrap();
    assert_eq!(ScriptHost::sys_path().unwrap(), before);
    // Nothing set: nothing to put back.
    end_run_paths().unwrap();
    assert_eq!(ScriptHost::sys_path().unwrap(), before);
    std::fs::remove_dir_all(&base).ok();
}
