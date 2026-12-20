// SPDX-License-Identifier: GPL-3.0-only

//! LIB-VIEW: the lists of the vJoy Viewer and the Device Mapping Editor's device list
//! (`gremlin/ui/module_pairing.py`: `device_rows`, `_module_pair_rows`;
//! `gremlin/ui/viewer_devices.py`: `device_rows`). The rules live here; what only the program
//! knows (the device lists, the module files, the output modules' documents, the Home cards'
//! names, the built-in inputs' own labels) comes through [`ModulePairingPort`], on top of
//! [`PairingPort`] for the open profile's inputs and their refs.
//!
//! Golden: `test/golden_files/module_pairing_expected.json`, made by
//! `make_module_pairing_expected.py` from the frozen Python modules, which records what each
//! seam answered for each call; the Rust test answers the same calls from that record.

use std::collections::HashSet;

use serde_json::Value as Json;

use crate::dest_text::{axis_short, claim_allows, claim_ids, kind_of_type, vjoy_dest_short};
use crate::error::{ErrorText, GremlinError, Result};
use crate::modules::{always_forwarded, guid_key};
use crate::pairing::{device_name, identifier_of, maps_of, PairingPort};

/// What the lists read outside themselves, by the Python seam each answers.
pub trait ModulePairingPort: PairingPort {
    /// `device_initialization.physical_devices()`: (`str(device_guid)`, name).
    fn physical_devices(&self) -> Vec<(String, String)>;
    /// `device_initialization.input_devices()`.
    fn input_devices(&self) -> Vec<(String, String)>;
    /// `device_initialization.joystick_devices()`.
    fn joystick_devices(&self) -> Vec<(String, String)>;
    /// `str(device_id)` of each device of the open profile's inputs, in the profile's order
    /// (`None`: no profile is open).
    fn profile_devices(&self) -> Option<Vec<String>>;
    /// `device_class.device_kind(guid, name)`.
    fn device_kind(&self, guid: &str, name: &str) -> String;
    /// `device_class.home_key(kind)`: the Home card's key of a built-in kind, "" for none.
    fn home_key(&self, kind: &str) -> String;
    /// `device_class.class_of_kind(kind) is DeviceClass.INTERNAL_INPUT`.
    fn is_internal_kind(&self, kind: &str) -> bool;
    /// `device_class.display_name(kind)`.
    fn kind_display_name(&self, kind: &str) -> String;
    /// Every input module that has its own folder: (id, shown name), in folder order. The ids
    /// are the folders' own, so a device that isn't plugged in is found by them (03 S150).
    fn module_devices(&self) -> Vec<(String, String)>;
    /// `device_class.INTERNAL_INPUTS`: (`str(guid)`, name), in the order the dict holds.
    fn internal_inputs(&self) -> Vec<(String, String)>;
    /// `store.exists(name, guid)`.
    fn store_exists(&self, name: &str, guid: &str) -> bool;
    /// `store.read(name, guid)`: the module file's document, `None` when it has none.
    fn store_read(&self, name: &str, guid: &str) -> Option<Json>;
    /// `registry.output_for_vjoy(vjoy_id)`: `None` when no output module drives it, else
    /// its document (`None` inside when it has none).
    fn output_module(&self, vjoy_id: i64) -> Option<Option<Json>>;
    /// `device_aliases.display_name(key, default)`.
    fn display_name(&self, key: &str, default: &str) -> String;
    /// `module_pairing._builtin_label(kind, input_type, hid)`: OSC's and the Logical
    /// Device's own names for an input, "" for others.
    fn builtin_label(&self, kind: &str, input_type: i64, hid: i64) -> String;
    /// `claim._osc_uid(kind, number)`: the permanent uid of an OSC input, "" for none.
    fn osc_uid(&self, kind: &str, number: i64) -> String;
    /// The mode of item `index` of the last `items()` answer ("" when modes aren't known:
    /// every item then counts as the one mode).
    fn item_mode(&self, _index: usize) -> String {
        String::new()
    }
    /// The mode the viewer follows now: the running mode, else the profile's top mode.
    fn active_mode(&self) -> String {
        String::new()
    }
    /// `mode` and the modes it inherits from, nearest first (04: the inheritance every page
    /// uses).
    fn mode_chain(&self, mode: &str) -> Vec<String> {
        vec![mode.to_owned()]
    }
    /// The partner text of a Change Mode that item `index` runs: its target mode for a
    /// Switch or Temporary, else the action's word ("Previous", "Unwind", "Cycle"); `None`
    /// when the item has no Change Mode (03 S155).
    fn item_change_mode(&self, _index: usize) -> Option<String> {
        None
    }
    /// Whether item `index` has a binding with actions in its mode. Such a binding replaces
    /// the parent mode's for the input, even when it sends nothing to vJoy (the runtime's
    /// rule, wiring.rs `lookup`).
    fn item_has_actions(&self, _index: usize) -> bool {
        true
    }
}

/// What one input does toward vJoy in one mode: its first Map to vJoy, else its Change Mode;
/// `out_kind` "" is a binding that sends neither (it still replaces the parent mode's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeTarget {
    /// The mode of the binding ("" when the port knows no modes).
    pub mode: String,
    /// The output's kind: "axis", "button", "hat", "mode" for a Change Mode, or "" for none.
    pub out_kind: String,
    /// The vJoy number (0 for a Change Mode).
    pub vjoy_id: i64,
    pub vjoy_input: i64,
    /// A Change Mode's partner text: its target mode, or "Previous" / "Unwind" / "Cycle".
    pub word: String,
}

/// One wired input of a source module, following the active mode (03 S154-S157). The
/// `vjoy_*` fields and `dest_claimed` are the active mode's target; a row with none there is
/// `dimmed` and keeps its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairRow {
    pub identifier: i64,
    pub label: String,
    pub vjoy_id: i64,
    pub vjoy_input: i64,
    pub vjoy_label: String,
    pub vjoy_guid: String,
    pub dest_claimed: bool,
    /// The source input's type (2 axis, 3 button, 4 hat): an axis row a button makes reads
    /// the button's live value.
    pub in_type: i64,
    /// The active target's kind ("axis", "button", "hat", "mode"; "" when dimmed): the viewer
    /// reads the vJoy value of this kind, whatever the input's kind (S157).
    pub out_kind: String,
    /// The vJoy the active target is on (0 for a Change Mode or a dimmed row).
    pub out_vjoy: i64,
    /// A chip's right half: "30", "S2", "v2 30", "Extra", "Previous"; "—" when dimmed.
    pub partner: String,
    /// The output is on another vJoy than the card's usual one (S157: "v2 30").
    pub other_vjoy: bool,
    /// Sends nothing in the active mode (S154): shown dimmed, `vjoy_label` "— in <mode>".
    pub dimmed: bool,
    /// Every mode's target of this input, in the profile's order.
    pub targets: Vec<ModeTarget>,
}

/// A source module with vJoy wires (`module_pairing.device_rows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairDevice {
    pub guid: String,
    pub name: String,
    pub device_name: String,
    pub pair_label: String,
    pub dest_empty: bool,
}

/// A device of the Device Mapping Editor's list (`viewer_devices.device_rows`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewerDevice {
    pub guid: String,
    pub name: String,
    pub pair_label: String,
    pub mapped: bool,
    /// Plugged in now (a built-in always is); false for a device with only its module.
    pub connected: bool,
}

/// A Change Mode's output kind (03 S155).
pub const OUT_MODE: &str = "mode";

/// What a row that sends nothing in the active mode reads before the mode's name (03 S154,
/// pictures 13 and 18: "— in Run").
pub const DIMMED_PREFIX: &str = "\u{2014} in ";

/// What the Device Mapping Editor's list adds to the name of a device that isn't plugged in
/// (07 S5); the row's `name` stays the device's own.
pub const NOT_CONNECTED_SUFFIX: &str = " (Not connected)";

fn raised(class: &str, text: &str) -> GremlinError {
    // UNLOGGED: `class` is a Python builtin exception (TypeError, ValueError, IndexError...), not a GremlinError.
    GremlinError::Gremlin(ErrorText::unlogged(format!("{class}: {text}")))
}

/// `str(value)` of a document field that should be text.
fn text_of(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// Python truthiness of a document field.
fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Json::String(s)) => !s.is_empty(),
        Some(Json::Array(a)) => !a.is_empty(),
        Some(Json::Object(o)) => !o.is_empty(),
    }
}

/// `read_claim(doc)`'s claim, as the dict `doc["claim"]` is (`claim_ids` reads it clean).
pub fn claim_of(doc: Option<&Json>) -> Json {
    match doc.and_then(|d| d.get("claim")) {
        Some(c @ Json::Object(_)) => c.clone(),
        _ => Json::Object(serde_json::Map::new()),
    }
}

pub fn ids(claim: &Json, kind: &str) -> Vec<i128> {
    claim_ids(claim, kind).unwrap_or_default()
}

/// `claim.claim_friendly(claim, kind, hid)`: the user's name for a claimed input, "" for none.
pub fn claim_friendly(port: &dyn ModulePairingPort, claim: &Json, kind: &str, hid: i64) -> String {
    let empty = serde_json::Map::new();
    let names = claim
        .get("friendly")
        .and_then(Json::as_object)
        .unwrap_or(&empty);
    let value = if names.keys().any(|k| k.starts_with("osc:")) {
        let uid = port.osc_uid(kind, hid);
        if uid.is_empty() {
            return String::new();
        }
        names.get(&format!("osc:{uid}"))
    } else {
        names.get(&format!("{kind}:{hid}"))
    };
    if truthy(value) {
        crate::pytext::strip(&text_of(value)).to_owned()
    } else {
        String::new()
    }
}

/// What `_dest_for_vjoy` gives: the output's shown name, its id and its claim.
struct Dest {
    name: String,
    guid: String,
    claim: Json,
}

fn dest_for_vjoy(port: &dyn ModulePairingPort, vjoy_id: i64) -> Dest {
    let name = format!("vJoy {vjoy_id}");
    let guid = port.vjoy_guid(vjoy_id);
    let doc = match port.output_module(vjoy_id) {
        Some(doc) => doc,
        None => port.store_read(&name, &guid),
    };
    let doc = doc.filter(|d| truthy(Some(d)));
    let shown =
        crate::pytext::strip(&text_of(doc.as_ref().and_then(|d| d.get("device")))).to_owned();
    Dest {
        name: if shown.is_empty() { name } else { shown },
        guid,
        claim: claim_of(doc.as_ref()),
    }
}

/// `_vjoy_maps_only(item)` for item `index` of the last `items()` answer.
fn vjoy_maps(port: &dyn ModulePairingPort, index: usize) -> Result<Vec<(Json, i64, i64)>> {
    let refs = port.item_refs(index)?;
    let maps = maps_of(&refs).map_err(|r| raised(r.class, &r.text))?;
    Ok(maps
        .into_iter()
        .filter_map(|(target, kind, control)| kind.map(|k| (target, k, control)))
        .collect())
}

/// `_src_label(input_type, hid, claim, kind)`.
fn src_label(
    port: &dyn ModulePairingPort,
    input_type: i64,
    hid: i64,
    claim: &Json,
    kind: &str,
) -> String {
    let custom = claim_friendly(port, claim, kind_of_type(input_type), hid);
    if !custom.is_empty() {
        return custom;
    }
    let builtin = port.builtin_label(kind, input_type, hid);
    if !builtin.is_empty() {
        return builtin;
    }
    match input_type {
        2 => axis_short(hid),
        4 => format!("H{hid}"),
        _ => hid.to_string(),
    }
}

/// One source input with what it does toward vJoy in each mode.
struct Wired {
    input_type: i64,
    identifier: i64,
    targets: Vec<ModeTarget>,
}

/// What item `index` (of mode `mode`) does toward vJoy: its first Map to vJoy, else its
/// Change Mode; a target of kind "" for a binding with actions that does neither; `None` for
/// an item with no actions.
fn item_target(
    port: &dyn ModulePairingPort,
    index: usize,
    mode: &str,
) -> Result<Option<ModeTarget>> {
    if let Some((target, kind, vinput)) = vjoy_maps(port, index)?.first().cloned() {
        // Map to vJoy treats keys as buttons.
        let kind = if kind == 1 { 3 } else { kind };
        return Ok(Some(ModeTarget {
            mode: mode.to_owned(),
            out_kind: kind_of_type(kind).to_owned(),
            vjoy_id: identifier_of(&target).unwrap_or(0),
            vjoy_input: vinput,
            word: String::new(),
        }));
    }
    if let Some(word) = port.item_change_mode(index) {
        return Ok(Some(ModeTarget {
            mode: mode.to_owned(),
            out_kind: OUT_MODE.to_owned(),
            vjoy_id: 0,
            vjoy_input: 0,
            word,
        }));
    }
    Ok(port.item_has_actions(index).then(|| ModeTarget {
        mode: mode.to_owned(),
        out_kind: String::new(),
        vjoy_id: 0,
        vjoy_input: 0,
        word: String::new(),
    }))
}

/// Every input of the device that sends to vJoy or changes the mode in any mode, in the
/// profile's order of first appearance.
fn wired_inputs(port: &dyn ModulePairingPort, guid: &str) -> Result<Vec<Wired>> {
    let items = port.items(guid)?;
    let mut wired: Vec<Wired> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Some(input_type) = item.input_type else {
            continue;
        };
        let Some(identifier) = identifier_of(&item.input_id) else {
            continue;
        };
        let Some(target) = item_target(port, index, &port.item_mode(index))? else {
            continue;
        };
        match wired
            .iter_mut()
            .find(|w| w.input_type == input_type && w.identifier == identifier)
        {
            Some(found) => found.targets.push(target),
            None => wired.push(Wired {
                input_type,
                identifier,
                targets: vec![target],
            }),
        }
    }
    // An input that sends nothing to vJoy in any mode isn't wired.
    wired.retain(|w| w.targets.iter().any(|t| !t.out_kind.is_empty()));
    Ok(wired)
}

/// The target that counts in a mode whose chain (nearest first) is `chain`: the nearest
/// mode with its own binding for the input decides, as at run time (wiring.rs `lookup`); a
/// binding that sends nothing (kind "") still replaces the parent's.
pub fn target_in<'a>(targets: &'a [ModeTarget], chain: &[String]) -> Option<&'a ModeTarget> {
    chain
        .iter()
        .find_map(|mode| targets.iter().find(|t| &t.mode == mode))
}

/// The card's usual vJoy (S157): the vJoy most of its top-mode rows send to; the lower
/// number on a tie, 0 when none sends.
pub fn usual_vjoy(rows: &[&[ModeTarget]], top_chain: &[String]) -> i64 {
    let mut counts: Vec<(i64, usize)> = Vec::new();
    for targets in rows {
        let Some(t) = target_in(targets, top_chain) else {
            continue;
        };
        if t.out_kind == OUT_MODE || t.vjoy_id == 0 {
            continue;
        }
        match counts.iter_mut().find(|(id, _)| *id == t.vjoy_id) {
            Some(entry) => entry.1 += 1,
            None => counts.push((t.vjoy_id, 1)),
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map_or(0, |(id, _)| id)
}

/// A chip's right half for a target (S155, S157).
fn partner_of(target: &ModeTarget, other: bool) -> String {
    let plain = match target.out_kind.as_str() {
        OUT_MODE => return target.word.clone(),
        "axis" => axis_short(target.vjoy_input),
        "hat" => format!("H{}", target.vjoy_input),
        _ => target.vjoy_input.to_string(),
    };
    if other {
        format!("v{} {plain}", target.vjoy_id)
    } else {
        plain
    }
}

/// What the rows of one card need to know about the modes.
struct ModeView {
    /// The active mode's name.
    active: String,
    /// The active mode and its parents, nearest first.
    chain: Vec<String>,
    /// The card's usual vJoy.
    usual: i64,
}

fn mode_view(port: &dyn ModulePairingPort, wired: &[Wired]) -> ModeView {
    let active = port.active_mode();
    let chain = port.mode_chain(&active);
    // The top mode: the end of the active mode's chain (Run in a Run / Power / Extra profile).
    let top = chain.last().cloned().unwrap_or_default();
    let top_chain = port.mode_chain(&top);
    let all: Vec<&[ModeTarget]> = wired.iter().map(|w| w.targets.as_slice()).collect();
    ModeView {
        usual: usual_vjoy(&all, &top_chain),
        active,
        chain,
    }
}

/// One row of an input, as the active mode has it.
fn pair_row(
    port: &dyn ModulePairingPort,
    wired: &Wired,
    label: String,
    view: &ModeView,
    want_kind: Option<&str>,
) -> Result<PairRow> {
    let active = target_in(&wired.targets, &view.chain)
        .filter(|t| want_kind.is_none_or(|k| t.out_kind == k));
    let mut row = PairRow {
        identifier: wired.identifier,
        label,
        vjoy_id: 0,
        vjoy_input: 0,
        vjoy_label: format!("{DIMMED_PREFIX}{}", view.active),
        vjoy_guid: String::new(),
        dest_claimed: false,
        in_type: wired.input_type,
        out_kind: String::new(),
        out_vjoy: 0,
        partner: "\u{2014}".to_owned(),
        other_vjoy: false,
        dimmed: true,
        targets: wired.targets.clone(),
    };
    let Some(target) = active.filter(|t| !t.out_kind.is_empty()) else {
        return Ok(row);
    };
    row.dimmed = false;
    row.out_kind.clone_from(&target.out_kind);
    if target.out_kind == OUT_MODE {
        row.vjoy_label.clone_from(&target.word);
        row.partner.clone_from(&target.word);
        row.dest_claimed = true;
        return Ok(row);
    }
    let (vjoy_id, vinput) = (target.vjoy_id, target.vjoy_input);
    let kind = match target.out_kind.as_str() {
        "axis" => 2,
        "hat" => 4,
        _ => 3,
    };
    let dest = dest_for_vjoy(port, vjoy_id);
    let dest_kind = kind_of_type(kind);
    let dest_claimed = claim_allows(&dest.claim, dest_kind, vinput).unwrap_or(false);
    let dest_custom = claim_friendly(port, &dest.claim, dest_kind, vinput);
    // The output's own name when it has one; otherwise the shared short label, which
    // also says "(not claimed)".
    row.vjoy_label = if dest_claimed && !dest_custom.is_empty() {
        dest_custom
    } else {
        let short =
            vjoy_dest_short(port, vjoy_id, kind, vinput).map_err(|r| raised(r.class, &r.text))?;
        if kind == 4 {
            // The hats row reads "vJoy 3 Hat 1" (picture 12); other screens keep "H1".
            short.replacen(&format!(" H{vinput}"), &format!(" Hat {vinput}"), 1)
        } else {
            short
        }
    };
    row.vjoy_guid = if dest.guid.is_empty() {
        port.vjoy_guid(vjoy_id)
    } else {
        dest.guid
    };
    row.vjoy_id = vjoy_id;
    row.vjoy_input = vinput;
    row.dest_claimed = dest_claimed;
    row.out_vjoy = vjoy_id;
    row.other_vjoy = view.usual != 0 && vjoy_id != view.usual;
    row.partner = partner_of(target, row.other_vjoy);
    Ok(row)
}

/// The source module's claim and which of its inputs of a kind may be listed (`None`: all;
/// OSC and the Logical Device need no claim, 03 S90b).
fn allowed_inputs(src_claim: &Json, guid: &str, input_type: i64) -> Option<Vec<i128>> {
    if always_forwarded().contains(&guid_key(guid)) {
        None
    } else {
        Some(ids(src_claim, kind_of_type(input_type)))
    }
}

/// `_module_pair_rows(guid, device_name, input_type)`: the wired inputs of one kind of a
/// source module, one row per input, in the profile's order. Each row shows its target in the
/// active mode (03 S154; inherited from the parent mode when the mode has none); an input that
/// sends to vJoy only in other modes keeps its row, dimmed; a Change Mode gets its own row
/// (S155).
pub fn module_pair_rows(
    port: &dyn ModulePairingPort,
    guid: &str,
    name: &str,
    input_type: i64,
) -> Result<Vec<PairRow>> {
    let src_claim = claim_of(port.store_read(name, guid).as_ref());
    let allowed = allowed_inputs(&src_claim, guid, input_type);
    if allowed.as_ref().is_some_and(Vec::is_empty) {
        return Ok(Vec::new());
    }
    let src_kind = port.device_kind(guid, name);
    let wired = wired_inputs(port, guid)?;
    let view = mode_view(port, &wired);
    let mut rows = Vec::new();
    for input in &wired {
        if input.input_type != input_type
            || allowed
                .as_ref()
                .is_some_and(|a| !a.contains(&i128::from(input.identifier)))
        {
            continue;
        }
        let label = src_label(port, input_type, input.identifier, &src_claim, &src_kind);
        rows.push(pair_row(port, input, label, &view, None)?);
    }
    Ok(rows)
}

/// The axis rows an input of another kind adds (03 S157): every button or hat that sends to
/// a vJoy axis in any mode gets a full axis row, lit only while the active mode sends it to
/// an axis ("B7 → vJoy 3 S2"), dimmed "— in <mode>" otherwise.
pub fn cross_axis_rows(
    port: &dyn ModulePairingPort,
    guid: &str,
    name: &str,
) -> Result<Vec<PairRow>> {
    let src_claim = claim_of(port.store_read(name, guid).as_ref());
    let src_kind = port.device_kind(guid, name);
    let wired = wired_inputs(port, guid)?;
    let view = mode_view(port, &wired);
    let mut rows = Vec::new();
    for input in &wired {
        if input.input_type == 2 || !input.targets.iter().any(|t| t.out_kind == "axis") {
            continue;
        }
        let allowed = allowed_inputs(&src_claim, guid, input.input_type);
        if allowed
            .as_ref()
            .is_some_and(|a| !a.contains(&i128::from(input.identifier)))
        {
            continue;
        }
        let own = src_label(
            port,
            input.input_type,
            input.identifier,
            &src_claim,
            &src_kind,
        );
        // A button's plain number reads "B7" beside the axis names.
        let label = if own == input.identifier.to_string() {
            format!("B{own}")
        } else {
            own
        };
        rows.push(pair_row(port, input, label, &view, Some("axis"))?);
    }
    Ok(rows)
}

/// Every vJoy number the device's inputs send to, in any mode (what the card's live values
/// poll).
pub fn sent_vjoys(port: &dyn ModulePairingPort, guid: &str) -> Result<Vec<i64>> {
    let mut found: Vec<i64> = Vec::new();
    for input in wired_inputs(port, guid)? {
        for t in input.targets {
            if t.out_kind != OUT_MODE && t.vjoy_id != 0 && !found.contains(&t.vjoy_id) {
                found.push(t.vjoy_id);
            }
        }
    }
    Ok(found)
}

/// `_shown_title(device_name, guid)`: the user's name for the device, else the module file's.
fn shown_title(port: &dyn ModulePairingPort, name: &str, guid: &str) -> String {
    let doc = port.store_read(name, guid);
    let raw = crate::pytext::strip(&text_of(doc.as_ref().and_then(|d| d.get("device")))).to_owned();
    let title = if raw.is_empty() {
        crate::pytext::strip(name).to_owned()
    } else {
        raw
    };
    let slug = port.home_key(&port.device_kind(guid, ""));
    let key = if slug.is_empty() {
        guid.to_owned()
    } else {
        slug
    };
    if key.is_empty() {
        title
    } else {
        port.display_name(&key, &title)
    }
}

/// `module_pairing.device_rows()`: the source modules that have vJoy wires, in the order they
/// are found.
pub fn device_rows(port: &dyn ModulePairingPort) -> Result<Vec<PairDevice>> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut roster: Vec<(String, String)> = Vec::new();
    let devices = port
        .physical_devices()
        .into_iter()
        .chain(port.input_devices());
    for (guid, name) in devices {
        if name.to_lowercase().starts_with("vjoy") {
            continue;
        }
        let key = guid_key(&guid);
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        roster.push((guid, name));
    }
    if let Some(ids) = port.profile_devices() {
        for device_id in ids {
            let key = guid_key(&device_id);
            if key.is_empty() || seen.contains(&key) {
                continue;
            }
            let items = port.items(&device_id)?;
            let mut any = false;
            for index in 0..items.len() {
                if !vjoy_maps(port, index)?.is_empty() {
                    any = true;
                    break;
                }
            }
            if !any {
                continue;
            }
            // A built-in (OSC, the Logical Device) by its fixed name: DILL knows only
            // hardware, and the file is found by that name.
            let kind = port.device_kind(&device_id, "");
            let name = if port.is_internal_kind(&kind) {
                port.kind_display_name(&kind)
            } else {
                device_name(port, &device_id)
            };
            seen.insert(key);
            roster.push((device_id, name));
        }
    }
    let forwarded = always_forwarded();
    let mut rows = Vec::new();
    for (guid, raw_name) in roster {
        // OSC and the Logical Device need no module file (03 S90b; gap 33).
        if !forwarded.contains(&guid_key(&guid)) && !port.store_exists(&raw_name, &guid) {
            continue;
        }
        let items = port.items(&guid)?;
        let mut dest_ids: Vec<i64> = Vec::new();
        for index in 0..items.len() {
            for (target, _kind, _control) in vjoy_maps(port, index)? {
                dest_ids.push(identifier_of(&target).unwrap_or(0));
            }
        }
        dest_ids.sort_unstable();
        dest_ids.dedup();
        if dest_ids.is_empty() {
            continue;
        }
        let dests: Vec<Dest> = dest_ids.iter().map(|id| dest_for_vjoy(port, *id)).collect();
        let dest_empty = dests.iter().all(|d| {
            ["button", "axis", "hat"]
                .iter()
                .all(|kind| ids(&d.claim, kind).is_empty())
        });
        rows.push(PairDevice {
            name: shown_title(port, &raw_name, &guid),
            device_name: raw_name,
            pair_label: dests
                .iter()
                .map(|d| d.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
            guid,
            dest_empty,
        });
    }
    Ok(rows)
}

/// `viewer_devices._pair_label(items)`: the outputs a device's inputs are wired to; Xbox pads
/// are Xbox pads, not vJoy devices.
fn pair_label(port: &dyn ModulePairingPort, count: usize) -> Result<String> {
    let mut vjoy: Vec<i64> = Vec::new();
    let mut xbox: Vec<i64> = Vec::new();
    for index in 0..count {
        let refs = port.item_refs(index)?;
        for (target, kind, _) in maps_of(&refs).map_err(|r| raised(r.class, &r.text))? {
            let id = identifier_of(&target).unwrap_or(0);
            if kind.is_none() {
                xbox.push(id);
            } else {
                vjoy.push(id);
            }
        }
    }
    vjoy.sort_unstable();
    vjoy.dedup();
    xbox.sort_unstable();
    xbox.dedup();
    let mut labels: Vec<String> = vjoy.iter().map(|v| format!("vJoy Device {v}")).collect();
    labels.extend(xbox.iter().map(|p| format!("Xbox 360 {p}")));
    Ok(labels.join(", "))
}

/// The ids of every device that is there now: the driver's lists and the built-in inputs.
fn connected_keys(port: &dyn ModulePairingPort) -> HashSet<String> {
    let mut connected: HashSet<String> = HashSet::new();
    for list in [
        port.joystick_devices(),
        port.physical_devices(),
        port.input_devices(),
        port.internal_inputs(),
    ] {
        for (guid, _) in list {
            let key = guid_key(&guid);
            if !key.is_empty() {
                connected.insert(key);
            }
        }
    }
    connected
}

/// Whether any input of the device `guid` has a wire to an output.
fn has_wires(port: &dyn ModulePairingPort, guid: &str) -> Result<(usize, bool)> {
    let items = port.items(guid)?;
    for index in 0..items.len() {
        let refs = port.item_refs(index)?;
        if !maps_of(&refs)
            .map_err(|r| raised(r.class, &r.text))?
            .is_empty()
        {
            return Ok((items.len(), true));
        }
    }
    Ok((items.len(), false))
}

/// `viewer_devices.device_rows()` for the devices that are there now (the vJoy Viewer's rule,
/// 03 S122): the Device Mapping Editor's list adds the others through [`device_map_rows`].
pub fn viewer_device_rows(port: &dyn ModulePairingPort) -> Result<Vec<ViewerDevice>> {
    let connected = connected_keys(port);
    let internal = port.internal_inputs();
    let mut rows = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if let Some(ids) = port.profile_devices() {
        for guid in ids {
            let (count, any) = has_wires(port, &guid)?;
            if !any {
                continue;
            }
            let key = guid_key(&guid);
            if !connected.contains(&key) {
                continue;
            }
            let label = pair_label(port, count)?;
            rows.push(ViewerDevice {
                name: port.device_name(&guid),
                pair_label: label,
                mapped: true,
                connected: true,
                guid,
            });
            seen.insert(key);
        }
    }
    for (guid, name) in port.physical_devices() {
        if name.to_lowercase().starts_with("vjoy") {
            continue;
        }
        let key = guid_key(&guid);
        if key.is_empty() || !connected.contains(&key) || seen.contains(&key) {
            continue;
        }
        rows.push(ViewerDevice {
            name: if guid.is_empty() {
                name
            } else {
                port.device_name(&guid)
            },
            pair_label: String::new(),
            mapped: false,
            connected: true,
            guid,
        });
        seen.insert(key);
    }
    // The internal inputs (03 S90b), by name: Keyboard, Logical Device, OSC.
    let mut extras = internal;
    extras.sort_by(|a, b| a.1.cmp(&b.1));
    for (guid, label) in extras {
        let key = guid_key(&guid);
        if seen.contains(&key) {
            continue;
        }
        rows.push(ViewerDevice {
            guid,
            name: label,
            pair_label: String::new(),
            mapped: false,
            connected: true,
        });
        seen.insert(key);
    }
    Ok(rows)
}

/// The Device Mapping Editor's list (07 S5): the devices that are there now, as
/// [`viewer_device_rows`] has them, then every other device that has a module (03 S150), by
/// the order of its folders. The vJoy Viewer keeps [`viewer_device_rows`].
pub fn device_map_rows(port: &dyn ModulePairingPort) -> Result<Vec<ViewerDevice>> {
    let mut rows = viewer_device_rows(port)?;
    let mut seen: HashSet<String> = rows.iter().map(|r| guid_key(&r.guid)).collect();
    let connected = connected_keys(port);
    for (guid, name) in port.module_devices() {
        let key = guid_key(&guid);
        // A device known by its name only ("name:...") can't be told from another.
        if key.is_empty()
            || key.starts_with("name:")
            || connected.contains(&key)
            || seen.contains(&key)
            || !port.device_kind(&guid, &name).is_empty()
        {
            continue;
        }
        let (count, mapped) = has_wires(port, &guid)?;
        rows.push(ViewerDevice {
            pair_label: if mapped {
                pair_label(port, count)?
            } else {
                String::new()
            },
            mapped,
            connected: false,
            name,
            guid,
        });
        seen.insert(key);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests;
