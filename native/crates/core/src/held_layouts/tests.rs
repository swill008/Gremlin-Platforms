// SPDX-License-Identifier: GPL-3.0-only

//! The held layouts against the old program's `store.py` rules (`normalize_layout`, `set_pending_layout`,
//! `layout_for`, `discard_pending`, `save_pending`, held parts of, drop replaced); the
//! page's backend golden (`ui::backends::hardware_layout`) replays the old program's calls over this
//! owner as well.

use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;

use serde_json::json;

use super::*;
use crate::error::GremlinError;
use crate::notices::{Delivery, Handler, SubscriptionId, Topic};
use crate::owners::{Doc, FileOwner};

const G: &str = "{11111111-1111-1111-1111-111111111111}";

/// The module store in memory: a file per device id (`None`: damaged), the folders it made,
/// and a switch that makes the next write fail.
#[derive(Default)]
struct Mem {
    files: Mutex<HashMap<String, Option<Map<String, Value>>>>,
    made: Mutex<Vec<String>>,
    fail: AtomicBool,
}

impl Mem {
    fn put(&self, guid: &str, doc: Value) {
        self.files
            .lock()
            .unwrap()
            .insert(guid_key(guid), doc.as_object().cloned());
    }
    fn get(&self, guid: &str) -> Option<Map<String, Value>> {
        self.files
            .lock()
            .unwrap()
            .get(&guid_key(guid))
            .cloned()
            .flatten()
    }
    fn key_of(path: &Path) -> String {
        path.parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }
}

impl LayoutFiles for Mem {
    fn path(&self, guid: &str, _name: &str) -> Option<PathBuf> {
        Some(PathBuf::from(format!("mem/{}/module.json", guid_key(guid))))
    }
    fn doc(&self, guid: &str, _name: &str) -> Option<Map<String, Value>> {
        Some(self.get(guid).unwrap_or_default())
    }
    fn file_exists(&self, guid: &str, _name: &str) -> bool {
        self.files.lock().unwrap().contains_key(&guid_key(guid))
    }
}

impl FileOwner for Mem {
    fn owner_name(&self) -> &'static str {
        "memory store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for Mem {
    fn read_path(&self, path: &Path) -> Doc {
        self.files
            .lock()
            .unwrap()
            .get(&Self::key_of(path))
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> Result<bool> {
        if self.fail.load(Ordering::SeqCst) {
            // UNLOGGED: a fake store failing with an OS error.
            return Err(GremlinError::Gremlin(crate::error::ErrorText::unlogged(
                "disk full",
            )));
        }
        let key = Self::key_of(path);
        let mut files = self.files.lock().unwrap();
        let Some(slot) = files.get_mut(&key) else {
            return Ok(false);
        };
        let Some(doc) = slot else {
            return Ok(false);
        };
        Ok(change(doc))
    }
    fn delete_path(&self, _path: &Path, _who: &str) -> Result<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<PathBuf> {
        self.made.lock().unwrap().push(name.to_owned());
        self.files
            .lock()
            .unwrap()
            .entry(guid_key(guid))
            .or_insert_with(|| Some(Map::new()));
        Ok(PathBuf::from(format!("mem/{}", guid_key(guid))))
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

/// A hub that keeps what it was sent.
#[derive(Default)]
struct Sent(Mutex<Vec<Notice>>);

impl NoticeHub for Sent {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, _: Origin) {
        self.0.lock().unwrap().push(notice);
    }
}

fn held() -> (Arc<Mem>, Arc<Sent>, HeldLayouts) {
    let mem = Arc::new(Mem::default());
    let sent = Arc::new(Sent::default());
    let held = HeldLayouts::new(mem.clone(), mem.clone(), sent.clone());
    (mem, sent, held)
}

#[test]
fn normalize_keeps_only_what_a_layout_may_hold() {
    let got = normalize_layout(&json!({
        "groups": [" A ", "", "A", null, 5, "B"],
        "order": ["x:1", " x:1", "", "y:2"],
        "group_of": {"x:1": "A", " y:2 ": " B ", "z:3": "Gone", "": "A"},
    }));
    assert_eq!(got.groups, ["A", "5", "B"]);
    assert_eq!(got.order, ["x:1", "y:2"]);
    assert_eq!(
        got.group_of,
        [("x:1".into(), "A".into()), ("y:2".into(), "B".into())]
    );
    assert_eq!(normalize_layout(&json!("junk")), Layout::default());
    // The old program iterated whatever it was given (a number raised, a string split into letters);
    // a damaged layout is empty here.
    assert_eq!(normalize_layout(&json!({"groups": 3})), Layout::default());
    assert_eq!(
        normalize_layout(&json!({"groups": "ab"})),
        Layout::default()
    );
}

#[test]
fn a_change_back_to_the_file_holds_nothing() {
    let (mem, _, held) = held();
    mem.put(
        G,
        json!({"layout": {"groups": ["A"], "order": ["axis:1"], "group_of": {}},
               "claim": {"friendly": {"axis:1": " Roll "}}}),
    );
    let told = Arc::new(AtomicUsize::new(0));
    let t = Arc::clone(&told);
    held.add_listener(Arc::new(move |what, _| {
        assert_eq!(what, "changed");
        t.fetch_add(1, Ordering::SeqCst);
    }));
    held.set_pending_name(G, "axis:1", "Pitch", "Stick");
    assert!(held.has_pending());
    assert_eq!(held.friendly_name_for(G, "axis:1", "Stick"), "Pitch");
    held.set_pending_name(G, "axis:1", " Roll ", "Stick");
    assert!(!held.has_pending(), "back to the file's name: nothing held");
    assert_eq!(held.friendly_name_for(G, "axis:1", "Stick"), "Roll");
    assert_eq!(told.load(Ordering::SeqCst), 2);
}

#[test]
fn the_held_layout_wins_until_discarded() {
    let (_, _, held) = held();
    let new = json!({"groups": ["Left"], "order": ["button:2"], "group_of": {"button:2": "Left"}});
    held.set_pending_layout(G, Some(&new), &[], "Stick");
    assert_eq!(held.layout_for(G, "Stick").groups, ["Left"]);
    assert_eq!(held.pending_layout(G).unwrap().names, []);
    // The id compares as the store's key does (braces, case, dashes).
    assert!(held
        .pending_layout("11111111-1111-1111-1111-111111111111")
        .is_some());
    held.discard_pending("");
    assert!(held.layout_for(G, "Stick").groups.is_empty());
    assert!(held.pending_layout(G).is_none());
}

#[test]
fn a_listener_may_read_the_layouts_back() {
    let (_, _, held) = held();
    let held = Arc::new(held);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (h, s) = (Arc::clone(&held), Arc::clone(&seen));
    let id = held.add_listener(Arc::new(move |what, guid| {
        s.lock()
            .unwrap()
            .push((what.to_owned(), guid.to_owned(), h.has_pending()));
    }));
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    held.discard_pending(G);
    held.remove_listener(id);
    held.discard_pending("");
    assert_eq!(
        *seen.lock().unwrap(),
        [
            ("changed".to_owned(), G.to_owned(), true),
            ("discarded".to_owned(), G.to_owned(), false),
        ]
    );
}

// -- File > Save Profile -----------------------------------------------------------------

#[test]
fn save_writes_the_layout_and_the_names_of_claimed_controls_in_one_write() {
    let (mem, _, held) = held();
    mem.put(
        G,
        json!({"claim": {"buttons": [1, 2], "friendly": {"button:1": "Old"}}, "pic": 1}),
    );
    let layout = json!({"groups": ["G"], "order": ["button:2"], "group_of": {"button:2": "G"}});
    held.set_pending_layout(
        G,
        Some(&layout),
        &[
            ("button:1".into(), String::new()),
            ("button:2".into(), " Fire ".into()),
            ("button:9".into(), "Unclaimed".into()),
        ],
        "Stick",
    );
    let told = Arc::new(Mutex::new(Vec::new()));
    let t = Arc::clone(&told);
    held.add_listener(Arc::new(move |what, guid| {
        t.lock().unwrap().push(format!("{what}|{guid}"));
    }));
    assert_eq!(held.save_pending("Device Bindings").unwrap(), 1);
    assert!(!held.has_pending());
    let doc = mem.get(G).unwrap();
    assert_eq!(doc["layout"], layout);
    assert_eq!(
        doc["claim"]["friendly"],
        json!({"button:2": "Fire"}),
        "03 S42, blank removes"
    );
    assert_eq!(doc["pic"], json!(1), "the rest of the file is kept");
    assert_eq!(*told.lock().unwrap(), ["saved|"]);
}

#[test]
fn an_empty_layout_removes_the_key() {
    let (mem, _, held) = held();
    mem.put(
        G,
        json!({"layout": {"groups": ["A"], "order": [], "group_of": {}}}),
    );
    held.set_pending_layout(G, Some(&json!({})), &[], "Stick");
    assert!(held.has_pending());
    held.save_pending("x").unwrap();
    assert!(mem.get(G).unwrap().get("layout").is_none());
}

#[test]
fn a_device_with_no_file_yet_gets_one_and_a_vanished_file_is_said() {
    let (mem, sent, held) = held();
    let layout = json!({"groups": ["A"], "order": [], "group_of": {}});
    held.set_pending_layout(G, Some(&layout), &[], "Stick");
    assert_eq!(held.save_pending("x").unwrap(), 1);
    assert_eq!(*mem.made.lock().unwrap(), ["Stick"]);
    assert_eq!(mem.get(G).unwrap()["layout"], layout);

    // A file that was there when the change was held and is gone at Save.
    let other = "22222222-2222-2222-2222-222222222222";
    mem.put(other, json!({"claim": {"axes": [1]}}));
    held.set_pending_name(other, "axis:1", "Roll", "Pedals");
    mem.files.lock().unwrap().remove(&guid_key(other));
    assert_eq!(held.save_pending("x").unwrap(), 0);
    assert!(!held.has_pending(), "the held change is dropped");
    let said = sent.0.lock().unwrap().clone();
    assert!(said
        .iter()
        .any(|n| matches!(n, Notice::ShowError { message, .. }
        if message == "The layout of Pedals couldn't be saved, because its module file is gone.")));
}

#[test]
fn a_failed_write_stays_held_and_is_raised_after_the_others_were_tried() {
    let (mem, _, held) = held();
    let other = "22222222-2222-2222-2222-222222222222";
    mem.put(G, json!({"claim": {"buttons": [1]}}));
    mem.put(other, json!({"claim": {"buttons": [1]}}));
    held.set_pending_name(G, "button:1", "A", "Stick");
    held.set_pending_name(other, "button:1", "B", "Pedals");
    mem.fail.store(true, Ordering::SeqCst);
    assert!(held.save_pending("x").is_err());
    assert!(held.has_pending(), "both stay held");
    mem.fail.store(false, Ordering::SeqCst);
    assert_eq!(held.save_pending("x").unwrap(), 2);
    assert!(!held.has_pending());
}

// -- the newer file wins -----------------------------------------------------------------

#[test]
fn a_write_by_anything_else_drops_the_layout_it_replaced_and_keeps_the_names() {
    let (mem, sent, held) = held();
    mem.put(
        G,
        json!({"claim": {"buttons": [1], "friendly": {}}, "layout": {"groups": ["A"]}, "x": 1}),
    );
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    held.set_pending_layout(G, Some(&json!({"groups": ["B"]})), &[], "Stick");
    let told = Arc::new(Mutex::new(Vec::new()));
    let t = Arc::clone(&told);
    held.add_listener(Arc::new(move |what, guid| {
        t.lock().unwrap().push(format!("{what}|{guid}"));
    }));
    let path = mem.path(G, "Stick").unwrap();
    let parts = held.held_parts_of(&path);
    assert_eq!(parts.0.len(), 1);
    assert!(held
        .held_parts_of(Path::new("mem/other/module.json"))
        .is_empty());

    // A write that leaves the layout and the claim alone (a picture) keeps the change.
    let same =
        json!({"claim": {"buttons": [1], "friendly": {}}, "layout": {"groups": ["A"]}, "x": 2});
    held.drop_replaced(&parts, Some(&same.to_string()));
    assert_eq!(
        held.pending_layout(G).unwrap().layout.map(|l| l.groups),
        Some(vec!["B".to_owned()])
    );
    // One that changes the claim (a Configure Module Save) drops the unsaved layout, tells the
    // pages and says so; the waiting name stays (LG19: the names are the one owner's).
    let changed = json!({"claim": {"buttons": [1, 2]}, "layout": {"groups": ["A"]}});
    held.drop_replaced(&parts, Some(&changed.to_string()));
    let left = held.pending_layout(G).expect("the name still waits");
    assert_eq!(left.layout, None);
    assert_eq!(left.names, [("button:1".to_owned(), "Fire".to_owned())]);
    assert_eq!(held.friendly_name_for(G, "button:1", "Stick"), "Fire");
    assert_eq!(*told.lock().unwrap(), [format!("replaced|{G}")]);
    assert!(sent
        .0
        .lock()
        .unwrap()
        .iter()
        .any(|n| matches!(n, Notice::ShowNotification { title, text }
        if title == "Unsaved layout" && text.contains("unsaved layout changes for Stick were dropped"))));
}

/// LG19 (the user 2026-12-25, "so this wuld need one owner."): a write of the module file that
/// changes its claim (Configure Module's Save) never drops a waiting name, and says nothing when
/// a name was all the device held. Fails on the old code: the whole change was dropped ("The
/// layout changed elsewhere; your unsaved changes for Stick were dropped.").
#[test]
fn a_write_of_the_claim_never_drops_a_waiting_name() {
    let (mem, sent, held) = held();
    mem.put(G, json!({"claim": {"buttons": [1], "friendly": {}}}));
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    let path = mem.path(G, "Stick").unwrap();
    let parts = held.held_parts_of(&path);
    let changed = json!({"claim": {"buttons": [1, 2], "friendly": {}}});
    held.drop_replaced(&parts, Some(&changed.to_string()));
    assert!(held.has_pending());
    assert_eq!(held.friendly_name_for(G, "button:1", "Stick"), "Fire");
    assert!(
        sent.0.lock().unwrap().is_empty(),
        "nothing was dropped, nothing is said"
    );
    // Its Save writes the name as it writes every held one.
    mem.put(G, changed);
    assert_eq!(held.save_pending("x").unwrap(), 1);
    assert_eq!(mem.get(G).unwrap()["claim"]["friendly"]["button:1"], "Fire");
}

/// The Configure Module Save wrote the waiting names itself: they wait no more, and a layout
/// the device holds stays.
#[test]
fn names_written_ends_the_names_waiting_and_keeps_the_layout() {
    let (mem, _, held) = held();
    mem.put(G, json!({"claim": {"buttons": [1]}}));
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    held.names_written(G);
    assert!(!held.has_pending());
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    held.set_pending_layout(G, Some(&json!({"groups": ["B"]})), &[], "Stick");
    held.names_written(G);
    let left = held.pending_layout(G).unwrap();
    assert!(left.names.is_empty());
    assert_eq!(left.layout.map(|l| l.groups), Some(vec!["B".to_owned()]));
    assert_eq!(held.waiting_names(G), Vec::<(String, String)>::new());
}

/// A deleted or unreadable file drops the whole change, names too (they have no file to go to).
#[test]
fn a_file_that_is_gone_drops_the_names_too() {
    let (mem, sent, held) = held();
    mem.put(G, json!({"claim": {"buttons": [1], "friendly": {}}}));
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    let path = mem.path(G, "Stick").unwrap();
    held.drop_replaced(&held.held_parts_of(&path), None);
    assert!(!held.has_pending());
    assert!(sent
        .0
        .lock()
        .unwrap()
        .iter()
        .any(|n| matches!(n, Notice::ShowNotification { title, text }
        if title == "Unsaved layout" && text.contains("for Stick were dropped"))));
    held.drop_replaced(&held.held_parts_of(&path), None);
}

#[test]
fn nothing_is_held_for_the_hooks_while_a_save_writes() {
    let (mem, _, held) = held();
    mem.put(G, json!({"claim": {"buttons": [1]}}));
    held.set_pending_name(G, "button:1", "Fire", "Stick");
    held.saving.store(true, Ordering::SeqCst);
    assert!(held.held_parts_of(&mem.path(G, "").unwrap()).is_empty());
}
