// SPDX-License-Identifier: GPL-3.0-only

//! The files a Copy or Make Active wrote outside what the autosave puts back (other devices'
//! files, sounds, the pictures it added), put back by the one Undo owner's rules
//! (`crate::import_undo`; 10 S41, user 2026-12-21, questions 6 a, 8 a-11 a): a file saved
//! again since is asked about first, a `sounds` folder left empty goes, a device folder the
//! change made goes once nothing else is in it, and a file whose device's folder is gone is
//! named. The record stays in `library.json`; at Undo it becomes the owner's [`LastImport`],
//! each file where its device's folder is now (found by the device's id: a renamed folder is
//! followed).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{Made, MadeFile};
use crate::device_pack::{shown_path, PackStore, Written};
use crate::import_undo::{folder_gone_note, sounds_kept_note, LastImport, PackFiles};

impl MadeFile {
    /// Where it is now (None: its device's folder is gone).
    fn now(&self, store: &dyn PackStore) -> Option<PathBuf> {
        store
            .dir_of_id(&self.device)
            .map(|dir| dir.join(&self.file))
    }

    /// Its name as the messages show it ("vJoy 1\module.json", "sounds\beep.wav").
    fn shown(&self) -> String {
        shown_path(&Path::new(&self.folder).join(&self.file))
    }
}

impl Made {
    /// The owner's record of these files and folders where they are now (those whose device's
    /// folder is still here).
    fn record(&self, store: &dyn PackStore) -> LastImport {
        self.record_of(store, &|_, _| true)
    }

    /// [`record`](Self::record) of the files `keep` takes. A file with no mark of what the
    /// change wrote (it couldn't be read then) is not checked for a later save.
    fn record_of(
        &self,
        store: &dyn PackStore,
        keep: &dyn Fn(&MadeFile, &Path) -> bool,
    ) -> LastImport {
        let mut record = LastImport::default();
        for file in &self.files {
            let Some(path) = file.now(store) else {
                continue;
            };
            if !keep(file, &path) {
                continue;
            }
            if !file.wrote.is_empty() {
                record.written.insert(
                    path.to_string_lossy().into_owned(),
                    Some(file.wrote.clone()),
                );
            }
            record.files.push((path, file.before.clone()));
        }
        record.dirs = self
            .dirs
            .iter()
            .filter_map(|id| store.dir_of_id(id))
            .collect();
        record
    }

    /// Files the change wrote that were saved again since: Undo asks before it discards those
    /// changes (10 S41, question 8 a). Only files Undo will change are named: not the sounds
    /// in `used` (an action that stays plays them), nor a file the change made that is gone
    /// already. Shown names, each once.
    pub fn changed_since(&self, store: &dyn PackStore, used: &BTreeSet<String>) -> Vec<String> {
        let undone = |file: &MadeFile, path: &Path| {
            !used.contains(&file.id()) && (file.before.is_some() || path.exists())
        };
        self.record_of(store, &undone)
            .changed_since(&PackFiles(store))
    }

    /// Puts the files back as they were before the change, the last written first, but for
    /// the sounds in `used`; then the folders it made go, when every file went back. What
    /// stays or couldn't be put back is said in `notes`; the change still becomes Redo
    /// (question 9 a).
    pub(super) fn put_files_back(
        &self,
        used: &BTreeSet<String>,
        store: &dyn PackStore,
        notes: &mut Vec<String>,
    ) {
        let record = self.record(store);
        let files = PackFiles(store);
        let mut failed: Vec<Written> = Vec::new();
        let mut sounds_kept: Vec<String> = Vec::new();
        for file in self.files.iter().rev() {
            let Some(path) = file.now(store) else {
                if file.before.is_some() {
                    notes.push(folder_gone_note(&file.shown()));
                }
                continue;
            };
            if !path.exists() && file.before.is_none() {
                continue;
            }
            if used.contains(&file.id()) {
                let name = path.file_name().unwrap_or_default();
                sounds_kept.push(name.to_string_lossy().into_owned());
                continue;
            }
            record.put_file_back(&files, &(path, file.before.clone()), notes, &mut failed);
        }
        if !sounds_kept.is_empty() {
            sounds_kept.reverse();
            notes.push(sounds_kept_note(&sounds_kept));
        }
        if failed.is_empty() {
            record.remove_made_dirs(&files);
        }
    }
}
