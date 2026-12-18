// SPDX-License-Identifier: GPL-3.0-only

//! The sounds a device file brings (08 S136): `sounds/<file>` in the file, kept in the target
//! device's own `sounds` folder here (03 S152). Reading them, putting them there, and telling
//! that one is here already.

use super::*;
use crate::device_sounds::{allowed, free_sound_name, sound_at, sound_file};
use crate::file_refs::{kept, Kept, SOUNDS};

/// The plain name of a sound in a device file ("" for any other entry, and for a name that
/// isn't a plain sound file's): the rules of the pictures.
pub(super) fn safe_sound_member(entry: &str) -> &str {
    let Some(file) = entry
        .strip_prefix(SOUNDS)
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return "";
    };
    let plain = !pack_safe_member(&format!("{PICTURES}/{file}")).is_empty()
        && !file.contains(|c: char| c.is_control() || "<>\"|?*".contains(c));
    if plain && allowed(file) {
        file
    } else {
        ""
    }
}

/// What an import does with the sounds its actions use.
#[derive(Debug, Default)]
pub(super) struct SoundPlan {
    /// The path an action of the file holds -> the path it gets here.
    pub paths: BTreeMap<String, String>,
    /// The sounds to write: the name it gets here, its name in the file.
    pub new: Vec<(String, String)>,
}

impl SoundPlan {
    /// The names of the sounds the import adds.
    pub fn added(&self) -> String {
        let names: Vec<&str> = self.new.iter().map(|(here, _)| here.as_str()).collect();
        names.join(", ")
    }
}

/// Every sound these actions play, by its path text, each once.
fn sound_paths(blocks: &[String]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for found in blocks.iter().flat_map(|block| refs_of(block)) {
        if let PackRef::Sound(path) = found {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

/// The sound of the file that `path` names: its name and bytes. None for a path that names
/// another device's sound, and for a sound that isn't in the file.
pub(super) fn sound_in_file<'l>(
    loaded: &'l Loaded,
    exported_guid: &str,
    path: &str,
) -> Option<(&'l String, &'l Vec<u8>)> {
    let sound = kept(path)?;
    let own = sound.device.is_empty()
        || parse_guid(&sound.device).is_some_and(|device| device == exported_guid);
    let want = sound.file.to_lowercase();
    loaded
        .sounds
        .iter()
        .find(|(name, _)| own && name.to_lowercase() == want)
}

impl PackImport<'_> {
    /// The id a device's kept sounds are named by: the stick's own, or the key of a vJoy's
    /// folder.
    fn sound_owner(&self, name: &str, guid: &str) -> String {
        let key = self.store.id_key(name, guid);
        if key.starts_with("name:") {
            return key;
        }
        parse_guid(guid).unwrap_or(key)
    }

    /// Where the sounds of the plan's actions go in the device folder `dir`. Nothing is
    /// written: the same sound here is used as it is, another one of its name is left alone.
    pub(super) fn plan_sounds(
        &self,
        loaded: &Loaded,
        plan: &Plan,
        dir: &Path,
        name: &str,
        guid: &str,
    ) -> SoundPlan {
        let device = self.sound_owner(name, guid);
        let mut out = SoundPlan::default();
        // The names given so far, with the sound that has each.
        let mut given: Vec<(String, &Vec<u8>)> = Vec::new();
        for path in sound_paths(&plan.actions) {
            let Some((member, data)) = sound_in_file(loaded, &plan.exported_guid, &path) else {
                continue;
            };
            let mut ask = member.clone();
            let mut number = 2;
            let file = loop {
                let free = free_sound_name(dir, &ask, data);
                let other = given
                    .iter()
                    .any(|(n, held)| n.to_lowercase() == free.to_lowercase() && *held != data);
                if !other {
                    break free;
                }
                ask = format!("{} ({number}){}", stem_of(member), suffix_of(member));
                number += 1;
            };
            let known = given
                .iter()
                .any(|(n, _)| n.to_lowercase() == file.to_lowercase());
            if !known {
                if !sound_at(dir, &file).exists() {
                    out.new.push((file.clone(), member.clone()));
                }
                given.push((file.clone(), data));
            }
            let here = Kept {
                device: device.clone(),
                file,
            };
            out.paths.insert(path, here.path());
        }
        out
    }

    /// Writes the plan's new sounds into the device folder `base`.
    pub(super) fn write_sounds(
        &self,
        base: &Path,
        loaded: &Loaded,
        plan: &SoundPlan,
        record: &mut Vec<Written>,
    ) -> io::Result<()> {
        for (file, member) in &plan.new {
            let Some(data) = loaded.sounds.get(member) else {
                continue;
            };
            let at = sound_at(base, file);
            record.push((at.clone(), None));
            self.store.put_picture_at(&at, data)?;
        }
        Ok(())
    }

    /// The bytes of the sound an action here names (None: it can't be read).
    fn sound_here(&self, path: &str) -> Option<Vec<u8>> {
        let file = self.sound_file_here(path)?;
        std::fs::read(file).ok()
    }

    /// The file of the sound an action names, when it is on this PC.
    pub(super) fn sound_file_here(&self, path: &str) -> Option<PathBuf> {
        if kept(path).is_some_and(|sound| sound.device.is_empty()) {
            return None;
        }
        sound_file(path, &|id| self.store.dir_of_id(id)).filter(|file| file.is_file())
    }

    /// What puts an action of the file and the same action here in the same words, to compare
    /// them (08 S116, S133): nothing that names the user, no mark of a program that waits to
    /// be linked, and a sound by the name of the same sound in the file.
    pub(super) fn same_words(
        &self,
        loaded: &Loaded,
        plan: &Plan,
        profile: &ProfileModel,
    ) -> RefMoves {
        let in_file = |data: &[u8]| {
            let (file, _) = loaded
                .sounds
                .iter()
                .find(|(_, held)| held.as_slice() == data)?;
            let sound = Kept {
                device: String::new(),
                file: file.clone(),
            };
            Some(sound.path())
        };
        let mut sounds: BTreeMap<String, String> = BTreeMap::new();
        for path in sound_paths(&plan.actions) {
            let found = sound_in_file(loaded, &plan.exported_guid, &path);
            if let Some(same) = found.and_then(|(_, data)| in_file(data)) {
                sounds.insert(path, same);
            }
        }
        if !sounds.is_empty() {
            let here: Vec<String> = profile.library().iter().map(et_tostring).collect();
            for path in sound_paths(&here) {
                if let Some(same) = self.sound_here(&path).and_then(|data| in_file(&data)) {
                    sounds.insert(path, same);
                }
            }
        }
        RefMoves {
            files: FileMoves {
                sounds,
                hide: Some(self.places.clone()),
                ..FileMoves::default()
            },
            ..RefMoves::default()
        }
    }
}
