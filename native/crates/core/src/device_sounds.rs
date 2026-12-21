// SPDX-License-Identifier: GPL-3.0-only

//! The sounds a device keeps in its own folder (03 S152): `<device folder>\sounds\<file>`.

use std::path::{Path, PathBuf};

use crate::clock::Clock;
use crate::device_class::INTERNAL_INPUTS;
use crate::file_refs::{kept, SOUNDS};
use crate::module_file_io::write_bytes_unnoted;
use crate::modules::{dir_of_id, read_folders};

/// The sound types Select File takes.
pub const TYPES: [&str; 4] = ["wav", "mp3", "ogg", "flac"];

/// Whether the file name has one of the [`TYPES`].
pub fn allowed(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| TYPES.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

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

/// The folder of the device with this id in the modules folder (found by id, never by name).
pub fn dir_in(modules: &Path, id: &str) -> Option<PathBuf> {
    dir_of_id(&read_folders(modules), id).map(|f| f.path.clone())
}

/// [`sound_file`] over the modules folder: the file a sound's path text names on this PC.
pub fn resolve(path: &str, modules: &Path) -> Option<PathBuf> {
    sound_file(path, &|id| dir_in(modules, id))
}

/// The line under a kept sound's file name in the editor ("" for any other path).
pub fn kept_note(path: &str) -> String {
    let Some(sound) = kept(path) else {
        return String::new();
    };
    let own = INTERNAL_INPUTS
        .iter()
        .any(|k| k.fixed_id() == Some(sound.device.as_str()));
    let (place, owner) = if own {
        ("device's", "device")
    } else {
        ("stick's", "stick")
    };
    format!("Kept in this {place} folder, so it travels with the {owner}.")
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

/// Copies the chosen sound into the device folder's `sounds` folder, written whole or not at
/// all. Gives the plain file name it has there; an identical sound already kept is reused.
pub fn keep(dir: &Path, source: &Path, clock: &dyn Clock) -> Result<String, String> {
    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !allowed(&name) {
        return Err(format!(
            "'{name}' isn't a sound the program can play. Choose a .wav, .mp3, .ogg or .flac file."
        ));
    }
    let data = std::fs::read(source)
        .map_err(|e| format!("The sound '{name}' couldn't be read: {e}. Nothing was changed."))?;
    let found = free_sound_name(dir, &name, &data);
    let target = sound_at(dir, &found);
    if std::fs::read(&target).is_ok_and(|held| held == data) {
        return Ok(found);
    }
    write_bytes_unnoted(&target, &data, clock).map_err(|e| {
        format!(
            "The sound '{name}' couldn't be copied: {}. Nothing was changed.",
            e.text
        )
    })?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SystemClock;
    use crate::event::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
    use crate::file_refs::Kept;
    use crate::modules::UUID_OSC;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gremlin-sounds-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_chosen_sound_is_copied_into_the_device_folder() {
        let base = folder("keep");
        let (device, from) = (base.join("stick"), base.join("elsewhere"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("beep.wav"), b"RIFF1").unwrap();
        let name = keep(&device, &from.join("beep.wav"), &SystemClock).unwrap();
        assert_eq!(name, "beep.wav");
        assert_eq!(std::fs::read(sound_at(&device, &name)).unwrap(), b"RIFF1");
        // The same sound again is the same file; another sound of that name gets (2).
        let again = keep(&device, &from.join("beep.wav"), &SystemClock).unwrap();
        assert_eq!(again, "beep.wav");
        std::fs::write(from.join("beep.wav"), b"RIFF2").unwrap();
        let other = keep(&device, &from.join("beep.wav"), &SystemClock).unwrap();
        assert_eq!(other, "beep (2).wav");
        let first = std::fs::read(sound_at(&device, "beep.wav")).unwrap();
        assert_eq!(first, b"RIFF1");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_wrong_type_or_a_missing_file_changes_nothing_and_says_why() {
        let base = folder("refuse");
        let device = base.join("stick");
        std::fs::write(base.join("notes.txt"), b"x").unwrap();
        let wrong = keep(&device, &base.join("notes.txt"), &SystemClock).unwrap_err();
        assert!(
            wrong.contains("notes.txt") && wrong.contains(".wav"),
            "{wrong}"
        );
        let gone = keep(&device, &base.join("gone.wav"), &SystemClock).unwrap_err();
        assert!(
            gone.contains("gone.wav") && gone.contains("Nothing was changed"),
            "{gone}"
        );
        assert!(
            !device.exists(),
            "nothing is made for a sound that wasn't kept"
        );
        for name in ["a.WAV", "a.mp3", "a.ogg", "a.flac"] {
            assert!(allowed(name), "{name}");
        }
        assert!(!allowed("a.mid") && !allowed("wav"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_note_says_stick_or_device_and_only_for_a_kept_sound() {
        let kept_in = |device: &str| {
            Kept {
                device: device.into(),
                file: "a.wav".into(),
            }
            .path()
        };
        assert_eq!(
            kept_note(&kept_in("03357ca0-a6e3-11f1-8001-444553540000")),
            "Kept in this stick's folder, so it travels with the stick."
        );
        for own in [UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_OSC] {
            assert_eq!(
                kept_note(&kept_in(own)),
                "Kept in this device's folder, so it travels with the device."
            );
        }
        assert_eq!(kept_note("C:\\Sounds\\a.wav"), "");
    }

    #[test]
    fn a_kept_sound_is_found_by_the_device_id_not_the_folder_name() {
        let modules = folder("resolve");
        let id = "03357ca0-a6e3-11f1-8001-444553540000";
        let dir = modules.join("Renamed Stick");
        std::fs::create_dir_all(dir.join(SOUNDS)).unwrap();
        std::fs::write(
            dir.join("device.json"),
            format!("{{\"id\": \"{id}\", \"name\": \"x\"}}"),
        )
        .unwrap();
        std::fs::write(dir.join(SOUNDS).join("a.wav"), b"RIFF").unwrap();
        let path = Kept {
            device: id.into(),
            file: "a.wav".into(),
        }
        .path();
        assert_eq!(resolve(&path, &modules), Some(sound_at(&dir, "a.wav")));
        assert_eq!(
            resolve("C:\\x\\a.wav", &modules),
            Some(PathBuf::from("C:\\x\\a.wav"))
        );
        let other = Kept {
            device: "11111111-1111-4111-8111-111111111111".into(),
            file: "a.wav".into(),
        }
        .path();
        assert_eq!(resolve(&other, &modules), None);
        let _ = std::fs::remove_dir_all(&modules);
    }

    /// Copying an action onto another input or stick keeps the path text: it names the device
    /// by id, so the copy still plays the sound kept for the first stick (03 S152).
    #[test]
    fn a_copied_action_keeps_the_kept_sounds_path() {
        use crate::profile_model::{LoadContext, ProfileModel};
        let path = Kept {
            device: "03357ca0-a6e3-11f1-8001-444553540000".into(),
            file: "beep.wav".into(),
        }
        .path();
        let (a, r) = (
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        );
        let xml = format!(
            "<profile version=\"16\"><inputs></inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library>\
             <action id=\"{a}\" type=\"play-sound\"><property type=\"string\"><name>filename</name>\
             <value>{}</value></property><property type=\"int\"><name>volume</name><value>50</value>\
             </property></action>\
             <action id=\"{r}\" type=\"root\"><actions><action-id>{a}</action-id></actions></action>\
             </library><modes><mode>Default</mode></modes></profile>",
            path.replace('<', "&lt;").replace('>', "&gt;")
        );
        let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).unwrap();
        let copy = model.duplicate(a).unwrap();
        let held = crate::action_write::read_string(model.action(&copy).unwrap(), "filename");
        assert_eq!(held.as_deref(), Some(path.as_str()));
    }
}
