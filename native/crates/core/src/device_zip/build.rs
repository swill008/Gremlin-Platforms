// SPDX-License-Identifier: GPL-3.0-only

//! `build_gmap`: the zip entries, pictures and sounds.

use super::*;
use crate::stores::GMAP_VERSION;

// ---- build_gmap ---------------------------------------------------------------------

/// `build_gmap`'s options.
#[derive(Debug, Clone, Copy, Default)]
pub struct GmapOptions<'a> {
    /// A damaged module file goes in as it is, its reason in `gmap.json["damaged"]`.
    pub keep_damaged: bool,
    /// A stick with no module file: no folder part, only its bindings.
    pub no_file_ok: bool,
    pub made_by: &'a str,
    pub note: &'a str,
    /// The modes whose wires go in (None: every mode).
    pub modes: Option<&'a [String]>,
}

/// An output module the wires send to: the title it is shown by, the name it was looked up
/// by, and the module.
type OutputEntry = (String, String, OutputModule);

/// `device_zip._bindings`: the bindings part of the wires and the output modules they
/// send to.
pub(super) fn bindings(wires: &Value, env: &dyn GmapEnv) -> (Option<Value>, Vec<OutputEntry>) {
    if !truthy(wires.get("modes")) {
        return (None, Vec::new());
    }
    let mut part = Map::new();
    part.insert("modes".into(), wires["modes"].clone());
    part.insert(
        "actions".into(),
        wires.get("actions").cloned().unwrap_or(Value::Null),
    );
    part.insert(
        "tree".into(),
        wires.get("tree").cloned().unwrap_or(Value::Null),
    );
    for key in ["osc", "oscTargets"] {
        if truthy(wires.get(key)) {
            part.insert(key.into(), wires[key].clone());
        }
    }
    let mut outputs = Vec::new();
    for name in wires
        .get("outputs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = str_of(Some(name));
        if let Some(found) = output_module_of(&name, env) {
            outputs.push(found);
        }
    }
    (Some(Value::Object(part)), outputs)
}

/// The output module for "vJoy N" or a pad: by its title, and for a vJoy also by the name of
/// the module that really drives that vJoy (A2-5). Not found, or empty: None.
fn output_module_of(title: &str, env: &dyn GmapEnv) -> Option<OutputEntry> {
    let number = title
        .strip_prefix("vJoy ")
        .and_then(|n| n.trim().parse::<i64>().ok());
    let mut tries = vec![title.to_owned()];
    if let Some(n) = number {
        let own = env.vjoy_module_name(n);
        if !own.is_empty() && own != title {
            tries.push(own);
        }
    }
    tries.into_iter().find_map(|name| {
        let module = env.output_module(&name)?;
        truthy(Some(&module.doc)).then(|| (title.to_owned(), name, module))
    })
}

/// [`carry_pictures`]' answer: the document, the files to pack, the names not read.
type Carried = (Value, Vec<(String, Vec<u8>)>, Vec<String>);

/// A module document with every picture it names as `pictures/<file>`, the picture files to
/// pack, and what could not be read (D-XI-FIXES 9). `fetch(normal, stored)`: the bytes of a
/// picture; `normal` is its `pictures/<file>` name ("" for one outside the folder), `stored`
/// the reference as the document has it.
fn carry_pictures(
    doc: &Value,
    makes_photo: &dyn Fn(&Value) -> bool,
    fetch: &dyn Fn(&str, &str) -> Option<Vec<u8>>,
) -> Carried {
    let stored = named_refs_with(doc, makes_photo);
    let mut mapping: HashMap<String, String> = HashMap::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let photo = picture_ref(DEVICE_PHOTO);
    // The pictures in the device's own folder keep their names.
    for reference in &stored {
        let normal = normal_ref(reference);
        let file = picture_name(&normal);
        if file.is_empty() {
            continue;
        }
        mapping.insert(reference.clone(), normal.clone());
        if files.iter().any(|(f, _)| *f == file) {
            continue;
        }
        match fetch(&normal, reference) {
            Some(bytes) => files.push((file, bytes)),
            // The made device photo may not exist yet: not a loss.
            None if normal != photo => unread.push(file),
            None => {}
        }
    }
    // The ones outside it are copied in under a free name.
    for reference in &stored {
        let normal = normal_ref(reference);
        if !picture_name(&normal).is_empty() || normal.is_empty() {
            continue;
        }
        let base = outside_name(reference);
        match fetch("", reference) {
            Some(bytes) => {
                let file = free_picture_name(&base, &files);
                mapping.insert(reference.clone(), format!("{PICTURES}{file}"));
                files.push((file, bytes));
            }
            None => unread.push(base),
        }
    }
    unread.sort();
    unread.dedup();
    (replace_strings(doc, &mapping), files, unread)
}

/// The file name an outside picture reference ends in ("a.png" for `C:\x\a.png` and for
/// `file:///C:/x/a.png`), a plain name safe to write.
fn outside_name(reference: &str) -> String {
    let local = crate::module_pictures::local_path(reference);
    let name = local
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| last_name(reference));
    safe_picture_file(&name)
}

/// A file name for a picture in a pack: no folder parts, and not a name Windows reserves for a
/// device (a name like "NUL.png" gets a "_" before it).
pub(crate) fn safe_picture_file(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let plain = plain.trim_matches([' ', '.']).to_owned();
    let plain = if plain.is_empty() {
        "picture".to_owned()
    } else {
        plain
    };
    if crate::stores::is_reserved_file_name(&plain) {
        format!("_{plain}")
    } else {
        plain
    }
}

/// `name`, or "name (2).ext" and so on, not yet one of `files` (compared as Windows does).
pub(super) fn free_picture_name(name: &str, files: &[(String, Vec<u8>)]) -> String {
    let taken = |n: &str| files.iter().any(|(f, _)| f.eq_ignore_ascii_case(n));
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| name.to_owned())
}

/// "2 images could not be read and are not in the file (a.png, b.png)".
fn unread_text(files: &[String]) -> String {
    left_out_text(
        files,
        "image that couldn't be read, so it isn't in the file",
        "images that couldn't be read, so they aren't in the file",
    )
}

/// Why a module file Export reads can't be exported: "" when it can. A file that is only open
/// in another program is not called damaged (G14).
fn module_unreadable_text(env: &dyn GmapEnv, name: &str, guid: &str, damaged: &str) -> String {
    if module_busy_now(damaged) {
        format!(
            "The module file of {} can't be read right now: another program may have it \
             open. Try again in a moment.",
            env.folder_name(name, guid)
        )
    } else {
        format!(
            "The module file of {} is damaged and can't be read, so it can't be exported. To go on, \
             choose Start Fresh on the device's card. The program keeps the damaged file.",
            env.folder_name(name, guid)
        )
    }
}

/// The reason a module file can't be read (`store.damage_of`) comes from the disk, not from
/// what the file holds: it is locked or not allowed right now.
pub fn module_busy_now(reason: &str) -> bool {
    reason.starts_with("it can't be read ([Errno")
        || reason.starts_with("it can't be read ([WinError")
}

/// `device_zip.build_gmap` as the entries of the zip, in Python's order (pictures sorted).
/// An `Err` says why it can't be made.
pub fn gmap_members(
    env: &dyn GmapEnv,
    device_name: &str,
    guid: &str,
    wires: Option<&Value>,
    opts: &GmapOptions<'_>,
) -> Result<Members, String> {
    gmap_members_report(env, device_name, guid, wires, opts).map(|(members, _)| members)
}

/// [`gmap_members`] with what was left out: the pictures that could not be read.
pub fn gmap_members_report(
    env: &dyn GmapEnv,
    device_name: &str,
    guid: &str,
    wires: Option<&Value>,
    opts: &GmapOptions<'_>,
) -> Result<(Members, Vec<String>), String> {
    let name = clean(device_name);
    let guid = guid.trim();
    if name.is_empty() {
        return Err("Choose a device.".into());
    }
    let module = env.module_source(&name, guid);
    let has_file = module.is_some();
    if !has_file && !opts.no_file_ok {
        return Err(NO_FILE.into());
    }
    let damaged = module
        .as_ref()
        .map(|m| m.damaged.clone())
        .unwrap_or_default();
    if !damaged.is_empty() && !opts.keep_damaged {
        return Err(module_unreadable_text(env, &name, guid, &damaged));
    }
    let mut label = Map::new();
    label.insert("format".into(), json!(GMAP_FORMAT));
    label.insert("version".into(), json!(GMAP_VERSION));
    label.insert("device".into(), json!(env.shown_name_of(&name, guid)));
    label.insert("deviceName".into(), json!(name));
    label.insert("id".into(), json!(env.id_key(&name, guid)));
    label.insert("direction".into(), json!(env.direction_for(&name, guid)));
    label.insert("exportedAt".into(), json!(env.now_iso()));
    label.insert("app".into(), json!(env.code_version()));
    label.insert(
        "parts".into(),
        if has_file {
            json!(["folder"])
        } else {
            json!([])
        },
    );
    label.insert("madeBy".into(), json!(clean(opts.made_by)));
    label.insert("note".into(), json!(opts.note.trim()));
    label.insert("modes".into(), json!([]));
    let mut part = None;
    let mut outputs: Vec<OutputEntry> = Vec::new();
    if let Some(wires) = wires {
        if let Some(parts) = label.get_mut("parts").and_then(Value::as_array_mut) {
            parts.push(json!("bindings"));
        }
        let (p, o) = bindings(&only_modes(wires, opts.modes), env);
        if let Some(p) = &p {
            let names: Vec<String> = p["modes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(mode_name)
                .collect();
            label.insert("modes".into(), json!(names));
        }
        part = p;
        outputs = o;
    }
    // The sounds the actions play go into the file and the actions name them there (08 S136).
    let (sounds, lost_sounds) = match part.as_mut() {
        Some(part) => carry_sounds(part, env),
        None => (Vec::new(), Vec::new()),
    };
    let mut members: Members = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    match module {
        None => members.push((GMAP_JSON.into(), entry_json(&Value::Object(label)))),
        Some(module) if !damaged.is_empty() => {
            label.insert("damaged".into(), json!(damaged));
            members.push((GMAP_JSON.into(), entry_json(&Value::Object(label))));
            members.push((MODULE_JSON.into(), module.bytes));
        }
        Some(module) => {
            let fetch = |normal: &str, stored: &str| {
                let inside = (!normal.is_empty())
                    .then(|| env.picture(&name, guid, normal))
                    .flatten();
                inside.or_else(|| env.source_picture(&name, guid, stored))
            };
            let (doc, pictures, lost) =
                carry_pictures(&module.doc, &|d| env.makes_device_photo(d), &fetch);
            unread.extend(lost);
            let mut doc = doc.as_object().cloned().unwrap_or_default();
            doc.shift_remove("boundGuidLocal");
            doc.shift_remove("boundName");
            members.push((GMAP_JSON.into(), entry_json(&Value::Object(label))));
            members.push((MODULE_JSON.into(), entry_json(&Value::Object(doc))));
            let mut pictures = pictures;
            pictures.sort_by(|a, b| a.0.cmp(&b.0));
            for (file, bytes) in pictures {
                members.push((format!("{PICTURES}{file}"), bytes));
            }
        }
    }
    if let Some(part) = part {
        members.push((WIRES_ENTRY.into(), entry_json(&part)));
    }
    for (file, bytes) in sounds {
        members.push((format!("{SOUNDS}/{file}"), bytes));
    }
    for (title, looked_up, module) in outputs {
        let fetch = |normal: &str, stored: &str| {
            let inside = (!normal.is_empty())
                .then(|| env.output_picture(&looked_up, normal))
                .flatten();
            inside.or_else(|| env.source_picture(&looked_up, "", stored))
        };
        let (doc, pictures, lost) =
            carry_pictures(&module.doc, &|d| env.makes_device_photo(d), &fetch);
        unread.extend(lost);
        let mut doc = doc.as_object().cloned().unwrap_or_default();
        doc.shift_remove("boundGuidLocal");
        doc.shift_remove("boundName");
        doc.insert("device".into(), json!(title));
        if env.is_output_name(&title) {
            doc.insert("direction".into(), json!("dest"));
        }
        doc.insert(
            "pack".into(),
            json!({"exportedName": title, "exportedGuid": module.guid, "slug": module.slug}),
        );
        let slug = module.slug;
        members.push((
            format!("{OUTPUTS}{slug}.json"),
            entry_json(&Value::Object(doc)),
        ));
        let mut pictures = pictures;
        pictures.sort_by(|a, b| a.0.cmp(&b.0));
        for (file, bytes) in pictures {
            members.push((format!("{OUTPUTS}{slug}/{PICTURES}{file}"), bytes));
        }
    }
    unread.sort();
    unread.dedup();
    let mut left_out = Vec::new();
    if !unread.is_empty() {
        left_out.push(unread_text(&unread));
    }
    if !lost_sounds.is_empty() {
        left_out.push(left_out_text(
            &lost_sounds,
            "sound that couldn't be read, so it isn't in the file",
            "sounds that couldn't be read, so they aren't in the file",
        ));
    }
    Ok((members, left_out))
}

/// Every sound the actions of the bindings play, as the files to pack (`sounds/<file>`) and the
/// names of those that couldn't be read. The actions are rewritten to name each packed sound
/// as `<device>\sounds\<file>`; an unread sound stays as it is. The same sound twice is
/// packed once; two different sounds with one file name get a free name (08 S136).
fn carry_sounds(part: &mut Value, env: &dyn GmapEnv) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let Some(blocks) = part.get_mut("actions").and_then(Value::as_array_mut) else {
        return (Vec::new(), Vec::new());
    };
    let mut stored: Vec<String> = Vec::new();
    for block in blocks.iter().filter_map(Value::as_str) {
        for named in refs_of(block) {
            if let PackRef::Sound(path) = named {
                if !stored.contains(&path) {
                    stored.push(path);
                }
            }
        }
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let mut moved = std::collections::BTreeMap::new();
    for path in stored {
        let name = sound_member_name(&path);
        let Some(bytes) = env.sound(&path) else {
            unread.push(name);
            continue;
        };
        let file = free_sound_member(&name, &bytes, &files);
        if !files.iter().any(|(f, _)| f.eq_ignore_ascii_case(&file)) {
            files.push((file.clone(), bytes));
        }
        let packed = Kept {
            device: String::new(),
            file,
        };
        moved.insert(path, packed.path());
    }
    if !moved.is_empty() {
        let moves = RefMoves {
            files: FileMoves {
                sounds: moved,
                ..FileMoves::default()
            },
            ..RefMoves::default()
        };
        for block in blocks.iter_mut() {
            if let Value::String(text) = block {
                *text = rewrite(text, &moves);
            }
        }
    }
    unread.sort();
    unread.dedup();
    (files, unread)
}

/// The plain file name a sound is packed under: its own, with no folder.
fn sound_member_name(stored: &str) -> String {
    let name = match kept(stored) {
        Some(sound) => sound.file,
        None => stored
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default()
            .to_owned(),
    };
    safe_picture_file(&name)
}

/// `name` when no packed sound has it, or the one that has it is the same sound; else
/// "name (2).ext", "name (3).ext" and so on.
fn free_sound_member(name: &str, bytes: &[u8], files: &[(String, Vec<u8>)]) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut file = name.to_owned();
    let mut number = 2;
    loop {
        match files.iter().find(|(f, _)| f.eq_ignore_ascii_case(&file)) {
            Some((_, held)) if held != bytes => {
                file = format!("{stem} ({number}){ext}");
                number += 1;
            }
            _ => return file,
        }
    }
}
