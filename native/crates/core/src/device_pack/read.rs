// SPDX-License-Identifier: GPL-3.0-only

//! Reading a file: the checked controls, the pictures, `read_zip`, the item ids and the device limits.

use crate::library_copy::PackIds;
use crate::modules::guid_key;
use crate::profile_model::Controls;
use crate::profile_xml::parse_element;
use crate::stores::pack_safe_member;
use crate::stores::DevicePack;
use crate::stores::PackMembers;
use crate::stores::GMAP_VERSION;
use serde_json::Value;
use std::collections::BTreeSet;
use std::collections::HashSet;

use super::*;

pub(super) fn friendly_kind(kind: &str) -> &'static str {
    match kind {
        "btn" | "button" => "button",
        "axis" => "axis",
        "hat" => "hat",
        _ => "",
    }
}

/// `_node_controls`: (kind, number) pairs a map node stands for.
pub(super) fn node_controls(node: &Value) -> BTreeSet<(String, i64)> {
    let mut found = BTreeSet::new();
    let kind = node.get("kind").map(py_str).unwrap_or_default();
    if kind == "image" {
        return found;
    }
    if let Some(n) = node.get("hwId").filter(|v| !v.is_null()).and_then(py_int) {
        found.insert((kind.clone(), n));
    }
    if let Some(members) = node.get("members").and_then(Value::as_array) {
        for member in members.iter().filter(|m| m.is_object()) {
            if let Some(n) = member.get("hwId").and_then(py_int) {
                found.insert((member_kind(node, member).to_owned(), n));
            }
        }
    }
    found
}

/// `claim_ids(claim, kind)`: the positive ids of one bucket, sorted.
pub(super) fn claim_ids(claim: &Doc, bucket: &str) -> BTreeSet<i64> {
    claim
        .get(bucket)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(py_int).filter(|n| *n > 0).collect())
        .unwrap_or_default()
}

/// `_checked_ids(doc)`: the checked buttons, axes and hats.
pub fn checked_ids(doc: &Doc) -> (BTreeSet<i64>, BTreeSet<i64>, BTreeSet<i64>) {
    let claim = dict_of(doc.get("claim"));
    (
        claim_ids(&claim, "buttons"),
        claim_ids(&claim, "axes"),
        claim_ids(&claim, "hats"),
    )
}

/// The keys a Keyboard file claims, in its order, and whether it was saved with none ticked
/// (`claim.keysChosen`): part of "Checked controls" with the buttons, axes and hats.
pub fn checked_keys(doc: &Doc) -> (Vec<i64>, bool) {
    let claim = dict_of(doc.get("claim"));
    let mut keys: Vec<i64> = Vec::new();
    if let Some(items) = claim.get("keys").and_then(Value::as_array) {
        for n in items.iter().filter_map(py_int).filter(|n| *n > 0) {
            if !keys.contains(&n) {
                keys.push(n);
            }
        }
    }
    let chosen = claim.get("keysChosen").is_some_and(truthy);
    (keys, chosen)
}

pub(super) fn controls_of(
    buttons: &BTreeSet<i64>,
    axes: &BTreeSet<i64>,
    hats: &BTreeSet<i64>,
) -> Controls {
    let mut out = Controls::new();
    out.insert("button".into(), buttons.iter().copied().collect());
    out.insert("axis".into(), axes.iter().copied().collect());
    out.insert("hat".into(), hats.iter().copied().collect());
    out
}

// ---- reading a pack ---------------------------------------------------------------

/// The pack's pictures, or its sounds, by plain name, in zip order (a Python dict's order).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pictures(Vec<(String, Vec<u8>)>);

impl Pictures {
    /// `dict[name] = data`: a name seen again keeps its place and takes the new data.
    pub(super) fn set(&mut self, name: &str, data: &[u8]) {
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = data.to_vec(),
            None => self.0.push((name.to_owned(), data.to_vec())),
        }
    }

    /// `dict.setdefault(name, data)`.
    pub(super) fn set_default(&mut self, name: &str, data: &[u8]) {
        if !self.contains_key(name) {
            self.0.push((name.to_owned(), data.to_vec()));
        }
    }

    pub fn get(&self, name: &str) -> Option<&Vec<u8>> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, d)| d)
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|(n, _)| n)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<u8>)> {
        self.0.iter().map(|(n, d)| (n, d))
    }
}

/// `_read_zip`'s answer: the module file with its pictures by plain name and its label
/// in `doc["pack"]`, the bindings' wires and output modules, every picture.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub doc: Doc,
    pub wires: Doc,
    pub outputs: Vec<Doc>,
    pub files: Pictures,
    /// The sounds its actions use, by plain name (`sounds/<name>`, 08 S136).
    pub sounds: Pictures,
    pub gmap: Value,
}

pub(super) fn error_text(e: crate::error::GremlinError) -> String {
    match e {
        crate::error::GremlinError::Gremlin(m) => m.into_string(),
        other => other.to_string(),
    }
}

/// `pack_checks.wires_problem` ("" when nothing is wrong).
pub fn wires_problem(wires: &Value) -> String {
    let is_block = |v: &Value| v.as_str().is_some_and(|t| parse_element(t).is_ok());
    let Some(wires) = wires.as_object() else {
        return "Its wires.json isn't a document.".into();
    };
    match wires.get("modes") {
        None | Some(Value::Null) => {}
        Some(Value::Array(modes)) => {
            for mode in modes {
                let Some(mode) = mode.as_object() else {
                    return "Its wires.json has a mode that isn't a document.".into();
                };
                let name = mode.get("name");
                if let Some(n) = name {
                    if !n.is_null() && !n.is_string() {
                        return "Its wires.json has a mode whose name isn't text.".into();
                    }
                }
                let shown = name
                    .filter(|n| truthy(n))
                    .map(py_str)
                    .unwrap_or_else(|| "Default".into());
                let label = format!("mode \"{shown}\"");
                match mode.get("lines") {
                    None | Some(Value::Null) => {}
                    Some(Value::Array(l)) if l.iter().all(Value::is_string) => {}
                    _ => {
                        return format!(
                            "Its wires.json has lines in {label} that aren't a list of text."
                        )
                    }
                }
                match mode.get("inputs") {
                    None | Some(Value::Null) => {}
                    Some(Value::Array(l)) if l.iter().all(is_block) => {}
                    _ => {
                        return format!("Its wires.json has inputs in {label} that can't be read.")
                    }
                }
            }
        }
        Some(_) => return "Its wires.json has modes that aren't a list.".into(),
    }
    match wires.get("actions") {
        None | Some(Value::Null) => {}
        Some(Value::Array(l)) if l.iter().all(is_block) => {}
        _ => return "Its wires.json has actions that can't be read.".into(),
    }
    match wires.get("tree") {
        None | Some(Value::Null) => {}
        Some(Value::Object(t)) if t.values().all(|v| v.is_string() || v.is_null()) => {}
        _ => return "Its wires.json has a mode tree that isn't a document.".into(),
    }
    match wires.get("osc") {
        None | Some(Value::Null) | Some(Value::Array(_)) => {}
        Some(_) => return "Its wires.json has OSC rows that aren't a list.".into(),
    }
    String::new()
}

/// A device file that can't be read, in plain words (gripe 92); the exact cause goes to the log.
pub(crate) fn plain_pack_problem(cause: &str) -> String {
    log::warn!(target: "system", "A device file could not be read: {cause}");
    crate::device_pack::xml_error::plain_read_reason(
        crate::device_pack::xml_error::FileKind::DeviceFile,
        cause,
    )
}

/// `_read_zip(path)` over the file's bytes: `Err` is the reason it can't be read.
pub fn read_zip(bytes: &[u8]) -> Result<Loaded, String> {
    if bytes.is_empty() {
        return Err(plain_pack_problem("no element found"));
    }
    let pack = DevicePack::read(bytes).map_err(error_text)?;
    if let Some(wires) = &pack.wires {
        let problem = wires_problem(wires);
        if !problem.is_empty() {
            return Err(plain_pack_problem(
                &problem.replace("wires.json", "bindings/wires.json"),
            ));
        }
    }
    let label = pack.gmap.as_object().cloned().unwrap_or_default();
    let mut doc: Doc = match &pack.module {
        None => {
            let mut damaged = Doc::new();
            damaged.insert("file".into(), "module.json".into());
            damaged.insert(
                "reason".into(),
                label.get("damaged").map(py_str).unwrap_or_default().into(),
            );
            let mut d = Doc::new();
            d.insert("damaged".into(), Value::Object(damaged));
            d
        }
        Some(Value::Object(module)) => plain_refs(module),
        Some(_) => Doc::new(),
    };
    let name = first_text(&[label.get("deviceName"), label.get("device")])
        .trim()
        .to_owned();
    let exported_id = label.get("id").map(py_str).unwrap_or_default();
    if !doc.contains_key("device") {
        doc.insert("device".into(), name.clone().into());
    }
    let plain: String = exported_id
        .trim()
        .replace(['{', '}', '-'], "")
        .chars()
        .collect();
    let guid_like = plain.len() == 32 && plain.chars().all(|c| c.is_ascii_hexdigit());
    let exported_guid = if guid_like {
        let h = plain.to_uppercase();
        format!(
            "{{{}-{}-{}-{}-{}}}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    } else {
        String::new()
    };
    let exported_on: String = label
        .get("exportedAt")
        .map(py_str)
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect();
    let mut pack_label = Doc::new();
    pack_label.insert("exportedName".into(), name.into());
    pack_label.insert("exportedGuid".into(), exported_guid.into());
    let version = label
        .get("version")
        .filter(|v| truthy(v))
        .and_then(py_int)
        .unwrap_or(1);
    pack_label.insert("format".into(), version.into());
    pack_label.insert("program".into(), first_text(&[label.get("app")]).into());
    pack_label.insert("exportedOn".into(), exported_on.into());
    pack_label.insert(
        "author".into(),
        collapse_or_trim(&first_text(&[label.get("madeBy")])).into(),
    );
    pack_label.insert(
        "note".into(),
        first_text(&[label.get("note")]).trim().to_owned().into(),
    );
    doc.insert("pack".into(), Value::Object(pack_label));
    // Python's dicts keep the zip's order: pictures, then output modules and theirs.
    let members = PackMembers::read(bytes).map_err(error_text)?;
    let mut files = Pictures::default();
    let mut sounds = Pictures::default();
    let mut slugs: Vec<String> = Vec::new();
    let mut out_files: Vec<(String, String, Vec<u8>)> = Vec::new();
    for (name, data) in &members.members {
        if let Some(rest) = name.strip_prefix("bindings/outputs/") {
            if !rest.contains('/') && rest.to_lowercase().ends_with(".json") {
                let slug = rest[..rest.len() - ".json".len()].to_owned();
                if !slugs.contains(&slug) {
                    slugs.push(slug);
                }
            } else if let Some((slug, inner)) = rest.split_once('/') {
                let file = pack_safe_member(inner);
                if !file.is_empty() {
                    out_files.push((slug.to_owned(), file.to_owned(), data.clone()));
                }
            }
            continue;
        }
        let sound = sounds::safe_sound_member(name);
        if !sound.is_empty() {
            sounds.set(sound, data);
            continue;
        }
        let file = pack_safe_member(name);
        if !file.is_empty() {
            files.set(file, data);
        }
    }
    let mut outputs = Vec::new();
    for slug in &slugs {
        let Some(out) = pack.outputs.get(slug) else {
            continue;
        };
        let out = out.as_object().cloned().unwrap_or_default();
        let mut out = plain_refs(&out);
        let mut out_label = dict_of(out.get("pack"));
        if !out_label.contains_key("slug") {
            out_label.insert("slug".into(), slug.clone().into());
        }
        out.insert("pack".into(), Value::Object(out_label));
        outputs.push(out);
        for (s2, file, data) in &out_files {
            if s2 == slug {
                files.set_default(file, data);
            }
        }
    }
    let wires = pack
        .wires
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    Ok(Loaded {
        doc,
        wires,
        outputs,
        files,
        sounds,
        gmap: pack.gmap,
    })
}

/// `" ".join(text.split())` for `madeBy` (the label's, which `read_gmap` already
/// collapses), then `.strip()`.
pub(super) fn collapse_or_trim(text: &str) -> String {
    collapse(text)
}

/// `_too_new`: why a pack from a newer program can't be read ("" when it can).
pub fn too_new(doc: &Doc) -> String {
    let label = dict_of(doc.get("pack"));
    let made = label
        .get("format")
        .filter(|v| truthy(v))
        .and_then(py_int)
        .unwrap_or(1);
    if made <= GMAP_VERSION {
        return String::new();
    }
    let program = first_text(&[label.get("program")]).trim().to_owned();
    let by = if program.is_empty() {
        String::new()
    } else {
        format!(" (version {program})")
    };
    format!("This file was made by a newer Gremlin-Platforms{by}. Update the program to import it.")
}

pub(super) fn pack_label(doc: &Doc) -> Doc {
    dict_of(doc.get("pack"))
}

/// The window's piece ids of a pack's input device (`_module_items` with prefix `in.`,
/// then the pictures): the Library's `pack_item_ids`.
pub fn item_ids(loaded: &Loaded) -> Result<PackIds, String> {
    let doc = &loaded.doc;
    let newer = too_new(doc);
    if !newer.is_empty() {
        return Err(newer);
    }
    let mut arcs: Vec<String> = Vec::new();
    if let Some(nodes) = doc.get("nodes").and_then(Value::as_array) {
        for node in nodes.iter().filter(|n| is_picture(n)) {
            let arc = path_name(&node.get("src").map(py_str).unwrap_or_default());
            if !arc.is_empty() && loaded.files.contains_key(&arc) && !arcs.contains(&arc) {
                arcs.push(arc);
            }
        }
    }
    let mut ids: Vec<String> = Vec::new();
    let claim = dict_of(doc.get("claim"));
    let friendly = dict_of(claim.get("friendly"));
    let (buttons, axes, hats) = checked_ids(doc);
    let (keys, keys_chosen) = checked_keys(doc);
    if !(buttons.is_empty()
        && axes.is_empty()
        && hats.is_empty()
        && keys.is_empty()
        && !keys_chosen)
    {
        ids.push("in.checks".into());
    }
    let labelled = |kind: &str, set: &BTreeSet<i64>| {
        set.iter().any(|n| {
            friendly
                .get(&format!("{kind}:{n}"))
                .filter(|v| truthy(v))
                .is_some_and(|v| !py_str(v).trim().is_empty())
        })
    };
    let named = |prefix: &str| {
        friendly
            .iter()
            .any(|(k, v)| k.starts_with(prefix) && truthy(v) && !py_str(v).trim().is_empty())
    };
    if labelled("button", &buttons)
        || labelled("axis", &axes)
        || labelled("hat", &hats)
        || named(OSC_NAME)
        || named(KEY_NAME)
    {
        ids.push("in.names".into());
    }
    if doc
        .get("calibration")
        .and_then(Value::as_object)
        .is_some_and(|c| {
            c.keys()
                .any(|k| py_int(&Value::String(k.clone())).is_some())
        })
    {
        ids.push("in.calibration".into());
    }
    if let Some(view) = doc.get("view").and_then(Value::as_object) {
        let known = VIEW_WORDS.iter().any(|k| view.contains_key(*k));
        let extra = view
            .keys()
            .any(|k| !VIEW_WORDS.contains(&k.as_str()) && k != "meters");
        let meters = view
            .get("meters")
            .and_then(Value::as_array)
            .is_some_and(|m| !m.is_empty());
        if known || extra || meters {
            ids.push("in.view".into());
        }
    }
    if let Some(layout) = doc.get(LAYOUT_KEY).filter(|v| v.is_object()) {
        if !layout_is_empty(&normalize_layout(layout)) {
            ids.push("in.groups".into());
        }
    }
    let image = device_image_ref(doc);
    let image_arc = path_name(&image);
    if !image_arc.is_empty() && loaded.files.contains_key(&image_arc) {
        ids.push("in.image".into());
    }
    if doc.get(LOGICAL_KEY).is_some_and(Value::is_object) {
        ids.push("in.logical".into());
    }
    if doc.get("inputs").is_some_and(Value::is_array)
        || doc.get("server").is_some_and(Value::is_object)
    {
        ids.push("in.osc".into());
    }
    let has_chip = doc
        .get("nodes")
        .and_then(Value::as_array)
        .is_some_and(|nodes| {
            nodes.iter().filter(|n| n.is_object()).any(|node| {
                if is_background(node) || node.get("kind").and_then(Value::as_str) != Some("stack")
                {
                    return true;
                }
                node.get("members")
                    .and_then(Value::as_array)
                    .is_some_and(|m| m.iter().any(Value::is_object))
            })
        });
    if has_chip {
        ids.push("in.layout".into());
    }
    ids.extend(arcs.iter().map(|a| format!("pic:{a}")));
    let ui = dict_of(doc.get("ui"));
    if MAP_VIEW_KEYS.iter().any(|k| ui.contains_key(*k)) {
        ids.push("in.mapview".into());
    }
    if PRINT_KEYS.iter().any(|k| ui.contains_key(*k)) {
        ids.push("in.print".into());
    }
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    let modes = loaded
        .wires
        .get("modes")
        .and_then(Value::as_array)
        .map(|modes| {
            modes
                .iter()
                .filter_map(Value::as_object)
                .filter(|m| m.get("inputs").is_some_and(truthy))
                .map(|m| {
                    let name = first_text(&[m.get("name")]);
                    if name.is_empty() {
                        "Default".to_owned()
                    } else {
                        name
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(PackIds { input: ids, modes })
}

/// `_device_limits(guid)`: the buttons, axes and hats the connected device has.
pub fn device_limits(live: &[LiveDevice], guid: &str) -> Option<Controls> {
    // One key for every spelling (braces, dashes, case): the Library hands in the stored form
    // and the live list holds the driver's (gripe 37; `library_copy::same_stick` does the same).
    let want = guid_key(guid);
    if want.is_empty() {
        return None;
    }
    let dev = live.iter().find(|d| guid_key(&d.guid) == want)?;
    let count = dev.axis_count.max(0);
    let mut axes: HashSet<i64> = dev
        .axis_indices
        .iter()
        .take(count as usize)
        .copied()
        .filter(|a| *a != 0)
        .collect();
    if (axes.len() as i64) < count {
        axes = (1..=count).collect();
    }
    let mut out = Controls::new();
    out.insert("button".into(), (1..=dev.button_count.max(0)).collect());
    out.insert("axis".into(), axes);
    out.insert("hat".into(), (1..=dev.hat_count.max(0)).collect());
    Some(out)
}

/// `_vjoy_number`: N of "vJoy N" (0: not a vJoy name).
pub(crate) fn vjoy_number(name: &str) -> i64 {
    let lower = name.trim().to_lowercase();
    let Some(rest) = lower.strip_prefix("vjoy") else {
        return 0;
    };
    let digits = rest.trim();
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        digits.parse().unwrap_or(0)
    } else {
        0
    }
}

// ---- the plan ----------------------------------------------------------------------
