// SPDX-License-Identifier: GPL-3.0-only

//! History's profile record: what a save changes, the entries it writes, the "(by API)" mark. The
//! box tests (an input as boxes and connections) are in `tests/boxes.rs`.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use super::*;
use crate::clock::{Clock, SystemClock, VirtualClock};
use crate::history::{Entry, HistoryFiles, HistoryHost, KeptFiles};

/// The area files, in memory.
#[derive(Default)]
struct Files {
    areas: Mutex<HashMap<String, String>>,
    /// While set, an append waits (and sets `entered`): the writer held on one item.
    hold: AtomicBool,
    entered: AtomicBool,
}

impl HistoryFiles for Files {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        self.areas
            .lock()
            .unwrap()
            .get(area)
            .map(|t| t.as_bytes().to_vec())
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.areas
            .lock()
            .unwrap()
            .get(area)
            .is_some_and(|t| !t.is_empty() && !t.ends_with('\n'))
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        while self.hold.load(Ordering::SeqCst) {
            self.entered.store(true, Ordering::SeqCst);
            SystemClock.sleep(Duration::from_millis(5));
        }
        self.areas
            .lock()
            .unwrap()
            .entry(area.to_owned())
            .or_default()
            .push_str(text);
        Ok(())
    }
    fn write_area(&self, area: &str, data: &[u8]) -> io::Result<()> {
        self.areas
            .lock()
            .unwrap()
            .insert(area.to_owned(), String::from_utf8_lossy(data).into_owned());
        Ok(())
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.areas.lock().unwrap().remove(area);
        Ok(())
    }
    fn area_size(&self, area: &str) -> u64 {
        self.read_area(area).map_or(0, |d| d.len() as u64)
    }
    fn kept_read(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn kept_write(&self, _name: &str, _data: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
    fn kept_remove(&self, _name: &str) -> io::Result<()> {
        Ok(())
    }
}

/// Nothing of the host is used by a profile save.
struct Host;

impl HistoryHost for Host {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, _v: &Value) -> String {
        String::new()
    }
    fn settings_history_title(&self, _keys: &[String]) -> String {
        String::new()
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        String::new()
    }
    fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_input(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_module(&self, _e: &Entry, _s: &Entry, _k: &dyn KeptFiles) -> (bool, String) {
        (false, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, _path: &Path) -> bool {
        false
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        true
    }
    fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
        Ok(())
    }
}

/// A host that notes the inputs History put back into the open profile.
#[derive(Default)]
struct RecHost {
    restored: Mutex<Vec<String>>,
}

impl HistoryHost for RecHost {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &Entry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, _v: &Value) -> String {
        String::new()
    }
    fn settings_history_title(&self, _keys: &[String]) -> String {
        String::new()
    }
    fn library_text(&self, _side: Option<&Entry>) -> String {
        String::new()
    }
    fn restore_library(&self, _e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        (false, String::new())
    }
    fn restore_input(&self, e: &Entry, _s: Option<&Entry>) -> (bool, String) {
        let subject = e.get("subject").cloned().unwrap_or(Value::Null);
        self.restored
            .lock()
            .unwrap()
            .push(subject["inputId"].as_str().unwrap_or("").to_owned());
        (true, "Restored.".into())
    }
    fn restore_module(&self, _e: &Entry, _s: &Entry, _k: &dyn KeptFiles) -> (bool, String) {
        (false, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&Entry>,
    ) -> Result<Vec<(String, String, String, Value)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Value) {}
    fn file_exists(&self, _path: &Path) -> bool {
        false
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        true
    }
    fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
        Ok(())
    }
}

/// The one naming rule (02 S151) where the program knows no device: a built-in's name, the
/// name the saved profile stored, else the id.
struct NoDevices<'a>(&'a str);

impl crate::binding_edit::EditEnv for NoDevices<'_> {
    fn editing_locked(&self) -> bool {
        false
    }
    fn targets(&self, _action: &crate::profile_xml::Element) -> Vec<crate::binding_edit::Target> {
        Vec::new()
    }
    fn input_label(
        &self,
        _input_type: crate::event::InputType,
        _input_id: &crate::binding_edit::InputId,
    ) -> String {
        String::new()
    }
    fn internal_name(&self, uid: &str) -> Option<String> {
        crate::references::builtin_name(uid).map(str::to_owned)
    }
    fn driver_name(&self, _uid: &str) -> String {
        self.0.to_owned()
    }
}

fn rule(guid: &str, held: &str) -> String {
    crate::binding_edit::device_name(guid, None, &NoDevices(held))
}

/// A device no profile stores and the program doesn't know reads as "Unnamed device", the rule's last
/// step, not a text of History's own ("A device"); the user's name comes first.
#[test]
fn history_names_a_device_by_the_one_rule() {
    let text = |name: &str| {
        format!(
            "<profile><devices><device><device-id>11111111-1111-4111-8111-111111111111</device-id>\
             <device-name>{name}</device-name></device></devices><inputs><input>\
             <device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button\
             </input-type><input-id>4</input-id></input></inputs></profile>"
        )
    };
    let found = changes(None, &text(""), &rule);
    assert_eq!(
        found[0].title,
        "Added the actions of Unnamed device Button 4 in Default"
    );
    let aliased = |guid: &str, held: &str| {
        assert_eq!(held, "Stored Stick");
        format!("Alias of {guid}")
    };
    let found = changes(None, &text("Stored Stick"), &aliased);
    assert_eq!(
        found[0].subject["device"],
        "Alias of 11111111-1111-4111-8111-111111111111"
    );
}

/// The in-memory files, shared with the test that reads them back.
struct SharedFiles(Arc<Files>);

impl HistoryFiles for SharedFiles {
    fn read_area(&self, area: &str) -> Option<Vec<u8>> {
        self.0.read_area(area)
    }
    fn ends_cut(&self, area: &str) -> bool {
        self.0.ends_cut(area)
    }
    fn append_area(&self, area: &str, text: &str) -> io::Result<()> {
        self.0.append_area(area, text)
    }
    fn write_area(&self, area: &str, data: &[u8]) -> io::Result<()> {
        self.0.write_area(area, data)
    }
    fn remove_area(&self, area: &str) -> io::Result<()> {
        self.0.remove_area(area)
    }
    fn area_size(&self, area: &str) -> u64 {
        self.0.area_size(area)
    }
    fn kept_read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.kept_read(name)
    }
    fn kept_write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.0.kept_write(name, data)
    }
    fn kept_list(&self) -> Vec<(String, u64)> {
        self.0.kept_list()
    }
    fn kept_remove(&self, name: &str) -> io::Result<()> {
        self.0.kept_remove(name)
    }
}

#[test]
fn an_element_ends_with_its_tail_and_comments_are_dropped() {
    let root = parse(Some(
        "<a>x<!-- c -->y<b k=\"1\">t</b>\n  t<!-- c -->ail&amp;</a>",
    ))
    .unwrap();
    assert_eq!(root.text.as_deref(), Some("xy"));
    assert_eq!(root.children[0].tostring(), "<b k=\"1\">t</b>\n  tail&amp;");
    assert!(parse(Some("<a>")).is_none());
    assert!(parse(Some("")).is_none());
    assert!(parse(Some("\u{feff}\u{feff}<a/>")).is_some());
}

#[test]
fn python_string_rules() {
    assert_eq!(squeezed("  My \u{2003} Stick\u{1c}"), "My Stick");
    assert_eq!(capitalize("sLIDER"), "Slider");
}

/// 13 S7: a save marks the entries of the inputs the control API changed "(by API)" (the
/// entry's `by` is "api"), whoever saves; another input's entry and the save's own entry keep
/// no mark. Fails on the old code: `record_save` took no `by_api` and marked an entry only
/// inside `made_by("api")`.
#[test]
fn the_inputs_the_api_changed_are_marked_by_api_whoever_saves() {
    const DEVICE: &str = "11111111-1111-4111-8111-111111111111";
    let input = |id: u32| {
        format!(
            "<input><device-id>{DEVICE}</device-id><input-type>button</input-type>\
             <input-id>{id}</input-id><mode>Default</mode></input>"
        )
    };
    let after = format!(
        "<profile><inputs>{}{}</inputs></profile>",
        input(3),
        input(5)
    );
    let files = Arc::new(Files::default());
    let history = History::new(
        Box::new(SharedFiles(Arc::clone(&files))),
        Arc::new(Host),
        Arc::new(VirtualClock::starting_now()),
    );
    let by_api = [ModelKey::new(
        &DEVICE.to_uppercase(),
        InputType::JoystickButton,
        3,
        "Default",
    )];
    let rule = |_: &str, _: &str| "Stick".to_owned();
    record_save(
        &history,
        "C:/p/one.xml",
        "one.xml",
        Some("<profile><inputs/></profile>"),
        &after,
        &rule,
        &by_api,
    );
    let text = files
        .read_area("profile")
        .map(|d| String::from_utf8(d).unwrap())
        .unwrap_or_default();
    let entries: Vec<(String, Value)> = text
        .lines()
        .map(|line| {
            let entry = crate::pyjson::parse(line).expect("line");
            (
                entry["title"].as_str().unwrap().to_owned(),
                entry["by"].clone(),
            )
        })
        .collect();
    assert_eq!(
        entries,
        [
            (
                "Added the actions of Stick Button 3 in Default (by API)".to_owned(),
                Value::from("api")
            ),
            (
                "Added the actions of Stick Button 5 in Default".to_owned(),
                Value::Null
            ),
            ("Saved one.xml (2 inputs)".to_owned(), Value::Null),
        ]
    );
}

/// 08 S97, S140: an Auto Mapping Tool run is one group entry holding each input it changed
/// (both Restores offered), and the next save of the profile writes only its "Saved" entry for
/// those inputs, not a second entry per input. Fails on the old code: `record_run`,
/// `set_group_title` and the run marks do not exist, and a save wrote one entry per input.
#[test]
fn an_auto_mapping_run_is_one_group_entry_and_the_save_does_not_repeat_it() {
    const DEVICE: &str = "11111111-1111-4111-8111-111111111111";
    let input = |id: u32| {
        format!(
            "<input><device-id>{DEVICE}</device-id><input-type>button</input-type>\
             <input-id>{id}</input-id><mode>Default</mode></input>"
        )
    };
    let after = format!(
        "<profile><inputs>{}{}</inputs></profile>",
        input(3),
        input(5)
    );
    let files = Arc::new(Files::default());
    let history = History::new(
        Box::new(SharedFiles(Arc::clone(&files))),
        Arc::new(Host),
        Arc::new(VirtualClock::starting_now()),
    );
    let rule = |_: &str, _: &str| "Stick".to_owned();
    let snap = |id: u32| InputSnapshot {
        input: input(id),
        actions: Vec::new(),
    };
    let run: Vec<RunInput> = [3, 5]
        .into_iter()
        .map(|id| RunInput {
            device_id: DEVICE.to_uppercase(),
            input_type: "button".into(),
            input_id: id.to_string(),
            mode: "Default".into(),
            before: None,
            after: Some(snap(id)),
        })
        .collect();
    let token = history.begin_group("", "profile", None);
    record_run(&history, "C:/p/one.xml", "one.xml", &run, &rule);
    history.set_group_title(&token, "Auto Mapping Tool: made 2 actions in Default");
    history.end_group(&token);
    history.flush();
    record_save(
        &history,
        "C:/p/one.xml",
        "one.xml",
        Some("<profile><inputs/></profile>"),
        &after,
        &rule,
        &[],
    );
    let text = files
        .read_area("profile")
        .map(|d| String::from_utf8(d).unwrap())
        .unwrap_or_default();
    let entries: Vec<(String, String, usize)> = text
        .lines()
        .map(|line| {
            let entry = crate::pyjson::parse(line).expect("line");
            (
                entry["title"].as_str().unwrap().to_owned(),
                entry["kind"].as_str().unwrap().to_owned(),
                entry["subject"]["parts"].as_array().map_or(0, Vec::len),
            )
        })
        .collect();
    assert_eq!(
        entries,
        [
            (
                "Auto Mapping Tool: made 2 actions in Default".to_owned(),
                "group".to_owned(),
                2
            ),
            ("Saved one.xml".to_owned(), "profile".to_owned(), 0),
        ]
    );
}

const RUN_DEVICE: &str = "11111111-1111-4111-8111-111111111111";

fn run_input(id: u32, actions: &str) -> String {
    format!(
        "<input><device-id>{RUN_DEVICE}</device-id><input-type>button</input-type>\
         <input-id>{id}</input-id><mode>Default</mode><binding id=\"s{id}\"><behavior>button</behavior>{actions}</binding></input>"
    )
}

/// A profile whose inputs 3 and 5 each use the action `a<n>` of the library, version `v<n>`.
fn run_profile(v3: u32, v5: u32) -> String {
    format!(
        "<profile><inputs>{}{}</inputs><library><action id=\"a3\" v=\"{v3}\"/>\
         <action id=\"a5\" v=\"{v5}\"/></library></profile>",
        run_input(3, "<connect id=\"c3\" to=\"a3\"/>"),
        run_input(5, "<connect id=\"c5\" to=\"a5\"/>"),
    )
}

/// Records a run of inputs 3 and 5 (as `profile`'s inputs are) as the group entry carrying the
/// marker "run-1"; returns the history and its files.
fn made_run(profile: &str, host: Arc<dyn HistoryHost>) -> (History, Arc<Files>) {
    let files = Arc::new(Files::default());
    let history = History::new(
        Box::new(SharedFiles(Arc::clone(&files))),
        host,
        Arc::new(VirtualClock::starting_now()),
    );
    record_made_run(&history, profile);
    (history, files)
}

/// The run of `made_run`, recorded in `history` and flushed.
fn record_made_run(history: &History, profile: &str) {
    let rule = |_: &str, _: &str| "Stick".to_owned();
    let made = changes(None, profile, &rule);
    let run: Vec<RunInput> = made
        .iter()
        .filter(|c| c.kind == "input")
        .map(|c| RunInput {
            device_id: RUN_DEVICE.to_uppercase(),
            input_type: "button".into(),
            input_id: c.subject["inputId"].as_str().unwrap().to_owned(),
            mode: "Default".into(),
            before: None,
            after: Some(InputSnapshot {
                input: c.after["input"].as_str().unwrap().to_owned(),
                actions: c.after["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().to_owned())
                    .collect(),
            }),
        })
        .collect();
    assert_eq!(run.len(), 2, "the profile has two inputs");
    let mut extra = Entry::new();
    extra.insert("run".into(), "run-1".into());
    let token = history.begin_group("", "profile", Some(extra));
    record_run(history, "C:/p/one.xml", "one.xml", &run, &rule);
    history.set_group_title(&token, "Auto Mapping Tool: made 2 actions in Default");
    history.end_group(&token);
    history.flush();
}

/// 08 S97: the tool's Undo this run does the run entry's Restore to before this change: every
/// input of the run is put back in one step, and the button greys after (`can_undo_run` false).
/// Fails on the old code: `run_entry`, `can_undo_run` and `undo_run` do not exist.
#[test]
fn undo_this_run_puts_back_every_input_once() {
    let host = Arc::new(RecHost::default());
    let (history, _files) = made_run(
        &run_profile(1, 1),
        Arc::clone(&host) as Arc<dyn HistoryHost>,
    );
    assert_eq!(history.can_undo_run("run-1"), Ok(true));
    assert_eq!(history.can_undo_run("another run"), Ok(false));
    let result = history.undo_run("run-1").expect("written");
    assert!(result.ok, "{}", result.message);
    let mut put_back = host.restored.lock().unwrap().clone();
    put_back.sort();
    assert_eq!(put_back, ["3", "5"]);
    assert_eq!(history.can_undo_run("run-1"), Ok(false), "used once");
    assert!(!history.undo_run("run-1").expect("written").ok);
    assert_eq!(
        host.restored.lock().unwrap().len(),
        2,
        "nothing put back twice"
    );
}

/// 08 S24, S97: Undo this run while the writer is held on an unrelated item. Its own Restore
/// entry would wait in the queue, so a second press could not see that the run was taken back:
/// both presses answer `StillWriting` and put nothing back. Fails on bec49c643: `can_undo_run`
/// read the run's entry (already written), never flushed before the earlier-Restore check, and
/// answered `Ok(true)`; the first press put the run back, the second again.
#[test]
fn undo_this_run_while_the_writer_is_held_never_restores_twice() {
    let host = Arc::new(RecHost::default());
    let files = Arc::new(Files::default());
    let history = History::shared(
        Box::new(SharedFiles(Arc::clone(&files))),
        Arc::clone(&host) as Arc<dyn HistoryHost>,
        Arc::new(SystemClock),
    );
    record_made_run(&history, &run_profile(1, 1));
    // The writer is held on an unrelated item, written after the run's entry.
    files.hold.store(true, Ordering::SeqCst);
    history.record(
        "profile",
        "Unrelated",
        serde_json::json!({}),
        Value::Null,
        Value::Null,
        "save",
    );
    let started = SystemClock.monotonic();
    while !files.entered.load(Ordering::SeqCst) {
        assert!(
            SystemClock.monotonic() - started < Duration::from_secs(30),
            "writer held"
        );
        SystemClock.sleep(Duration::from_millis(5));
    }
    for _press in 0..2 {
        assert_eq!(
            history.can_undo_run("run-1"),
            Err(crate::history::StillWriting)
        );
        assert_eq!(
            history.undo_run("run-1").map(|r| r.ok),
            Err(crate::history::StillWriting)
        );
    }
    assert!(host.restored.lock().unwrap().is_empty(), "nothing put back");
    files.hold.store(false, Ordering::SeqCst);
    assert!(history.stop_writer(Duration::from_secs(5)));
}

/// 08 S97, S140: an input edited again after the run, before the save, gets its own entry at
/// the save; the run's other input still gets none. Fails on the old code: the run's mark
/// skipped every change of the input, so the later edit was never recorded.
#[test]
fn an_input_edited_after_the_run_gets_its_own_entry_at_save() {
    let (history, files) = made_run(&run_profile(1, 1), Arc::new(Host));
    let rule = |_: &str, _: &str| "Stick".to_owned();
    // Input 5's action is edited (v 1 -> 2) before the save; input 3 is as the run left it.
    record_save(
        &history,
        "C:/p/one.xml",
        "one.xml",
        Some("<profile><inputs/></profile>"),
        &run_profile(1, 2),
        &rule,
        &[],
    );
    let text = files
        .read_area("profile")
        .map(|d| String::from_utf8(d).unwrap())
        .unwrap_or_default();
    let titles: Vec<String> = text
        .lines()
        .map(|line| {
            crate::pyjson::parse(line).expect("line")["title"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    assert!(titles[0].starts_with("Auto Mapping Tool"), "{titles:?}");
    assert!(titles[1].contains("Button 5"), "{titles:?}");
    assert!(titles[2].starts_with("Saved"), "{titles:?}");
}

mod boxes;
mod places;

/// N4 (the post-C review, the lead): History's own XML reader has the profile reader's depth
/// limit (`profile_xml::MAX_DEPTH`, F7): a whole-profile snapshot nested 3,000 levels deep is
/// refused as XML that can't be read (no changes are named from it) on Windows' 1 MB
/// main-thread stack, never a stack overflow; one at the limit still reads. Old code: no limit,
/// the walk recursed once per level.
#[test]
fn a_snapshot_nested_too_deeply_is_refused_on_a_1_mb_stack() {
    let nested = |levels: usize| {
        format!(
            "<profile version=\"17\"><inputs>{}{}</inputs></profile>",
            "<a>".repeat(levels - 2),
            "</a>".repeat(levels - 2)
        )
    };
    let (deep, at_limit, named) =
        crate::threads::on_stack_of(1 << 20, std::time::Duration::from_secs(120), move || {
            let deep = nested(3000);
            let rule = |_: &str, name: &str| name.to_owned();
            (
                parse(Some(&deep)).is_none(),
                parse(Some(&nested(crate::profile_xml::MAX_DEPTH))).is_some(),
                changes(None, &deep, &rule).len(),
            )
        })
        .expect("the read did not finish on a 1 MB stack (a stack overflow)");
    assert!(deep, "3,000 levels are refused");
    assert!(at_limit, "the limit itself still reads");
    assert_eq!(named, 0);
}
