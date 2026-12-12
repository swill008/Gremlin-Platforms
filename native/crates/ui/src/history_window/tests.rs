// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use std::sync::Mutex;

type Row = (String, String, String, bool, bool);

/// A recording fake: entries newest first as (id, thing, day, restore, danger, tag).
#[derive(Default)]
struct Fake {
    entries: Mutex<Vec<Row>>,
    tags: Mutex<Vec<(String, String)>>,
    /// What a read brings in: entries added to the front at the next `read`.
    later: Mutex<Vec<Row>>,
    reads: Mutex<Vec<bool>>,
}

fn entry(id: &str, thing: &str, day: &str) -> Row {
    (id.into(), thing.into(), day.into(), false, false)
}

impl Fake {
    fn with(entries: Vec<Row>) -> Fake {
        Fake {
            entries: Mutex::new(entries),
            ..Fake::default()
        }
    }
}

impl HistoryBackend for Fake {
    fn read(&self, replace: bool) {
        self.reads.lock().unwrap().push(replace);
        let mut later = self.later.lock().unwrap();
        let mut all = self.entries.lock().unwrap();
        for e in later.drain(..).rev() {
            all.insert(0, e);
        }
    }
    fn tags(&self) -> Vec<(String, String)> {
        self.tags.lock().unwrap().clone()
    }
    fn visible(&self, filter: &str, search: &str) -> Vec<Item> {
        self.entries
            .lock()
            .unwrap()
            .iter()
            .filter(|e| !e.3 && (search.is_empty() || e.0.contains(search)))
            .filter(|e| filter == "{}" || e.1 == filter)
            .map(|e| Item {
                id: e.0.clone(),
                danger: e.4,
            })
            .collect()
    }
    fn grouping(&self, ids: &[String]) -> Vec<(String, String)> {
        let all = self.entries.lock().unwrap();
        ids.iter()
            .map(|id| {
                let e = all.iter().find(|e| &e.0 == id).unwrap();
                (e.1.clone(), e.2.clone())
            })
            .collect()
    }
    fn text(&self, id: &str, name: &str) -> String {
        format!("{name}:{id}")
    }
    fn normalise_filter(&self, text: &str) -> String {
        if text.is_empty() {
            "{}".into()
        } else {
            text.into()
        }
    }
    fn detail(&self, id: &str, tag: Option<&str>) -> (String, String, String) {
        (
            format!("{{\"id\":\"{id}\",\"tag\":\"{}\"}}", tag.unwrap_or("-")),
            "[1]".into(),
            "[0]".into(),
        )
    }
    fn restore(&self, _: &str, _: &str, _: bool) -> (String, bool) {
        (String::new(), false)
    }
    fn summary(&self) -> String {
        String::new()
    }
    fn clear_all(&self) -> String {
        String::new()
    }
}

fn ids(w: &HistoryWindow) -> Vec<String> {
    w.row_ids()
}

fn loaded(fake: &Fake) -> HistoryWindow {
    let mut w = HistoryWindow::new();
    let pending = w.reload(fake);
    w.commit(pending);
    w
}

fn role(name: &str) -> i32 {
    role_id(name).unwrap()
}

#[test]
fn roles_have_their_ids_in_order() {
    assert_eq!(role("entryId"), 257);
    assert_eq!(role("effect"), 269);
    assert_eq!(role_id("nope"), None);
}

#[test]
fn same_thing_on_the_same_day_folds_into_one_run() {
    let fake = Fake::with(vec![
        entry("e5", "a", "Today"),
        entry("e4", "a", "Today"),
        entry("e3", "b", "Today"),
        entry("e2", "a", "Today"),
        entry("e1", "a", "Yesterday"),
    ]);
    let w = loaded(&fake);
    assert_eq!(ids(&w), ["e5", "e3", "e2", "e1"]);
    assert_eq!(w.run_of("e5").unwrap().size, 2);
    assert!(!w.run_of("e4").unwrap().first);
    assert_eq!(w.run_of("e4").unwrap().key, "e5");
    assert_eq!(w.run_of("e2").unwrap().size, 1);
}

#[test]
fn an_empty_thing_never_folds() {
    let fake = Fake::with(vec![entry("e2", "", "Today"), entry("e1", "", "Today")]);
    let w = loaded(&fake);
    assert_eq!(ids(&w), ["e2", "e1"]);
}

#[test]
fn toggle_opens_and_closes_a_run_under_its_first_row() {
    let fake = Fake::with(vec![
        entry("e3", "a", "Today"),
        entry("e2", "a", "Today"),
        entry("e1", "a", "Today"),
        entry("e0", "z", "Today"),
    ]);
    let mut w = loaded(&fake);
    assert_eq!(ids(&w), ["e3", "e0"]);
    let t = w.toggle("e3").unwrap();
    assert!(matches!(&t, Toggle::Open { head: 0, members } if members.len() == 2));
    w.commit_toggle("e3", t);
    assert_eq!(ids(&w), ["e3", "e2", "e1", "e0"]);
    assert_eq!(w.data(&fake, 0, role("groupOpen")), Some(Cell::Bool(true)));
    let t = w.toggle("e3").unwrap();
    assert!(matches!(t, Toggle::Close { head: 0, count: 2 }));
    w.commit_toggle("e3", t);
    assert_eq!(ids(&w), ["e3", "e0"]);
    // A single entry, and a key that is not a row, do nothing.
    assert!(w.toggle("e0").is_none());
    assert!(w.toggle("e2").is_none());
    assert!(w.toggle("zzz").is_none());
}

#[test]
fn data_gives_each_role() {
    let fake = Fake::with(vec![entry("e2", "a", "Today"), entry("e1", "a", "Today")]);
    fake.tags
        .lock()
        .unwrap()
        .push(("e2".into(), "Restored · 19:47".into()));
    let w = loaded(&fake);
    let at = |name: &str| w.data(&fake, 0, role(name));
    assert_eq!(at("entryId"), Some(Cell::Text("e2".into())));
    assert_eq!(at("when"), Some(Cell::Text("when:e2".into())));
    assert_eq!(at("areaName"), Some(Cell::Text("areaName:e2".into())));
    assert_eq!(at("title"), Some(Cell::Text("title:e2".into())));
    assert_eq!(at("day"), Some(Cell::Text("day:e2".into())));
    assert_eq!(at("time"), Some(Cell::Text("time:e2".into())));
    assert_eq!(at("danger"), Some(Cell::Bool(false)));
    assert_eq!(at("groupKey"), Some(Cell::Text("e2".into())));
    assert_eq!(at("groupSize"), Some(Cell::Int(2)));
    assert_eq!(at("groupFirst"), Some(Cell::Bool(true)));
    assert_eq!(at("groupOpen"), Some(Cell::Bool(false)));
    assert_eq!(at("tag"), Some(Cell::Text("Restored · 19:47".into())));
    assert_eq!(at("effect"), Some(Cell::Text("effect:e2".into())));
    assert_eq!(w.data(&fake, 5, role("title")), None);
    assert_eq!(w.data(&fake, 0, USER_ROLE), None);
    assert_eq!(w.data(&fake, 0, USER_ROLE + 14), None);
    assert_eq!(w.data(&fake, 0, 0), None);
}

#[test]
fn a_cleared_entry_is_danger() {
    let mut cleared = entry("c1", "", "Today");
    cleared.4 = true;
    let fake = Fake::with(vec![cleared]);
    let w = loaded(&fake);
    assert_eq!(w.data(&fake, 0, role("danger")), Some(Cell::Bool(true)));
}

#[test]
fn refresh_counts_new_changes_and_retags_rows_in_place() {
    let fake = Fake::with(vec![entry("e2", "a", "Today"), entry("e1", "b", "Today")]);
    let mut w = loaded(&fake);
    fake.later.lock().unwrap().push(entry("e3", "c", "Today"));
    fake.tags
        .lock()
        .unwrap()
        .push(("e1".into(), "Reapplied · 19:48".into()));
    let (changed, moved) = w.refresh(&fake);
    assert_eq!(changed, vec![1]);
    assert!(moved);
    assert_eq!(w.new_count(), 1);
    // The rows did not change.
    assert_eq!(ids(&w), ["e2", "e1"]);
    assert_eq!(
        w.data(&fake, 1, role("tag")),
        Some(Cell::Text("Reapplied · 19:48".into()))
    );
    // A second refresh with nothing new changes nothing.
    let (changed, moved) = w.refresh(&fake);
    assert!(changed.is_empty());
    assert!(!moved);
    assert_eq!(*fake.reads.lock().unwrap(), vec![true, false, false]);
}

#[test]
fn show_new_inserts_above_when_the_rest_stays_as_it_was() {
    let fake = Fake::with(vec![entry("e2", "a", "Today"), entry("e1", "b", "Today")]);
    let mut w = loaded(&fake);
    fake.later
        .lock()
        .unwrap()
        .extend([entry("e4", "d", "Today"), entry("e3", "c", "Today")]);
    w.refresh(&fake);
    assert_eq!(w.new_count(), 2);
    match w.show_new(&fake) {
        Shown::Insert { added, view } => {
            assert_eq!(added, 2);
            w.commit_shown(view);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(ids(&w), ["e4", "e3", "e2", "e1"]);
    assert_eq!(w.new_count(), 0);
}

#[test]
fn show_new_resets_when_the_top_row_regroups() {
    let fake = Fake::with(vec![entry("e2", "a", "Today"), entry("e1", "b", "Today")]);
    let mut w = loaded(&fake);
    fake.later.lock().unwrap().push(entry("e3", "a", "Today"));
    w.refresh(&fake);
    match w.show_new(&fake) {
        Shown::Reset { view } => {
            w.commit_shown(view);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(ids(&w), ["e3", "e1"]);
    assert_eq!(w.run_of("e3").unwrap().size, 2);
    assert_eq!(w.new_count(), 0);
}

#[test]
fn show_new_with_nothing_waiting_does_nothing() {
    let fake = Fake::with(vec![entry("e1", "a", "Today")]);
    let w = loaded(&fake);
    assert!(matches!(w.show_new(&fake), Shown::Nothing));
}

#[test]
fn an_open_run_stays_open_across_a_reload_while_it_exists() {
    let fake = Fake::with(vec![entry("e2", "a", "Today"), entry("e1", "a", "Today")]);
    let mut w = loaded(&fake);
    let t = w.toggle("e2").unwrap();
    w.commit_toggle("e2", t);
    assert_eq!(ids(&w), ["e2", "e1"]);
    let pending = w.reload(&fake);
    w.commit(pending);
    assert_eq!(ids(&w), ["e2", "e1"]);
    // The search drops the run: its key leaves the open set.
    w.set_search("zzz");
    let pending = w.prepare(&fake);
    w.commit(pending);
    assert!(ids(&w).is_empty());
    w.set_search("");
    let pending = w.prepare(&fake);
    w.commit(pending);
    assert_eq!(ids(&w), ["e2"]);
}

#[test]
fn filter_and_search_go_to_the_backend() {
    let fake = Fake::with(vec![entry("e2", "a", "Today"), entry("e1", "b", "Today")]);
    let mut w = loaded(&fake);
    assert_eq!(w.filter_text(), "{}");
    w.set_filter(&fake, "b");
    assert_eq!(w.filter_text(), "b");
    let pending = w.prepare(&fake);
    w.commit(pending);
    assert_eq!(ids(&w), ["e1"]);
    w.set_filter(&fake, "");
    assert_eq!(w.filter_text(), "{}");
}

#[test]
fn detail_keeps_the_diff_for_the_properties() {
    let fake = Fake::with(vec![entry("e1", "a", "Today")]);
    let mut w = loaded(&fake);
    assert_eq!(w.diff_rows(), "[]");
    assert_eq!(w.diff_blocks(), "[]");
    let json = w.detail(&fake, "e1");
    assert_eq!(json, "{\"id\":\"e1\",\"tag\":\"\"}");
    assert_eq!(w.diff_rows(), "[1]");
    assert_eq!(w.diff_blocks(), "[0]");
}
