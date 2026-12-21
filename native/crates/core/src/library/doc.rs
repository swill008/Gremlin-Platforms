// SPDX-License-Identifier: GPL-3.0-only

//! The list document's helpers: reading and writing records, setups and their fields, the
//! setup rows, ISO times, the write-and-read-back check, and the library-folder path helpers.

use super::*;

pub(super) fn fail_text(f: &Fail) -> String {
    match f {
        Fail::Damaged(s) | Fail::Io(s) => s.clone(),
    }
}

/// Why a change of the list was not kept.
pub(super) fn not_saved(f: &Fail) -> String {
    format!(
        "The Device Library list couldn't be saved ({}). Close any program that has it open, \
         then try again.",
        fail_text(f)
    )
}

pub(super) fn empty_doc() -> Map<String, Value> {
    let mut doc = Map::new();
    doc.insert("format".into(), json!(FORMAT));
    doc.insert(
        "settings".into(),
        json!({"keep": DEFAULT_KEEP, "default_parts": DEFAULT_PARTS}),
    );
    doc.insert("devices".into(), json!([]));
    doc.insert("lastChange".into(), Value::Null);
    doc
}

pub(super) fn devices_of(doc: &Map<String, Value>) -> &[Value] {
    doc.get("devices")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(super) fn devices_mut(doc: &mut Map<String, Value>) -> &mut Vec<Value> {
    if !doc.get("devices").is_some_and(Value::is_array) {
        doc.insert("devices".into(), json!([]));
    }
    match doc.get_mut("devices") {
        Some(Value::Array(a)) => a,
        _ => unreachable!("devices was just made a list"),
    }
}

pub(super) fn setups_of(rec: &Value) -> &[Value] {
    rec.get("setups")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(super) fn setups_mut(rec: &mut Value) -> &mut Vec<Value> {
    if !rec.get("setups").is_some_and(Value::is_array) {
        if let Some(o) = rec.as_object_mut() {
            o.insert("setups".into(), json!([]));
        }
    }
    match rec.get_mut("setups") {
        Some(Value::Array(a)) => a,
        _ => unreachable!("setups was just made a list"),
    }
}

/// `_find_setup`: `(device index, setup index)`.
pub(super) fn find_setup(doc: &Map<String, Value>, key: &str) -> Option<(usize, usize)> {
    for (d, rec) in devices_of(doc).iter().enumerate() {
        for (s, setup) in setups_of(rec).iter().enumerate() {
            if setup.get("key").and_then(Value::as_str) == Some(key) {
                return Some((d, s));
            }
        }
    }
    None
}

/// `_find_record`: the device's index.
pub(super) fn find_record(doc: &Map<String, Value>, key: &str) -> Option<usize> {
    devices_of(doc)
        .iter()
        .position(|r| r.get("key").and_then(Value::as_str) == Some(key))
}

/// `_match`: the record for a device by id, else by name (S7). The device of a device file is
/// a stick only by its id, never by its name (S70).
pub(super) fn match_record(records: &[Value], name: &str, guid: &str) -> Option<usize> {
    let want = stored_guid_key(guid);
    if !want.is_empty() {
        for (i, rec) in records.iter().enumerate() {
            if rec.is_object() && stored_guid_key(&st(rec, "guid")) == want {
                return Some(i);
            }
        }
    }
    let named = collapsed(name);
    if named.is_empty() {
        return None;
    }
    for (i, rec) in records.iter().enumerate() {
        if !rec.is_object() {
            continue;
        }
        let rg = st(rec, "guid");
        if !want.is_empty() && !rg.is_empty() && stored_guid_key(&rg) != want {
            continue;
        }
        if st(rec, "kind") == "pack" && want.is_empty() != rg.is_empty() {
            continue;
        }
        if collapsed(&st(rec, "name")) == named || collapsed(&st(rec, "ownName")) == named {
            return Some(i);
        }
    }
    None
}

pub(super) fn readable_setup(setup: &Value) -> bool {
    let Some(o) = setup.as_object() else {
        return false;
    };
    let key_ok = o
        .get("key")
        .and_then(Value::as_str)
        .is_some_and(|k| !k.is_empty());
    let file_ok = o.get("file").is_none_or(Value::is_string);
    key_ok
        && file_ok
        && ["holds", "profiles", "history", "covers"]
            .iter()
            .all(|k| is_list_or_falsy(o.get(*k)))
        && is_dict_or_falsy(o.get("vjoys"))
}

pub(super) fn readable_record(rec: &Value) -> bool {
    let Some(o) = rec.as_object() else {
        return false;
    };
    o.get("key")
        .and_then(Value::as_str)
        .is_some_and(|k| !k.is_empty())
        && ["name", "ownName", "guid", "description", "seen", "kind"]
            .iter()
            .all(|k| !truthy(o.get(*k)) || o.get(*k).is_some_and(Value::is_string))
}

/// A configuration's name as it is stored: one line, at most [`NAME_LIMIT`] characters.
pub(super) fn limited_name(text: &str) -> String {
    let name: String = clean(text).chars().take(NAME_LIMIT).collect();
    name.trim_end().to_owned()
}

/// The name, or without one the date it was saved (else came in), "2026-12-05".
pub(super) fn name_or_date(name: &str, made: &str, created: &str) -> String {
    if !name.is_empty() {
        return name.to_owned();
    }
    let date = if made.is_empty() { created } else { made };
    date.chars().take(10).collect()
}

/// What a configuration is called everywhere it is shown (S73).
pub fn setup_title(setup: &SetupRow) -> String {
    name_or_date(&setup.name, &setup.made, &setup.created)
}

/// [`setup_title`] of a setup in the list.
pub(super) fn title_of(setup: &Value) -> String {
    name_or_date(
        &clean(&st(setup, "name")),
        &st(setup, "made"),
        &st(setup, "created"),
    )
}

/// The active configuration of a record, None when it has none.
pub(super) fn active_of(rec: &Value) -> Option<Active> {
    let active = rec.get("active")?;
    let setup = st(active, "setup");
    (!setup.is_empty()).then(|| Active {
        setup,
        profile: st(active, "profile"),
        module: st(active, "module"),
        bindings: st(active, "bindings"),
        model: st(active, "model"),
    })
}

/// The `active` record of a mark; `model` only for a never-saved profile.
pub(crate) fn active_json(a: &Active) -> Value {
    let mut v = json!({"setup": a.setup, "profile": a.profile,
                       "module": a.module, "bindings": a.bindings});
    if !a.model.is_empty() {
        v["model"] = json!(a.model);
    }
    v
}

/// The record has no active configuration any more: `gone` was deleted (None: whichever).
pub(super) fn drop_active(rec: &mut Value, gone: Option<&str>) {
    let hit = active_of(rec).is_some_and(|a| gone.is_none_or(|k| a.setup == k));
    if let (true, Some(o)) = (hit, rec.as_object_mut()) {
        o.remove("active");
    }
}

/// What a setup holds, from a draft whose pack is the file `file`.
pub(super) fn put_contents(setup: &mut Map<String, Value>, draft: &SetupDraft, file: &str) {
    setup.insert("holds".into(), json!(draft.holds));
    setup.insert("profiles".into(), Value::Array(draft.profiles.clone()));
    setup.insert("vjoys".into(), Value::Object(draft.vjoys.clone()));
    setup.insert("file".into(), json!(file));
    if let Some(covers) = &draft.covers {
        setup.insert("covers".into(), json!(covers));
        setup.insert("moduleFile".into(), json!(draft.module_file));
    } else {
        setup.remove("covers");
        setup.remove("moduleFile");
    }
}

/// What a configuration holds, with the date it was saved: what replacing it changes.
pub(super) const CONTENTS: [&str; 7] = [
    "holds",
    "profiles",
    "vjoys",
    "file",
    "covers",
    "moduleFile",
    "made",
];
/// Whose a configuration is; an autosave of its earlier contents keeps these in "replaced".
pub(super) const WHOSE: [&str; 3] = ["origin", "own", "reason"];

/// These fields of `from` in `to`, gone from `to` when `from` lacks them.
pub(super) fn copy_fields(to: &mut Map<String, Value>, from: &Value, keys: &[&str]) {
    for key in keys {
        match from.get(*key) {
            Some(value) => {
                to.insert((*key).to_owned(), value.clone());
            }
            None => {
                to.remove(*key);
            }
        }
    }
}

/// `_newest_first`: newest first; kept in the same second, the later one first.
pub(super) fn newest_first(setups: &[Value]) -> Vec<&Value> {
    let mut order: Vec<(usize, &Value)> = setups.iter().enumerate().collect();
    order.sort_by_key(|a| (st(a.1, "created"), a.0));
    order.into_iter().rev().map(|(_, s)| s).collect()
}

pub(super) fn setup_out(fs: &dyn LibraryFs, device_key: &str, setup: &Value) -> SetupRow {
    let holds_set: Vec<&str> = setup
        .get("holds")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let list = |k: &str| -> Vec<Value> {
        setup
            .get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let has_covers = setup.get("covers").is_some();
    SetupRow {
        key: st(setup, "key"),
        device: device_key.to_owned(),
        name: st(setup, "name"),
        description: st(setup, "description"),
        made_by: st(setup, "madeBy"),
        made: st(setup, "made"),
        created: st(setup, "created"),
        origin: st_or(Some(setup), "origin", "user"),
        from_file: [Some(setup), setup.get("replaced")]
            .into_iter()
            .flatten()
            .any(|s| st(s, "origin") == "pack"),
        own: truthy(setup.get("own")),
        reason: st(setup, "reason"),
        holds: HOLDS
            .iter()
            .filter(|p| holds_set.contains(p))
            .map(|p| (*p).to_owned())
            .collect(),
        profiles: list("profiles"),
        vjoys: setup
            .get("vjoys")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        pack: fs.display(&st(setup, "file")),
        history: list("history"),
        covers: has_covers.then(|| {
            list("covers")
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        }),
        module_file: if has_covers {
            st(setup, "moduleFile")
        } else {
            String::new()
        },
    }
}

/// Parses a stored date ("2026-12-11T10:30:00", fractions and a zone cut).
pub(super) fn parse_iso(text: &str) -> Option<PrimitiveDateTime> {
    let head: Vec<char> = text.chars().take(19).collect();
    if head.len() != 19 {
        return None;
    }
    let num = |from: usize, to: usize, sep: Option<(usize, char)>| -> Option<i32> {
        if let Some((at, c)) = sep {
            if head[at] != c {
                return None;
            }
        }
        let t: String = head[from..to].iter().collect();
        if t.chars().all(|c| c.is_ascii_digit()) {
            t.parse().ok()
        } else {
            None
        }
    };
    let year = num(0, 4, None)?;
    let month = num(5, 7, Some((4, '-')))?;
    let day = num(8, 10, Some((7, '-')))?;
    let hour = num(11, 13, Some((10, 'T')))?;
    let minute = num(14, 16, Some((13, ':')))?;
    let second = num(17, 19, Some((16, ':')))?;
    let date = time::Date::from_calendar_date(
        year,
        time::Month::try_from(u8::try_from(month).ok()?).ok()?,
        u8::try_from(day).ok()?,
    )
    .ok()?;
    let at = time::Time::from_hms(
        u8::try_from(hour).ok()?,
        u8::try_from(minute).ok()?,
        u8::try_from(second).ok()?,
    )
    .ok()?;
    Some(PrimitiveDateTime::new(date, at))
}

/// `_write_pack`'s file work (on a program thread through [`Library::write_pack`]): writes
/// the pack, reads it back (and `entry`'s bytes: `_same_entry`), removes it when it doesn't
/// read back; "" or why it failed.
pub(super) fn write_and_read_back(
    fs: &dyn LibraryFs,
    rel: &str,
    data: &[u8],
    entry: Option<&(String, Vec<u8>)>,
) -> String {
    let leaf = rel.rsplit('/').next().unwrap_or(rel);
    if let Err(e) = fs.write(rel, data) {
        return format!("{leaf} couldn't be written ({e}).");
    }
    let back = fs.read(rel).ok().flatten();
    let same = |bytes: &[u8]| match entry {
        None => true,
        Some((name, want)) => PackMembers::read(bytes)
            .ok()
            .is_some_and(|m| m.get(name) == Some(want.as_slice())),
    };
    if back
        .as_deref()
        .map(|b| DevicePack::read(b).is_ok() && same(b))
        != Some(true)
    {
        let _ = fs.remove_file(rel);
        return format!("{leaf} was written but couldn't be read back.");
    }
    String::new()
}

/// `util.is_inside(path, library folder)` for a relative name: not absolute, no `..`.
pub(super) fn inside(rel: &str) -> bool {
    let bytes = rel.as_bytes();
    if rel.starts_with(['/', '\\']) || bytes.get(1) == Some(&b':') {
        return false;
    }
    !rel.split(['/', '\\']).any(|p| p == "..")
}

/// `_own_dirs`: the device folders the Library made, lower case.
pub(super) fn own_dirs(doc: &Map<String, Value>) -> HashSet<String> {
    let mut found = HashSet::new();
    for rec in devices_of(doc) {
        if !rec.is_object() {
            continue;
        }
        found.insert(file_name(&st(rec, "name")).to_lowercase());
        for setup in setups_of(rec) {
            let file = st(setup, "file");
            let parts: Vec<&str> = file.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
            if parts.len() > 1 {
                found.insert(parts[0].to_lowercase());
            }
        }
    }
    found.remove("");
    found
}
