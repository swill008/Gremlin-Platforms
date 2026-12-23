// SPDX-License-Identifier: GPL-3.0-only

//! The Log Files window's rules (01 S250) over a fake program: the groups, Suggested / All /
//! None, the texts, the questions, Clear through the Recycle Bin, Empty through the log's
//! owner and the sort.

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::*;

const LOGS: &str = "C:\\data\\logs";
const TESTER: &str = "C:\\data\\tester";

/// One folder's files: name, bytes, modified.
type FileRows = Vec<(String, u64, String)>;

#[derive(Default)]
struct Fake {
    /// Folder -> files (name, bytes, modified).
    files: Mutex<BTreeMap<String, FileRows>>,
    live: Vec<String>,
    records: Vec<String>,
    /// Log path -> its copies, newest first.
    copies: BTreeMap<String, Vec<String>>,
    recycled: Mutex<Vec<String>>,
    emptied: Mutex<Vec<String>>,
    shown: Mutex<Vec<String>>,
    /// Files the Recycle Bin refuses, with why.
    refuse: BTreeMap<String, String>,
}

fn at(folder: &str, name: &str) -> String {
    format!("{folder}\\{name}")
}

impl Fake {
    /// The picture's folder: five logs in use, older copies (some made by hand), crash.log and
    /// other logs, a dump, the records, and the Input Tester's log with one copy.
    fn picture() -> Fake {
        let mut files = BTreeMap::new();
        let logs = [
            ("system.log", 497_664, "2026-12-23 05:18"),
            ("trace.log", 2_097_152, "2026-12-23 05:17"),
            ("qt.log", 73_728, "2026-12-23 05:12"),
            ("device_helper.log", 121_856, "2026-12-23 02:09"),
            ("logs.txt", 2_048, "2026-12-23 05:18"),
            ("system.log.1", 1_048_576, "2026-12-22 03:48"),
            ("system.log.2", 1_048_000, "2026-12-21 19:33"),
            ("trace.log.1", 5_242_880, "2026-12-15 04:37"),
            ("qt.log.1", 1_048_576, "2026-12-22 04:02"),
            (
                "system-before-2026-12-22.log",
                1_005_568,
                "2026-12-21 19:33",
            ),
            ("crash.log", 10_240, "2026-12-20 10:00"),
            ("crash.log.1", 20_480, "2026-12-19 10:00"),
            ("dill_debug.log", 40_960, "2026-12-23 05:00"),
            ("vjoy_install.log", 20_480, "2026-11-20 12:00"),
            ("crash-20261220-100000.dmp", 3_145_728, "2026-12-20 10:00"),
            ("device-history.log", 4_096, "2026-12-23 05:11"),
            ("start-environments.jsonl", 2_048, "2026-12-23 05:10"),
            ("running.marker", 10, "2026-12-23 05:10"),
        ];
        files.insert(
            LOGS.to_owned(),
            logs.iter()
                .map(|(n, b, m)| ((*n).to_owned(), *b, (*m).to_owned()))
                .collect(),
        );
        files.insert(
            TESTER.to_owned(),
            vec![
                ("tester.log".into(), 482_304, "2026-12-23 04:00".into()),
                ("tester.log.1".into(), 1_048_576, "2026-12-22 04:00".into()),
                ("expected.json".into(), 512, "2026-12-23 04:00".into()),
            ],
        );
        let live = [
            "system.log",
            "trace.log",
            "qt.log",
            "device_helper.log",
            "logs.txt",
        ]
        .iter()
        .map(|n| at(LOGS, n))
        .collect();
        let records = [
            "device-history.log",
            "start-environments.jsonl",
            "running.marker",
        ]
        .iter()
        .map(|n| at(LOGS, n))
        .collect();
        let mut copies = BTreeMap::new();
        for (log, older) in [
            ("system.log", vec!["system.log.1", "system.log.2"]),
            ("trace.log", vec!["trace.log.1"]),
            ("qt.log", vec!["qt.log.1"]),
            ("crash.log", vec!["crash.log.1"]),
        ] {
            copies.insert(at(LOGS, log), older.iter().map(|n| at(LOGS, n)).collect());
        }
        copies.insert(at(TESTER, "tester.log"), vec![at(TESTER, "tester.log.1")]);
        Fake {
            files: Mutex::new(files),
            live,
            records,
            copies,
            ..Fake::default()
        }
    }
}

impl LogFilesEnv for Fake {
    fn logs_dir(&self) -> String {
        LOGS.to_owned()
    }
    fn tester_dir(&self) -> Option<String> {
        Some(TESTER.to_owned())
    }
    fn files_in(&self, folder: &str) -> Vec<Found> {
        self.files
            .lock()
            .unwrap()
            .get(folder)
            .map(|list| {
                list.iter()
                    .map(|(name, bytes, modified)| Found {
                        path: at(folder, name),
                        name: name.clone(),
                        bytes: *bytes,
                        modified: modified.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn live_logs(&self) -> Vec<String> {
        self.live.clone()
    }
    fn records(&self) -> Vec<String> {
        self.records.clone()
    }
    fn copies(&self, log: &str) -> Vec<String> {
        self.copies.get(log).cloned().unwrap_or_default()
    }
    fn empty(&self, path: &str) -> Result<(), String> {
        self.emptied.lock().unwrap().push(path.to_owned());
        Ok(())
    }
    fn recycle(&self, path: &str) -> Result<(), String> {
        if let Some(why) = self.refuse.get(path) {
            return Err(why.clone());
        }
        self.recycled.lock().unwrap().push(path.to_owned());
        let mut files = self.files.lock().unwrap();
        for list in files.values_mut() {
            list.retain(|(name, _, _)| !path.ends_with(&format!("\\{name}")));
        }
        Ok(())
    }
    fn show(&self, path: &str) {
        self.shown.lock().unwrap().push(path.to_owned());
    }
    fn open_folder(&self, folder: &str) {
        self.shown.lock().unwrap().push(format!("folder {folder}"));
    }
}

fn names(list: &LogFiles, group: Group) -> Vec<String> {
    list.group_rows(group)
        .iter()
        .map(|r| r.file.name.clone())
        .collect()
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

/// 01 S250: every file goes in its group. Logs in use, their older copies (crash.log's and the
/// `-before-` copies too), other logs, the Input Tester's log and copy (not its other files),
/// the crash dumps and the program records. Fails on the old code: there was no Log Files
/// window.
#[test]
fn every_file_goes_in_its_group() {
    let list = LogFiles::new(Arc::new(Fake::picture()));
    assert_eq!(
        sorted(names(&list, Group::InUse)),
        [
            "device_helper.log",
            "logs.txt",
            "qt.log",
            "system.log",
            "trace.log"
        ]
    );
    assert_eq!(
        sorted(names(&list, Group::Older)),
        [
            "crash.log.1",
            "qt.log.1",
            "system-before-2026-12-22.log",
            "system.log.1",
            "system.log.2",
            "trace.log.1"
        ]
    );
    assert_eq!(
        sorted(names(&list, Group::Other)),
        ["crash.log", "dill_debug.log", "vjoy_install.log"]
    );
    assert_eq!(
        sorted(names(&list, Group::Tester)),
        ["tester.log", "tester.log.1"]
    );
    assert_eq!(names(&list, Group::Dumps), ["crash-20261220-100000.dmp"]);
    assert_eq!(
        sorted(names(&list, Group::Records)),
        [
            "device-history.log",
            "running.marker",
            "start-environments.jsonl"
        ]
    );
    let kind = |key: &str| list.rows().iter().find(|r| r.key == key).unwrap().kind;
    assert_eq!(kind("older/system.log.1"), "Older log");
    assert_eq!(kind("tester/tester.log.1"), "Older log");
    assert_eq!(kind("tester/tester.log"), "Log");
    assert_eq!(kind("inUse/logs.txt"), "Text");
    assert_eq!(kind("records/start-environments.jsonl"), "JSON lines");
    assert_eq!(kind("dumps/crash-20261220-100000.dmp"), "Crash dump");
}

/// 01 S250: the window opens on Suggested, the older copies; All selects every file that can
/// be cleared, None clears them; logs in use and program records can never be selected.
#[test]
fn suggested_all_and_none_set_the_checkboxes() {
    let mut list = LogFiles::new(Arc::new(Fake::picture()));
    assert!(list.is_suggested());
    assert_eq!(list.selected_count(), 6);
    assert_eq!(list.group_check(Group::Older), "all");
    assert_eq!(list.group_check(Group::Other), "none");
    assert_eq!(list.group_check(Group::InUse), "");
    assert_eq!(list.group_check(Group::Records), "locked");

    list.select_all();
    assert!(!list.is_suggested());
    assert_eq!(list.selected_count(), 6 + 3 + 2 + 1);
    list.select_none();
    assert_eq!(list.selected_count(), 0);
    assert_eq!(list.clear_text(), "Clear Logs");

    assert!(!list.set_selected("inUse/system.log", true));
    assert!(!list.set_selected("records/running.marker", true));
    assert!(!list.set_group_selected(Group::InUse, true));
    assert!(!list.set_selected("older/no-such.log", true));
    assert_eq!(list.selected_count(), 0);

    assert!(list.set_selected("other/crash.log", true));
    assert_eq!(list.group_check(Group::Other), "some");
    assert!(list.set_group_selected(Group::Other, true));
    assert_eq!(list.group_check(Group::Other), "all");
    list.select_suggested();
    assert!(list.is_suggested());
}

/// 01 S250: the heading, the line under the list and the two Clear buttons say how many and
/// how much.
#[test]
fn the_texts_count_and_size_the_files() {
    let mut list = LogFiles::new(Arc::new(Fake::picture()));
    assert!(list.heading_text().starts_with("Log files (20, "));
    // 1,048,576 + 1,048,000 + 5,242,880 + 1,048,576 + 1,005,568 + 20,480 = 9,414,080 bytes.
    assert_eq!(
        list.summary_text(),
        "6 selected, 9.0 MB. Cleared files go to the Recycle Bin."
    );
    assert_eq!(list.clear_text(), "Clear 6 Logs (9.0 MB)");
    assert!(list.clear_all_text().starts_with("Clear All Logs ("));
    list.select_none();
    list.set_selected("other/crash.log", true);
    assert_eq!(list.clear_text(), "Clear 1 Log (10 KB)");
    let ask = list.clear_question(false);
    assert_eq!(ask["title"], "Clear 1 log?");
    assert_eq!(ask["action"], "Clear Logs");
    assert_eq!(ask["note"], "You can restore them from the Recycle Bin.");
    assert_eq!(list.clear_question(true)["action"], "Clear All Logs");
    assert_eq!(
        list.empty_question("inUse/system.log").unwrap()["title"],
        "Empty system.log?"
    );
    assert!(list.empty_question("older/system.log.1").is_none());
}

/// 01 S250: Clear moves the selected files to the Recycle Bin, deletes nothing outright, lists
/// again and says what it did; a file the Recycle Bin refuses is named and stays selected.
#[test]
fn clear_moves_the_selected_files_to_the_recycle_bin() {
    let mut fake = Fake::picture();
    fake.refuse
        .insert(at(LOGS, "trace.log.1"), "the file is in use".into());
    let fake = Arc::new(fake);
    let mut list = LogFiles::new(fake.clone());
    list.clear_selected();
    let recycled = sorted(fake.recycled.lock().unwrap().clone());
    assert_eq!(recycled.len(), 5);
    assert!(!recycled.contains(&at(LOGS, "trace.log.1")));
    assert_eq!(names(&list, Group::Older), ["trace.log.1"]);
    assert!(list.is_selected("older/trace.log.1"));
    let (message, failed) = list.message();
    assert!(failed);
    assert_eq!(
        message,
        "5 files moved to the Recycle Bin. Not moved: trace.log.1 (the file is in use)."
    );
    // Clear All takes every file that can be cleared, never a log in use or a record.
    list.clear_all();
    let recycled = fake.recycled.lock().unwrap().clone();
    assert!(recycled.iter().all(|p| !fake.live.contains(p)));
    assert!(recycled.iter().all(|p| !fake.records.contains(p)));
    assert_eq!(names(&list, Group::Other), Vec::<String>::new());
    assert_eq!(names(&list, Group::Tester), Vec::<String>::new());
    assert_eq!(names(&list, Group::InUse).len(), 5);
    assert_eq!(names(&list, Group::Records).len(), 3);
}

/// 01 S250, S249: Empty empties a log in use through its owner and is refused for any other
/// row; Show opens File Explorer on the row's own file.
#[test]
fn empty_goes_through_the_owner_and_show_names_the_file() {
    let fake = Arc::new(Fake::picture());
    let mut list = LogFiles::new(fake.clone());
    assert!(list.empty("inUse/qt.log"));
    assert!(!list.empty("older/qt.log.1"));
    assert!(!list.empty("records/running.marker"));
    assert_eq!(*fake.emptied.lock().unwrap(), [at(LOGS, "qt.log")]);
    assert_eq!(list.message(), ("qt.log emptied.", false));
    assert!(list.show("tester/tester.log.1"));
    assert!(!list.show("older/nothing"));
    list.open_folder();
    assert_eq!(
        *fake.shown.lock().unwrap(),
        [at(TESTER, "tester.log.1"), format!("folder {LOGS}")]
    );
}

/// 01 S250: a click on a heading sorts each group's files by it; the same heading again turns
/// the order round. The window opens sorted by size, largest first.
#[test]
fn a_heading_sorts_the_files_inside_each_group() {
    let mut list = LogFiles::new(Arc::new(Fake::picture()));
    assert_eq!(list.sort(), (Column::Size, true));
    assert_eq!(names(&list, Group::Older)[0], "trace.log.1");
    list.sort_by(Column::Name);
    assert_eq!(list.sort(), (Column::Name, false));
    assert_eq!(
        names(&list, Group::Other),
        ["crash.log", "dill_debug.log", "vjoy_install.log"]
    );
    list.sort_by(Column::Name);
    assert_eq!(
        names(&list, Group::Other),
        ["vjoy_install.log", "dill_debug.log", "crash.log"]
    );
    list.sort_by(Column::Date);
    assert_eq!(names(&list, Group::Other)[0], "dill_debug.log");
}

/// The list shows a row per group, then its files while it is open; the groups open as in
/// the picture (in use and older copies), and an empty group says "none".
#[test]
fn the_list_shows_open_groups_with_their_files() {
    let fake = Fake::picture();
    fake.files
        .lock()
        .unwrap()
        .get_mut(LOGS)
        .unwrap()
        .retain(|(n, _, _)| !n.ends_with(".dmp"));
    let mut list = LogFiles::new(Arc::new(fake));
    let shown = list.list_json();
    let rows = shown.as_array().unwrap();
    let groups: Vec<&str> = rows
        .iter()
        .filter(|r| r["type"] == "group")
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(groups, Group::ALL.map(Group::title));
    // 6 group rows, 5 in use and 6 older copies open; the others folded.
    assert_eq!(rows.len(), 6 + 5 + 6);
    let dumps = rows.iter().find(|r| r["key"] == "dumps").unwrap();
    assert_eq!(dumps["size"], "none");
    assert_eq!(dumps["selectable"], false);
    list.toggle_open(Group::Tester);
    assert_eq!(list.list_json().as_array().unwrap().len(), 6 + 5 + 6 + 2);
    assert_eq!(Group::named("input tester"), Some(Group::Tester));
    assert_eq!(Group::named("older"), Some(Group::Older));
    let files = list.files_json();
    assert_eq!(files.as_array().unwrap().len(), list.rows().len());
}

/// 01 S248: the window lists as Crash dumps exactly the files "Crash dumps to keep" keeps and
/// prunes (one rule, `os_win`'s). Fails on the old code, which lower-cased the name and took
/// any `crash-*.dmp`: `CRASH-1.DMP` was listed as a dump the program never pruned, and the
/// person's own `crash-notes.dmp` as one it might.
#[test]
fn a_crash_dump_is_what_the_program_prunes() {
    assert!(is_dump("crash-20261220-100000.dmp"));
    assert!(is_dump("crash-20261220-100000-2.dmp"));
    assert!(!is_dump("CRASH-1.DMP"));
    assert!(!is_dump("crash-notes.dmp"));
}
