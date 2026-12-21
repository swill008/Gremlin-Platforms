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

/// The files' own folder, found by the devices' ids.
struct Folders(PathBuf);

impl UndoFiles for Folders {
    fn replace(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        std::fs::write(path, data)
    }
    fn delete(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }
    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        std::fs::read_dir(&self.0).ok()?.flatten().find_map(|e| {
            let id = crate::module_folders::dir_id(&e.path());
            id.eq_ignore_ascii_case(key).then(|| e.path())
        })
    }
    fn dirs_changed(&self) {}
    fn folder_gone(&self, _key: &str) {}
}

fn device(folder: &Path, id: &str) {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join(ID_FILE), format!("{{\"id\": \"{id}\"}}")).unwrap();
}

/// A device folder renamed since the import, whose old name another device took meanwhile: the
/// Undo goes to the renamed folder and leaves the other device's alone. Fails on the old code:
/// any folder at the old path was taken for the import's, so the other device's picture was
/// deleted and the renamed folder stayed.
#[test]
fn a_folder_another_device_took_the_name_of_is_left_alone() {
    let root = std::env::temp_dir().join(format!("gremlin-import-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let old = root.join("Stick");
    device(&old, "K1");
    std::fs::write(old.join("a.png"), b"import").unwrap();
    let record = LastImport::of(vec![(old.join("a.png"), None)], vec![old.clone()]);
    let renamed = root.join("Stick renamed");
    std::fs::rename(&old, &renamed).unwrap();
    device(&old, "K2");
    std::fs::write(old.join("a.png"), b"other device").unwrap();

    let files = Folders(root.clone());
    let (mut notes, mut failed) = (Vec::new(), Vec::new());
    record.put_file_back(&files, &(old.join("a.png"), None), &mut notes, &mut failed);
    record.remove_made_dirs(&files);
    assert!(notes.is_empty() && failed.is_empty(), "{notes:?}");
    assert_eq!(std::fs::read(old.join("a.png")).unwrap(), b"other device");
    assert!(!renamed.exists(), "the import's own folder goes");
    let _ = std::fs::remove_dir_all(&root);
}
