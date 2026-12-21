// SPDX-License-Identifier: GPL-3.0-only

//! Module Setup's Undo of "Import from" by Restore Import's file rules (08 gap #22, user
//! 2026-12-21, questions 35-38 a): the pictures the import copied in go, a folder it made
//! goes, a file saved again since is asked about first, a renamed device folder is found
//! again by its id.

use super::*;

/// The test folder with picture copies and device ids: `copy_pictures` writes each chip into
/// the device's `pictures` folder, `named_refs` names every image node's `src`, and
/// `dir_of_id` finds the folder whose `device.json` holds the id.
struct WithPictures(Fake);

impl WithPictures {
    fn new(tag: &str) -> Self {
        Self(Fake::new(tag))
    }

    /// A device folder with an id (its `device.json`) and a module file.
    fn device(&self, folder: &str, id: &str, doc: &Value) -> PathBuf {
        let path = self.0.put(folder, doc);
        fs::write(
            path.parent().unwrap().join(crate::modules::ID_FILE),
            json!({ "id": id }).to_string(),
        )
        .unwrap();
        path
    }
}

impl ImportEnv for WithPictures {
    fn module_files(&self) -> Vec<PathBuf> {
        self.0.module_files()
    }
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.0.device_dir(name, guid)
    }
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.0.module_file(name, guid)
    }
    fn named_dir(&self, name: &str) -> Option<PathBuf> {
        self.0.named_dir(name)
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        self.0.ensure_device_dir(name, guid)
    }
    fn read_doc(&self, path: &Path) -> Option<Doc> {
        self.0.read_doc(path)
    }
    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()> {
        self.0.replace(path, data, who, force)
    }
    fn delete_path(&self, path: &Path, who: &str) -> io::Result<()> {
        self.0.delete_path(path, who)
    }
    fn copy_pictures(
        &self,
        _src_dir: &Path,
        refs: &[String],
        dest_dir: &Path,
    ) -> io::Result<BTreeMap<String, String>> {
        let mut moved = BTreeMap::new();
        for reference in refs {
            let name = name_of(Path::new(reference));
            let dest = dest_dir.join(crate::module_pictures::PICTURES);
            fs::create_dir_all(&dest)?;
            fs::write(dest.join(&name), b"picture")?;
            moved.insert(reference.clone(), format!("pictures/{name}"));
        }
        Ok(moved)
    }
    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        nodes_of(doc)
            .iter()
            .filter_map(|n| n.get("src").and_then(Value::as_str).map(str::to_owned))
            .collect()
    }
    fn connected_limits(&self, guid: &str) -> Option<Limits> {
        self.0.connected_limits(guid)
    }
    fn device_kind(&self, guid: &str, name: &str) -> String {
        self.0.device_kind(guid, name)
    }
    fn archive_stamp(&self) -> String {
        self.0.archive_stamp()
    }
    fn bad_stamp(&self) -> String {
        self.0.bad_stamp()
    }
    fn move_aside_path(&self, path: &Path, stamp: &str) -> io::Result<PathBuf> {
        self.0.move_aside_path(path, stamp)
    }
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.0.trace(action, who, function, path, result);
    }
    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        fs::read_dir(&self.0.root)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|folder| {
                fs::read(folder.join(crate::modules::ID_FILE))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .is_some_and(|v| v["id"] == key)
            })
    }
}

/// A module file to import from with one picture chip.
fn file_with_a_chip() -> Value {
    let mut doc = stick_file();
    doc["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "image", "src": "pictures/chip.png"}));
    doc
}

const WINDOW: &str = "Configure Module";

/// Question 35 a: Undo removes the picture the import copied in; the device's own stays. (Old
/// code: the record held only the module file, so `chip.png` stayed, named by nothing.)
#[test]
fn undo_removes_the_pictures_the_import_copied_in() {
    let env = WithPictures::new("undo-pictures");
    env.0.put("Other Stick", &file_with_a_chip());
    let path = env.device("My Stick", "dev-1", &stick_file());
    let pictures = path.parent().unwrap().join("pictures");
    fs::create_dir_all(&pictures).unwrap();
    fs::write(pictures.join("own.png"), b"mine").unwrap();
    let before = fs::read(&path).unwrap();
    let imports = ModuleImport::new();
    let said = imports.import_file(&env, "My Stick", "G", "Other Stick", "source", WINDOW);
    assert!(said.starts_with("Imported into My Stick."), "{said}");
    assert!(pictures.join("chip.png").is_file());
    assert_eq!(
        imports.undo(&env, "My Stick", "G", WINDOW),
        "Undone. The previous module file was put back."
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!pictures.join("chip.png").exists());
    assert!(pictures.join("own.png").is_file());
}

/// Question 36 a: Undo of an import onto a device with no folder removes the folder the import
/// made, the pictures it copied in with it. (Old code: the module file went, the folder and
/// its `pictures` stayed.)
#[test]
fn undo_removes_the_device_folder_the_import_made() {
    let env = WithPictures::new("undo-folder");
    env.0.put("Other Stick", &file_with_a_chip());
    let imports = ModuleImport::new();
    let said = imports.import_file(&env, "New Stick", "G", "Other Stick", "source", WINDOW);
    assert!(said.starts_with("Imported into New Stick."), "{said}");
    let folder = env.device_dir("New Stick", "G");
    assert!(folder.join("pictures").join("chip.png").is_file());
    assert_eq!(
        imports.undo(&env, "New Stick", "G", WINDOW),
        "Undone. The new module file was removed."
    );
    assert!(!folder.exists());
    assert!(!imports.can_undo("New Stick", "G", WINDOW));
}

/// Question 37 a (08 Q5): a module file saved again after the import is asked about first:
/// the question comes back and nothing changes; after the answer it is put back. (Old code:
/// Undo put the old file over the later save at once, and there was no question.)
#[test]
fn undo_asks_first_when_the_file_was_saved_again() {
    let env = WithPictures::new("undo-ask");
    env.0.put("Other Stick", &stick_file());
    let path = env.device("My Stick", "dev-1", &stick_file());
    let before = fs::read(&path).unwrap();
    let imports = ModuleImport::new();
    imports.import_file(&env, "My Stick", "G", "Other Stick", "source", WINDOW);
    assert_eq!(imports.undo_question(&env, "My Stick", "G", WINDOW), "");
    let mut saved = fs::read(&path).unwrap();
    saved.push(b' ');
    fs::write(&path, &saved).unwrap();
    let question = "These files changed after the import: My Stick\\module.json. Undo \
                    discards those changes.";
    assert_eq!(
        imports.undo_question(&env, "My Stick", "G", WINDOW),
        question
    );
    assert_eq!(imports.undo(&env, "My Stick", "G", WINDOW), question);
    assert_eq!(fs::read(&path).unwrap(), saved);
    assert!(imports.can_undo("My Stick", "G", WINDOW));
    assert_eq!(
        imports.undo_anyway(&env, "My Stick", "G", WINDOW),
        "Undone. The previous module file was put back."
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!imports.can_undo("My Stick", "G", WINDOW));
}

/// Question 38 a: a device folder renamed after the import is found again by its id; the file
/// goes back there, and the old name is not made again. (Old code: Undo wrote to the old path,
/// making a "My Stick" folder again, and the renamed folder kept the imported file.)
#[test]
fn undo_follows_a_renamed_device_folder() {
    let env = WithPictures::new("undo-rename");
    env.0.put("Other Stick", &stick_file());
    let path = env.device("My Stick", "dev-1", &stick_file());
    let before = fs::read(&path).unwrap();
    let imports = ModuleImport::new();
    imports.import_file(&env, "My Stick", "G", "Other Stick", "source", WINDOW);
    let old_folder = path.parent().unwrap().to_path_buf();
    let new_folder = env.0.root.join("Renamed Stick");
    fs::rename(&old_folder, &new_folder).unwrap();
    assert_eq!(
        imports.undo(&env, "My Stick", "G", WINDOW),
        "Undone. The previous module file was put back."
    );
    assert_eq!(fs::read(new_folder.join(MODULE_FILE)).unwrap(), before);
    assert!(!old_folder.exists());
}
