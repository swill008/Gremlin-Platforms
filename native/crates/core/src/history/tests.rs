// SPDX-License-Identifier: GPL-3.0-only

//! Mirror the old unit tests: test_history_store (append and read
//! back, damaged line, limits, a picture kept once), test_history_clear
//! (clear keeps "cleared" entries, refused while running), and
//! test_history_restore (settings, whole profile copy, filters, an
//! input), plus describe texts computed by the old program
//! (`history_restore.describe`) for the golden sample entries.
use super::*;
use crate::clock::VirtualClock;
use serde_json::json;
use std::sync::atomic::AtomicUsize;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_folder() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("gremlin_history_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[derive(Default)]
struct FakeHost {
    running: bool,
    calls: Mutex<Vec<String>>,
    existing: Mutex<HashSet<PathBuf>>,
    written: Mutex<Vec<(PathBuf, String)>>,
    limits: Option<(i64, i64)>,
}

impl HistoryHost for FakeHost {
    fn limits(&self) -> Option<(i64, i64)> {
        self.limits
    }
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn profile_running(&self) -> bool {
        self.running
    }
    fn plugin_name(&self, tag: &str) -> String {
        match tag {
            "map-to-vjoy" => "Map to vJoy".into(),
            other => other.into(),
        }
    }
    fn module_text(&self, doc: &Entry, _shown: Option<&[String]>) -> String {
        py_or_empty(doc.get("name"))
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_string()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Value) -> String {
        py_str(value)
    }
    fn settings_history_title(&self, keys: &[String]) -> String {
        format!("Changed {}", keys.join(", "))
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        "library".into()
    }
    fn restore_plugin_files(
        &self,
        _e: &Entry,
        which: &str,
        kept: &dyn KeptFiles,
    ) -> (bool, String) {
        let had = kept.kept_file("missing.binds").is_some();
        lock(&self.calls).push(format!("plugin-file:{which}:{had}"));
        (true, "Restored Custom.4.2.binds.".into())
    }
    fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        lock(&self.calls).push("library".into());
        (
            true,
            "Restored the Device Library change; later changes stay.".into(),
        )
    }
    fn restore_input(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        lock(&self.calls).push("input".into());
        (
            true,
            "Restored into the open profile. Save the profile to keep it.".into(),
        )
    }
    fn restore_module(&self, _e: &Entry, side: &Entry, kept: &dyn KeptFiles) -> (bool, String) {
        let pic = side
            .get("pictures")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|p| p.get("keptFile"))
            .and_then(Value::as_str)
            .and_then(|n| kept.kept_file(n));
        lock(&self.calls).push(format!("module:{}", pic.map_or(0, |p| p.len())));
        (true, "Restored x.".into())
    }
    fn restore_module_in_library_step(
        &self,
        _e: &Entry,
        _side: &Entry,
        _kept: &dyn KeptFiles,
        word: &str,
    ) -> (bool, String) {
        lock(&self.calls).push("module-in-library-step".into());
        (true, format!("{word} Twin Stick/module.json."))
    }
    fn settings_values(
        &self,
        side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        let mut out = Vec::new();
        for (k, v) in side.into_iter().flatten() {
            let p: Vec<&str> = k.splitn(3, '/').collect();
            out.push((p[0].into(), p[1].into(), p[2].into(), v.clone()));
        }
        Ok(out)
    }
    fn set_setting(&self, s: &str, g: &str, n: &str, value: &Value) {
        lock(&self.calls).push(format!("set {s}/{g}/{n}={value}"));
    }
    fn file_exists(&self, path: &Path) -> bool {
        lock(&self.existing).contains(path)
    }
    fn inside_profiles_dir(&self, folder: &Path) -> bool {
        folder.starts_with("profiles")
    }
    fn write_profile_copy(&self, path: &Path, text: &str) -> io::Result<()> {
        lock(&self.written).push((path.to_path_buf(), text.to_string()));
        Ok(())
    }
    fn save_settings_now(&self) {}
}

fn setup(host: FakeHost) -> (History, Arc<FakeHost>, PathBuf, Arc<VirtualClock>) {
    let dir = temp_folder();
    let host = Arc::new(host);
    let clock = Arc::new(VirtualClock::new(
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_100_000),
        std::time::Duration::ZERO,
    ));
    let h = History::new(
        Box::new(FolderFiles::new(&dir)),
        host.clone(),
        clock.clone(),
    );
    (h, host, dir, clock)
}

fn entry(v: Value) -> Entry {
    v.as_object().unwrap().clone()
}

#[test]
fn an_entry_is_appended_and_read_back() {
    // test_history_store::test_an_entry_is_appended_and_read_back
    let (h, _, dir, _) = setup(FakeHost::default());
    let id = h.record(
        "settings",
        "Changed an option",
        json!({"keys": ["a/b/c"]}),
        json!({"a/b/c": 1}),
        json!({"a/b/c": 2}),
        "save",
    );
    assert_eq!(id.len(), 32);
    let all = h.entries(None);
    assert_eq!(all.len(), 1);
    assert_eq!(str_of(&all[0], "id"), id);
    assert_eq!(str_of(&all[0], "title"), "Changed an option");
    assert!(dir.join("settings.jsonl").is_file());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_unknown_area_is_filed_under_settings_and_made_by_marks_the_title() {
    let (h, _, dir, _) = setup(FakeHost::default());
    made_by("api", || {
        h.record(
            "nowhere",
            "Did it",
            json!({}),
            Value::Null,
            Value::Null,
            "save",
        );
    });
    let e = &h.entries(Some("settings"))[0];
    assert_eq!(str_of(e, "title"), "Did it (by API)");
    assert_eq!(str_of(e, "by"), "api");
    assert_eq!(History::original_title(e), "Did it");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_line_is_skipped_and_the_next_entry_starts_on_its_own_line() {
    // test_history_store::test_a_damaged_line_is_skipped; S21
    let (h, _, dir, _) = setup(FakeHost::default());
    h.record(
        "settings",
        "one",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    h.flush();
    let path = dir.join("settings.jsonl");
    let mut data = std::fs::read(&path).unwrap();
    data.extend_from_slice(b"{\"id\": \"cut");
    std::fs::write(&path, data).unwrap();
    h.record(
        "settings",
        "two",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    let titles: Vec<String> = h
        .entries(None)
        .iter()
        .map(|e| str_of(e, "title").to_string())
        .collect();
    assert_eq!(titles.len(), 2);
    assert!(titles.contains(&"one".to_string()) && titles.contains(&"two".to_string()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn old_entries_and_unneeded_pictures_go() {
    // test_history_store::test_old_entries_and_unneeded_pictures_go
    let (h, _, dir, clock) = setup(FakeHost {
        limits: Some((1, 20)),
        ..Default::default()
    });
    let keep = h.keep_file(b"png-bytes", "C:\\a\\Photo.PNG");
    assert!(keep.ends_with(".png") && keep.len() == 44);
    let stale = FolderFiles::new(&dir);
    stale.kept_write(&"b".repeat(40), b"stale").unwrap();
    let old = json!({"id": "old", "at": 1_000_000.0, "area": "settings", "kind": "save", "title": "old", "subject": {}, "before": null, "after": null});
    let fresh = json!({"id": "new", "at": 1_780_099_990.0, "area": "settings", "kind": "save", "title": "new", "subject": {}, "before": null, "after": {"keptFile": keep}});
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.jsonl"), format!("{old}\n{fresh}\n")).unwrap();
    h.prune();
    let ids: Vec<String> = h
        .entries(None)
        .iter()
        .map(|e| str_of(e, "id").to_string())
        .collect();
    assert_eq!(ids, vec!["new"]);
    let names: Vec<String> = stale.kept_list().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, vec![keep]);
    let _ = clock;
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_past_its_size_loses_its_oldest_entries() {
    // test_history_store::test_a_file_past_its_size_loses_its_oldest_entries
    let (h, _, dir, _) = setup(FakeHost {
        limits: Some((90, 1)),
        ..Default::default()
    });
    std::fs::create_dir_all(&dir).unwrap();
    let big = "x".repeat(400_000);
    let mut text = String::new();
    for i in 0..4 {
        let e = json!({"id": format!("e{i}"), "at": 1_780_099_000.0 + i as f64, "area": "settings", "kind": "save", "title": big, "subject": {}, "before": null, "after": null});
        text.push_str(&format!("{e}\n"));
    }
    std::fs::write(dir.join("settings.jsonl"), text).unwrap();
    h.prune();
    let ids: Vec<String> = h
        .entries(None)
        .iter()
        .map(|e| str_of(e, "id").to_string())
        .collect();
    assert_eq!(ids, vec!["e3", "e2"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_picture_is_kept_once_and_a_cut_short_copy_is_written_again() {
    // test_history_store::test_a_picture_is_kept_once_and_put_back;
    // test_history_robust::test_a_cut_short_kept_copy_is_*
    let (h, _, dir, _) = setup(FakeHost::default());
    let a = h.keep_file(b"data", "x.jpg");
    let b = h.keep_file(b"data", "y.jpg");
    assert_eq!(a, b);
    assert_eq!(h.kept_file(&a).unwrap(), b"data");
    FolderFiles::new(&dir).kept_write(&a, b"dat").unwrap();
    assert!(h.kept_file(&a).is_none());
    assert_eq!(h.keep_file(b"data", "x.jpg"), a);
    assert_eq!(h.kept_file(&a).unwrap(), b"data");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_golden_history_sample_reads_and_describes_as_python_does() {
    // test/golden_files/stores/samples/history; the texts were computed
    // with history_restore.describe on the same lines.
    let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/stores/samples/history");
    let (h, _, dir, _) = setup(FakeHost::default());
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["modules", "profile", "settings"] {
        std::fs::copy(
            sample.join(format!("{name}.jsonl")),
            dir.join(format!("{name}.jsonl")),
        )
        .unwrap();
    }
    let all = h.entries(None);
    let ids: Vec<&str> = all.iter().map(|e| str_of(e, "id")).collect();
    assert_eq!(ids[0], "00000000000000000000000000000003");
    assert_eq!(ids.len(), 3);
    let settings = h.describe(&all[0]);
    assert_eq!(settings.title, "Changed global/general/count");
    assert_eq!(settings.before, "count: 1");
    assert_eq!(settings.after, "count: 2");
    assert_eq!(settings.note, "Restoring saves it right away.");
    assert!(settings.can_restore_before && settings.can_restore_after);
    assert_eq!(settings.area, "Settings");
    assert_eq!(settings.when, "2026-05-28 20:26");
    // A profile line whose sides are plain strings (not {"packed": ...}) is "Not kept."
    let profile = h.describe(&all[1]);
    assert_eq!(
        (profile.before.as_str(), profile.after.as_str()),
        ("Not kept.", "Not kept.")
    );
    assert!(!profile.can_restore_before);
    assert_eq!(
        profile.effect,
        "There's no version from before this change to restore."
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn describe_texts_for_cleared_group_input_and_module() {
    let (h, _, dir, _) = setup(FakeHost::default());
    let cleared = entry(
        json!({"id": "c", "at": 0, "area": "history", "kind": "cleared", "title": "History cleared", "subject": {"entries": 1, "bytes": 2048}}),
    );
    let d = h.describe(&cleared);
    assert_eq!(d.before, "1 change and 2 KB of kept copies deleted.");
    assert!(d.danger && !d.can_restore_before);
    assert_eq!(
        d.effect,
        "There's nothing to restore, because History before this point was deleted."
    );
    let size = |n| size_text(n);
    assert_eq!(size(1_572_864), "2 MB");
    assert_eq!(size(2560), "2 KB"); // 2.5 rounds half to even, as Python does
    assert_eq!(size(10), "10 bytes");

    let action = r#"<action id="11111111-1111-1111-1111-111111111111" type="map-to-vjoy"><property><name>vjoy-device-id</name><value>1</value></property><property><name>vjoy-input-id</name><value>3</value></property><property><name>vjoy-input-type</name><value>button</value></property><property><name>button-inverted</name><value>False</value></property><property><name>action-label</name><value>x</value></property></action>"#;
    let input = r#"<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id="s1"><behavior>button</behavior><connect id="c1" to="11111111-1111-1111-1111-111111111111"/></binding></input>"#;
    let e = entry(
        json!({"id": "i", "at": 0, "area": "profile", "kind": "input",
        "title": "Added", "subject": {"profileName": "P"},
        "before": null, "after": {"input": input, "actions": [action]}}),
    );
    let d = h.describe(&e);
    assert_eq!(d.before, "No actions.");
    // Gripe 100: "vJoy 1 \u{b7} Button 3" and Off / On, not "vjoy device id 1, ... False".
    assert_eq!(
        d.after,
        "Map to vJoy (vJoy 1 \u{b7} Button 3, button inverted Off)"
    );
    assert_eq!(d.effect_after, "Puts this input's actions in P back as it was after this change, into the open profile. Save the profile to keep it.");
    let bad = entry(
        json!({"id": "i", "area": "profile", "kind": "input", "before": {"input": "<a", "actions": []}, "after": 5}),
    );
    let d = h.describe(&bad);
    assert_eq!(
        (d.before.as_str(), d.after.as_str()),
        ("Can't be read.", "Can't be read.")
    );

    let module = entry(
        json!({"id": "m", "at": 0, "area": "modules", "kind": "save", "title": "Saved X",
        "subject": {"device": "Stick"}, "before": null, "after": {"text": "{\"name\": \"Stick\"}"}}),
    );
    let d = h.describe(&module);
    assert_eq!((d.before.as_str(), d.after.as_str()), ("No file.", "Stick"));
    assert_eq!((d.can_restore_before, d.can_restore_after), (false, true));
    assert_eq!(d.effect_after, "Puts Stick's module file back as it was after this change, with its images, and saves it right away.");
    assert_eq!(d.note, "Restoring saves it right away, with its images.");
    let _ = std::fs::remove_dir_all(dir);
}

/// One `<input>` with a start joined to `first`, and one box.
fn boxed_input(connects: &str) -> String {
    format!(
        "<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>1</input-id><binding id=\"s1\"><behavior>button</behavior>{connects}</binding></input>"
    )
}

fn box_text(id: &str, kind: &str, connects: &str) -> String {
    format!("<action id=\"{id}\" type=\"{kind}\">{connects}</action>")
}

/// 08 S30: an input's boxes are lines, each once, with the connections that leave it; a loop through
/// a Wait box reads "\u{21ba}" and the Wait box is named once. Fails today: the old reader looked for
/// `<action-configuration>` and said "No actions." for a version 17 entry.
#[test]
fn a_version_17_entry_is_described_by_its_boxes_each_once() {
    let (h, _, dir, _) = setup(FakeHost::default());
    let input = boxed_input(r#"<connect id="c0" to="t"/>"#);
    let actions = [
        box_text(
            "t",
            "tempo",
            r#"<connect id="c1" point="short" to="a"/><connect id="c2" point="long" to="w"/>"#,
        ),
        box_text("a", "map-to-keyboard", ""),
        box_text("w", "wait", r#"<connect id="c3" point="out" to="t"/>"#),
    ];
    let e = entry(
        json!({"id": "i", "at": 0, "area": "profile", "kind": "input", "title": "Added",
        "subject": {"profileName": "P"}, "before": null, "after": {"input": input, "actions": actions}}),
    );
    let d = h.describe(&e);
    assert_eq!(d.before, "No actions.");
    assert_eq!(
        d.after,
        "tempo: short \u{2192} map-to-keyboard, long \u{2192} wait\n\
         map-to-keyboard\n\
         wait: \u{21ba} tempo"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// 08 S30, 16 S79: the loop arrow is on the connection that runs back, the one the chart draws
/// dashed. Entered at its Wait box (wait -> tempo, tempo's long point back to the Wait box), the
/// arrow is on tempo's "long" and the Wait box's own connection reads "\u{2192}". Fails on the
/// old code: the arrow followed `loop_returns`, the Wait box's connection round the loop
/// ("wait: \u{21ba} tempo", "long \u{2192} wait").
#[test]
fn a_loop_entered_at_its_wait_box_has_the_arrow_on_the_connection_back() {
    let (h, _, dir, _) = setup(FakeHost::default());
    let input = boxed_input(r#"<connect id="c0" to="w"/>"#);
    let actions = [
        box_text("w", "wait", r#"<connect id="c1" point="out" to="t"/>"#),
        box_text(
            "t",
            "tempo",
            r#"<connect id="c2" point="short" to="a"/><connect id="c3" point="long" to="w"/>"#,
        ),
        box_text("a", "map-to-keyboard", ""),
    ];
    let e = entry(
        json!({"id": "i", "at": 0, "area": "profile", "kind": "input", "title": "Added",
        "subject": {"profileName": "P"}, "before": null, "after": {"input": input, "actions": actions}}),
    );
    assert_eq!(
        h.describe(&e).after,
        "wait: \u{2192} tempo\n\
         tempo: short \u{2192} map-to-keyboard, long \u{21ba} wait\n\
         map-to-keyboard"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// 08 S30, S145, 16 S302: an entry saved before the Binding Flow Editor is shown as if it had been
/// saved in the new layout, and what is on disk is not changed. Fails today: no converter.
#[test]
fn an_old_layout_entry_is_shown_converted_and_kept_as_it_was() {
    let (h, _, dir, _) = setup(FakeHost::default());
    let old_input =
        "<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode>\
        <input-id>1</input-id><action-configuration><root-action>r</root-action>\
        <behavior>button</behavior></action-configuration></input>";
    let old_actions = [
        r#"<action id="r" type="root"><actions><action-id>m</action-id></actions></action>"#,
        r#"<action id="m" type="map-to-vjoy"><property><name>vjoy-device-id</name><value>1</value></property></action>"#,
    ];
    let e = entry(
        json!({"id": "i", "at": 0, "area": "profile", "kind": "input", "title": "Added",
        "subject": {"profileName": "P"}, "before": null,
        "after": {"input": old_input, "actions": old_actions}}),
    );
    let d = h.describe(&e);
    assert_eq!(d.after, "Map to vJoy (vJoy 1)");
    assert_eq!(e["after"]["input"], old_input);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_go_back_through_apply_now_or_the_host() {
    // test_history_restore::test_settings_go_back
    let (h, host, dir, _) = setup(FakeHost::default());
    h.register_apply_now(("global", "general", "ui-scale"), Box::new(|_| true));
    let id = h.record(
        "settings",
        "Changed",
        json!({"keys": ["global/general/count", "global/general/ui-scale"]}),
        json!({"global/general/count": 1, "global/general/ui-scale": 1.0}),
        json!({"global/general/count": 2, "global/general/ui-scale": 1.5}),
        "save",
    );
    let r = h.restore(&id, "before", false);
    assert!(r.ok, "{r:?}");
    assert_eq!(r.message, "Settings restored.");
    assert_eq!(
        *lock(&host.calls),
        vec!["set global/general/count=1".to_string()]
    );
    // The restore is one entry linked to the original, tagged on it.
    let all = h.entries(None);
    let restore = all.iter().find(|e| History::is_restore(e)).unwrap();
    assert_eq!(str_of(restore, "title"), "Restored: Changed");
    assert_eq!(str_of(restore, "restore"), "before");
    assert_eq!(
        h.tags(&all).get(&id).map(String::as_str),
        Some("Restored · 00:13")
    );
    // A restore of a restore names the first original, never stacked.
    assert_eq!(h.restore_title(restore, "after"), "Reapplied: Changed");
    let _ = std::fs::remove_dir_all(dir);
}

/// 08 S145, 16 S302: restoring an old whole profile writes a copy in the new layout, and the entry
/// keeps what it held. Fails today: the copy was the old text, which no longer opens.
#[test]
fn an_old_whole_profile_is_restored_as_a_copy_in_the_new_layout() {
    let (h, host, dir, _) = setup(FakeHost::default());
    let old = "<profile version=\"16\"><inputs><input><device-id>d</device-id>\
        <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
        <action-configuration><root-action>r</root-action><behavior>button</behavior>\
        </action-configuration></input></inputs><library>\
        <action id=\"r\" type=\"root\"><actions><action-id>m</action-id></actions></action>\
        <action id=\"m\" type=\"map-to-vjoy\"/></library><modes><mode>Default</mode></modes></profile>";
    let id = h.record(
        "profile",
        "Saved P",
        json!({"profile": "profiles/P.xml", "profileName": "P"}),
        Value::Null,
        json!({"packed": crate::stores::history_pack_text(old)}),
        "save",
    );
    let r = h.restore(&id, "after", false);
    assert!(r.ok, "{r:?}");
    let written = lock(&host.written).clone();
    assert_eq!(written.len(), 1);
    assert!(
        written[0].1.contains("<profile version=\"17\""),
        "{}",
        written[0].1
    );
    assert!(written[0].1.contains("<binding "));
    assert!(!written[0].1.contains("action-configuration"));
    let kept = h.side_text(&h.entry(&id).unwrap(), "after").unwrap();
    assert_eq!(kept, old);
    let _ = std::fs::remove_dir_all(dir);
}

/// The smallest profile the program opens.
const SMALL_PROFILE: &str = "<profile version=\"17\"><inputs/><settings><startup-mode>Last Active\
</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library/><modes>\
<mode>Default</mode></modes></profile>";

#[test]
fn a_whole_profile_is_written_as_a_copy_and_outside_folders_ask() {
    // test_history_restore::test_a_whole_profile_is_written_as_a_copy;
    // test_history_robust::test_a_profile_restore_anywhere_else_asks_and_writes_nothing
    let (h, host, dir, _) = setup(FakeHost::default());
    // A profile the program opens (post-C batch 2: a copy that doesn't open is not written).
    let packed = crate::stores::history_pack_text(SMALL_PROFILE);
    let id = h.record(
        "profile",
        "Saved P",
        json!({"profile": "profiles/P.xml", "profileName": "P"}),
        Value::Null,
        json!({"packed": packed}),
        "save",
    );
    let d = h.describe(&h.entry(&id).unwrap());
    assert_eq!(d.after, "The whole profile (0 KB).");
    assert_eq!((d.can_restore_before, d.can_restore_after), (false, true));
    let r = h.restore(&id, "before", false);
    assert!(!r.ok);
    assert_eq!(r.message, "That version can't be restored.");
    let r = h.restore(&id, "after", false);
    assert!(r.ok, "{r:?}");
    let written = lock(&host.written).clone();
    assert_eq!(written.len(), 1);
    assert_eq!(
        written[0].0,
        Path::new("profiles").join("P (history 2026-05-30 00.13.20 after).xml")
    );
    assert_eq!(written[0].1, SMALL_PROFILE);
    // The same copy name exists: a number is added.
    lock(&host.existing).insert(written[0].0.clone());
    assert!(h
        .restore(&id, "after", false)
        .message
        .contains("after) 2.xml"));
    // A folder that is neither the profiles folder nor where the file is: ask.
    let far = h.record(
        "profile",
        "Saved Q",
        json!({"profile": "elsewhere/Q.xml"}),
        Value::Null,
        json!({"packed": packed}),
        "save",
    );
    let r = h.restore(&far, "after", false);
    assert!(r.ask && !r.ok);
    assert!(r
        .message
        .starts_with("Write the restored profile to elsewhere?"));
    assert_eq!(lock(&host.written).len(), 2);
    assert!(h.restore(&far, "after", true).ok);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_module_goes_back_with_its_kept_picture_and_a_group_restores_each_part() {
    // test_history_restore::test_a_module_file_and_its_picture_go_back; 10 S51
    let (h, host, dir, _) = setup(FakeHost::default());
    let pic = h.keep_file(b"12345", "p.png");
    let token = h.begin_group("Removed X", "modules", None);
    h.record(
        "modules",
        "Deleted the module file of X",
        json!({"device": "X"}),
        json!({"text": "{}", "pictures": [{"ref": "p.png", "keptFile": pic}]}),
        Value::Null,
        "save",
    );
    h.record(
        "settings",
        "Library list",
        json!({"keys": ["global/a/b"]}),
        json!({"global/a/b": 1}),
        json!({"global/a/b": 2}),
        "save",
    );
    h.end_group(&token);
    let all = h.entries(None);
    assert_eq!(all.len(), 1);
    let group = &all[0];
    assert_eq!(str_of(group, "kind"), "group");
    assert_eq!(
        group["subject"]["parts"],
        json!(["Deleted the module file of X", "Library list"])
    );
    let d = h.describe(group);
    assert_eq!((d.can_restore_before, d.can_restore_after), (true, true));
    assert_eq!(
        d.effect,
        "Puts back all 2 parts of this change, as it was before this change, at once."
    );
    assert_eq!(
        d.before,
        "Deleted the module file of X\nNot set.\n\nChanged global/a/b\nb: 1"
    );
    let r = h.restore(str_of(group, "id"), "before", false);
    assert!(r.ok, "{r:?}");
    // Last step first: the setting, then the module file with its 5-byte picture.
    assert_eq!(
        *lock(&host.calls),
        vec!["set global/a/b=1".to_string(), "module:5".to_string()]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_library_step_says_its_change_once_and_words_its_file_as_restored() {
    // Full check 2026-12-14 (D4): the Library sentence came twice and the file read
    // "Put back Twin Stick/module.json." (gripe 100: every History restore now says
    // "Restored").
    let (h, _host, dir, _) = setup(FakeHost::default());
    let token = h.begin_group("Renamed Twin Stick", "modules", None);
    let lib = |a: &str, b: &str| {
        (
            json!({"files": [], "text": a}),
            json!({"files": [], "text": b}),
        )
    };
    let (b1, a1) = lib("1", "2");
    h.record(
        "modules",
        "Renamed Twin Stick",
        json!({}),
        b1,
        a1,
        "library",
    );
    h.record(
        "modules",
        "Changed the module file of Twin Stick",
        json!({"device": "Twin Stick"}),
        json!({"text": "{}"}),
        json!({"text": "{\"a\": 1}"}),
        "save",
    );
    let (b2, a2) = lib("2", "3");
    h.record(
        "modules",
        "Renamed Twin Stick again",
        json!({}),
        b2,
        a2,
        "library",
    );
    h.end_group(&token);
    let all = h.entries(None);
    assert_eq!(all.len(), 1);
    let r = h.restore(str_of(&all[0], "id"), "before", false);
    assert!(r.ok, "{r:?}");
    assert_eq!(
        r.message,
        "Restored the Device Library change; later changes stay. Restored Twin Stick/module.json."
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_input_restore_goes_through_the_host_and_a_missing_entry_is_said() {
    // test_history_restore::test_an_input_goes_back_into_the_open_profile
    let (h, host, dir, _) = setup(FakeHost::default());
    let id = h.record(
        "profile",
        "Changed",
        json!({"profileName": "P"}),
        json!({"input": "<a/>", "actions": []}),
        json!({"input": "<a/>", "actions": []}),
        "input",
    );
    let r = h.restore(&id, "after", false);
    assert!(r.ok);
    assert_eq!(*lock(&host.calls), vec!["input".to_string()]);
    let r = h.restore("nope", "after", false);
    assert_eq!(r.message, "That change isn't in History anymore.");
    let _ = std::fs::remove_dir_all(dir);
}

/// 15 S27: a plugin file entry reads as its files, can be put back both ways when its
/// copies are kept, never folds, and its Restore goes to the host's plugin file restore.
/// Fails on the old code: kind `plugin-file` fell through to the module file branch
/// ("There's no file to restore.").
#[test]
fn a_plugin_file_entry_restores_through_the_host() {
    let (h, host, dir, _) = setup(FakeHost::default());
    let before = json!({"files": [
        {"path": "E:\\B\\Custom.4.2.binds", "exists": true, "sha256": "aa", "keptFile": "k1.binds"},
        {"path": "E:\\B\\New.4.2.binds", "exists": false, "sha256": ""}
    ]});
    let after = json!({"files": [
        {"path": "E:\\B\\Custom.4.2.binds", "exists": true, "sha256": "bb", "keptFile": "k2.binds"},
        {"path": "E:\\B\\New.4.2.binds", "exists": true, "sha256": "cc", "keptFile": "k3.binds"}
    ]});
    let id = h.record(
        "settings",
        "Rebind Landing Gear in Elite",
        json!({"plugin": "elite-dangerous", "backup": "E:\\backups\\x"}),
        before,
        after,
        PLUGIN_FILE_KIND,
    );
    h.flush();
    let entry = h.entry(&id).expect("recorded");
    let d = h.describe(&entry);
    assert!(d.can_restore_before && d.can_restore_after);
    assert_eq!(d.area, PLUGIN_FILE_AREA);
    assert!(d.before.contains("Custom.4.2.binds") && d.before.contains("Not there."));
    assert_eq!(thing(&entry), "");
    let r = h.restore(&id, "before", false);
    assert!(r.ok, "{r:?}");
    assert_eq!(r.message, "Restored Custom.4.2.binds.");
    assert_eq!(
        *lock(&host.calls),
        vec!["plugin-file:before:false".to_string()]
    );
    // A side whose existing file has no kept copy can't be put back.
    let id = h.record(
        "settings",
        "Rebind",
        json!({}),
        json!({"files": [{"path": "E:\\B\\A.binds", "exists": true, "sha256": "aa"}]}),
        json!({"files": []}),
        PLUGIN_FILE_KIND,
    );
    h.flush();
    let d = h.describe(&h.entry(&id).expect("recorded"));
    assert!(!d.can_restore_before && !d.can_restore_after);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn filters_match_a_device_id_however_written() {
    // test_history_restore::test_filters_match_a_device_id_however_written
    let host = FakeHost::default();
    let e = entry(json!({"area": "profile", "subject": {"deviceId": "abcdef", "mode": "Default"}}));
    assert!(matches(
        &host,
        &e,
        &entry(json!({"deviceId": "{ABCD-EF}", "mode": "default"}))
    ));
    assert!(!matches(
        &host,
        &e,
        &entry(json!({"deviceId": "{ABCD-00}"}))
    ));
    assert!(matches(&host, &e, &entry(json!({"area": "profile"}))));
    assert!(!matches(&host, &e, &entry(json!({"area": "settings"}))));
    // An old module entry has no id: its device name decides.
    let old =
        entry(json!({"area": "modules", "subject": {"fileName": "s.json", "device": "Stick  X"}}));
    assert!(matches(
        &host,
        &old,
        &entry(json!({"deviceId": "G", "deviceName": "stick x"}))
    ));
    let lib = entry(
        json!({"area": "modules", "kind": "library", "subject": {"devices": [{"guid": "{AB-CD}", "name": "n"}]}}),
    );
    assert!(matches(
        &host,
        &lib,
        &entry(json!({"ofDevice": {"guid": "ab-cd"}}))
    ));
    assert!(!matches(
        &host,
        &lib,
        &entry(json!({"ofDevice": {"guid": "ffff"}}))
    ));
}

#[test]
fn repeated_changes_fold_by_thing() {
    let e = entry(json!({"area": "settings", "kind": "save", "subject": {"keys": ["b", "a"]}}));
    assert_eq!(thing(&e), "settings|a,b");
    let m = entry(json!({"area": "modules", "kind": "save", "subject": {"deviceId": "{AB-CD}"}}));
    assert_eq!(thing(&m), "module|abcd");
    assert_eq!(thing(&entry(json!({"kind": "group"}))), "");
}

#[test]
fn clear_deletes_history_keeps_cleared_entries_and_is_refused_while_running() {
    // test_history_clear::test_clear_deletes_history_only,
    // ::test_refused_while_a_profile_runs, ::test_cleared_entries_stay_*
    let (h, _, dir, _) = setup(FakeHost {
        running: true,
        ..Default::default()
    });
    let (ok, msg, n, b) = h.clear_all();
    assert!(!ok && msg == REFUSED_RUNNING && n == 0 && b == 0);
    let (h, _, dir2, _) = setup(FakeHost::default());
    h.keep_file(b"abc", "a.png");
    h.record(
        "settings",
        "one",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    h.record(
        "profile",
        "two",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    let told = Arc::new(AtomicUsize::new(0));
    let t2 = told.clone();
    h.add_cleared_listener(move || {
        t2.fetch_add(1, Ordering::SeqCst);
    });
    let (ok, _, entries, bytes) = h.clear_all();
    assert!(ok);
    assert_eq!(entries, 2);
    assert!(bytes > 0);
    assert_eq!(told.load(Ordering::SeqCst), 1);
    let all = h.entries(None);
    assert_eq!(all.len(), 1);
    assert_eq!(str_of(&all[0], "kind"), CLEARED_KIND);
    assert!(FolderFiles::new(&dir2).kept_list().is_empty());
    // A second clearing keeps the first "cleared" entry and adds one.
    let (ok, ..) = h.clear_all();
    assert!(ok);
    assert_eq!(h.entries(None).len(), 2);
    // Pruning never removes them, whatever their age.
    h.prune();
    assert_eq!(h.entries(None).len(), 2);
    let d = h.describe(&h.entries(None)[0]);
    assert_eq!(d.area, "History");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}

#[test]
fn close_writes_at_once_and_time_helpers_follow_the_clock() {
    // test_audit_saving::test_history_close_writes_at_once
    let (h, _, dir, _) = setup(FakeHost::default());
    h.record(
        "settings",
        "queued",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    assert!(!dir.join("settings.jsonl").exists());
    h.close();
    assert!(dir.join("settings.jsonl").is_file());
    h.record(
        "settings",
        "after quit",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    assert_eq!(h.entries(None).len(), 2);
    let now = 1_780_100_000.0;
    assert_eq!(h.day(now), "Today");
    assert_eq!(h.day(now - 86_400.0), "Yesterday");
    assert_eq!(h.day(now - 3.0 * 86_400.0), "2026-05-27");
    assert_eq!(h.when(f64::NAN), "");
    let _ = std::fs::remove_dir_all(dir);
}

// ---- the writer thread and the read cache (RUST-HISTORY-WRITER) ----------------

fn shared(host: FakeHost) -> (Arc<History>, PathBuf) {
    let dir = temp_folder();
    let clock = Arc::new(VirtualClock::new(
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_100_000),
        std::time::Duration::ZERO,
    ));
    let h = History::shared(Box::new(FolderFiles::new(&dir)), Arc::new(host), clock);
    // The limits are not what these tests are about.
    h.set_session_cleanup(None);
    (h, dir)
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let real = crate::clock::SystemClock;
    let end = real.monotonic() + Duration::from_secs(5);
    while !done() && real.monotonic() < end {
        real.sleep(Duration::from_millis(10));
    }
    assert!(done(), "{what}");
}

fn writer_gone(h: &History) -> bool {
    lock(&h.writer).as_ref().is_none_or(|w| !w.is_alive())
}

#[test]
fn the_writer_writes_what_is_queued_and_ends_by_itself() {
    // test_history_store::test_an_entry_is_appended_and_read_back,
    // ::test_the_writer_ends_by_itself
    let (h, dir) = shared(FakeHost::default());
    let first = h.record(
        "profile",
        "Saved profile",
        json!({}),
        json!("x"),
        json!("y"),
        "save",
    );
    let second = h.record(
        "modules",
        "Saved Stick",
        json!({}),
        json!({}),
        json!({"a": 1}),
        "save",
    );
    // A read waits for the writer, then lists what it wrote.
    let ids: Vec<String> = h
        .entries(None)
        .iter()
        .map(|e| str_of(e, "id").to_string())
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&first) && ids.contains(&second));
    assert!(dir.join("profile.jsonl").is_file());
    assert!(dir.join("modules.jsonl").is_file());
    wait_until("the writer ends when idle", || writer_gone(&h));
    // Later work starts a new writer.
    h.record(
        "settings",
        "again",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    assert_eq!(h.entries(Some("settings")).len(), 1);
    h.close();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_flush_beside_the_writer_keeps_the_order() {
    // test_history_quit_order::test_flush_beside_the_writer_keeps_the_order
    let (h, dir) = shared(FakeHost::default());
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    // flush() is mid-item (holding the handle lock) when two more are queued and
    // the writer wakes for them.
    let held = h.take_handle(SETTLE).expect("taken");
    for name in ["first", "second"] {
        let order = Arc::clone(&order);
        h.later(move |_| lock(&order).push(name));
    }
    crate::clock::SystemClock.sleep(Duration::from_millis(100));
    h.flush();
    h.release_handle(held);
    wait_until("both written", || lock(&order).len() == 2);
    assert_eq!(*lock(&order), ["first", "second"]);
    h.close();
    let _ = std::fs::remove_dir_all(dir);
}

/// 08 S24: the handle goes to the oldest waiter. The writer lets the handle go after an item
/// and asks again at once (`run_writer`); a flush already waiting gets it first, every round,
/// so beside a busy writer it gets its turn within its bound. Fails on 649c41ed1 (a twin that
/// pauses 100 ms instead of reading the ticket list): the thread that let go took it straight
/// back and the flush waited behind it.
#[test]
fn the_handle_goes_to_the_oldest_waiter_first() {
    let (h, dir) = shared(FakeHost::default());
    for round in 0..20 {
        let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let held = h.take_handle(SETTLE).expect("taken");
        let flush = {
            let (h, order) = (Arc::clone(&h), Arc::clone(&order));
            crate::threads::start(
                "History test flush",
                move || {
                    let taken = h.take_handle(SETTLE).expect("its turn, within the bound");
                    lock(&order).push("waiting first");
                    h.release_handle(taken);
                },
                None,
            )
            .expect("started")
        };
        wait_until("the flush waits", || lock(&h.handle).waiting.len() == 1);
        // As the writer does after an item: let go, then ask again at once.
        h.release_handle(held);
        let again = h.take_handle(SETTLE).expect("taken again");
        lock(&order).push("asked again");
        h.release_handle(again);
        assert!(flush.wait(Duration::from_secs(5)));
        assert_eq!(
            *lock(&order),
            ["waiting first", "asked again"],
            "round {round}"
        );
    }
    h.close();
    let _ = std::fs::remove_dir_all(dir);
}

/// 08 S24: `flush` writes what was queued when it was called, and answers within its bound,
/// while another thread keeps queuing more (each item is slow, so two writers can't drain it).
/// Fails on 649c41ed1 and on d951fe36e: the flush ran until the queue was empty, which never
/// happens while items are added faster than they are written, so it came back only when the
/// adder stopped (here about 5 s later), long past its bound.
#[test]
fn a_flush_writes_what_was_queued_at_its_call_while_more_keep_coming() {
    let (h, dir) = shared(FakeHost::default());
    let written = Arc::new(Mutex::new(Vec::<usize>::new()));
    let slow = |written: &Arc<Mutex<Vec<usize>>>, n: usize| {
        let written = Arc::clone(written);
        move |_: &History| {
            crate::clock::SystemClock.sleep(Duration::from_millis(20));
            lock(&written).push(n);
        }
    };
    let marked = 10;
    for n in 0..marked {
        h.later(slow(&written, n));
    }
    let more = Arc::new(AtomicBool::new(true));
    let adder = {
        let (h, more, written) = (Arc::clone(&h), Arc::clone(&more), Arc::clone(&written));
        crate::threads::start(
            "History test adder",
            move || {
                let mut n = marked;
                let end = crate::clock::SystemClock.monotonic() + Duration::from_secs(5);
                while more.load(Ordering::SeqCst) && crate::clock::SystemClock.monotonic() < end {
                    h.later(slow(&written, n));
                    n += 1;
                    crate::clock::SystemClock.sleep(Duration::from_millis(4));
                }
            },
            None,
        )
        .expect("started")
    };
    let real = crate::clock::SystemClock;
    let start = real.monotonic();
    let answer = h.flush();
    let took = real.monotonic() - start;
    // The adder is still going: a flush that waited for an empty queue would still be running.
    let still_adding = more.load(Ordering::SeqCst);
    more.store(false, Ordering::SeqCst);
    assert!(adder.wait(Duration::from_secs(5)));
    assert!(still_adding && answer, "the flush answered true");
    assert!(took < Duration::from_secs(2), "took {took:?}");
    let got = lock(&written).clone();
    for n in 0..marked {
        assert!(got.contains(&n), "item {n} of the marked ones written");
    }
    h.close();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn close_stops_the_writer_and_later_entries_are_written_at_once() {
    // test_audit_saving::test_history_close_writes_at_once, with the writer
    let (h, dir) = shared(FakeHost::default());
    h.record(
        "settings",
        "queued",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    h.close();
    assert!(dir.join("settings.jsonl").is_file());
    assert!(writer_gone(&h));
    h.record(
        "settings",
        "after quit",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    assert!(writer_gone(&h), "no writer is started after close");
    assert_eq!(h.entries(None).len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn work_that_panics_is_a_log_line_and_the_writer_goes_on() {
    // history._handle: "History: could not record a change"
    let (h, dir) = shared(FakeHost::default());
    h.later(|_| panic!("boom"));
    h.record(
        "settings",
        "after",
        json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    assert_eq!(h.entries(None).len(), 1);
    h.close();
    let _ = std::fs::remove_dir_all(dir);
}

/// Files that note where each read of an area file starts.
struct Counting {
    inner: FolderFiles,
    reads: Arc<Mutex<Vec<usize>>>,
}

impl HistoryFiles for Counting {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        lock(&self.reads).push(0);
        self.inner.read_area(area)
    }
    fn area_stat(&self, area: &str) -> Option<(u128, u64)> {
        self.inner.area_stat(area)
    }
    fn read_area_from(&self, area: &str, offset: usize) -> Option<Vec<u8>> {
        lock(&self.reads).push(offset);
        self.inner.read_area_from(area, offset)
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.inner.ends_cut(area)
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.inner.append_area(area, text)
    }
    fn write_area(&self, area: &str, data: &[u8]) -> io::Result<()> {
        self.inner.write_area(area, data)
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.inner.remove_area(area)
    }
    fn area_size(&self, area: &str) -> u64 {
        self.inner.area_size(area)
    }
    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        self.inner.kept_read(name)
    }
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.inner.kept_write(name, data)
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        self.inner.kept_list()
    }
    fn kept_remove(&self, name: &str) -> io::Result<()> {
        self.inner.kept_remove(name)
    }
}

fn line(id: &str, at: f64, pad: &str) -> String {
    format!(
        "{{\"id\": \"{id}\", \"at\": {at}, \"area\": \"profile\", \"pad\": \"{pad}\"}}
"
    )
}

#[test]
fn the_read_cache_parses_only_what_was_appended() {
    // history._lines (GL-041)
    let dir = temp_folder();
    std::fs::create_dir_all(&dir).unwrap();
    let reads = Arc::new(Mutex::new(Vec::new()));
    let h = History::new(
        Box::new(Counting {
            inner: FolderFiles::new(&dir),
            reads: Arc::clone(&reads),
        }),
        Arc::new(FakeHost::default()),
        Arc::new(VirtualClock::new(
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_780_100_000),
            std::time::Duration::ZERO,
        )),
    );
    let ids = |h: &History| -> Vec<String> {
        h.lines("profile")
            .iter()
            .map(|e| str_of(e, "id").to_string())
            .collect()
    };
    let path = dir.join("profile.jsonl");
    assert!(ids(&h).is_empty(), "no file, no entries");
    lock(&reads).clear();
    let first = line("a", 1.0, &"p".repeat(100)) + &line("b", 2.0, "q");
    std::fs::write(&path, &first).unwrap();
    assert_eq!(ids(&h), ["a", "b"]);
    assert_eq!(*lock(&reads), [0]);
    // Unchanged: nothing is read.
    assert_eq!(ids(&h), ["a", "b"]);
    assert_eq!(lock(&reads).len(), 1);
    // Appended, the last line cut short: only whole lines are read, from just
    // before the old end (to check the text is the same up to there).
    let c = line("c", 3.0, "r");
    let d = line("d", 4.0, "s");
    let (d_head, d_tail) = d.split_at(10);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    io::Write::write_all(&mut f, format!("{c}{d_head}").as_bytes()).unwrap();
    drop(f);
    assert_eq!(ids(&h), ["a", "b", "c"]);
    assert_eq!(*lock(&reads), [0, first.len() - TAIL]);
    // The cut line is finished: it is read again with what came after it.
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    io::Write::write_all(&mut f, d_tail.as_bytes()).unwrap();
    drop(f);
    assert_eq!(ids(&h), ["a", "b", "c", "d"]);
    assert_eq!(lock(&reads)[2], first.len() + c.len() - TAIL);
    // A file replaced by another with other text before the old end: read again.
    let other = line("x", 5.0, &"z".repeat(300));
    std::fs::write(&path, &other).unwrap();
    assert_eq!(ids(&h), ["x"]);
    assert_eq!(lock(&reads).last(), Some(&0));
    // A shorter file: read again.
    std::fs::write(&path, line("y", 6.0, "")).unwrap();
    assert_eq!(ids(&h), ["y"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stored_text_numbers_are_read_as_python() {
    assert_eq!(py_float(&json!("1_0.5")), Some(10.5));
    assert_eq!(py_int_or_zero(Some(&json!("1_0"))), 10);
    assert_eq!(py_int_or_zero(Some(&json!("\u{ff17}"))), 7);
}

/// Questions 13 a / 22 a: Clear History on an entry the old program could not encode shows plain
/// words, never the old program's `UnicodeEncodeError` text (the detail is logged).
#[test]
fn clear_with_an_unencodable_entry_shows_plain_words() {
    let (h, _, dir, _) = setup(FakeHost::default());
    let line = concat!(r#"{"id": "r", "kind": "cleared", "t": "\ud800"}"#, "\n");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.jsonl"), line).unwrap();
    let (ok, msg, n, b) = h.clear_all();
    assert!(!ok && n == 0 && b == 0);
    assert_eq!(
        msg,
        "History couldn't be cleared: one entry holds a character that can't be saved."
    );
    assert!(!msg.contains("codec") && !msg.contains("surrogate"));
    let _ = std::fs::remove_dir_all(dir);
}

// Golden from the code before `norm` moved onto `naming::clean` (02 S151): the squeeze, then
// the brace trim, then lower case. Written first on the old code.
#[test]
fn norm_keeps_its_result_after_the_move() {
    assert_eq!(helpers::norm(Some(&json!(" {AB12}  cd "))), "ab12} cd");
    assert_eq!(helpers::norm(Some(&json!("{x}"))), "x");
    assert_eq!(helpers::norm(Some(&json!("a\t b"))), "a b");
    assert_eq!(helpers::norm(Some(&json!("  {AB-12}\u{a0} "))), "ab-12");
    assert_eq!(helpers::norm(Some(&json!(null))), "");
    assert_eq!(helpers::norm(None), "");
    assert_eq!(helpers::id_of(Some(&json!("{AB-12}"))), "ab12");
}

/// The damaged-file study's History faults (Q3b H1-H3).
mod damaged;
