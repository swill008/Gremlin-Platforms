// SPDX-License-Identifier: GPL-3.0-only

//! The sounds a device keeps in its own folder (03 S152): `<device folder>\sounds\<file>`.

use std::path::{Path, PathBuf};

use crate::file_refs::{kept, SOUNDS};

/// The file a sound's path text names: a kept sound in its device's folder, any other path as
/// it is. `dir_of` finds a device's folder by its id. None: the device has no folder here.
pub fn sound_file(path: &str, dir_of: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    match kept(path) {
        None => Some(PathBuf::from(path)),
        Some(sound) => Some(sound_at(&dir_of(&sound.device)?, &sound.file)),
    }
}

/// The file of a kept sound in a device folder.
pub fn sound_at(dir: &Path, file: &str) -> PathBuf {
    dir.join(SOUNDS).join(file)
}

/// The plain file name the sound `data` gets in `dir`: `name` when it is free or the same sound
/// is there already (then nothing needs writing), else "name (2).wav".
pub fn free_sound_name(dir: &Path, name: &str, data: &[u8]) -> String {
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()));
    let mut found = name.to_owned();
    let mut number = 2;
    while let Ok(held) = std::fs::read(sound_at(dir, &found)) {
        if held == data {
            break;
        }
        found = format!("{stem} ({number}){}", ext.clone().unwrap_or_default());
        number += 1;
    }
    found
}
