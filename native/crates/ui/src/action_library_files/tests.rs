// SPDX-License-Identifier: GPL-3.0-only

//! Import and Export of flow files (16 S184-S187): the answer shape both windows share. Before
//! `action_library_files` existed every test here failed to build.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gremlin_core::action_library::{
    write_gflow, ActionLibrary, FileUse, FlowLevel, ItemKey, NameClash, OpenEnd, SavedFlow,
};
use gremlin_core::clock::VirtualClock;
use gremlin_core::file_refs::Places;
use gremlin_core::profile_xml::parse_element;
use serde_json::Value;

use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("gremlin-library-files-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn store(folder: &Folder) -> ActionLibrary {
    ActionLibrary::new(
        folder.0.join("action library"),
        "2.0.7".to_owned(),
        Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles"),
        Vec::new(),
        Arc::new(|_: &str| {}),
        Arc::new(|| {}),
        Arc::new(VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_577_600),
            Duration::from_secs(100),
        )),
    )
}

fn flow(name: &str) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: String::new(),
        level: FlowLevel::Simple,
        boxes: vec![parse_element(
            r#"<action id="b1" type="map-to-keyboard"><input><property type="int"><name>scan-code</name><value>30</value></property><property type="bool"><name>is-extended</name><value>False</value></property></input></action>"#,
        )
        .unwrap()],
        open_ends: vec![OpenEnd {
            n: 1,
            to: "b1".to_owned(),
        }],
        stick: None,
        osc_targets: Vec::new(),
        osc_inputs: Vec::new(),
        texts: None,
    }
}

fn gflow_file(folder: &Folder, file: &str, name: &str) -> PathBuf {
    let path = folder.0.join(file);
    std::fs::write(&path, write_gflow(&flow(name), FileUse::Export, "2.0.7")).unwrap();
    path
}

/// S185-S187: a good file is added (named), a damaged `.gflow` and a `.zip` are named in one
/// message of two lines. Fails on the old code: no `action_library_files`.
#[test]
fn import_answers_added_and_one_message_for_the_refused() {
    let folder = Folder::new();
    let lib = store(&folder);
    let good = gflow_file(&folder, "good.gflow", "Toggle");
    let broken = folder.0.join("broken.gflow");
    std::fs::write(&broken, "this is not a flow").unwrap();
    let zip = folder.0.join("x.zip");
    std::fs::write(&zip, "PK").unwrap();

    let got = import_json(&lib, &[good, broken, zip]);
    assert_eq!(got["added"].as_array().unwrap().len(), 1);
    assert_eq!(got["added"][0]["name"], "Toggle");
    assert!(got["added"][0]["key"]
        .as_str()
        .unwrap()
        .starts_with("file:"));
    let message = got["message"].as_str().unwrap();
    let lines: Vec<&str> = message.lines().collect();
    assert_eq!(lines.len(), 2, "{message}");
    assert!(
        lines[0].starts_with("broken.gflow can't be imported: "),
        "{message}"
    );
    assert_eq!(lines[1], "x.zip: Only .gflow files can be added here.");
    assert_eq!(got["refused"].as_array().unwrap().len(), 2);
    assert_eq!(lib.items().len(), 1, "the refused files added nothing");
}

/// S186: nothing refused gives an empty message; a taken name gets "(2)". Fails on the old code:
/// no `action_library_files`.
#[test]
fn nothing_refused_is_an_empty_message_and_a_taken_name_gets_2() {
    let folder = Folder::new();
    let lib = store(&folder);
    lib.save_to_mine(flow("Toggle"), NameClash::Ask).unwrap();
    let path = gflow_file(&folder, "toggle.gflow", "Toggle");
    let got = import_json(&lib, &[path]);
    assert_eq!(got["message"], "");
    assert_eq!(got["added"][0]["name"], "Toggle (2)");
}

/// S184: Export writes the item (no origin), the suggested name is `<name>.gflow` with the
/// characters Windows refuses made spaces, and a key no item has is refused. Fails on the old
/// code: no `action_library_files`.
#[test]
fn export_writes_the_item_and_suggests_its_name_dot_gflow() {
    let folder = Folder::new();
    let lib = store(&folder);
    let key: ItemKey = lib
        .save_to_mine(flow("Short / long press"), NameClash::Ask)
        .unwrap();
    let name = export_file_name(&lib, &key.text());
    assert!(name.ends_with(".gflow"), "{name}");
    assert!(name.starts_with("Short"), "{name}");
    assert!(!name.contains('/') && !name.contains('\\'), "{name}");

    let path = folder.0.join(&name);
    let got = export_json(&lib, &key.text(), &path);
    assert_eq!(got["path"], Value::String(path.display().to_string()));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Short / long press"));
    assert!(!text.contains("<origin"));

    let gone = export_json(&lib, "file:nothing.gflow", &folder.0.join("a.gflow"));
    assert_eq!(gone["refused"], "That's no longer in the Action Library.");
    assert_eq!(export_file_name(&lib, "file:nothing.gflow"), "");
    assert_eq!(export_file_name(&lib, "not a key"), "");
}
