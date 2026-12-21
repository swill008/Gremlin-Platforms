// SPDX-License-Identifier: GPL-3.0-only

//! Tests: Undo and Redo steps.

use super::*;

fn record_entry(h: &FakeHistory, id: &str, kind: &str, title: &str, at: f64) {
    lock(&h.entries).push(HistoryRef {
        id: id.into(),
        kind: kind.into(),
        title: title.into(),
        at,
    });
}

#[test]
fn steps_alone() {
    // test_steps_alone
    let steps = Steps::new(history());
    assert_eq!(steps.undo_text(), "");
    assert!(!steps.undo().ok);
    assert!(!steps.redo().ok);
    assert!(
        !steps.note(0.0, "", None, None),
        "nothing recorded: no step"
    );
}

#[test]
fn several_steps_undo_redo_and_titles() {
    // test_library_undo_redo.py::test_several_steps_undo_redo_and_titles
    let h = history();
    let steps = Steps::new(h.clone());
    record_entry(
        &h,
        "e1",
        "library",
        "Saved Stick A to the Device Library",
        1.0,
    );
    assert!(steps.note(1.0, "", None, None));
    record_entry(&h, "e2", "library", "Deleted configuration X", 2.0);
    record_entry(&h, "e3", "files", "A file", 2.0);
    assert!(steps.note(2.0, "", None, None));
    assert_eq!(steps.undo_text(), "Undo Deleted configuration X");
    assert_eq!(steps.redo_text(), "");
    // Undo: History's Restore of "before", newest entry first.
    assert!(steps.undo().ok);
    assert_eq!(
        *lock(&h.restored),
        [
            ("e3".into(), "before".into()),
            ("e2".into(), "before".into())
        ]
    );
    assert_eq!(steps.redo_text(), "Redo Deleted configuration X");
    assert_eq!(
        steps.undo_text(),
        "Undo Saved Stick A to the Device Library"
    );
    // Redo: "after", oldest first.
    lock(&h.restored).clear();
    assert!(steps.redo().ok);
    assert_eq!(
        *lock(&h.restored),
        [("e2".into(), "after".into()), ("e3".into(), "after".into())]
    );
    assert_eq!(steps.redo_text(), "");
    // Walk back through both, then nothing.
    assert!(steps.undo().ok && steps.undo().ok);
    assert_eq!(steps.undo_text(), "");
    assert!(!steps.undo().ok);
    // A new action clears Redo.
    record_entry(&h, "e4", "library", "Saved again", 4.0);
    assert!(steps.note(4.0, "", None, None));
    assert_eq!(steps.redo_text(), "");
    steps.clear();
    assert_eq!(steps.undo_text(), "");
}

/// `library_undo.put_back`: several entries put back are one History entry (a group
/// begun before the first and ended after the last, also when one fails); one entry
/// alone is no group.
#[test]
fn several_entries_put_back_are_one_history_group() {
    let h = history();
    let steps = Steps::new(h.clone());
    record_entry(&h, "e1", "library", "Deleted A", 1.0);
    record_entry(&h, "e2", "files", "A file", 1.0);
    assert!(steps.note(1.0, "", None, None));
    assert!(steps.undo().ok);
    assert_eq!(*lock(&h.groups), ["begin Deleted A before e2,e1", "end t1"]);
    lock(&h.groups).clear();
    *lock(&h.fail_on) = Some("e1".into());
    assert!(!steps.redo().ok);
    assert_eq!(*lock(&h.groups), ["begin Deleted A after e2,e1", "end t1"]);
    // One entry: no group.
    let one = history();
    let steps = Steps::new(one.clone());
    record_entry(&one, "e9", "library", "Renamed", 2.0);
    assert!(steps.note(2.0, "", None, None));
    assert!(steps.undo().ok);
    assert_eq!(*lock(&one.groups), ["end "].map(str::to_owned));
}

#[test]
fn a_step_with_its_own_undo_and_a_failed_restore_stays_put() {
    let h = history();
    let steps = Steps::new(h.clone());
    let ran = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let (u, r) = (Arc::clone(&ran), Arc::clone(&ran));
    assert!(steps.note(
        0.0,
        "Copy A to B",
        Some(Box::new(move || {
            lock(&u).push("undo");
            LibResult::good()
        })),
        Some(Box::new(move || {
            lock(&r).push("redo");
            LibResult::good()
        })),
    ));
    assert_eq!(steps.undo_text(), "Undo Copy A to B");
    assert!(steps.undo().ok && steps.redo().ok);
    assert_eq!(*lock(&ran), ["undo", "redo"]);
    assert!(lock(&h.restored).is_empty());
    // A restore that fails leaves the step where it was.
    record_entry(&h, "e1", "library", "Deleted", 5.0);
    steps.note(5.0, "", None, None);
    *lock(&h.fail_on) = Some("e1".into());
    let out = steps.undo();
    assert!(!out.ok);
    assert_eq!(out.error, "It can't be put back.");
    assert_eq!(steps.undo_text(), "Undo Deleted");
    // A step with an undo but no entries can't be redone.
    let empty = Steps::new(history());
    empty.note(0.0, "x", Some(Box::new(LibResult::good)), None);
    assert!(empty.undo().ok);
    assert_eq!(empty.redo_text(), "Redo x");
    assert_eq!(empty.redo().error, "That change can't be put back.");
}
