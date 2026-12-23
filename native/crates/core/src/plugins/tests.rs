// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the plugin owner. Every folder is a fresh temporary one; the real data folder and
//! the real plugins folders are never touched. Each test fails on the old code because the
//! `plugins` module did not exist (a missing item); the rule each one pins is in its name.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

use super::*;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("gremlin-plugins-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap_or_default();
        Dir(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn manifest_json(id: &str) -> Value {
    json!({
        "interface": 1, "id": id, "name": format!("Plugin {id}"), "version": "1.0.0",
        "maker": "Someone", "description": "Does a thing.",
        "can": ["Reads keybinds"], "reads": ["%LOCALAPPDATA%\\Game"],
        "dll": "plugin.dll", "qml": "ui/Main.qml", "timeoutMs": 1500
    })
}

/// A complete plugin folder `<root>/<id>` with a DLL holding `dll_bytes`.
fn make_plugin(root: &Path, id: &str, dll_bytes: &[u8]) -> PathBuf {
    let folder = root.join(id);
    std::fs::create_dir_all(folder.join("ui")).unwrap();
    std::fs::write(folder.join("plugin.json"), manifest_json(id).to_string()).unwrap();
    std::fs::write(folder.join("plugin.dll"), dll_bytes).unwrap();
    std::fs::write(folder.join("ui").join("Main.qml"), "Item {}").unwrap();
    folder
}

fn write_manifest(folder: &Path, value: &Value) {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("plugin.json"), value.to_string()).unwrap();
}

fn parse(value: Value) -> Result<Manifest, String> {
    manifest::parse_manifest(&value.to_string())
}

// ---- manifest -------------------------------------------------------------------------

#[test]
fn a_good_manifest_is_read_in_full() {
    let dir = Dir::new();
    write_manifest(&dir.path().join("p"), &manifest_json("elite-dangerous"));
    let m = read_manifest(&dir.path().join("p")).unwrap();
    assert_eq!(m.interface, 1);
    assert_eq!(m.id, "elite-dangerous");
    assert_eq!(m.name, "Plugin elite-dangerous");
    assert_eq!(m.version, "1.0.0");
    assert_eq!(m.maker, "Someone");
    assert_eq!(m.can, vec!["Reads keybinds"]);
    assert_eq!(m.reads, vec!["%LOCALAPPDATA%\\Game"]);
    assert_eq!(m.dll, "plugin.dll");
    assert_eq!(m.qml, "ui/Main.qml");
    assert_eq!(m.timeout_ms, 1500);
}

#[test]
fn ids_are_lower_case_letters_digits_and_hyphens_up_to_40() {
    assert!(valid_plugin_id("a"));
    assert!(valid_plugin_id("elite-dangerous-2"));
    assert!(valid_plugin_id(&"a".repeat(40)));
    for bad in [
        "",
        "Upper",
        "has space",
        "under_score",
        "dot.dot",
        "../x",
        "a/b",
        "é",
    ] {
        assert!(!valid_plugin_id(bad), "{bad:?}");
    }
    assert!(!valid_plugin_id(&"a".repeat(41)));
    let mut m = manifest_json("x");
    m["id"] = json!("Bad_Id");
    assert!(parse(m).unwrap_err().contains("\"id\""));
}

#[test]
fn a_missing_manifest_or_missing_field_is_refused_with_a_sentence() {
    let dir = Dir::new();
    assert!(read_manifest(&dir.path().join("none"))
        .unwrap_err()
        .contains("plugin.json"));
    for key in ["interface", "id", "name", "version", "dll", "qml"] {
        let mut m = manifest_json("x");
        m.as_object_mut().unwrap().remove(key);
        let err = parse(m).unwrap_err();
        assert!(err.contains(key), "{key}: {err}");
    }
    assert!(manifest::parse_manifest("not json").is_err());
    assert!(manifest::parse_manifest("[1,2]").is_err());
}

#[test]
fn optional_fields_default_to_empty_and_wrong_types_are_refused() {
    let mut m = manifest_json("x");
    for key in ["maker", "description", "can", "reads", "timeoutMs"] {
        m.as_object_mut().unwrap().remove(key);
    }
    let ok = parse(m).unwrap();
    assert_eq!(ok.maker, "");
    assert!(ok.can.is_empty() && ok.reads.is_empty());
    assert_eq!(ok.timeout_ms, 2000);
    for (key, bad) in [
        ("name", json!(5)),
        ("can", json!("one")),
        ("can", json!([1])),
        ("interface", json!("1")),
        ("timeoutMs", json!("fast")),
        ("version", json!(null)),
    ] {
        let mut m = manifest_json("x");
        m[key] = bad;
        assert!(parse(m).is_err(), "{key}");
    }
}

#[test]
fn sizes_are_limited() {
    let mut m = manifest_json("x");
    m["name"] = json!("n".repeat(81));
    assert!(parse(m).is_err());
    let mut m = manifest_json("x");
    m["description"] = json!("d".repeat(2001));
    assert!(parse(m).is_err());
    let mut m = manifest_json("x");
    m["can"] = json!(vec!["c"; 31]);
    assert!(parse(m).is_err());
    let mut m = manifest_json("x");
    m["reads"] = json!(["r".repeat(401)]);
    assert!(parse(m).is_err());
    let mut m = manifest_json("x");
    m["name"] = json!("tab\there");
    assert!(parse(m).is_err());
    // A file over 64 KiB is refused before it is read.
    let dir = Dir::new();
    let folder = dir.path().join("big");
    std::fs::create_dir_all(&folder).unwrap();
    let pad = " ".repeat(manifest::MAX_MANIFEST_BYTES as usize + 1);
    std::fs::write(
        folder.join("plugin.json"),
        format!("{}{pad}", manifest_json("big")),
    )
    .unwrap();
    assert!(read_manifest(&folder).unwrap_err().contains("too big"));
}

#[test]
fn the_timeout_is_clamped() {
    let mut m = manifest_json("x");
    m["timeoutMs"] = json!(999_999);
    assert_eq!(parse(m).unwrap().timeout_ms, 30_000);
    let mut m = manifest_json("x");
    m["timeoutMs"] = json!(30_000);
    assert_eq!(parse(m).unwrap().timeout_ms, 30_000);
    let mut m = manifest_json("x");
    m["timeoutMs"] = json!(0);
    assert_eq!(parse(m).unwrap().timeout_ms, 2000);
    let mut m = manifest_json("x");
    m["timeoutMs"] = json!(250);
    assert_eq!(parse(m).unwrap().timeout_ms, 250);
}

#[test]
fn file_names_stay_inside_the_plugin_folder() {
    for (key, bad) in [
        ("dll", "../evil.dll"),
        ("dll", "sub/plugin.dll"),
        ("dll", "C:\\x\\plugin.dll"),
        ("dll", "plugin.exe"),
        ("qml", "../Main.qml"),
        ("qml", "/abs/Main.qml"),
        ("qml", "ui\\..\\..\\Main.qml"),
        ("qml", "C:/Main.qml"),
        ("qml", "ui//Main.qml"),
        ("qml", "./Main.qml"),
        ("qml", "ui/Main.txt"),
    ] {
        let mut m = manifest_json("x");
        m[key] = json!(bad);
        assert!(parse(m).is_err(), "{key} {bad}");
    }
    let mut m = manifest_json("x");
    m["dll"] = json!("Plugin.DLL");
    m["qml"] = json!("ui\\sub\\Main.qml");
    assert!(parse(m).is_ok());
}

// ---- state file -----------------------------------------------------------------------

#[test]
fn a_plugin_is_off_until_turned_on_and_only_while_its_hash_matches() {
    let dir = Dir::new();
    let path = StateFile::in_folder(dir.path());
    let mut state = StateFile::load(&path);
    assert!(!state.is_on("a", "abc"));
    state.turn_on("a", "ABC").unwrap();
    assert!(state.is_on("a", "abc"));
    assert!(state.is_on("a", "ABC"));
    assert!(!state.is_on("a", "abd"));
    assert!(state.changed_since_on("a", "abd"));
    assert!(!state.is_on("a", ""));
    assert!(!state.is_on("b", "abc"));
    let again = StateFile::load(&path);
    assert!(again.is_on("a", "abc"));
    assert!(!again.is_on("a", "other"));
}

#[test]
fn turning_off_and_forgetting_are_written() {
    let dir = Dir::new();
    let path = StateFile::in_folder(dir.path());
    let mut state = StateFile::load(&path);
    state.turn_on("a", "h1").unwrap();
    state.turn_on("b", "h2").unwrap();
    state.turn_off("a").unwrap();
    assert!(!state.is_on("a", "h1"));
    assert!(state.is_on("b", "h2"));
    state.forget("b").unwrap();
    let again = StateFile::load(&path);
    assert!(!again.is_on("a", "h1"));
    assert!(!again.is_on("b", "h2"));
    assert_eq!(again.ids(), vec!["a".to_string()]);
    // Turning off or forgetting what isn't there changes nothing and writes nothing.
    let mut empty = StateFile::load(&dir.path().join("sub").join("s.json"));
    empty.turn_off("zzz").unwrap();
    empty.forget("zzz").unwrap();
    assert!(!dir.path().join("sub").exists());
}

#[test]
fn the_state_file_has_the_contract_shape_and_leaves_no_temp_file() {
    let dir = Dir::new();
    let path = StateFile::in_folder(dir.path());
    let mut state = StateFile::load(&path);
    state.turn_on("elite-dangerous", "ab12").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        value,
        json!({"plugins": {"elite-dangerous": {"on": true, "sha256": "ab12"}}})
    );
    assert_eq!(path.file_name().unwrap(), STATE_FILE_NAME);
    assert!(!path.with_extension("tmp").exists());
}

#[test]
fn a_failed_write_leaves_the_state_as_it_was() {
    let dir = Dir::new();
    // The state file's folder is a file, so writing fails.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "x").unwrap();
    let mut state = StateFile::load(&blocker.join("plugins-state.json"));
    assert!(state.turn_on("a", "h").is_err());
    assert!(!state.is_on("a", "h"));
}

#[test]
fn a_missing_or_damaged_state_file_means_everything_off() {
    let dir = Dir::new();
    let path = StateFile::in_folder(dir.path());
    assert!(!StateFile::load(&path).is_on("a", "h"));
    for text in [
        "",
        "not json",
        "[]",
        "{\"plugins\": 5}",
        "{\"plugins\": {\"a\": 7}}",
    ] {
        std::fs::write(&path, text).unwrap();
        assert!(!StateFile::load(&path).is_on("a", "h"), "{text}");
    }
    std::fs::write(&path, r#"{"plugins":{"a":{"on":true}}}"#).unwrap();
    assert!(!StateFile::load(&path).is_on("a", "h"), "no hash recorded");
}

// ---- sha256 ---------------------------------------------------------------------------

#[test]
fn file_sha256_is_the_streamed_lower_case_hash() {
    let dir = Dir::new();
    let f = dir.path().join("f.bin");
    std::fs::write(&f, b"abc").unwrap();
    assert_eq!(
        file_sha256(&f).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    std::fs::write(&f, b"").unwrap();
    assert_eq!(
        file_sha256(&f).unwrap(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert!(file_sha256(&dir.path().join("missing")).is_err());
    // A file bigger than the read buffer: one byte less gives another hash.
    let big = vec![7u8; (1 << 20) + 5];
    std::fs::write(&f, &big).unwrap();
    let streamed = file_sha256(&f).unwrap();
    assert_eq!(streamed.len(), 64);
    std::fs::write(&f, &big[..big.len() - 1]).unwrap();
    assert_ne!(file_sha256(&f).unwrap(), streamed);
}

// ---- discover -------------------------------------------------------------------------

fn state_in(dir: &Dir) -> StateFile {
    StateFile::load(&StateFile::in_folder(&dir.path().join("user")))
}

#[test]
fn discover_lists_plugins_off_and_sorted_by_name() {
    let dir = Dir::new();
    let shipped = dir.path().join("shipped");
    let user = dir.path().join("user");
    make_plugin(&shipped, "zeta", b"z");
    make_plugin(&user, "alpha", b"a");
    let found = discover(&shipped, &user, &state_in(&dir));
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].manifest.id, "alpha");
    assert!(!found[0].shipped);
    assert_eq!(found[1].manifest.id, "zeta");
    assert!(found[1].shipped);
    for f in &found {
        assert_eq!(f.state, PluginState::Off);
        assert_eq!(f.sha256.len(), 64);
        assert!(f.note.is_none());
    }
    assert_eq!(found[0].folder, user.join("alpha"));
}

#[test]
fn a_missing_plugins_folder_has_no_plugins() {
    let dir = Dir::new();
    let found = discover(
        &dir.path().join("nope"),
        &dir.path().join("nada"),
        &StateFile::default(),
    );
    assert!(found.is_empty());
}

#[test]
fn a_plugin_is_on_while_the_dll_is_the_one_turned_on_and_off_again_when_it_changes() {
    let dir = Dir::new();
    let user = dir.path().join("user");
    let folder = make_plugin(&user, "p", b"version one");
    let none = dir.path().join("none");
    let mut state = state_in(&dir);
    let found = discover(&none, &user, &state);
    state.turn_on("p", &found[0].sha256).unwrap();
    let found = discover(&none, &user, &state);
    assert_eq!(found[0].state, PluginState::On);
    assert!(found[0].note.is_none());
    std::fs::write(folder.join("plugin.dll"), b"version two").unwrap();
    let found = discover(&none, &user, &state);
    assert_eq!(found[0].state, PluginState::Off);
    let note = found[0].note.as_deref().unwrap();
    assert!(
        note.contains("plugin.dll") && note.contains("changed"),
        "{note}"
    );
    // Turning it on again for the new file works.
    state.turn_on("p", &found[0].sha256).unwrap();
    assert_eq!(discover(&none, &user, &state)[0].state, PluginState::On);
}

#[test]
fn the_same_id_in_both_folders_uses_the_shipped_one_and_says_so() {
    let dir = Dir::new();
    let shipped = dir.path().join("shipped");
    let user = dir.path().join("user");
    make_plugin(&shipped, "same", b"shipped dll");
    make_plugin(&user, "same", b"user dll");
    make_plugin(&user, "other", b"o");
    let found = discover(&shipped, &user, &state_in(&dir));
    assert_eq!(found.len(), 2);
    let same = found.iter().find(|f| f.manifest.id == "same").unwrap();
    assert!(same.shipped);
    assert_eq!(same.folder, shipped.join("same"));
    assert_eq!(
        same.sha256,
        file_sha256(&shipped.join("same").join("plugin.dll")).unwrap()
    );
    let note = same.note.as_deref().unwrap();
    assert!(
        note.contains("same id") && note.contains("came with Gremlin"),
        "{note}"
    );
    assert!(found.iter().any(|f| f.manifest.id == "other" && !f.shipped));
}

/// A shipped plugin's data folder (<user plugins>\<id>, no plugin.json) is not listed as a
/// failed plugin of its own. Fails on the first version, which listed it as Failed.
#[test]
fn a_shipped_plugins_data_folder_is_not_a_plugin() {
    let dir = Dir::new();
    let shipped = dir.path().join("shipped");
    let user = dir.path().join("user");
    make_plugin(&shipped, "elite", b"e");
    std::fs::create_dir_all(user.join("elite").join("data")).unwrap();
    let found = discover(&shipped, &user, &state_in(&dir));
    assert_eq!(found.len(), 1);
    assert!(found[0].shipped && found[0].note.is_none());
}

#[test]
fn another_interface_version_is_needs_update_and_never_hashed() {
    let dir = Dir::new();
    let user = dir.path().join("user");
    let mut m = manifest_json("future");
    m["interface"] = json!(2);
    write_manifest(&user.join("future"), &m);
    // A manifest of a different shape still says Needs update.
    write_manifest(
        &user.join("shape"),
        &json!({"interface": 7, "title": "New style", "name": "New Name", "version": "9"}),
    );
    let none = dir.path().join("none");
    let found = discover(&none, &user, &state_in(&dir));
    assert_eq!(found.len(), 2);
    let future = found.iter().find(|f| f.manifest.id == "future").unwrap();
    assert_eq!(future.state, PluginState::NeedsUpdate);
    assert_eq!(future.manifest.interface, 2);
    assert!(future.sha256.is_empty());
    let note = future.note.as_deref().unwrap();
    assert!(note.contains('2') && note.contains('1'), "{note}");
    let shape = found.iter().find(|f| f.folder.ends_with("shape")).unwrap();
    assert_eq!(shape.state, PluginState::NeedsUpdate);
    assert_eq!(shape.manifest.name, "New Name");
    assert_eq!(shape.manifest.version, "9");
    // It is never On, even when the state file says so.
    let mut state = state_in(&dir);
    state.turn_on("future", "").unwrap();
    let again = discover(&none, &user, &state);
    let future = again.iter().find(|f| f.manifest.id == "future").unwrap();
    assert_eq!(future.state, PluginState::NeedsUpdate);
}

#[test]
fn unreadable_plugins_are_failed_with_the_reason() {
    let dir = Dir::new();
    let user = dir.path().join("user");
    std::fs::create_dir_all(user.join("empty")).unwrap();
    let bad = user.join("bad");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("plugin.json"), "{ nope").unwrap();
    let nodll = make_plugin(&user, "nodll", b"x");
    std::fs::remove_file(nodll.join("plugin.dll")).unwrap();
    let noqml = make_plugin(&user, "noqml", b"x");
    std::fs::remove_file(noqml.join("ui").join("Main.qml")).unwrap();
    let wrong = make_plugin(&user, "right", b"x");
    std::fs::rename(&wrong, user.join("wrong-name")).unwrap();
    // A plain file in the plugins folder is ignored.
    std::fs::write(user.join("readme.txt"), "hi").unwrap();

    let found = discover(&dir.path().join("none"), &user, &StateFile::default());
    assert_eq!(found.len(), 5);
    let reason = |folder: &str| -> String {
        let f = found.iter().find(|f| f.folder.ends_with(folder)).unwrap();
        match &f.state {
            PluginState::Failed(r) => r.clone(),
            other => panic!("{folder}: {other:?}"),
        }
    };
    assert!(reason("empty").contains("plugin.json"));
    assert!(reason("bad").contains("not valid JSON"));
    assert!(reason("nodll").contains("plugin.dll"));
    assert!(reason("noqml").contains("ui/Main.qml"));
    assert!(reason("wrong-name").contains("named after its id"));
    // A failed plugin carries no hash and is shown under its folder's name.
    let f = found.iter().find(|f| f.folder.ends_with("empty")).unwrap();
    assert!(f.sha256.is_empty());
    assert_eq!(f.manifest.name, "empty");
}

#[test]
fn a_failed_user_plugin_is_not_hidden_by_a_shipped_one_with_the_same_folder_name() {
    let dir = Dir::new();
    let shipped = dir.path().join("shipped");
    let user = dir.path().join("user");
    make_plugin(&shipped, "dup", b"s");
    // A broken plugin.json (a folder with none is the shipped plugin's data folder).
    std::fs::create_dir_all(user.join("dup")).unwrap();
    std::fs::write(user.join("dup").join("plugin.json"), b"{ not json").unwrap();
    let found = discover(&shipped, &user, &StateFile::default());
    assert_eq!(found.len(), 2);
    assert!(found
        .iter()
        .any(|f| matches!(f.state, PluginState::Failed(_))));
    assert!(found
        .iter()
        .any(|f| f.shipped && f.state == PluginState::Off));
}

// ---- in-call markers ------------------------------------------------------------------

#[test]
fn a_marker_exists_during_a_call_and_is_gone_after() {
    let dir = Dir::new();
    let user = dir.path().join("plugins");
    {
        let _marker = InCallMarker::begin(&user, "elite-dangerous").unwrap();
        assert!(user.join("elite-dangerous.in-call").is_file());
        assert_eq!(
            crashed_at_last_run(&user),
            vec!["elite-dangerous".to_string()]
        );
    }
    assert!(!user.join("elite-dangerous.in-call").exists());
    assert!(crashed_at_last_run(&user).is_empty());
}

#[test]
fn a_marker_left_behind_names_the_plugin_that_crashed() {
    let dir = Dir::new();
    let user = dir.path().join("plugins");
    // A call that never returned: the guard is leaked, as when the process ends inside it.
    std::mem::forget(InCallMarker::begin(&user, "b-plugin").unwrap());
    std::mem::forget(InCallMarker::begin(&user, "a-plugin").unwrap());
    // Things that are not markers are ignored.
    std::fs::write(user.join("plugins-state.json"), "{}").unwrap();
    std::fs::write(user.join("Bad_Id.in-call"), "x").unwrap();
    std::fs::create_dir_all(user.join("dir.in-call")).unwrap();
    assert_eq!(
        crashed_at_last_run(&user),
        vec!["a-plugin".to_string(), "b-plugin".to_string()]
    );
    state::clear_in_call(&user, "a-plugin");
    assert_eq!(crashed_at_last_run(&user), vec!["b-plugin".to_string()]);
    state::clear_in_call(&user, "../escape");
    assert!(crashed_at_last_run(&dir.path().join("none")).is_empty());
}

#[test]
fn a_marker_for_a_bad_id_is_refused() {
    let dir = Dir::new();
    for id in ["", "../x", "A", "a/b"] {
        assert!(InCallMarker::begin(dir.path(), id).is_err(), "{id:?}");
    }
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
}

/// M6: a marker left beside a quit note (the end of a normal quit cut a call short) is not a
/// crash; the note and that marker are gone after the start reads them; a marker without a
/// note still is a crash. Fails on the old code: there was no quit note, so every marker
/// counted as a crash.
#[test]
fn a_marker_left_by_a_normal_quit_is_not_a_crash() {
    let dir = Dir::new();
    let user = dir.path().join("plugins");
    std::mem::forget(InCallMarker::begin(&user, "quitter").unwrap());
    std::mem::forget(InCallMarker::begin(&user, "crasher").unwrap());
    note_clean_quit(&user, "quitter").unwrap();
    assert!(note_clean_quit(&user, "../x").is_err());
    assert_eq!(crashed_at_last_run(&user), vec!["crasher".to_string()]);
    assert!(!user.join("quitter.in-call").exists());
    assert!(!user.join("quitter.quit").exists());
    // The note is used once: a later crash in that plugin counts again.
    std::mem::forget(InCallMarker::begin(&user, "quitter").unwrap());
    assert_eq!(
        crashed_at_last_run(&user),
        vec!["crasher".to_string(), "quitter".to_string()]
    );
}

/// M9: a plugin removed while its folder was held is noted for the next start, listed until
/// cleared. Fails on the old code: there was no such note.
#[test]
fn a_removal_waits_for_the_next_start() {
    let dir = Dir::new();
    let user = dir.path().join("plugins");
    assert!(removals_due(&user).is_empty());
    mark_remove_at_start(&user, "held").unwrap();
    assert!(mark_remove_at_start(&user, "Bad Id").is_err());
    assert_eq!(removals_due(&user), vec!["held".to_string()]);
    clear_remove_at_start(&user, "held");
    assert!(removals_due(&user).is_empty());
}

/// M5: the program's own methods are known by name; a window's method is not one of them.
/// Fails on the old code: there was no `is_program_method`.
#[test]
fn the_programs_own_methods_are_known() {
    for m in ["start", "stop", "tick", "files_changed", "event"] {
        assert!(Request::is_program_method(m), "{m}");
    }
    for m in ["echo", "snapshots", "starts", ""] {
        assert!(!Request::is_program_method(m), "{m}");
    }
}

// ---- protocol -------------------------------------------------------------------------

#[test]
fn a_request_is_the_contract_json() {
    let r = Request::new(17, "list_commands", json!({"area": "ship"}));
    let value: Value = serde_json::from_str(&r.to_json().unwrap()).unwrap();
    assert_eq!(
        value,
        json!({"id": 17, "method": "list_commands", "args": {"area": "ship"}})
    );
    // Arguments that are not an object are sent as {}.
    let r = Request::new(1, "echo", json!(5));
    let value: Value = serde_json::from_str(&r.to_json().unwrap()).unwrap();
    assert_eq!(value["args"], json!({}));
    let long = "m".repeat(65);
    for bad in ["", "Bad", "has space", "a-b", long.as_str()] {
        assert!(
            Request::new(1, bad, json!({})).to_json().is_err(),
            "{bad:?}"
        );
    }
}

#[test]
fn start_and_stop_have_the_arguments_of_the_contract() {
    let folder = Path::new("C:\\Data\\Gremlin Platforms\\plugins\\p\\data");
    let r = Request::start(1, folder, true, "2.0.2");
    let value: Value = serde_json::from_str(&r.to_json().unwrap()).unwrap();
    assert_eq!(value["method"], "start");
    assert_eq!(
        value["args"],
        json!({"interface": 1, "dataFolder": folder.display().to_string(),
               "testMode": true, "programVersion": "2.0.2"})
    );
    let value: Value = serde_json::from_str(&Request::stop(9).to_json().unwrap()).unwrap();
    assert_eq!(value, json!({"id": 9, "method": "stop", "args": {}}));
    assert_eq!(INTERFACE_VERSION, 1);
}

#[test]
fn replies_are_read_strictly() {
    let ok = Reply::parse(r#"{"id": 3, "ok": true, "result": {"a": 1}}"#, Some(3)).unwrap();
    assert_eq!(ok, Reply::ok(3, json!({"a": 1})));
    assert!(ok.is_ok());
    let no_result = Reply::parse(r#"{"id": 3, "ok": true}"#, None).unwrap();
    assert_eq!(no_result.outcome, Ok(Value::Null));
    let err = Reply::parse(
        r#"{"id": 4, "ok": false, "error": {"code": "not_found", "text": "No such command."}}"#,
        Some(4),
    )
    .unwrap();
    assert_eq!(err, Reply::error(4, "not_found", "No such command."));
    assert!(!err.is_ok());
    // An error without text still says something.
    let bare = Reply::parse(r#"{"id": 4, "ok": false, "error": {"code": "x"}}"#, None).unwrap();
    assert!(matches!(&bare.outcome, Err(e) if !e.text.is_empty()));
    for bad in [
        "",
        "nonsense",
        "[]",
        r#"{"ok": true, "result": 1}"#,
        r#"{"id": 3, "result": 1}"#,
        r#"{"id": "3", "ok": true}"#,
        r#"{"id": 3, "ok": false}"#,
        r#"{"id": 3, "ok": false, "error": {"text": "t"}}"#,
        r#"{"id": 3, "ok": false, "error": {"code": ""}}"#,
    ] {
        assert!(Reply::parse(bad, None).is_err(), "{bad}");
    }
}

#[test]
fn a_reply_for_another_request_or_too_big_is_refused() {
    let err = Reply::parse(r#"{"id": 5, "ok": true, "result": 1}"#, Some(6)).unwrap_err();
    assert!(err.contains('5') && err.contains('6'), "{err}");
    let big = format!(
        r#"{{"id": 1, "ok": true, "result": "{}"}}"#,
        "x".repeat(protocol::MAX_REPLY_BYTES)
    );
    assert!(Reply::parse(&big, None).unwrap_err().contains("too big"));
}

#[test]
fn the_timeout_reply_is_the_one_the_window_gets() {
    let r = Reply::timeout(12);
    let value: Value = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(value["ok"], false);
    assert_eq!(value["id"], 12);
    assert_eq!(value["error"]["code"], "timeout");
    assert_eq!(value["error"]["text"], "The plugin did not answer in time.");
    assert_eq!(Reply::parse(&r.to_json(), Some(12)).unwrap(), r);
    let ok = Reply::ok(1, json!({"x": [1, 2]}));
    assert_eq!(Reply::parse(&ok.to_json(), Some(1)).unwrap(), ok);
}

// ---- binding requests -----------------------------------------------------------------

fn full_request() -> Value {
    json!({
        "input": {"device": "{ABC-123}", "kind": "button", "id": 5},
        "mode": "Default", "replace": false, "note": "Landing Gear",
        "link": {"plugin": "elite-dangerous", "command": "LandingGearToggle"},
        "actions": [
            {"type": "map-to-keyboard", "keys": [
                {"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]},
            {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5},
            {"type": "map-to-vjoy", "vjoy": 1, "kind": "hat", "id": 1, "direction": "north-east"},
            {"type": "map-to-vjoy", "vjoy": 1, "kind": "axis", "id": 4, "buttonEnd": "upper"}
        ]
    })
}

fn request_err(change: impl FnOnce(&mut Value)) -> String {
    let mut v = full_request();
    change(&mut v);
    BindingRequest::from_value(&v).unwrap_err()
}

fn remove_key(v: &mut Value, key: &str) {
    if let Some(obj) = v.as_object_mut() {
        obj.remove(key);
    }
}

#[test]
fn the_contract_example_is_a_valid_binding_request() {
    let r = BindingRequest::parse(&full_request().to_string()).unwrap();
    assert_eq!(r.input.device, "{ABC-123}");
    assert_eq!(r.input.kind, ControlKind::Button);
    assert_eq!(r.input.id, 5);
    assert_eq!(r.input.direction, None);
    assert_eq!(r.mode.as_deref(), Some("Default"));
    assert!(!r.replace);
    assert_eq!(r.note, "Landing Gear");
    assert_eq!(r.link.property_value(), "elite-dangerous:LandingGearToggle");
    assert_eq!(r.actions.len(), 4);
    assert_eq!(
        r.actions[0],
        ActionRequest::MapToKeyboard {
            keys: vec![
                KeyPress {
                    scan_code: 29,
                    extended: false
                },
                KeyPress {
                    scan_code: 38,
                    extended: false
                }
            ]
        }
    );
    assert_eq!(
        r.actions[2],
        ActionRequest::MapToVjoy {
            vjoy: 1,
            kind: ControlKind::Hat,
            id: 1,
            direction: Some(HatDirection::NorthEast),
            button_end: None
        }
    );
    assert_eq!(
        r.actions[3],
        ActionRequest::MapToVjoy {
            vjoy: 1,
            kind: ControlKind::Axis,
            id: 4,
            direction: None,
            button_end: Some(ButtonEnd::Upper)
        }
    );
}

#[test]
fn a_binding_request_round_trips_through_json() {
    let r = BindingRequest::from_value(&full_request()).unwrap();
    assert_eq!(BindingRequest::parse(&r.to_json()).unwrap(), r);
    assert_eq!(r.to_value(), full_request());
    // Optional parts left out stay out.
    let mut v = full_request();
    remove_key(&mut v, "mode");
    v["input"] = json!({"device": "d", "kind": "hat", "id": 1, "direction": "south"});
    let r = BindingRequest::from_value(&v).unwrap();
    assert_eq!(r.mode, None);
    assert_eq!(r.input.direction, Some(HatDirection::South));
    assert_eq!(BindingRequest::from_value(&r.to_value()).unwrap(), r);
    assert!(r.to_value().get("mode").is_none());
}

#[test]
fn all_eight_directions_have_names_and_parse_back() {
    let names = [
        "north",
        "north-east",
        "east",
        "south-east",
        "south",
        "south-west",
        "west",
        "north-west",
    ];
    for (d, n) in HatDirection::ALL.into_iter().zip(names) {
        assert_eq!(d.name(), n);
        assert_eq!(HatDirection::parse(n), Some(d));
    }
    assert_eq!(HatDirection::parse("up"), None);
    assert_eq!(HatDirection::parse("North"), None);
    assert_eq!(ButtonEnd::parse("upper"), Some(ButtonEnd::Upper));
    assert_eq!(ButtonEnd::parse("lower"), Some(ButtonEnd::Lower));
    assert_eq!(ButtonEnd::parse("middle"), None);
}

#[test]
fn defaults_for_mode_replace_and_note() {
    let mut v = full_request();
    for key in ["mode", "replace", "note"] {
        remove_key(&mut v, key);
    }
    let r = BindingRequest::from_value(&v).unwrap();
    assert_eq!(r.mode, None);
    assert!(!r.replace);
    assert_eq!(r.note, "");
    v["mode"] = json!("");
    v["replace"] = json!(true);
    let r = BindingRequest::from_value(&v).unwrap();
    assert_eq!(r.mode, None);
    assert!(r.replace);
}

#[test]
fn bad_direction_names_are_refused() {
    let e = request_err(|v| v["actions"][2]["direction"] = json!("up"));
    assert!(e.contains("\"up\"") && e.contains("north-east"), "{e}");
    let e = request_err(|v| {
        v["input"] = json!({"device": "d", "kind": "hat", "id": 1, "direction": "NORTH"})
    });
    assert!(e.contains("hat direction"), "{e}");
    let e = request_err(|v| v["actions"][2]["direction"] = json!(3));
    assert!(e.contains("direction"), "{e}");
}

#[test]
fn directions_and_ends_only_where_they_belong() {
    let e = request_err(|v| v["input"]["direction"] = json!("north"));
    assert!(e.contains("hat input"), "{e}");
    let e = request_err(|v| v["actions"][1]["direction"] = json!("north"));
    assert!(e.contains("hat"), "{e}");
    let e = request_err(|v| v["actions"][2]["buttonEnd"] = json!("upper"));
    assert!(e.contains("axis"), "{e}");
    let e = request_err(|v| v["actions"][1]["buttonEnd"] = json!("lower"));
    assert!(e.contains("axis"), "{e}");
    let e = request_err(|v| v["actions"][3]["buttonEnd"] = json!("middle"));
    assert!(e.contains("upper, lower"), "{e}");
    let e = request_err(|v| v["actions"][3]["buttonEnd"] = json!(1));
    assert!(e.contains("buttonEnd"), "{e}");
}

#[test]
fn kinds_ids_and_vjoy_numbers_are_checked() {
    let e = request_err(|v| v["input"]["kind"] = json!("trigger"));
    assert!(e.contains("trigger"), "{e}");
    for bad in [json!(0), json!(-1), json!(4097), json!("5"), json!(1.5)] {
        let e = request_err(|v| v["input"]["id"] = bad.clone());
        assert!(e.contains("\"id\""), "{bad}: {e}");
    }
    for (vjoy, ok) in [(0, false), (1, true), (16, true), (17, false)] {
        let mut v = full_request();
        v["actions"][1]["vjoy"] = json!(vjoy);
        assert_eq!(BindingRequest::from_value(&v).is_ok(), ok, "vjoy {vjoy}");
    }
    for (kind, id, ok) in [
        ("button", 128, true),
        ("button", 129, false),
        ("axis", 8, true),
        ("axis", 9, false),
        ("hat", 4, true),
        ("hat", 5, false),
        ("hat", 0, false),
    ] {
        let mut v = full_request();
        v["actions"][1] = json!({"type": "map-to-vjoy", "vjoy": 1, "kind": kind, "id": id});
        assert_eq!(BindingRequest::from_value(&v).is_ok(), ok, "{kind} {id}");
    }
}

#[test]
fn key_lists_are_checked() {
    let keys = |list: Value| -> Result<BindingRequest, String> {
        let mut v = full_request();
        v["actions"] = json!([{"type": "map-to-keyboard", "keys": list}]);
        BindingRequest::from_value(&v)
    };
    // Left Control + L; Right Control (extended) + Left Shift + K: modifiers first.
    assert!(keys(json!([{"scanCode": 29}, {"scanCode": 38}])).is_ok());
    assert!(keys(json!([
        {"scanCode": 29, "extended": true}, {"scanCode": 42}, {"scanCode": 37}
    ]))
    .is_ok());
    assert!(keys(json!([{"scanCode": 38}])).is_ok());
    // A modifier after another key.
    let e = keys(json!([{"scanCode": 38}, {"scanCode": 29}])).unwrap_err();
    assert!(e.contains("Modifier"), "{e}");
    // Empty, too many, bad scan codes, bad types.
    assert!(keys(json!([])).is_err());
    assert!(keys(json!(vec![json!({"scanCode": 30}); 9])).is_err());
    assert!(keys(json!(vec![json!({"scanCode": 30}); 8])).is_ok());
    assert!(keys(json!([{"scanCode": 0}])).is_err());
    assert!(keys(json!([{"scanCode": 256}])).is_err());
    assert!(keys(json!([{"scanCode": "a"}])).is_err());
    assert!(keys(json!([{"extended": true}])).is_err());
    assert!(keys(json!([{"scanCode": 30, "extended": "yes"}])).is_err());
    assert!(keys(json!(["a"])).is_err());
    assert!(keys(json!("keys")).is_err());
    // Right Shift (54) is a modifier; with the extended flag it is another key.
    assert!(keys(json!([{"scanCode": 54}, {"scanCode": 30}])).is_ok());
    assert!(keys(json!([{"scanCode": 54, "extended": true}, {"scanCode": 30}])).is_ok());
    assert!(keys(json!([{"scanCode": 30}, {"scanCode": 54, "extended": true}])).is_ok());
    assert!(keys(json!([{"scanCode": 30}, {"scanCode": 54}])).is_err());
}

#[test]
fn actions_notes_and_links_are_checked() {
    let e = request_err(|v| v["actions"] = json!([]));
    assert!(e.contains("no actions"), "{e}");
    let one = json!({"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 1});
    let e = request_err(|v| v["actions"] = json!(vec![one.clone(); 5]));
    assert!(e.contains("more than"), "{e}");
    let e = request_err(|v| v["actions"] = json!([{"type": "macro"}]));
    assert!(e.contains("macro"), "{e}");
    let e = request_err(|v| v["actions"] = json!(["x"]));
    assert!(e.contains("object"), "{e}");
    assert!(request_err(|v| remove_key(v, "actions")).contains("actions"));
    assert!(request_err(|v| remove_key(v, "input")).contains("input"));
    assert!(request_err(|v| remove_key(v, "link")).contains("link"));
    assert!(request_err(|v| v["note"] = json!("n".repeat(201))).contains("note"));
    assert!(request_err(|v| v["note"] = json!(5)).contains("note"));
    assert!(request_err(|v| v["mode"] = json!(5)).contains("mode"));
    assert!(request_err(|v| v["replace"] = json!("no")).contains("replace"));
    assert!(request_err(|v| v["input"]["device"] = json!("")).contains("device"));
    assert!(request_err(|v| v["link"]["plugin"] = json!("Bad Id")).contains("plugin id"));
    assert!(request_err(|v| v["link"]["command"] = json!("has space")).contains("command"));
    assert!(request_err(|v| v["link"]["command"] = json!("")).contains("command"));
    assert!(request_err(|v| v["link"]["command"] = json!("a:b")).contains("command"));
    assert!(BindingRequest::parse("{").is_err());
    assert!(BindingRequest::parse("[]").is_err());
    let big = format!("{{\"note\": \"{}\"}}", "x".repeat(300_000));
    assert!(BindingRequest::parse(&big).unwrap_err().contains("too big"));
}

#[test]
fn the_link_is_a_plugin_and_command_property_value() {
    let link = Link::from_property("elite-dangerous:LandingGearToggle").unwrap();
    assert_eq!(link.plugin, "elite-dangerous");
    assert_eq!(link.command, "LandingGearToggle");
    assert_eq!(link.property_value(), "elite-dangerous:LandingGearToggle");
    for bad in [
        "",
        "nocolon",
        ":cmd",
        "plugin:",
        "Bad:cmd",
        "p:has space",
        "p:a:b",
    ] {
        assert_eq!(Link::from_property(bad), None, "{bad:?}");
    }
}

#[test]
fn a_preview_answer_has_the_contract_keys() {
    let answer = PreviewAnswer {
        ok: true,
        now: "Map to Keyboard: A".into(),
        will_add: vec!["Map to Keyboard: Left Control + L".into()],
        will_select: vec!["vJoy 1 Button 5".into()],
        refused: String::new(),
    };
    let value: Value = serde_json::from_str(&answer.to_json()).unwrap();
    assert_eq!(
        value,
        json!({"ok": true, "now": "Map to Keyboard: A",
               "willAdd": ["Map to Keyboard: Left Control + L"],
               "willSelect": ["vJoy 1 Button 5"], "refused": ""})
    );
    assert_eq!(PreviewAnswer::from_value(&value).unwrap(), answer);
    let refused = PreviewAnswer::refused("The profile is running.");
    assert!(!refused.ok);
    let value = refused.to_value();
    assert_eq!(value["refused"], "The profile is running.");
    assert_eq!(value["willAdd"], json!([]));
    assert!(PreviewAnswer::from_value(&json!({"now": ""})).is_err());
    assert!(PreviewAnswer::from_value(&json!({"ok": true, "willAdd": "x"})).is_err());
    assert!(PreviewAnswer::from_value(&json!({"ok": true, "willAdd": [1]})).is_err());
    assert!(PreviewAnswer::from_value(&json!(3)).is_err());
}

#[test]
fn an_add_answer_is_the_preview_plus_undo() {
    let answer = AddAnswer {
        preview: PreviewAnswer {
            ok: true,
            ..PreviewAnswer::default()
        },
        undo: true,
    };
    let value = answer.to_value();
    assert_eq!(value["undo"], true);
    assert_eq!(value["ok"], true);
    assert!(value.get("willAdd").is_some());
    let value: Value = serde_json::from_str(&answer.to_json()).unwrap();
    assert_eq!(value["undo"], true);
}

// ---- a fake library satisfies the trait -----------------------------------------------

struct Fake;

impl PluginLibrary for Fake {
    fn interface_version(&self) -> u32 {
        INTERFACE_VERSION
    }
    fn call(&self, request_json: &str) -> Result<String, String> {
        let v: Value = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        Ok(json!({"id": v["id"], "ok": true, "result": v["args"]}).to_string())
    }
    fn shutdown(&self) {}
}

#[test]
fn a_library_speaks_requests_and_replies() {
    let lib: Box<dyn PluginLibrary> = Box::new(Fake);
    assert_eq!(lib.interface_version(), 1);
    let request = Request::new(7, "echo", json!({"x": 1}));
    let text = lib.call(&request.to_json().unwrap()).unwrap();
    let reply = Reply::parse(&text, Some(7)).unwrap();
    assert_eq!(reply, Reply::ok(7, json!({"x": 1})));
    lib.shutdown();
}

/// 33b: `writesTyped` names the two settings keys of a typed folder and its permission.
/// Fails on the old code: `Manifest` had no `writes_typed`.
#[test]
fn writes_typed_names_two_settings_keys() {
    let mut m = manifest_json("x");
    assert_eq!(parse(m.clone()).unwrap().writes_typed, None);
    m["writesTyped"] = json!({"folder": "bindingsFolder", "allow": "allowWrite"});
    assert_eq!(
        parse(m).unwrap().writes_typed,
        Some(("bindingsFolder".to_string(), "allowWrite".to_string()))
    );
    for bad in [
        json!({"folder": "a"}),
        json!({"folder": "a", "allow": "a"}),
        json!({"folder": "a b", "allow": "c"}),
        json!({"folder": "..", "allow": "c"}),
        json!("bindingsFolder"),
    ] {
        let mut m = manifest_json("x");
        m["writesTyped"] = bad.clone();
        assert!(parse(m).is_err(), "{bad} should be refused");
    }
}

/// 15 S27: the manifest's `writes` list (folders the host's file writer may change). Fails on
/// the old code: `Manifest` had no `writes`.
#[test]
fn writes_lists_whole_folders_only() {
    let mut m = manifest_json("x");
    m["writes"] = json!([
        "%LOCALAPPDATA%\\Frontier Developments\\Elite Dangerous\\Options\\Bindings",
        "E:\\Games\\Binds"
    ]);
    let ok = parse(m).unwrap();
    assert_eq!(ok.writes.len(), 2);
    assert!(parse(manifest_json("x")).unwrap().writes.is_empty());
    for bad in [
        "relative\\folder",
        "%LOCALAPPDATA%\\..\\Elsewhere",
        "C:\\Games\\*.binds",
        "%%\\x",
        "\\\\server\\share",
    ] {
        let mut m = manifest_json("x");
        m["writes"] = json!([bad]);
        assert!(parse(m).is_err(), "{bad} should be refused");
    }
}
