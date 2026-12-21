// SPDX-License-Identifier: GPL-3.0-only

//! The Library's History recorder: one entry per change, nested changes are one, quiet ones and
//! changes that changed nothing write none, two threads never mix their changes.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use super::*;
use crate::library::DiskFs;

#[derive(Default)]
struct Recorded {
    entries: Mutex<Vec<(String, Value, Value, Value)>>,
}

impl LibraryRecorder for Recorded {
    fn keep_file(&self, content: &[u8], file_name: &str) -> String {
        crate::fingerprint::history_picture_name(content, file_name)
    }
    fn record(&self, title: &str, subject: Value, before: Value, after: Value) {
        self.entries
            .lock()
            .unwrap()
            .push((title.to_owned(), subject, before, after));
    }
    fn restore_title(&self, entry: &Map<String, Value>, which: &str) -> String {
        format!("{which}: {}", entry["title"].as_str().unwrap_or(""))
    }
}

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rig() -> (Folder, RecordingFs, Arc<Recorded>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-librecord-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let fs = RecordingFs::new(Box::new(DiskFs::new(&dir)));
    let rec = Arc::new(Recorded::default());
    fs.set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    (Folder(dir), fs, rec)
}

fn titles(rec: &Recorded) -> Vec<String> {
    rec.entries
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.0.clone())
        .collect()
}

#[test]
fn a_change_is_one_entry_with_the_list_and_each_pack_before_and_after() {
    let (_dir, fs, rec) = rig();
    fs.write(LIST_NAME, b"{\"devices\": []}\n").unwrap();
    {
        let _a = fs.action("Saved it", false);
        fs.write("Dev/a.gmap", b"pack").unwrap();
        fs.write(LIST_NAME, b"{\"devices\": [{\"key\": \"d\", \"name\": \"Dev\", \"setups\": [{\"file\": \"Dev/a.gmap\"}]}]}\n")
            .unwrap();
        fs.write(LIST_NAME, b"{\"devices\": [{\"key\": \"d\", \"name\": \"Dev\", \"ownName\": \"Own\", \"setups\": [{\"file\": \"Dev/a.gmap\"}]}]}\n")
            .unwrap();
    }
    let entries = rec.entries.lock().unwrap();
    assert_eq!(entries.len(), 1);
    let (title, subject, before, after) = &entries[0];
    assert_eq!(title, "Saved it");
    assert_eq!(
        before["text"], "{\"devices\": []}\n",
        "the list before the first write"
    );
    assert!(after["text"].as_str().unwrap().contains("ownName"));
    assert_eq!(
        before["files"],
        json!([{"file": "Dev/a.gmap", "exists": false, "keptFile": ""}])
    );
    assert_eq!(after["files"][0]["exists"], true);
    assert!(after["files"][0]["keptFile"]
        .as_str()
        .unwrap()
        .ends_with(".gmap"));
    assert_eq!(subject["files"], json!(["Dev/a.gmap"]));
    assert_eq!(subject["devices"], json!([{"guid": "", "name": "Own"}]));
    let keys: Vec<&String> = before.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["files", "text"], "Python's key order");
}

#[test]
fn nested_changes_are_one_entry_named_by_their_titles() {
    let (_dir, fs, rec) = rig();
    {
        let _outer = fs.action("", false);
        for (n, title) in ["Deleted a", "Deleted b", "Deleted a"].iter().enumerate() {
            let _inner = fs.action("", false);
            fs.write(&format!("D/{n}.gmap"), b"x").unwrap();
            fs.name(&[(*title).to_owned()]);
        }
        assert!(titles(&rec).is_empty(), "nothing before the outer one ends");
    }
    assert_eq!(titles(&rec), ["Changed 2 things in the Device Library"]);
    {
        let _one = fs.action("", false);
        fs.remove_file("D/0.gmap").unwrap();
        fs.name(&["Deleted a".to_owned()]);
    }
    {
        let _none = fs.action("", false);
        fs.remove_file("D/1.gmap").unwrap();
    }
    {
        // A nested explicit title is offered to the outer one; the outer's own wins.
        let _outer = fs.action("Tidied", false);
        let _inner = fs.action("Inner", false);
        fs.remove_file("D/2.gmap").unwrap();
    }
    assert_eq!(
        titles(&rec),
        [
            "Changed 2 things in the Device Library",
            "Deleted a",
            "Changed the Device Library",
            "Tidied"
        ]
    );
}

#[test]
fn a_setup_with_an_empty_file_is_noted_as_dot_with_nothing_kept() {
    // The old program: `_rel(folder / "")` is ".", `_kept` of the folder says not a file.
    let (_dir, fs, rec) = rig();
    fs.write(LIST_NAME, b"{\"devices\": []}\n").unwrap();
    {
        let _a = fs.action("Saved it", false);
        fs.note_file("");
        fs.write(LIST_NAME, b"{\"devices\": [1]}\n").unwrap();
    }
    let entries = rec.entries.lock().unwrap();
    assert_eq!(entries.len(), 1);
    let (_, _, before, after) = &entries[0];
    let dot = json!([{"file": ".", "exists": false, "keptFile": ""}]);
    assert_eq!(before["files"], dot);
    assert_eq!(after["files"], dot);
}

#[test]
fn quiet_changes_and_changes_that_changed_nothing_write_no_entry() {
    let (_dir, fs, rec) = rig();
    fs.write(LIST_NAME, b"{}\n").unwrap();
    {
        let _q = fs.action("", true);
        fs.write(LIST_NAME, b"{\"seen\": {}}\n").unwrap();
        let _inner = fs.action("Named", false);
        fs.write("D/x.gmap", b"x").unwrap();
    }
    {
        let _same = fs.action("Same", false);
        fs.write(LIST_NAME, b"{\"seen\": {}}\n").unwrap();
    }
    {
        // A pack written and taken away again (a failed save).
        let _gone = fs.action("Failed", false);
        fs.write("D/y.gmap", b"y").unwrap();
        fs.remove_file("D/y.gmap").unwrap();
    }
    // No action open: nothing is noted (the old program's `_note_file` with no `_current`).
    fs.write("D/z.gmap", b"z").unwrap();
    assert!(titles(&rec).is_empty());
}

#[test]
fn without_a_recorder_nothing_is_recorded_and_files_are_still_written() {
    let (_dir, fs, rec) = rig();
    fs.set_recorder(None);
    {
        let _a = fs.action("T", false);
        fs.write("D/x.gmap", b"x").unwrap();
    }
    assert!(fs.exists("D/x.gmap"));
    assert!(titles(&rec).is_empty());
    assert_eq!(fs.restore_title(&Map::new(), "before"), "");
}

#[test]
fn the_devices_are_those_the_list_changed_or_whose_packs_were_touched() {
    let before = r#"{"devices": [
        {"key": "a", "guid": "G-A", "name": "A", "setups": [{"file": "A/1.gmap"}]},
        {"key": "b", "guid": "G-B", "name": "B", "ownName": "Bee", "setups": []},
        {"key": "c", "guid": "", "name": "C"}]}"#;
    let after = r#"{"devices": [
        {"key": "a", "guid": "G-A", "name": "A", "setups": [{"file": "A/1.gmap"}]},
        {"key": "b", "guid": "G-B", "name": "B2", "ownName": "Bee", "setups": []},
        {"key": "d", "guid": "G-D", "name": "D"}]}"#;
    let found = devices_changed(Some(before), Some(after), &["A/1.gmap".to_owned()]);
    assert_eq!(
        found,
        vec![
            json!({"guid": "G-A", "name": "A"}),
            json!({"guid": "G-B", "name": "Bee"}),
            json!({"guid": "", "name": "C"}),
            json!({"guid": "G-D", "name": "D"}),
        ]
    );
    assert!(devices_changed(None, Some("not json"), &[]).is_empty());
}

/// Two threads change the Library at once: each change is one entry holding only its own
/// pack, never the other thread's.
#[test]
fn two_threads_never_mix_their_changes() {
    let (_dir, fs, rec) = rig();
    let fs = Arc::new(fs);
    let mut jobs = Vec::new();
    for who in ["l", "r"] {
        let fs = Arc::clone(&fs);
        jobs.push(
            crate::threads::start(
                &format!("librecord {who}"),
                move || {
                    for n in 0..20 {
                        let _a = fs.action(&format!("{who}{n}"), false);
                        fs.write(&format!("{who}/{n}.gmap"), b"p").unwrap();
                        std::thread::yield_now();
                        let _nested = fs.action("", false);
                        fs.write(&format!("{who}/{n}b.gmap"), b"q").unwrap();
                    }
                },
                None,
            )
            .unwrap(),
        );
    }
    for job in jobs {
        assert!(job.wait(Duration::from_secs(30)), "a change never ended");
    }
    let entries = rec.entries.lock().unwrap();
    assert_eq!(entries.len(), 40);
    for (title, subject, _, _) in entries.iter() {
        let who = &title[..1];
        let n = &title[1..];
        assert_eq!(
            subject["files"],
            json!([format!("{who}/{n}.gmap"), format!("{who}/{n}b.gmap")]),
            "{title}"
        );
    }
}
