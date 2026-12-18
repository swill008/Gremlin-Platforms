// SPDX-License-Identifier: GPL-3.0-only

//! `FolderMemory`'s rules against the Python program's `gremlin/ui/folder_memory.py`
//! (`test/golden_files/folder_memory_expected.json`, made by `make_folder_memory_expected.py`).

use std::sync::Mutex;

use serde_json::{Map, Value};

use super::*;

#[derive(Default)]
struct Store {
    map: Mutex<Map<String, Value>>,
    writes: Mutex<usize>,
    places: Mutex<Places>,
}

impl FolderStore for Store {
    fn folders(&self) -> Map<String, Value> {
        self.map.lock().unwrap().clone()
    }
    fn set_folders(&self, folders: Map<String, Value>) {
        *self.map.lock().unwrap() = folders;
        *self.writes.lock().unwrap() += 1;
    }
    fn places(&self) -> Places {
        self.places.lock().unwrap().clone()
    }
}

/// Qt's `QUrl(url).toLocalFile()` for the golden's URL forms (a `file:` address; anything
/// else is not a local file).
fn local_file(url: &str) -> Option<String> {
    url.starts_with("file:")
        .then(|| crate::backends::scripts::to_local_path(url).replace('\\', "/"))
}

fn golden() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/folder_memory_expected.json"
    ))
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_rules_match_python() {
    let root = std::env::temp_dir().join(format!("folder_memory_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Profiles").join("Sub")).unwrap();
    std::fs::write(root.join("Profiles").join("p.xml"), "x").unwrap();
    let t = root.display().to_string();
    let put = |p: &str| p.replace("{T}", &t).replace("{TU}", &t.replace('\\', "/"));
    let take = |p: &str| p.replace(&t, "{T}");
    let g = golden();
    for case in g["normpath"].as_array().unwrap() {
        assert_eq!(
            normpath(case["in"].as_str().unwrap()),
            case["out"].as_str().unwrap(),
            "{case}"
        );
    }
    for case in g["local_path"].as_array().unwrap() {
        let got = take(&local_path(&put(case["in"].as_str().unwrap()), &local_file));
        assert_eq!(got, case["out"].as_str().unwrap(), "{case}");
    }
    let store = Store::default();
    for step in g["steps"].as_array().unwrap() {
        let kind = step["kind"].as_str().unwrap();
        match step["op"].as_str().unwrap() {
            "remember" => {
                let got = remember(
                    &store,
                    kind,
                    &put(step["url"].as_str().unwrap()),
                    &local_file,
                );
                assert_eq!(Value::Bool(got), step["out"], "{step}");
            }
            "last" => {
                let got = take(&last_folder(&store, kind));
                assert_eq!(got, step["out"].as_str().unwrap(), "{step}");
            }
            "remove" => std::fs::remove_dir_all(put(step["path"].as_str().unwrap())).unwrap(),
            other => panic!("{other}"),
        }
        let stored: Map<String, Value> = store
            .folders()
            .into_iter()
            .map(|(k, v)| (k, Value::String(take(v.as_str().unwrap_or("")))))
            .collect();
        assert_eq!(Value::Object(stored), step["stored"], "{step}");
    }
    assert_eq!(
        *store.writes.lock().unwrap(),
        g["writes"].as_u64().unwrap() as usize
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 05 S184: Link… opens where the file would be on this PC: `<user>` and `<profiles>` become
/// this PC's folders, the mark goes, and a folder that isn't here gives "" (the chooser then
/// opens where it last did). Fails on the old code: there was no `link_folder`.
#[test]
fn link_folder_is_where_the_file_would_be_here() {
    let root = std::env::temp_dir().join(format!("link_folder_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let user = root.join("Sam");
    std::fs::create_dir_all(user.join("tools")).unwrap();
    std::fs::create_dir_all(root.join("Profiles")).unwrap();
    let store = Store::default();
    *store.places.lock().unwrap() = Places::new(
        &user.display().to_string(),
        &root.join("Profiles").display().to_string(),
    );
    let tools = user.join("tools").display().to_string();
    assert_eq!(link_folder(&store, "<user>\\tools\\hello.exe"), tools);
    assert_eq!(
        link_folder(&store, "<unlinked><user>\\tools\\hello.exe"),
        tools
    );
    assert_eq!(
        link_folder(&store, "<profiles>\\flying.xml"),
        root.join("Profiles").display().to_string()
    );
    assert_eq!(link_folder(&store, "<user>\\nowhere\\a.exe"), "");
    assert_eq!(link_folder(&store, ""), "");
    let _ = std::fs::remove_dir_all(&root);
}
