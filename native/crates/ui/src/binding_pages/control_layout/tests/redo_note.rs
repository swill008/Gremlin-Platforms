// SPDX-License-Identifier: GPL-3.0-only

//! The pages' status bar after a Redo that put an insert's input back another way (the lead's Q4 d, 2026-12-24:
//! "a Redo pressed on a binding page that renames a made input says the same line there"). The note is the one
//! `ProfileAccess::take_note` (the Binding Flow Editor reads the same `FlowInsertWorld::take_note`); the engine
//! every binding page shares shows it in the change line.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::binding_pages::testkit::Log;

const NOTE: &str = "Button 3 was taken, so the input came back as Button 4.";

fn page() -> ControlLayout<FakePage> {
    let setup = golden().data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(FakePage::new(&setup, log));
    m.rebuild();
    m
}

/// A step made, undone, and the next Redo told to leave `note` behind (as the program's restore does).
fn undone(note: Option<&str>) -> ControlLayout<FakePage> {
    let mut m = page();
    m.set_user_name("parent:button:3", "Gear").unwrap();
    m.undo().unwrap();
    m.page.redo_note = note.map(str::to_owned);
    m
}

/// Fails on the old code: the engine never asked for the note, so the bar kept "Last change: ...".
#[test]
fn a_redo_that_renamed_a_made_input_says_so_in_the_status_bar() {
    let mut m = undone(Some(NOTE));
    m.redo().unwrap();
    assert_eq!(m.last_change(), NOTE);
    assert_eq!(m.undone(), "");
    // Said once: the note is taken, a second read finds none.
    assert_eq!(m.page.take_note(), None);
}

/// A Redo with no rename shows nothing new: the usual change line.
#[test]
fn a_redo_with_no_rename_shows_the_usual_change_line() {
    let mut m = undone(None);
    m.redo().unwrap();
    assert_eq!(m.last_change(), "Last change: Rename Button 3");
}

/// The next change clears the line; so does an Undo.
#[test]
fn the_next_change_or_undo_clears_the_note() {
    let mut m = undone(Some(NOTE));
    m.redo().unwrap();
    m.undo().unwrap();
    assert_eq!(m.last_change(), "");
    assert_eq!(m.undone(), "Undone: Rename Button 3");
    m.page.redo_note = Some(NOTE.into());
    m.redo().unwrap();
    assert_eq!(m.last_change(), NOTE);
    m.set_user_name("parent:button:3", "Tempo").unwrap();
    assert_eq!(m.last_change(), "Last change: Rename Button 3");
}

/// A note an earlier Redo left unread (a Redo of the control API's) is not shown by a later Redo of the page.
#[test]
fn an_old_unread_note_is_not_shown_by_a_later_redo() {
    let mut m = undone(None);
    *m.page.note.borrow_mut() = Some(NOTE.to_owned());
    m.redo().unwrap();
    assert_eq!(m.last_change(), "Last change: Rename Button 3");
}
