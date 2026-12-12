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
}

impl FolderStore for Store {
    fn folders(&self) -> Map<String, Value> {
        self.map.lock().unwrap().clone()
    }
    fn set_folders(&self, folders: Map<String, Value>) {
        *self.map.lock().unwrap() = folders;
        *self.writes.lock().unwrap() += 1;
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
