use super::*;
use std::path::PathBuf;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("test-home-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// 13 S137: an unmarked profile folder is refused, naming the marker and the flag that makes
/// one. Fails on the old code: test mode started in any folder.
#[test]
fn an_unmarked_home_is_refused() {
    let dir = temp("unmarked");
    fs::create_dir_all(&dir).unwrap();
    let why = check_marked(&dir).unwrap_err();
    assert!(
        why.contains(TEST_HOME_MARKER) && why.contains("--test-home"),
        "{why}"
    );
    fs::write(dir.join(TEST_HOME_MARKER), b"").unwrap();
    assert!(check_marked(&dir).is_ok());
    let _ = fs::remove_dir_all(&dir);
}

/// 13 S136: the folder is made with the marker, and marking twice keeps what is there.
#[test]
fn the_home_is_made_and_marked() {
    let dir = temp("mark").join("deep").join("home");
    mark(&dir).unwrap();
    assert!(dir.join(TEST_HOME_MARKER).is_file());
    fs::write(dir.join("keep.txt"), b"x").unwrap();
    mark(&dir).unwrap();
    assert!(dir.join("keep.txt").is_file());
    assert!(check_marked(&dir).is_ok());
    let _ = fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
}

/// 13 S136: test mode, offline, and off-screen unless a screen is named.
#[test]
fn the_copy_runs_in_test_mode_offline_and_off_screen_unless_a_screen_is_named() {
    let folder = Path::new(r"E:\homes\one");
    let get = |vars: &[(&str, OsString)], name: &str| {
        vars.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
    };
    let off = environment(folder, None);
    assert_eq!(
        get(&off, "USERPROFILE"),
        Some(folder.as_os_str().to_owned())
    );
    assert_eq!(get(&off, "GREMLIN_TEST_API"), Some(OsString::from("1")));
    assert_eq!(get(&off, "GREMLIN_OFFLINE"), Some(OsString::from("1")));
    assert_eq!(
        get(&off, "QT_QPA_PLATFORM"),
        Some(OsString::from("offscreen"))
    );
    let shown = environment(folder, Some("left"));
    assert_eq!(get(&shown, "QT_QPA_PLATFORM"), None);
    assert_eq!(get(&shown, "GREMLIN_TEST_API"), Some(OsString::from("1")));
}

/// 13 S137: `test.paths` answers the folders in use, all inside the home, and names a chosen
/// folder outside it with the one used instead (a copied configuration pointing at `C:\`).
/// Fails on the old code: the call did not exist and the folder was used as chosen.
#[test]
fn test_paths_answers_the_folders_in_use_and_the_fenced_ones() {
    use gremlin_core::config::Value as Setting;
    let root = temp("paths");
    let home = root.join("home");
    let data = home.join("Gremlin Platforms");
    fs::create_dir_all(&data).unwrap();
    let engine = super::super::Engine::new(&data).unwrap();
    let config = engine.sources.config();
    config
        .register(
            "global",
            "files",
            "scripts-folder",
            gremlin_core::config::PropertyType::String,
            Setting::Text(String::new()),
            "",
            serde_json::Map::new(),
            false,
        )
        .unwrap();
    let outside = root.join("outside").join("scripts");
    config
        .set(
            "global",
            "files",
            "scripts-folder",
            Setting::Text(outside.display().to_string()),
        )
        .unwrap();
    let api = super::super::calls::control_api(&engine, "test");
    let reply = api.dispatch("test.paths", Some(&serde_json::json!({})));
    let r = &reply["result"];
    assert_eq!(r["marker"], serde_json::json!(false), "{reply}");
    let inside = |key: &str| {
        let path = PathBuf::from(r[key].as_str().unwrap_or_else(|| panic!("{key}: {reply}")));
        path.starts_with(&home) || path.to_string_lossy().starts_with(&*home.to_string_lossy())
    };
    for key in [
        "data", "logs", "profiles", "modules", "scripts", "export", "history", "plugins",
        "library", "updates",
    ] {
        assert!(inside(key), "{key}: {reply}");
    }
    assert!(!outside.exists(), "nothing made outside the home");
    let fallbacks = r["fallbacks"].as_array().unwrap();
    assert_eq!(fallbacks.len(), 1, "{reply}");
    assert_eq!(
        fallbacks[0]["chosen"],
        serde_json::json!(outside.display().to_string())
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&root);
}

/// 13 S136: every variable of the copy goes through the one setter that reaches the C runtime
/// (where Qt reads QT_QPA_PLATFORM), and a refused one ends the start. Fails on the old code
/// (plain `set_var`, which Qt never saw); does not compile on it (`prepare_with` is new).
#[test]
fn the_variables_go_through_the_setter_that_qt_sees() {
    let dir = temp("setter");
    let mut seen: Vec<(String, OsString)> = Vec::new();
    prepare_with(&dir, None, |name, value| {
        seen.push((name.to_owned(), value.to_owned()));
        Ok(())
    })
    .unwrap();
    assert!(seen
        .iter()
        .any(|(n, v)| n == "QT_QPA_PLATFORM" && v == "offscreen"));
    assert!(seen
        .iter()
        .any(|(n, v)| n == "USERPROFILE" && v == dir.as_os_str()));
    let mut named: Vec<(String, OsString)> = Vec::new();
    prepare_with(&dir, Some("left"), |name, value| {
        named.push((name.to_owned(), value.to_owned()));
        Ok(())
    })
    .unwrap();
    assert!(!named.iter().any(|(n, _)| n == "QT_QPA_PLATFORM"));
    let why = prepare_with(&dir, None, |_, _| Err("no".to_owned())).unwrap_err();
    assert!(why.contains("could not be set"), "{why}");
    let _ = fs::remove_dir_all(&dir);
}
