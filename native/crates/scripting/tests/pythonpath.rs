// SPDX-License-Identifier: GPL-3.0-only

//! The environment's PYTHONPATH does not reach the embedded interpreter.
//! Its own test binary: Python reads PYTHONPATH once, at start-up.

use std::path::PathBuf;

use gremlin_scripting::ScriptHost;

#[test]
fn pythonpath_is_ignored() {
    let base = std::env::temp_dir().join(format!("gremlin_pythonpath_{}", std::process::id()));
    let leaked = base.join("leaked");
    let host_dir = base.join("host");
    std::fs::create_dir_all(&leaked).unwrap();
    std::fs::create_dir_all(&host_dir).unwrap();
    std::fs::write(leaked.join("leak_probe.py"), "VALUE = 1\n").unwrap();
    std::fs::write(host_dir.join("host_probe.py"), "VALUE = 2\n").unwrap();
    let script = base.join("imports.py");
    std::fs::write(
        &script,
        "import importlib.util\n\
         leak = importlib.util.find_spec('leak_probe') is not None\n\
         import host_probe\n",
    )
    .unwrap();
    std::env::set_var("PYTHONPATH", &leaked);

    let host = ScriptHost::load(&script, std::slice::from_ref(&host_dir)).unwrap();

    assert_eq!(host.global_repr("leak").unwrap(), "False");
    let path: Vec<PathBuf> = ScriptHost::sys_path()
        .unwrap()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    assert!(!path.contains(&leaked), "{path:?}");
    assert!(path.contains(&host_dir), "{path:?}");
    assert!(
        !path
            .iter()
            .any(|p| p.to_string_lossy().contains("site-packages")),
        "{path:?}"
    );
    std::fs::remove_dir_all(&base).ok();
}
