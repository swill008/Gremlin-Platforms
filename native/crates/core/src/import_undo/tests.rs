// SPDX-License-Identifier: GPL-3.0-only

//! The one Undo Import book (08 gap #22): each window's slot is its own (question 39 a).

#![allow(clippy::unwrap_used, reason = "test code")]

use super::*;

fn file(name: &str) -> Written {
    (PathBuf::from(name), None)
}

/// Dropping one window's Undo leaves the other's, and an import or Restore Import that takes
/// Export / Import Device's slot for its length keeps what Module Setup recorded meanwhile.
/// (Old code: two separate owners; the book had no Module Setup slots, so this does not
/// compile on it.)
#[test]
fn each_window_keeps_its_own_slot_in_the_one_book() {
    let mut book = ImportUndo::new();
    book.record(vec![file("pack.json")], None, "token");
    book.record_module("A", "", "Configure Module", vec![file("a.json")], None);
    book.drop_module_undo("", "", "Configure Module");
    assert!(book.can_undo());
    assert!(!book.can_undo_module("A", "", "Configure Module"));
    book.record_module("A", "", "Configure Module", vec![file("a.json")], None);
    book.drop_import_undo();
    assert!(!book.can_undo());
    assert!(book.can_undo_module("A", "", "Configure Module"));

    book.record(vec![file("pack.json")], None, "token");
    let taken = book.take_pack();
    assert!(!book.can_undo() && taken.can_undo());
    book.record_module("B", "", "Configure Module", vec![file("b.json")], None);
    book.put_pack(taken);
    assert!(book.can_undo());
    assert!(book.can_undo_module("A", "", "Configure Module"));
    assert!(book.can_undo_module("B", "", "Configure Module"));
    // With no device named, the latest one answers.
    let (key, record) = book.module_record("", "", "Configure Module").unwrap();
    assert_eq!(key.0, "name:b");
    assert_eq!(record.files, vec![file("b.json")]);
}

/// The question both windows ask before an Undo that would lose a later save (08 Q5).
#[test]
fn the_question_names_the_files_and_the_step() {
    let names = ["Right stick\\module.json".to_owned(), "x\\a.png".to_owned()];
    assert_eq!(
        changed_question(&names, "Restore Import"),
        "These files changed after the import: Right stick\\module.json, x\\a.png. Restore \
         Import discards those changes."
    );
    assert_eq!(
        changed_question(&names[..1], "Undo"),
        "These files changed after the import: Right stick\\module.json. Undo discards those \
         changes."
    );
}
