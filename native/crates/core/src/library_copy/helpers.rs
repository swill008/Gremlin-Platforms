// SPDX-License-Identifier: GPL-3.0-only

//! Small helpers shared by the copy, active, output and undo parts: temp files, labels,
//! the scans of what a profile names, and the module-file readers.

use super::*;
use crate::flow::{lane_of, FlowGraph};

/// ONE-TIME (OT-8): the old-layout branch of this function goes with the converter.
/// Why a configuration can't be read, as the window says it (10 S85, S86; 16 S304): a file in
/// the old layout gets the program's one sentence alone, so the update window can follow it;
/// any other reason follows "The configuration couldn't be read: ".
pub(super) fn unread(why: &str) -> String {
    if why.contains(crate::error::OLD_LAYOUT_SENTENCE) {
        crate::error::OLD_LAYOUT_SENTENCE.to_owned()
    } else {
        format!("The configuration couldn't be read: {why}")
    }
}

/// A folder for the packs of a device's current settings (S22): removed on drop.
pub struct Scratch {
    dir: PathBuf,
    count: usize,
}

impl Scratch {
    pub fn new() -> io::Result<Scratch> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gremlin-library-copy-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir)?;
        Ok(Scratch { dir, count: 0 })
    }

    pub(super) fn write_current(&mut self, data: &[u8]) -> io::Result<String> {
        self.count += 1;
        let path = self.dir.join(format!("current-{}.gmap", self.count));
        // The one shared save (01 S242), on the program clock.
        crate::module_file_io::write_bytes(&path, data, crate::clock::program().as_ref())
            .map_err(|e| e.error)?;
        Ok(path.to_string_lossy().into_owned())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

pub(super) fn damaged(setup: &SetupRow) -> bool {
    setup.holds.iter().any(|p| p.ends_with(DAMAGED_SUFFIX))
}

/// A device id as a normalised UUID (None: not one).
pub fn uid(guid: &str) -> Option<String> {
    let n = normalize_uuid(guid);
    let b = n.as_bytes();
    let ok = b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    ok.then_some(n)
}

/// The file's stem, "Untitled" for none.
pub fn profile_name(path: &str) -> String {
    if never_saved(path) {
        return "Untitled".to_owned();
    }
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_owned(),
        _ => name.to_owned(),
    }
}

/// The path of a profile as a change records it: "" while it was never saved.
pub(super) fn path_of(profile: &ProfileModel) -> String {
    profile
        .fpath()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `path` stands for the open profile that was never saved.
pub(super) fn never_saved(path: &str) -> bool {
    path.is_empty() || path == "."
}

/// Where a stick's bindings are read: [`bindings_home`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingsHome {
    /// The profile to read; None: none can be read.
    pub path: Option<String>,
    /// `path` is the profile the mark was taken in (its bindings can be compared and kept as
    /// its own); false: the open profile stands in, or the mark has no bindings.
    pub own: bool,
}

/// The profile whose bindings the stick's settings are read with for the active mark `mark`
/// (S82): its own while it can be read (a never-saved one only while that same loaded profile
/// is open), else the open one, which is not its own.
pub fn bindings_home(profiles: &dyn ProfilePort, mark: &Active) -> BindingsHome {
    let readable = |path: &str| profiles.read(path, &mut |_| ()).is_ok();
    let open = profiles.open_path().filter(|path| readable(path));
    if !mark.bindings.is_empty() {
        let own = if never_saved(&mark.profile) {
            open.as_deref().is_some_and(never_saved)
                && profiles.open_model().unwrap_or_default() == mark.model
        } else {
            readable(&mark.profile)
        };
        if own {
            let path = if never_saved(&mark.profile) {
                open
            } else {
                Some(mark.profile.clone())
            };
            return BindingsHome { path, own };
        }
    }
    BindingsHome {
        path: open,
        own: false,
    }
}

pub(super) fn same_file(a: &str, b: &str) -> bool {
    let plain = |p: &str| p.replace('/', "\\").to_lowercase();
    plain(a) == plain(b)
}

/// "a, b and c".
pub(super) fn listed(names: &[String]) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, first)) => format!("{} and {last}", first.join(", ")),
    }
}

pub(super) fn same_stick(a: &str, b: &str) -> bool {
    let key = stored_guid_key(a);
    !key.is_empty() && key == stored_guid_key(b)
}

pub(super) fn push_new(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

pub(super) fn dedupe(list: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in list {
        push_new(&mut out, item);
    }
    out
}

/// The pack items for parts. `everything`: the Library's own
/// put-back (Undo); `image`: the device image too (Make Active); Copy to
/// Another Stick never takes it (10 S62).
pub fn module_items(
    ids: &[String],
    parts: &[String],
    everything: bool,
    image: bool,
) -> Vec<String> {
    let mut wanted: Vec<String> = Vec::new();
    if image || everything {
        wanted.push(IMAGE_ITEM.to_owned());
    }
    for part in parts {
        wanted.extend(part_items(part).iter().map(|s| (*s).to_owned()));
    }
    if parts.iter().any(|p| p == "device_map") {
        wanted.extend(ids.iter().filter(|i| i.starts_with("pic:")).cloned());
        if everything {
            wanted.extend(MAP_SETTINGS.iter().map(|s| (*s).to_owned()));
        }
    }
    if everything {
        wanted.push(LOGICAL_ITEM.to_owned());
        wanted.push(OSC_ITEM.to_owned());
    }
    ids.iter().filter(|i| wanted.contains(i)).cloned().collect()
}

/// The wire items (`wire:<mode>`) for the pack modes, when the parts include bindings.
pub fn wire_items(
    pack_modes: &[String],
    parts: &[String],
    modes: Option<&[String]>,
) -> Vec<String> {
    if !parts.iter().any(|p| p == "bindings") {
        return Vec::new();
    }
    pack_modes
        .iter()
        .filter(|m| modes.is_none_or(|ms| ms.contains(m)))
        .map(|m| format!("wire:{m}"))
        .collect()
}

pub(super) fn autosave_keys(answer: &LibResult) -> Vec<String> {
    let mut keys: Vec<String> = answer.setups.iter().map(|s| s.key.clone()).collect();
    if keys.is_empty() {
        keys = answer.keys.clone();
    }
    dedupe(keys)
}

pub(super) fn is_setup_part(parts: &[String], want: &str) -> bool {
    parts.iter().any(|p| p == want)
}

fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

/// The path in a setup's profile row; the never-saved one is stored as "." and is "" here, as
/// in the renames an Undo follows.
pub(super) fn row_path(row: &Value) -> Option<String> {
    row.as_object()?;
    let path = text_of(row, "path");
    Some(if never_saved(&path) {
        String::new()
    } else {
        path
    })
}

pub(super) fn blank_setup(key: &str, name: &str, holds: Vec<String>) -> SetupRow {
    SetupRow {
        key: key.to_owned(),
        device: String::new(),
        name: name.to_owned(),
        description: String::new(),
        made_by: String::new(),
        made: String::new(),
        created: String::new(),
        origin: String::new(),
        from_file: false,
        own: false,
        reason: String::new(),
        holds,
        profiles: Vec::new(),
        vjoys: Map::new(),
        pack: String::new(),
        history: Vec::new(),
        covers: None,
        module_file: String::new(),
    }
}

pub(super) fn key_of(input: &Input) -> InputKey {
    InputKey::new(
        &input.device_id,
        InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid),
        input.input_id.trim().parse().unwrap_or(0),
        &input.mode,
    )
}

pub(super) fn mode_of(input: &Input) -> String {
    if input.mode.is_empty() {
        "Default".to_owned()
    } else {
        input.mode.clone()
    }
}

pub(super) fn inputs_of(profile: &ProfileModel, uid: &str) -> Vec<Input> {
    profile
        .inputs()
        .filter(|i| i.device_id == uid)
        .cloned()
        .collect()
}

/// The boxes of an input: those its starts reach (`FlowGraph::reach`, the one walk, as
/// `usages::reached_boxes` does for one start) through their connections, and those only a
/// lane of its starts holds (04 S14), each once (`graph` is the profile's, made once).
fn tree_of<'a>(profile: &'a ProfileModel, graph: &FlowGraph, item: &Input) -> Vec<&'a Element> {
    let starts: Vec<&str> = item.bindings.iter().map(|b| b.id.as_str()).collect();
    let mut ids: Vec<String> = graph.reach(&starts);
    let mut seen: std::collections::HashSet<String> = ids.iter().cloned().collect();
    let held: Vec<&str> = profile
        .library()
        .iter()
        .filter(|a| {
            lane_of(a)
                .and_then(|lane| lane.binding)
                .is_some_and(|start| starts.contains(&start.as_str()))
        })
        .filter_map(|a| a.attribute("id"))
        .collect();
    for id in graph.reach(&held) {
        if seen.insert(id.clone()) {
            ids.push(id);
        }
    }
    ids.iter().filter_map(|id| profile.action(id)).collect()
}

/// An action's property value (`<property><name>..</name><value>..</value>`).
fn prop_text(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|p| p.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

/// The `vjoy-id` properties anywhere inside an element.
pub(super) fn vjoy_number_ids(node: &Element, found: &mut Vec<i64>) {
    for child in node.elements() {
        if child.tag == "property"
            && child.child("name").and_then(Element::text).as_deref() == Some("vjoy-id")
        {
            if let Some(n) = child
                .child("value")
                .and_then(Element::text)
                .and_then(|t| t.trim().parse().ok())
            {
                found.push(n);
            }
        }
        vjoy_number_ids(child, found);
    }
}

/// One use of a vJoy by an action on an input (widened by 10 S30): a Map to
/// vJoy action, a Macro vJoy step or a vJoy Condition, at any depth.
pub(super) struct VjoyUse {
    pub(super) item: Input,
    pub(super) vjoy: i64,
    pub(super) kind: String,
    pub(super) number: i64,
    /// Map to vJoy and Macro steps send to the control; a Condition only reads it, so it needs
    /// no claim.
    pub(super) sends: bool,
}

fn prop_vjoy(element: &Element, name: &str) -> i64 {
    prop_text(element, name)
        .and_then(|t| python_int(&t))
        .unwrap_or(0)
}

/// What an action sends to a vJoy: (vjoy, kind word, control number) of a Map to vJoy action
/// and of each Macro vJoy step.
pub(crate) fn vjoy_sends(action: &Element) -> Vec<(i64, String, i64)> {
    let mut sends = Vec::new();
    match action.attribute("type") {
        Some("map-to-vjoy") => sends.push((
            prop_vjoy(action, "vjoy-device-id"),
            prop_text(action, "vjoy-input-type").unwrap_or_default(),
            prop_vjoy(action, "vjoy-input-id"),
        )),
        Some("macro") => macro_vjoy_steps(action, &mut sends),
        _ => {}
    }
    sends
}

fn macro_vjoy_steps(node: &Element, sends: &mut Vec<(i64, String, i64)>) {
    for child in node.elements() {
        if child.tag == "macro-action" && child.attribute("type") == Some("vjoy") {
            sends.push((
                prop_vjoy(child, "vjoy-id"),
                prop_text(child, "input-type").unwrap_or_default(),
                prop_vjoy(child, "input-id"),
            ));
        }
        macro_vjoy_steps(child, sends);
    }
}

/// Every use of a vJoy by the device's inputs. What an action names comes from
/// `pack_refs::refs_of`, the list Import moves by, so what is counted is what is moved.
pub(super) fn vjoy_actions(profile: &ProfileModel, uid: &str) -> Vec<VjoyUse> {
    let mut found = Vec::new();
    let graph = FlowGraph::of(profile.document());
    for item in inputs_of(profile, uid) {
        for action in tree_of(profile, &graph, &item) {
            let sends = vjoy_sends(action);
            let mut named = Vec::new();
            for r in refs_of(&actions::et_tostring(action)) {
                if let PackRef::Vjoy(n) = r {
                    named.push(n);
                }
            }
            for (vjoy, kind, number) in &sends {
                if *vjoy > 0 {
                    found.push(VjoyUse {
                        item: item.clone(),
                        vjoy: *vjoy,
                        kind: kind.trim().to_owned(),
                        number: *number,
                        sends: true,
                    });
                }
            }
            for n in named {
                if !sends.iter().any(|(v, _, _)| *v == n) {
                    found.push(VjoyUse {
                        item: item.clone(),
                        vjoy: n,
                        kind: String::new(),
                        number: 0,
                        sends: false,
                    });
                }
            }
        }
    }
    found
}

/// An input in a profile file: (path, mode, type, number).
pub(super) type InputId = (String, String, String, String);

pub(super) fn input_key(item: &Input, path: &str) -> InputId {
    (
        path.to_owned(),
        mode_of(item),
        item.input_type.clone(),
        item.input_id.clone(),
    )
}

/// `device_pack._input_word`: an axis as its device names it ("X Axis"), a hat or a button by
/// its number, anything else "Control N"; the words are the pack's own (`base_name`).
pub fn input_word(item: &Input) -> String {
    let kind = match InputType::from_name(&item.input_type) {
        Ok(InputType::JoystickAxis) => {
            return crate::references::control_word(&item.device_id, "axis", &item.input_id);
        }
        Ok(InputType::JoystickHat) => "hat",
        Ok(InputType::JoystickButton) => "button",
        _ => "",
    };
    crate::device_pack::base_name(kind, &item.input_id, true)
}

/// 10 S17: why the autosave before a Make Active was kept. An autosave's own name already says
/// "Autosave:", so it is quoted without that word.
pub(super) fn active_reason(title: &str) -> String {
    let title = title.strip_prefix("Autosave:").unwrap_or(title).trim();
    format!("Autosave: before making \u{201c}{title}\u{201d} active")
}

/// What a Make Active is called in the Library's record.
pub(super) fn active_label(title: &str) -> String {
    format!("Make \u{201c}{title}\u{201d} active")
}

/// The name of the configuration made from edits of `name`: no longer than a name may be, and
/// a name left empty stays empty.
pub(super) fn edited_name(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    let base: String = name.chars().take(NAME_LIMIT - EDITED_NAME.len()).collect();
    format!("{}{EDITED_NAME}", base.trim_end())
}

pub(super) fn not_recorded(why: &str) -> String {
    format!("The Device Library couldn't record the change ({why}).")
}

pub(super) fn input_label(item: &Input) -> String {
    format!("{} ({})", input_word(item), mode_of(item))
}

pub(super) fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// The name `profile` stored for device `uid` ("" when none).
pub(super) fn stored_name(profile: &ProfileModel, uid: &str) -> String {
    profile
        .document()
        .devices
        .iter()
        .find(|d| d.device_id == uid)
        .map(|d| d.device_name.clone())
        .unwrap_or_default()
}

/// `vjoy\s*\[\s*(\d+)\s*\]`, ignoring case, in a script's code.
pub(super) fn script_vjoy_numbers(code: &str) -> Vec<i64> {
    let chars: Vec<char> = code.chars().collect();
    let lower: Vec<char> = code.to_lowercase().chars().collect();
    let skip_space = |mut i: usize| {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        i
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i + 4 <= chars.len() && lower.len() == chars.len() {
        if lower[i..i + 4] == ['v', 'j', 'o', 'y'] {
            let j = skip_space(i + 4);
            if j < chars.len() && chars[j] == '[' {
                let k = skip_space(j + 1);
                let mut d = k;
                while d < chars.len() && chars[d].is_ascii_digit() {
                    d += 1;
                }
                if d > k {
                    let e = skip_space(d);
                    if e < chars.len() && chars[e] == ']' {
                        if let Ok(n) = chars[k..d].iter().collect::<String>().parse() {
                            found.push(n);
                        }
                        i = e + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    found
}

pub(super) fn clean_moves(moves: &BTreeMap<i64, i64>) -> BTreeMap<i64, i64> {
    moves
        .iter()
        .filter(|(a, b)| **a > 0 && **b > 0 && a != b)
        .map(|(a, b)| (*a, *b))
        .collect()
}

pub(super) fn moves_text(moves: &BTreeMap<i64, i64>) -> String {
    moves
        .iter()
        .map(|(a, b)| format!("vJoy {a} \u{2192} {b}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn kind_word(kind: &str) -> &'static str {
    match kind {
        "axis" => "axis",
        "button" => "button",
        "hat" => "hat",
        _ => "",
    }
}

/// The module file as an autosave kept it (`exact/` + its name), read from the pack.
pub fn exact_module_bytes(pack: &[u8], entry: &str) -> Option<Vec<u8>> {
    let members = PackMembers::read(pack).ok()?;
    members
        .get(&format!("{EXACT_ENTRY}{entry}"))
        .map(<[u8]>::to_vec)
}

/// The folder copy: a `.gmap` with every file of the device folder added
/// exactly under `exact/` + its path in the folder (S18). `files` are the folder's files
/// (path in the folder with `/`, bytes) in the order to add them (sorted by path).
/// The second answer is the module file's `(entry, bytes)` for the read-back.
#[allow(clippy::type_complexity)]
pub fn with_folder(
    pack: &[u8],
    files: &[(String, Vec<u8>)],
) -> Result<(Vec<u8>, Option<(String, Vec<u8>)>), String> {
    let mut members = PackMembers::read(pack).map_err(|e| e.to_string())?;
    let mut exact = None;
    for (rel, data) in files {
        let entry = format!("{EXACT_ENTRY}{rel}");
        if entry == format!("{EXACT_ENTRY}module.json") {
            exact = Some((entry.clone(), data.clone()));
        }
        members.members.push((entry, data.clone()));
    }
    let bytes = members.write().map_err(|e| e.to_string())?;
    Ok((bytes, exact))
}

/// `library.folder_files`: the folder an autosave kept exactly, `{path: bytes}`.
pub fn exact_folder_files(pack: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let Ok(members) = PackMembers::read(pack) else {
        return BTreeMap::new();
    };
    if !members.names().contains(&"gmap.json") {
        return BTreeMap::new();
    }
    members
        .names()
        .into_iter()
        .filter(|n| n.starts_with(EXACT_ENTRY) && !n.ends_with('/'))
        .filter_map(|n| {
            members
                .get(n)
                .map(|d| (n[EXACT_ENTRY.len()..].to_owned(), d.to_vec()))
        })
        .collect()
}

pub(super) fn uid_of(guid: &str) -> Option<String> {
    uid(guid)
}

pub(super) fn nothing_put_back(mut out: OpResult) -> OpResult {
    out.ok = false;
    out.error = format!(
        "Nothing could be put back.{}",
        if out.warnings.is_empty() {
            String::new()
        } else {
            format!(" {}", out.warnings.join(" "))
        }
    );
    out
}

/// `{kind: [numbers]}` as a [`Controls`].
pub(super) fn controls_of(raw: &Value) -> Option<Controls> {
    let mut found = Controls::new();
    if let Some(map) = raw.as_object() {
        for (kind, numbers) in map {
            let mut set = std::collections::HashSet::new();
            for n in numbers.as_array().into_iter().flatten() {
                set.insert(
                    n.as_i64()
                        .or_else(|| n.as_str().and_then(|s| s.trim().parse().ok()))?,
                );
            }
            found.insert(kind.clone(), set);
        }
    }
    Some(found)
}
