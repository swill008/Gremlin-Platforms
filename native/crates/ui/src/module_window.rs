// SPDX-License-Identifier: GPL-3.0-only

//! Home's status cards (03 S34-S90, 01 S143): the rules of `ModuleListModel` in
//! `gremlin/ui/module_model.py` that need no Qt, no hardware and no module file. The saved
//! card layout (hidden cards, order, stacks, sizes, split, compact view), its Undo / Redo
//! steps, which card shows, the target text of each card, the can't-send line and tip, and
//! the card status. Moved from `module_model.py`, names kept (`merged_order` is
//! `_merged_order`, `Home::stack_selected` is `ModuleListModel._stack_selected`).
//!
//! No Qt. What stays behind the backend (Python until the model is ported): reading and
//! writing the layout options ([`Status`]: `config.Configuration` under display/status and
//! `window_placement`'s Home divider), the Logical Device picture and a device image kept
//! for Undo, the module files (through the closure of [`renamed_cards`]), the profile's wires
//! and can't-send bindings, hardware and vJoy checks, the card rows' own reload, the
//! joystick polling, and the module file watch (`ModuleFileWatch.mapParts` stats the file, so
//! it stays with the store reads; [`map_parts`] is its text rule).
//!
//! Python's slots call `self._reload()`, `panesChanged.emit()` and the like in the middle of a
//! slot. Here a slot records [`Effect`]s in order in [`Home::take_effects`]; the model runs
//! them in that order when the slot returns (the rows are replaced at a reload, so a slot
//! never relies on rows replaced inside itself).

use std::collections::{BTreeMap, BTreeSet};

use gremlin_core::action_write::PyInt;
use gremlin_core::modules;
use gremlin_core::pyjson::{self, Style};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

/// The `display` / `status` option names (`_CFG_*`).
pub const CFG_HIDDEN: &str = "hidden-slugs";
pub const CFG_ORDER: &str = "card-order";
pub const CFG_SHOW_STUBS: &str = "show-stubs";
pub const CFG_SPLIT: &str = "split-mode";
pub const CFG_COMPACT: &str = "compact-view";
/// The Home band's Show disconnected tick box (03 S81, S96; on by default).
pub const CFG_SHOW_DISCONNECTED: &str = "show-disconnected";
pub const CFG_SPLIT_RATIO: &str = "split-ratio";
pub const CFG_STACKS: &str = "card-stacks";
pub const CFG_SIZES: &str = "card-sizes";
pub const CFG_KEPT_STUBS: &str = "kept-stubs";

/// The window Module Setup's imports (and their Undo) belong to.
pub const IMPORT_WINDOW: &str = "Configure Module";
/// Module Setup's edit (`HardwareProfile.beginEditFor(name, "setup")`).
pub const SETUP_EDIT: &str = "setup";
/// Home's Undo / Redo depth.
pub const HOME_STEPS: usize = 50;
/// The options one Home step keeps and puts back.
pub const HOME_LAYOUT_KEYS: [&str; 6] = [
    CFG_ORDER,
    CFG_STACKS,
    CFG_SIZES,
    CFG_COMPACT,
    CFG_SPLIT,
    CFG_SHOW_DISCONNECTED,
];

pub const DAMAGED_STATUS: &str = "This module file is damaged, so its inputs are blocked.";
/// The status of a card whose device is not plugged in (03 S96); the card's tag says it.
pub const NOT_CONNECTED_STATUS: &str = "Not connected";
/// A card's can't-send tip lists this many bindings, then "... and n more".
pub const CANT_SEND_TIP_LIMIT: usize = 10;
/// Pictures Import Image takes as they are; anything else is saved as `.jpg`.
pub const PHOTO_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".bmp"];

/// Where an OSC input's friendly name is kept in OSC's claim (`osc_friendly_key`).
pub fn osc_friendly_key(uid: &str) -> String {
    format!("osc:{uid}")
}

/// The extension Import Image saves a picture as (`import_photo`): the picked file's own
/// when it is one of [`PHOTO_EXT`], else `.jpg`. `suffix` is `Path.suffix` as written.
pub fn photo_ext(suffix: &str) -> String {
    let lower = pytext::lower(suffix);
    if PHOTO_EXT.contains(&lower.as_str()) {
        lower
    } else {
        ".jpg".to_string()
    }
}

/// The file a picture is saved as: `photo<ext>`.
#[cfg(test)]
pub fn photo_name(suffix: &str) -> String {
    format!("photo{}", photo_ext(suffix))
}

/// An input card takes Add / Change / Remove Image (`_takes_image`).
pub fn takes_image(row: &Card) -> bool {
    row.direction == "source" && row.slug != "logical"
}

/// The Device Mapping Editor's keys of a module file's map (`_MAP_KEYS`).
pub const MAP_KEYS: [&str; 1] = ["nodes"];

/// `map_parts`: the map parts of the module file's document as one string, "" when the file is
/// missing, damaged or empty. `json.dumps({"nodes": doc.get("nodes")}, sort_keys=True)`.
pub fn map_parts(doc: Option<&Value>) -> String {
    let Some(doc) = doc else {
        return String::new();
    };
    if !truthy(doc) {
        return String::new();
    }
    let mut parts = Map::new();
    for key in MAP_KEYS {
        parts.insert(
            key.to_string(),
            doc.get(key).cloned().unwrap_or(Value::Null),
        );
    }
    pyjson::dumps(&Value::Object(parts), &Style::DEFAULT.sorted())
}

/// The stored defaults of a card's page Appearance (`_DEFAULT_VIEW`).
pub fn default_view() -> Value {
    json!({
        "layout": "pads_meters_grid",
        "padAX": 1,
        "padAY": 2,
        "padBX": 4,
        "padBY": 5,
        "showPads": true,
        "showHats": true,
        "showMeters": true,
        "meterStyle": "vertical",
        "meterWidth": 22,
        "meters": [],
        "buttonSize": "medium",
        "buttonColumns": 12,
        "buttonWidth": 64,
        "colorLive": "",
        "colorMeter": "",
        "colorPress": "",
        "colorScreen": "#00000000",
        "screenImage": "",
    })
}

// ---- Python's own small rules -------------------------------------------------------------

/// Python truthiness of a JSON value.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `str(value or "")` for an option's value.
fn text_or_empty(value: &Value) -> String {
    if !truthy(value) {
        return String::new();
    }
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(_) => "True".to_string(),
        other => other.to_string(),
    }
}

/// `text.split()`.
fn py_split(text: &str) -> Vec<&str> {
    text.split(pytext::is_space)
        .filter(|part| !part.is_empty())
        .collect()
}

/// `" ".join(text.split())`.
fn squeeze(text: &str) -> String {
    py_split(text).join(" ")
}

/// Python `int(text)` for a str, of any size (the core reader): white space around, a sign,
/// digits of any script with single underscores between them. `None` where Python raises
/// `ValueError`.
pub fn py_int(text: &str) -> Option<PyInt> {
    PyInt::parse(text)
}

/// `n > 0` for a Python int of any size.
fn positive(n: &PyInt) -> bool {
    let text = n.text();
    !text.starts_with('-') && text != "0"
}

/// A card's size as saved: width and height, Python ints of any size.
pub type Dim = (PyInt, PyInt);

/// A size from two small ints (a clamped size, the tests).
pub fn dim(w: i64, h: i64) -> Dim {
    (PyInt::from_i64(w), PyInt::from_i64(h))
}

// ---- The saved option strings -------------------------------------------------------------

/// A comma separated list as a set (`_hidden_slugs`, `_kept_stubs`).
pub fn slug_set(raw: &str) -> BTreeSet<String> {
    slug_list(raw).into_iter().collect()
}

/// A comma separated list in order (`_order_slugs`).
pub fn slug_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(pytext::strip)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// The set as it is saved: sorted, comma separated.
pub fn pack_slug_set(slugs: &BTreeSet<String>) -> String {
    slugs.iter().cloned().collect::<Vec<_>>().join(",")
}

/// Whether a device's card shows (`_show_unconfigured`). A kept card whose device has a
/// module again goes into `released`.
pub fn show_unconfigured(
    slug: &str,
    saved: bool,
    show_stubs: bool,
    kept: &BTreeSet<String>,
    released: &mut BTreeSet<String>,
) -> bool {
    if saved {
        if kept.contains(slug) {
            released.insert(slug.to_string());
        }
        return true;
    }
    show_stubs || kept.contains(slug)
}

/// The card order to save (`_merged_order`): the showing cards in their given order, each
/// saved card that is not showing kept in its saved place, new showing cards last.
pub fn merged_order(saved: &[String], showing: &[String]) -> Vec<String> {
    let here: BTreeSet<&String> = showing.iter().collect();
    let mut queue = showing.iter();
    let mut out: Vec<String> = Vec::new();
    let mut seen: BTreeSet<&String> = BTreeSet::new();
    for slug in saved {
        if !seen.insert(slug) {
            continue;
        }
        if !here.contains(slug) {
            out.push(slug.clone());
            continue;
        }
        // Never empty here: the saved list holds each showing card once at most.
        out.push(queue.next().unwrap_or(slug).clone());
    }
    out.extend(queue.cloned());
    out
}

/// A card's key in the order after its stick was renamed (`_renamed_into_order`).
pub fn renamed_into_order(order: &[String], renamed: &[(String, String)]) -> Vec<String> {
    order
        .iter()
        .map(|slug| {
            renamed
                .iter()
                .find(|(old, _)| old == slug)
                .map_or_else(|| slug.clone(), |(_, new)| new.clone())
        })
        .collect()
}

/// The card sizes, in the order they are saved (a Python dict's insertion order).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sizes(pub Vec<(String, Dim)>);

impl Sizes {
    pub fn get(&self, slug: &str) -> Option<Dim> {
        self.0
            .iter()
            .find(|(s, _)| s == slug)
            .map(|(_, d)| d.clone())
    }
    /// `sizes[slug] = dim`: an existing key keeps its place.
    pub fn set(&mut self, slug: &str, dim: Dim) {
        match self.0.iter_mut().find(|(s, _)| s == slug) {
            Some(entry) => entry.1 = dim,
            None => self.0.push((slug.to_string(), dim)),
        }
    }
    pub fn remove(&mut self, slug: &str) {
        self.0.retain(|(s, _)| s != slug);
    }
    /// Dict equality: the same pairs in any order.
    pub fn same_as(&self, other: &Sizes) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(s, d)| other.get(s).as_ref() == Some(d))
    }
}

/// `_sizes`: "slug=WxH,..." as the sizes; a part that does not read is skipped.
pub fn parse_sizes(raw: &str) -> Sizes {
    let mut out = Sizes::default();
    for part in raw.split(',') {
        let part = pytext::strip(part);
        if !part.contains('=') || !part.contains('x') {
            continue;
        }
        let Some((slug, dim)) = part.split_once('=') else {
            continue;
        };
        let dim = pytext::lower(dim);
        let Some((w, h)) = dim.split_once('x') else {
            continue;
        };
        let (Some(w), Some(h)) = (py_int(w), py_int(h)) else {
            continue;
        };
        let slug = pytext::strip(slug);
        if !slug.is_empty() && positive(&w) && positive(&h) {
            out.set(slug, (w, h));
        }
    }
    out
}

/// `_set_sizes`: the sizes as they are saved.
pub fn pack_sizes(sizes: &Sizes) -> String {
    sizes
        .0
        .iter()
        .map(|(slug, (w, h))| format!("{slug}={}x{}", w.text(), h.text()))
        .collect::<Vec<_>>()
        .join(",")
}

/// `_clamp_size`: a card's size kept within what Home can draw.
pub fn clamp_size(w: i64, h: i64) -> (i64, i64) {
    (w.clamp(220, 1080), h.clamp(140, 780))
}

fn stack_groups(raw: &str) -> Vec<Vec<String>> {
    raw.split('|')
        .map(|part| {
            part.split('+')
                .map(pytext::strip)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// `_saved_stacks`: every saved stack of two or more.
pub fn saved_stacks(raw: &str) -> Vec<Vec<String>> {
    stack_groups(raw)
        .into_iter()
        .filter(|group| group.len() > 1)
        .collect()
}

/// `_set_stacks`: the stacks as saved.
pub fn pack_stacks(groups: &[Vec<String>]) -> String {
    groups
        .iter()
        .filter(|g| g.len() > 1)
        .map(|g| g.join("+"))
        .collect::<Vec<_>>()
        .join("|")
}

/// Each renamed stick's old card key and its new one (`_renamed_cards`), in the order the
/// cards were found. `old_key_of(guid)` is the card key the stick's module folder was saved
/// under: `None` where Python skipped the card (no folder, or a read that raised).
pub fn renamed_cards(
    order: &[String],
    rows: &[Card],
    hidden: &BTreeSet<String>,
    old_key_of: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let showing: BTreeSet<&str> = rows.iter().map(|r| r.slug.as_str()).collect();
    let mut out: Vec<(String, String)> = Vec::new();
    for row in rows {
        if row.direction != "source" || row.tab != "physical" || order.contains(&row.slug) {
            continue;
        }
        if row.guid.is_empty() {
            continue;
        }
        let Some(old) = old_key_of(&row.guid) else {
            continue;
        };
        if old.is_empty() || old == row.slug || !order.contains(&old) {
            continue;
        }
        if showing.contains(old.as_str())
            || hidden.contains(&old)
            || out.iter().any(|(o, _)| *o == old)
        {
            continue;
        }
        out.push((old, row.slug.clone()));
    }
    out
}

/// What `_carry_renamed_layout` writes: the new sizes and the new stacks, each only when
/// something moved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Carried {
    pub sizes: Option<String>,
    pub stacks: Option<String>,
}

/// `_carry_renamed_layout`: a renamed stick keeps its old card's size and stack.
pub fn carry_renamed_layout(
    renamed: &[(String, String)],
    sizes_raw: &str,
    stacks_raw: &str,
) -> Carried {
    if renamed.is_empty() {
        return Carried::default();
    }
    let rename = |slug: &str| -> String {
        renamed
            .iter()
            .find(|(old, _)| old == slug)
            .map_or_else(|| slug.to_string(), |(_, new)| new.clone())
    };
    let sizes = parse_sizes(sizes_raw);
    let mut moved = Sizes::default();
    for (slug, dim) in &sizes.0 {
        moved.set(&rename(slug), dim.clone());
    }
    for (old, new) in renamed {
        if let (Some(_), Some(kept)) = (sizes.get(old), sizes.get(new)) {
            moved.set(new, kept);
        }
    }
    let mut out = Carried::default();
    if !moved.same_as(&sizes) {
        out.sizes = Some(pack_sizes(&moved));
    }
    let groups: Vec<Vec<String>> = stack_groups(stacks_raw)
        .into_iter()
        .filter(|g| !g.is_empty())
        .collect();
    let carried: Vec<Vec<String>> = groups
        .iter()
        .map(|g| g.iter().map(|s| rename(s)).collect())
        .collect();
    if carried != groups {
        out.stacks = Some(
            carried
                .iter()
                .map(|g| g.join("+"))
                .collect::<Vec<_>>()
                .join("|"),
        );
    }
    out
}

// ---- Cards ----------------------------------------------------------------------------------

/// One Home card (`ModuleRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub slug: String,
    /// The shown name: the user's name for the device, else `raw_name`.
    pub name: String,
    /// Names the module file.
    pub raw_name: String,
    pub name_key: String,
    pub guid: String,
    pub direction: String,
    pub status: String,
    pub damaged: String,
    pub bus: String,
    pub buttons: i64,
    pub axes: i64,
    pub hats: i64,
    pub photo: String,
    pub is_stub: bool,
    pub is_module: bool,
    pub tab: String,
    pub target: String,
    pub vid: String,
    pub pid: String,
    pub last_friendly: String,
    pub last_hardware: String,
    pub vjoy_id: i64,
    pub cant_send_count: i64,
    pub cant_send_tip: String,
    /// A vJoy card's own state (03 S159): "unclaimed", "no-module", "none-yet" or "".
    pub vjoy_state: String,
    /// "unclaimed": how many outputs are used but not claimed; "no-module": how many bindings send.
    pub vjoy_count: i64,
    pub vjoy_tip: String,
    pub has_image: bool,
    /// False for the card of a device seen before that is not plugged in (03 S96).
    pub connected: bool,
}

impl Default for Card {
    fn default() -> Self {
        Self {
            slug: String::new(),
            name: String::new(),
            raw_name: String::new(),
            name_key: String::new(),
            guid: String::new(),
            direction: "source".into(),
            status: "Stub".into(),
            damaged: String::new(),
            bus: "DirectInput".into(),
            buttons: 0,
            axes: 0,
            hats: 0,
            photo: String::new(),
            is_stub: true,
            is_module: false,
            tab: "physical".into(),
            target: String::new(),
            vid: String::new(),
            pid: String::new(),
            last_friendly: String::new(),
            last_hardware: String::new(),
            vjoy_id: 0,
            cant_send_count: 0,
            cant_send_tip: String::new(),
            vjoy_state: String::new(),
            vjoy_count: 0,
            vjoy_tip: String::new(),
            has_image: false,
            connected: true,
        }
    }
}

impl Card {
    /// `_raw`: the device name as its module file and vJoy number know it.
    pub fn raw(&self) -> &str {
        if self.raw_name.is_empty() {
            &self.name
        } else {
            &self.raw_name
        }
    }
}

/// A profile wire: (source guid key, "vjoy" or "xbox", vJoy id or pad).
pub type Wire = (String, String, i64);

/// The names bound to each source guid and each destination key.
pub type Bound = BTreeMap<String, Vec<String>>;

/// `collect_bound_names`: the profile's wires as unique device names per source guid and
/// destination key (`xbox`, `vjoy:<id>`).
pub fn collect_bound_names(
    source_guid_to_name: &BTreeMap<String, String>,
    dest_vjoy_to_name: &BTreeMap<i64, String>,
    xbox_name: &str,
    maps: &[Wire],
) -> (Bound, Bound) {
    let mut src_bound = Bound::new();
    let mut dest_bound = Bound::new();
    fn add(bucket: &mut Bound, key: &str, value: &str) {
        if key.is_empty() || value.is_empty() {
            return;
        }
        let items = bucket.entry(key.to_string()).or_default();
        if !items.iter().any(|v| v == value) {
            items.push(value.to_string());
        }
    }
    for (guid, kind, dest_id) in maps {
        let src_name = source_guid_to_name.get(guid).map_or("", String::as_str);
        let (dest_name, dest_key) = if kind == "xbox" {
            let name = if xbox_name.is_empty() {
                "Xbox 360 Controller"
            } else {
                xbox_name
            };
            (name.to_string(), "xbox".to_string())
        } else {
            (
                dest_vjoy_to_name
                    .get(dest_id)
                    .cloned()
                    .unwrap_or_else(|| format!("vJoy {dest_id}")),
                format!("vjoy:{dest_id}"),
            )
        };
        add(&mut src_bound, guid, &dest_name);
        add(&mut dest_bound, &dest_key, src_name);
    }
    (src_bound, dest_bound)
}

/// `apply_bound_targets`: sets each card's `target` text from the profile's wires.
pub fn apply_bound_targets(rows: &mut [Card], maps: &[Wire]) {
    let mut guid_to_name: BTreeMap<String, String> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.direction == "source") {
        guid_to_name.insert(modules::guid_key(&row.guid), row.name.clone());
    }
    let mut vjoy_to_name: BTreeMap<i64, String> = BTreeMap::new();
    let mut xbox_name = String::new();
    for row in rows.iter().filter(|r| r.direction == "dest") {
        let raw = row.raw();
        if row.tab == "xbox" || modules::is_gremlin_xbox_name(raw) {
            xbox_name = row.name.clone();
            continue;
        }
        let vjoy_id = i64::from(modules::vjoy_id_from_name(raw));
        if vjoy_id != 0 {
            vjoy_to_name.insert(vjoy_id, row.name.clone());
        }
    }
    let (src_bound, dest_bound) =
        collect_bound_names(&guid_to_name, &vjoy_to_name, &xbox_name, maps);
    let none: Vec<String> = Vec::new();
    for row in rows.iter_mut() {
        let raw = row.raw().to_string();
        let names: &Vec<String> = if row.direction == "source" {
            src_bound
                .get(&modules::guid_key(&row.guid))
                .unwrap_or(&none)
        } else if row.tab == "xbox" || modules::is_gremlin_xbox_name(&raw) {
            dest_bound.get("xbox").unwrap_or(&none)
        } else {
            let vjoy_id = i64::from(modules::vjoy_id_from_name(&raw));
            if vjoy_id != 0 {
                dest_bound.get(&format!("vjoy:{vjoy_id}")).unwrap_or(&none)
            } else {
                &none
            }
        };
        // Spaces kept in a module file's name ("EVO OT L  ") don't show.
        row.target = names
            .iter()
            .map(|n| squeeze(n))
            .collect::<Vec<_>>()
            .join(", ");
    }
}

/// A binding whose output cannot be sent (`gremlin.modules.output.cant_send_bindings`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CantSend {
    pub device_guid: String,
    pub input_label: String,
    pub mode: String,
    pub text: String,
}

/// `cant_send_line`: the card's red line, "" when every binding can be sent.
#[cfg(test)]
pub fn cant_send_line(count: i64) -> String {
    if count <= 0 {
        return String::new();
    }
    format!(
        "\u{26a0} {count} binding output{} not found",
        if count == 1 { "" } else { "s" }
    )
}

/// `cant_send_tip`: the first ten as "<input> (<mode>) -> <text>", then "... and n more".
pub fn cant_send_tip(items: &[CantSend]) -> String {
    let mut lines: Vec<String> = items
        .iter()
        .take(CANT_SEND_TIP_LIMIT)
        .map(|item| {
            format!(
                "{} ({}) \u{2192} {}",
                item.input_label, item.mode, item.text
            )
        })
        .collect();
    if items.len() > CANT_SEND_TIP_LIMIT {
        lines.push(format!(
            "\u{2026} and {} more",
            items.len() - CANT_SEND_TIP_LIMIT
        ));
    }
    lines.join("\n")
}

/// `apply_cant_send`: each card's count and tip from the profile's can't-send bindings, by
/// the binding's source device id. Returns the indexes of the cards that changed.
pub fn apply_cant_send(rows: &mut [Card], bindings: &[CantSend]) -> Vec<usize> {
    let mut groups: BTreeMap<String, Vec<CantSend>> = BTreeMap::new();
    for item in bindings {
        groups
            .entry(modules::guid_key(&item.device_guid))
            .or_default()
            .push(item.clone());
    }
    let mut changed = Vec::new();
    for (idx, row) in rows.iter_mut().enumerate() {
        let items: &[CantSend] = if row.direction == "source" {
            groups
                .get(&modules::guid_key(&row.guid))
                .map_or(&[][..], Vec::as_slice)
        } else {
            &[][..]
        };
        let count = items.len() as i64;
        let tip = cant_send_tip(items);
        if (count, &tip) != (row.cant_send_count, &row.cant_send_tip) {
            row.cant_send_count = count;
            row.cant_send_tip = tip;
            changed.push(idx);
        }
    }
    changed
}

/// What sends to one vJoy (03 S159): the bindings that send to it and the outputs they use
/// that its output module doesn't claim, each as a tooltip line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VJoyUse {
    pub vjoy_id: i64,
    /// How many bindings send to this vJoy.
    pub senders: usize,
    /// One line per used output the module doesn't claim ("Button 5 (sent by A, B)").
    pub unclaimed: Vec<String>,
}

/// `apply_vjoy_states` (03 S159, the vJoy counterpart of the source card's red line): a vJoy card
/// with an output module and used outputs it doesn't claim reads "unclaimed"; one with bindings
/// sending to it and no module reads "no-module"; one with neither reads "none-yet"; every
/// other card and a vJoy that is fine read "". Returns the indexes of the cards that changed.
pub fn apply_vjoy_states(rows: &mut [Card], uses: &[VJoyUse]) -> Vec<usize> {
    let mut changed = Vec::new();
    for (idx, row) in rows.iter_mut().enumerate() {
        let (state, count, tip) = if row.direction == "dest" && row.vjoy_id != 0 {
            let used = uses.iter().find(|u| u.vjoy_id == row.vjoy_id);
            let senders = used.map_or(0, |u| u.senders);
            if !row.is_module {
                if senders > 0 {
                    ("no-module", senders as i64, String::new())
                } else {
                    ("none-yet", 0, String::new())
                }
            } else if let Some(u) = used.filter(|u| !u.unclaimed.is_empty()) {
                (
                    "unclaimed",
                    u.unclaimed.len() as i64,
                    unclaimed_tip(&u.unclaimed),
                )
            } else {
                ("", 0, String::new())
            }
        } else {
            ("", 0, String::new())
        };
        if (state, count, &tip) != (row.vjoy_state.as_str(), row.vjoy_count, &row.vjoy_tip) {
            row.vjoy_state = state.to_string();
            row.vjoy_count = count;
            row.vjoy_tip = tip;
            changed.push(idx);
        }
    }
    changed
}

/// The first ten lines, then "... and n more" (as `cant_send_tip`).
pub fn unclaimed_tip(lines: &[String]) -> String {
    let mut out: Vec<String> = lines.iter().take(CANT_SEND_TIP_LIMIT).cloned().collect();
    if lines.len() > CANT_SEND_TIP_LIMIT {
        out.push(format!(
            "\u{2026} and {} more",
            lines.len() - CANT_SEND_TIP_LIMIT
        ));
    }
    out.join("\n")
}

/// `_card_status`: damaged, a vJoy another program holds (`in_use_elsewhere` is asked only
/// for a vJoy card, as Python asked), or what the card is.
pub fn card_status(row: &Card, in_use_elsewhere: &dyn Fn(i64) -> bool) -> String {
    if !row.damaged.is_empty() {
        return DAMAGED_STATUS.to_string();
    }
    if !row.connected {
        return NOT_CONNECTED_STATUS.to_string();
    }
    if row.direction == "dest" {
        if row.vjoy_id != 0 && in_use_elsewhere(row.vjoy_id) {
            return "In use by another program".to_string();
        }
        return "Virtual".to_string();
    }
    if row.is_module { "Connected" } else { "Stub" }.to_string()
}

/// `_set_claimed_counts`: a card with a module file shows its claimed counts.
pub fn set_claimed_counts(row: &mut Card, buttons: usize, axes: usize, hats: usize) {
    row.buttons = buttons as i64;
    row.axes = axes as i64;
    row.hats = hats as i64;
}

// ---- Home's layout and its steps -----------------------------------------------------------

/// What a slot asks the model to do, in Python's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// `self._reload()`.
    Reload,
    /// `self.panesChanged.emit()`.
    PanesChanged,
    /// `signal.configChanged.emit()`.
    ConfigChanged,
    /// `self.stepsChanged.emit()`.
    StepsChanged,
    /// `self._set_card_photo(slug)`.
    SetCardPhoto(String),
    /// `persist_log(line)`: the whole line.
    PersistLog(String),
    /// `dataChanged.emit(index(first), index(last), roles)` (role ids, `UserRole + n`).
    DataChanged {
        first: usize,
        last: usize,
        roles: Vec<i32>,
    },
    /// `beginResetModel()`.
    BeginReset,
    /// `endResetModel()`.
    EndReset,
    /// `focusChanged.emit()`.
    FocusChanged,
    /// `targetsChanged.emit()`.
    TargetsChanged,
    /// `namesChanged.emit()`.
    NamesChanged,
    /// `cantSendChanged.emit()`.
    CantSendChanged,
    /// `claimsChanged.emit()`.
    ClaimsChanged,
    /// `lastChanged.emit()`.
    LastChanged,
    /// `_dest_targets = {}` and `_source_claims = {}`: the backend drops its cached claims.
    ClearClaimCaches,
}

/// What Home reads and writes outside the rules (see the module note).
pub trait Status {
    /// `config.Configuration().value("display", "status", key)`.
    fn value(&self, key: &str) -> Value;
    /// `_write_status(key, value)`.
    fn write(&self, key: &str, value: Value);
    /// `window_placement.split_ratio("home", old)`.
    fn split_ratio(&self, old: f64) -> f64;
    /// `window_placement.save_split("home", ratio)`; `Err` where Python raised.
    fn save_split(&self, ratio: f64) -> Result<(), String>;
    /// `_logical_picture()`.
    fn logical_picture(&self) -> Value;
    /// `_image_state(name, guid)`.
    fn image_state(&self, device_name: &str, guid: &str) -> Value;
    /// `_put_logical_picture(saved)`; `Err(repr(exc))` for an `OSError`.
    fn put_logical_picture(&self, saved: &Value) -> Result<(), String>;
    /// `_put_image_state(saved)`; `Err(repr(exc))` for an `OSError`.
    fn put_image_state(&self, saved: &Value) -> Result<(), String>;
}

/// A `_home_step` block open in the model ([`Home::open_step`]); an inner block has no
/// `before` and records nothing.
#[derive(Debug, Default)]
pub struct OpenStep {
    label: String,
    picture: bool,
    image: Option<(String, String, String)>,
    before: Option<Map<String, Value>>,
}

/// One Undo step: its label, what Undo puts back and what Redo does.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub label: String,
    pub undo: Map<String, Value>,
    pub redo: Map<String, Value>,
}

/// The layout options as the model reads them (`_hidden_slugs` and the like).
pub fn hidden_slugs(st: &dyn Status) -> BTreeSet<String> {
    slug_set(&text_or_empty(&st.value(CFG_HIDDEN)))
}

pub fn kept_stubs(st: &dyn Status) -> BTreeSet<String> {
    slug_set(&text_or_empty(&st.value(CFG_KEPT_STUBS)))
}

pub fn order_slugs(st: &dyn Status) -> Vec<String> {
    slug_list(&text_or_empty(&st.value(CFG_ORDER)))
}

pub fn sizes(st: &dyn Status) -> Sizes {
    parse_sizes(&text_or_empty(&st.value(CFG_SIZES)))
}

pub fn show_stubs(st: &dyn Status) -> bool {
    truthy(&st.value(CFG_SHOW_STUBS))
}

/// Whether Home also shows a card for each device seen before that isn't plugged in. On
/// unless the user turned it off: a setting never written reads on (03 S96).
pub fn show_disconnected(st: &dyn Status) -> bool {
    match st.value(CFG_SHOW_DISCONNECTED) {
        Value::Null => true,
        other => truthy(&other),
    }
}

/// The three Home view settings as Home last showed them (gripe 18: Options changes them too,
/// and Home follows at once, 01 S44).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSnap {
    compact: bool,
    show_disconnected: bool,
    show_stubs: bool,
}

/// What Home does when the settings change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewFollow {
    /// Compact view or Show disconnected changed: the page re-reads them (its tick boxes, card
    /// sizes and spacing).
    pub panes: bool,
    /// Show disconnected or Show devices without a module changed: the card list is built again.
    pub reload: bool,
}

impl ViewSnap {
    /// The settings now.
    pub fn read(st: &dyn Status) -> Self {
        Self {
            compact: truthy(&st.value(CFG_COMPACT)),
            show_disconnected: show_disconnected(st),
            show_stubs: show_stubs(st),
        }
    }

    /// What changed since `self` (an unknown start follows nothing: the first reload reads it).
    pub fn follow(prev: Option<Self>, now: Self) -> ViewFollow {
        let Some(prev) = prev else {
            return ViewFollow {
                panes: false,
                reload: false,
            };
        };
        ViewFollow {
            panes: prev.compact != now.compact || prev.show_disconnected != now.show_disconnected,
            reload: prev.show_disconnected != now.show_disconnected
                || prev.show_stubs != now.show_stubs,
        }
    }
}

fn set_hidden(st: &dyn Status, slugs: &BTreeSet<String>) {
    st.write(CFG_HIDDEN, Value::String(pack_slug_set(slugs)));
}

/// `_set_kept_stubs`.
pub fn set_kept_stubs(st: &dyn Status, slugs: &BTreeSet<String>) {
    st.write(CFG_KEPT_STUBS, Value::String(pack_slug_set(slugs)));
}

/// `_remember_stub`.
pub fn remember_stub(st: &dyn Status, slug: &str) {
    if slug.is_empty() {
        return;
    }
    let mut kept = kept_stubs(st);
    if kept.contains(slug) {
        return;
    }
    kept.insert(slug.to_string());
    set_kept_stubs(st, &kept);
}

/// `_set_order`.
pub fn set_order(st: &dyn Status, slugs: &[String]) {
    st.write(CFG_ORDER, Value::String(slugs.join(",")));
}

fn set_sizes(st: &dyn Status, value: &Sizes) {
    st.write(CFG_SIZES, Value::String(pack_sizes(value)));
}

/// `reset_all_card_sizes`: back to the default size for every card.
pub fn reset_all_card_sizes(st: &dyn Status) -> Vec<Effect> {
    set_sizes(st, &Sizes::default());
    vec![Effect::ConfigChanged]
}

/// `_carry_renamed_layout`, read and written through the options.
pub fn carry_renamed(st: &dyn Status, renamed: &[(String, String)]) {
    if renamed.is_empty() {
        return;
    }
    let carried = carry_renamed_layout(
        renamed,
        &text_or_empty(&st.value(CFG_SIZES)),
        &text_or_empty(&st.value(CFG_STACKS)),
    );
    if let Some(packed) = carried.sizes {
        st.write(CFG_SIZES, Value::String(packed));
    }
    if let Some(packed) = carried.stacks {
        st.write(CFG_STACKS, Value::String(packed));
    }
}

fn csv_slugs(csv: &str) -> Vec<String> {
    csv.split(',')
        .map(pytext::strip)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn strings(list: &[String]) -> Value {
    Value::Array(list.iter().cloned().map(Value::String).collect())
}

fn value_strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .collect(),
        _ => Vec::new(),
    }
}

/// The status cards' layout rules (the part of `ModuleListModel` that holds the cards, the
/// focus, the hidden names and the Undo / Redo steps).
#[derive(Debug, Default)]
pub struct Home {
    /// The cards showing now (`_rows`); the model replaces them at each reload.
    pub rows: Vec<Card>,
    /// `_focus`.
    pub focus: String,
    /// `_hidden_names`: slug to the name a hidden card shows.
    pub hidden_names: BTreeMap<String, String>,
    undo_steps: Vec<Step>,
    redo_steps: Vec<Step>,
    step_depth: u32,
    divider_before: Option<Map<String, Value>>,
    steps_profile: Option<u64>,
    effects: Vec<Effect>,
    /// `_last`: each card's last input line, (friendly, hardware).
    last: BTreeMap<String, (String, String)>,
}

impl Home {
    pub fn new() -> Self {
        Self::default()
    }

    /// The effects recorded since the last call, in order.
    /// How many effects are recorded and not yet taken (where a notice comes among them).
    pub fn effect_count(&self) -> usize {
        self.effects.len()
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn fx(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    // -- hidden cards --

    /// `ignoreSlug`.
    pub fn ignore_slug(&mut self, st: &dyn Status, slug: &str) {
        let mut hidden = hidden_slugs(st);
        hidden.insert(slug.to_string());
        set_hidden(st, &hidden);
        if self.focus == slug {
            self.focus.clear();
        }
        self.fx(Effect::Reload);
    }

    /// `hideSelected`: the listed cards, one step.
    pub fn hide_selected(&mut self, st: &dyn Status, slugs_csv: &str) {
        let slugs: BTreeSet<String> = csv_slugs(slugs_csv).into_iter().collect();
        let hidden = hidden_slugs(st);
        let added: Vec<String> = slugs.difference(&hidden).cloned().collect();
        if added.is_empty() {
            return;
        }
        let all: BTreeSet<String> = hidden.union(&slugs).cloned().collect();
        set_hidden(st, &all);
        let mut undo = Map::new();
        undo.insert("show".into(), strings(&added));
        let mut redo = Map::new();
        redo.insert("hide".into(), strings(&added));
        self.add_step("Hide Selected Cards", undo, redo);
        if slugs.contains(&self.focus) {
            self.focus.clear();
        }
        self.fx(Effect::Reload);
        self.fx(Effect::PanesChanged);
    }

    /// `unignoreSlug`.
    pub fn unignore_slug(&mut self, st: &dyn Status, slug: &str) {
        let mut hidden = hidden_slugs(st);
        hidden.remove(slug);
        set_hidden(st, &hidden);
        self.fx(Effect::Reload);
    }

    /// `unignoreAll`.
    pub fn unignore_all(&mut self, st: &dyn Status) {
        if hidden_slugs(st).is_empty() {
            return;
        }
        set_hidden(st, &BTreeSet::new());
        self.fx(Effect::Reload);
    }

    /// `hiddenList`.
    pub fn hidden_list(&self, st: &dyn Status) -> Vec<String> {
        hidden_slugs(st).into_iter().collect()
    }

    /// `hiddenCards`: each hidden card as (slug, name), by name; a card whose device is not
    /// here now shows its stored id. Equal names keep slug order (Python's set order there
    /// is unspecified).
    pub fn hidden_cards(&self, st: &dyn Status) -> Vec<(String, String)> {
        let mut cards: Vec<(String, String)> = hidden_slugs(st)
            .into_iter()
            .map(|s| {
                let name = self
                    .hidden_names
                    .get(&s)
                    .cloned()
                    .unwrap_or_else(|| s.clone());
                (s, name)
            })
            .collect();
        cards.sort_by_key(|c| pytext::lower(&c.1));
        cards
    }

    /// `visibleCount`.
    pub fn visible_count(&self) -> usize {
        self.rows.len()
    }

    // -- stacks --

    /// `_saved_stacks`: every saved stack, with the cards that are not showing.
    pub fn saved_stacks(&self, st: &dyn Status) -> Vec<Vec<String>> {
        saved_stacks(&text_or_empty(&st.value(CFG_STACKS)))
    }

    /// `_stacks`: the stacks as Home shows them, only cards that are showing.
    pub fn stacks(&self, st: &dyn Status) -> Vec<Vec<String>> {
        let visible: BTreeSet<&str> = self.rows.iter().map(|r| r.slug.as_str()).collect();
        self.saved_stacks(st)
            .into_iter()
            .map(|saved| {
                saved
                    .into_iter()
                    .filter(|s| visible.contains(s.as_str()))
                    .collect::<Vec<_>>()
            })
            .filter(|g| g.len() > 1)
            .collect()
    }

    fn set_stacks(&self, st: &dyn Status, groups: &[Vec<String>]) {
        st.write(CFG_STACKS, Value::String(pack_stacks(groups)));
    }

    fn leaders_and_members(
        &self,
        st: &dyn Status,
    ) -> (BTreeMap<String, Vec<String>>, BTreeSet<String>) {
        // Python builds `groups` first (a repeated leader overwrites) and takes `stacked`
        // from what is left in it, so cards of an overwritten stack are not stacked.
        let mut groups = BTreeMap::new();
        for g in self.stacks(st) {
            groups.insert(g[0].clone(), g);
        }
        let stacked = groups.values().flatten().cloned().collect();
        (groups, stacked)
    }

    /// `pileLeaders`: the cards that lead a pile or stand alone, optionally of one direction.
    pub fn pile_leaders(&self, st: &dyn Status, direction: &str) -> Vec<String> {
        let (groups, stacked) = self.leaders_and_members(st);
        self.rows
            .iter()
            .filter(|row| direction.is_empty() || row.direction == direction)
            .filter(|row| !(stacked.contains(&row.slug) && !groups.contains_key(&row.slug)))
            .map(|row| row.slug.clone())
            .collect()
    }

    /// `pileMembers`.
    pub fn pile_members(&self, st: &dyn Status, leader: &str) -> Vec<String> {
        for group in self.stacks(st) {
            if group.iter().any(|s| s == leader) {
                return group;
            }
        }
        if leader.is_empty() {
            Vec::new()
        } else {
            vec![leader.to_string()]
        }
    }

    /// `dropSlugBefore`: a card dragged to a new place, out of its stack, one step.
    pub fn drop_slug_before(&mut self, st: &dyn Status, slug: &str, before_slug: &str) {
        self.step(st, "Move Card", false, None, |h| {
            h.unstack_slug(st, slug);
            h.move_slug_before(st, slug, before_slug);
        });
    }

    /// `_move_slug_before`.
    pub fn move_slug_before(&mut self, st: &dyn Status, slug: &str, before_slug: &str) {
        let (groups, stacked) = self.leaders_and_members(st);
        let mut leaders: Vec<String> = Vec::new();
        for row in &self.rows {
            if stacked.contains(&row.slug) && !groups.contains_key(&row.slug) {
                continue;
            }
            leaders.push(row.slug.clone());
        }
        if !leaders.iter().any(|s| s == slug) {
            leaders.push(slug.to_string());
        }
        leaders.retain(|s| s != slug);
        match leaders.iter().position(|s| s == before_slug) {
            Some(at) if !before_slug.is_empty() => leaders.insert(at, slug.to_string()),
            _ => leaders.push(slug.to_string()),
        }
        let mut expanded: Vec<String> = Vec::new();
        for lead in &leaders {
            match groups.get(lead) {
                Some(group) => expanded.extend(group.iter().cloned()),
                None => expanded.push(lead.clone()),
            }
        }
        // Hidden cards keep their places: `merged_order` keeps every card not showing.
        set_order(st, &merged_order(&order_slugs(st), &expanded));
        self.fx(Effect::Reload);
        self.fx(Effect::PanesChanged);
    }

    /// `stackSelected`: the listed slugs onto the leader, one step.
    pub fn stack_selected(&mut self, st: &dyn Status, leader: &str, slugs_csv: &str) {
        self.step(st, "Stack Selected Cards", false, None, |h| {
            h.stack_selected_inner(st, leader, slugs_csv);
        });
    }

    fn stack_selected_inner(&mut self, st: &dyn Status, leader: &str, slugs_csv: &str) {
        if leader.is_empty() {
            return;
        }
        let mut names: Vec<String> = Vec::new();
        let mut candidates = vec![leader.to_string()];
        candidates.extend(slugs_csv.split(',').map(|p| pytext::strip(p).to_string()));
        for raw in candidates {
            if !raw.is_empty() && !names.contains(&raw) {
                names.push(raw);
            }
        }
        let mut dirs: BTreeMap<&str, &str> = BTreeMap::new();
        for row in &self.rows {
            dirs.insert(row.slug.as_str(), row.direction.as_str());
        }
        let lead_dir = dirs.get(leader).copied().unwrap_or("");
        names.retain(|s| {
            dirs.contains_key(s.as_str())
                && (lead_dir.is_empty() || dirs.get(s.as_str()) == Some(&lead_dir))
        });
        if !names.iter().any(|s| s == leader) || names.len() < 2 {
            return;
        }
        let mut groups: Vec<Vec<String>> = Vec::new();
        for group in self.saved_stacks(st) {
            let rest: Vec<String> = group.into_iter().filter(|s| !names.contains(s)).collect();
            if rest.len() > 1 {
                groups.push(rest);
            }
        }
        let mut merged = vec![leader.to_string()];
        merged.extend(names.iter().filter(|s| *s != leader).cloned());
        groups.push(merged.clone());
        self.set_stacks(st, &groups);
        let mut all = sizes(st);
        let mut shared = all.get(leader);
        if shared.is_none() {
            shared = names.iter().find_map(|s| all.get(s));
        }
        if let Some(dim) = shared {
            for member in &merged {
                all.set(member, dim.clone());
            }
            set_sizes(st, &all);
        }
        self.fx(Effect::Reload);
        self.fx(Effect::PanesChanged);
    }

    /// `unstackSlug`.
    pub fn unstack_slug(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Unstack", false, None, |h| {
            h.unstack_slug_inner(st, slug);
        });
    }

    fn unstack_slug_inner(&mut self, st: &dyn Status, slug: &str) {
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut changed = false;
        for group in self.saved_stacks(st) {
            if group.iter().any(|s| s == slug) {
                let rest: Vec<String> = group.into_iter().filter(|s| s != slug).collect();
                if rest.len() > 1 {
                    groups.push(rest);
                }
                changed = true;
            } else {
                groups.push(group);
            }
        }
        if changed {
            self.set_stacks(st, &groups);
            self.fx(Effect::Reload);
            self.fx(Effect::PanesChanged);
        }
    }

    /// `unstackAll`.
    pub fn unstack_all(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Unstack All", false, None, |h| {
            let mut groups: Vec<Vec<String>> = Vec::new();
            let mut changed = false;
            for group in h.saved_stacks(st) {
                if group.iter().any(|s| s == slug) {
                    changed = true;
                    continue;
                }
                groups.push(group);
            }
            if changed {
                h.set_stacks(st, &groups);
                h.fx(Effect::Reload);
                h.fx(Effect::PanesChanged);
            }
        });
    }

    /// `raiseSlug`: a stacked card to the front of its stack (not a step).
    pub fn raise_slug(&mut self, st: &dyn Status, slug: &str) {
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut changed = false;
        for mut group in self.saved_stacks(st) {
            if group.iter().any(|s| s == slug) && group.last().map(String::as_str) != Some(slug) {
                group.retain(|s| s != slug);
                group.push(slug.to_string());
                changed = true;
            }
            groups.push(group);
        }
        if changed {
            self.set_stacks(st, &groups);
            self.fx(Effect::Reload);
            self.fx(Effect::PanesChanged);
        }
    }

    // -- sizes --

    /// `cardWidth`.
    pub fn card_width(&self, st: &dyn Status, slug: &str) -> i64 {
        // Beyond 64 bits (a hand-edited option) reads as 0 here; Python's slot raised.
        sizes(st).get(slug).map_or(0, |d| d.0.as_i64().unwrap_or(0))
    }

    /// `cardHeight`.
    pub fn card_height(&self, st: &dyn Status, slug: &str) -> i64 {
        sizes(st).get(slug).map_or(0, |d| d.1.as_i64().unwrap_or(0))
    }

    /// `setPileSize`: a card's size, once its corner is let go (one step).
    pub fn set_pile_size(&mut self, st: &dyn Status, slug: &str, width: i64, height: i64) {
        let (w, h) = clamp_size(width, height);
        self.step(st, "Resize Card", false, None, |home| {
            let mut all = sizes(st);
            for member in home.pile_members(st, slug) {
                all.set(&member, dim(w, h));
            }
            set_sizes(st, &all);
        });
        self.fx(Effect::PanesChanged);
    }

    /// `resetCardSize`.
    pub fn reset_card_size(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Reset Size", false, None, |home| {
            let mut all = sizes(st);
            for member in home.pile_members(st, slug) {
                all.remove(&member);
            }
            set_sizes(st, &all);
        });
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `resetSelectedSizes`: each listed card and its stack, one step.
    pub fn reset_selected_sizes(&mut self, st: &dyn Status, slugs_csv: &str) {
        let slugs = csv_slugs(slugs_csv);
        if slugs.is_empty() {
            return;
        }
        self.step(st, "Reset Size of Selected Cards", false, None, |home| {
            let mut all = sizes(st);
            for slug in &slugs {
                for member in home.pile_members(st, slug) {
                    all.remove(&member);
                }
            }
            set_sizes(st, &all);
        });
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `clearCardSettings`: Reset Card Layout, one step.
    pub fn clear_card_settings(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Reset Card Layout", false, None, |h| {
            h.clear_card_settings_inner(st, slug);
        });
    }

    /// `_clear_card_settings`: the card's size and stack go (Reset Card Layout, Delete
    /// Device: only the first is a Home step).
    pub fn clear_card_settings_inner(&mut self, st: &dyn Status, slug: &str) {
        let mut all = sizes(st);
        all.remove(slug);
        set_sizes(st, &all);
        self.unstack_slug_inner(st, slug);
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `resetAllCardSizes`.
    pub fn reset_all_card_sizes(&mut self, st: &dyn Status) {
        self.step(st, "Reset All Card Sizes", false, None, |h| {
            for effect in reset_all_card_sizes(st) {
                h.fx(effect);
            }
        });
        self.fx(Effect::PanesChanged);
    }

    // -- view options --

    /// `compactView`.
    pub fn compact_view(&self, st: &dyn Status) -> bool {
        truthy(&st.value(CFG_COMPACT))
    }

    /// `setCompactView`.
    pub fn set_compact_view(&mut self, st: &dyn Status, compact: bool) {
        if compact == self.compact_view(st) {
            return;
        }
        let label = if compact {
            "Compact View On"
        } else {
            "Compact View Off"
        };
        self.step(st, label, false, None, |_| {
            st.write(CFG_COMPACT, Value::Bool(compact));
        });
        self.fx(Effect::PanesChanged);
    }

    /// `showDisconnected`.
    pub fn show_disconnected(&self, st: &dyn Status) -> bool {
        show_disconnected(st)
    }

    /// `setShowDisconnected`: the Home band's tick box. The cards of devices that are not
    /// plugged in come or go with a reload; their places in the order and in stacks stay
    /// (03 S81, S96). One Home Undo step, like Compact view (03 S136).
    pub fn set_show_disconnected(&mut self, st: &dyn Status, on: bool) {
        if on == show_disconnected(st) {
            return;
        }
        let label = if on {
            "Show Disconnected On"
        } else {
            "Show Disconnected Off"
        };
        self.step(st, label, false, None, |_| {
            st.write(CFG_SHOW_DISCONNECTED, Value::Bool(on));
        });
        self.fx(Effect::Reload);
    }

    /// `splitMode`: none, vertical or horizontal.
    pub fn split_mode(&self, st: &dyn Status) -> String {
        let raw = text_or_empty(&st.value(CFG_SPLIT));
        let raw = pytext::lower(if raw.is_empty() { "none" } else { &raw });
        match raw.as_str() {
            "none" | "vertical" | "horizontal" => raw,
            _ => "none".to_string(),
        }
    }

    /// `setSplitMode`.
    pub fn set_split_mode(&mut self, st: &dyn Status, mode: &str) {
        let lowered = pytext::lower(if mode.is_empty() { "none" } else { mode });
        let name = match lowered.as_str() {
            "none" | "vertical" | "horizontal" => lowered,
            _ => "none".to_string(),
        };
        if name == self.split_mode(st) {
            return;
        }
        let shown = match name.as_str() {
            "vertical" => "Side by side",
            "horizontal" => "Stacked",
            _ => "Single list",
        };
        let label = format!("Layout: {shown}");
        self.step(st, &label, false, None, |_| {
            st.write(CFG_SPLIT, Value::String(name.clone()));
        });
        self.fx(Effect::PanesChanged);
    }

    /// `splitRatio`: the Home divider within 0.2 to 0.8; a value saved the old way is the
    /// starting point.
    pub fn split_ratio(&self, st: &dyn Status) -> f64 {
        let old = match st.value(CFG_SPLIT_RATIO) {
            v if !truthy(&v) => 0.5,
            Value::Number(n) => n.as_f64().unwrap_or(0.5),
            Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.5),
            _ => 0.5,
        };
        st.split_ratio(old).clamp(0.2, 0.8)
    }

    /// `setSplitRatio`.
    pub fn set_split_ratio(&mut self, st: &dyn Status, ratio: f64) {
        let value = ratio.clamp(0.2, 0.8);
        if (value - self.split_ratio(st)).abs() < 0.001 {
            return;
        }
        if st.save_split(value).is_err() {
            return;
        }
        self.fx(Effect::PanesChanged);
    }

    /// `_ratio_now`: the divider's place as a step keeps it (`round(x, 4)`).
    fn ratio_now(&self, st: &dyn Status) -> f64 {
        format!("{:.4}", self.split_ratio(st))
            .parse()
            .unwrap_or_default()
    }

    /// `beginDivider`.
    pub fn begin_divider(&mut self, st: &dyn Status) {
        let mut before = Map::new();
        before.insert("ratio".into(), json!(self.ratio_now(st)));
        self.divider_before = Some(before);
    }

    /// `endDivider`: one step from where the divider was picked up.
    pub fn end_divider(&mut self, st: &dyn Status, ratio: f64) {
        let before = self.divider_before.take();
        self.set_split_ratio(st, ratio);
        if let Some(before) = before {
            let mut after = Map::new();
            after.insert("ratio".into(), json!(self.ratio_now(st)));
            self.push_step("Move Divider", &before, &after);
        }
    }

    // -- Undo / Redo --

    /// `_home_state`: the layout options, the divider, and optionally the Logical Device
    /// picture and one card's device image (slug, device name, guid).
    pub fn home_state(
        &self,
        st: &dyn Status,
        picture: bool,
        image: Option<(&str, &str, &str)>,
    ) -> Map<String, Value> {
        let mut state = Map::new();
        for key in HOME_LAYOUT_KEYS {
            state.insert(key.to_string(), st.value(key));
        }
        state.insert("ratio".into(), json!(self.ratio_now(st)));
        if picture {
            state.insert("picture".into(), st.logical_picture());
        }
        if let Some((slug, name, guid)) = image {
            let mut merged = Map::new();
            merged.insert("slug".into(), Value::String(slug.to_string()));
            if let Value::Object(more) = st.image_state(name, guid) {
                merged.extend(more);
            }
            state.insert("image".into(), Value::Object(merged));
        }
        state
    }

    /// `_home_step`: records what `f` changes as one step (the outermost block only).
    pub fn step<R>(
        &mut self,
        st: &dyn Status,
        label: &str,
        picture: bool,
        image: Option<(&str, &str, &str)>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if self.step_depth > 0 {
            return f(self);
        }
        let before = self.home_state(st, picture, image);
        self.step_depth += 1;
        let out = f(self);
        self.step_depth -= 1;
        let after = self.home_state(st, picture, image);
        self.push_step(label, &before, &after);
        out
    }

    /// The start of a `_home_step` block the model runs itself, when its slot must run
    /// effects inside the block (`dropSlugBefore` reloads between the unstack and the move).
    pub fn open_step(
        &mut self,
        st: &dyn Status,
        label: &str,
        picture: bool,
        image: Option<(&str, &str, &str)>,
    ) -> OpenStep {
        if self.step_depth > 0 {
            return OpenStep::default();
        }
        let before = self.home_state(st, picture, image);
        self.step_depth += 1;
        OpenStep {
            label: label.to_string(),
            picture,
            image: image.map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())),
            before: Some(before),
        }
    }

    /// The end of the block [`Home::open_step`] began: one step of what changed.
    pub fn close_step(&mut self, st: &dyn Status, step: OpenStep) {
        let Some(before) = step.before else {
            return;
        };
        self.step_depth -= 1;
        let image = step
            .image
            .as_ref()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()));
        let after = self.home_state(st, step.picture, image);
        self.push_step(&step.label, &before, &after);
    }

    fn push_step(&mut self, label: &str, before: &Map<String, Value>, after: &Map<String, Value>) {
        let changed: Vec<&String> = after
            .iter()
            .filter(|(key, value)| before.get(*key) != Some(*value))
            .map(|(key, _)| key)
            .collect();
        if changed.is_empty() {
            return;
        }
        let undo: Map<String, Value> = changed
            .iter()
            .map(|k| ((*k).clone(), before.get(*k).cloned().unwrap_or(Value::Null)))
            .collect();
        let redo: Map<String, Value> = changed
            .iter()
            .map(|k| ((*k).clone(), after[*k].clone()))
            .collect();
        self.add_step(label, undo, redo);
    }

    /// `_add_step`: `undo` and `redo` are what `_apply_state` puts back or redoes.
    pub fn add_step(&mut self, label: &str, undo: Map<String, Value>, redo: Map<String, Value>) {
        self.undo_steps.push(Step {
            label: label.to_string(),
            undo,
            redo,
        });
        if self.undo_steps.len() > HOME_STEPS {
            let extra = self.undo_steps.len() - HOME_STEPS;
            self.undo_steps.drain(..extra);
        }
        self.redo_steps.clear();
        self.fx(Effect::StepsChanged);
    }

    /// `_apply_state`.
    fn apply_state(&mut self, st: &dyn Status, state: &Map<String, Value>) {
        for key in HOME_LAYOUT_KEYS {
            if let Some(value) = state.get(key) {
                st.write(key, value.clone());
            }
        }
        if state.contains_key("show") || state.contains_key("hide") {
            let mut hidden = hidden_slugs(st);
            for slug in value_strings(state.get("show")) {
                hidden.remove(&slug);
            }
            hidden.extend(value_strings(state.get("hide")));
            set_hidden(st, &hidden);
        }
        if let Some(ratio) = state.get("ratio") {
            // A divider that cannot be saved is left where it was.
            let _ = st.save_split(ratio.as_f64().unwrap_or(0.0));
        }
        if let Some(picture) = state.get("picture") {
            if let Err(error) = st.put_logical_picture(picture) {
                self.fx(Effect::PersistLog(format!(
                    "Persist home undo picture failed error={error}"
                )));
            }
            self.fx(Effect::SetCardPhoto("logical".into()));
        }
        if let Some(image) = state.get("image") {
            if let Err(error) = st.put_image_state(image) {
                self.fx(Effect::PersistLog(format!(
                    "Persist home undo image failed error={error}"
                )));
            }
            let slug = image
                .get("slug")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            self.fx(Effect::SetCardPhoto(slug));
        }
        self.fx(Effect::Reload);
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `undo`.
    pub fn undo(&mut self, st: &dyn Status) {
        let Some(step) = self.undo_steps.pop() else {
            return;
        };
        self.apply_state(st, &step.undo);
        self.redo_steps.push(step);
        self.fx(Effect::StepsChanged);
    }

    /// `redo`.
    pub fn redo(&mut self, st: &dyn Status) {
        let Some(step) = self.redo_steps.pop() else {
            return;
        };
        self.apply_state(st, &step.redo);
        self.undo_steps.push(step);
        self.fx(Effect::StepsChanged);
    }

    /// `_forget_steps_on_switch`: another profile opened, its Home steps start empty.
    /// `profile` is `id(shared_state.current_profile)`.
    pub fn forget_steps_on_switch(&mut self, profile: u64) {
        if self.steps_profile == Some(profile) {
            return;
        }
        self.steps_profile = Some(profile);
        self.forget_steps();
    }

    /// `forgetSteps`.
    pub fn forget_steps(&mut self) {
        if self.undo_steps.is_empty() && self.redo_steps.is_empty() {
            return;
        }
        self.undo_steps.clear();
        self.redo_steps.clear();
        self.fx(Effect::StepsChanged);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_steps.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_steps.is_empty()
    }

    /// The labels, oldest first (the card menu's header, and the tests).
    pub fn undo_labels(&self) -> Vec<String> {
        self.undo_steps.iter().map(|s| s.label.clone()).collect()
    }

    pub fn redo_labels(&self) -> Vec<String> {
        self.redo_steps.iter().map(|s| s.label.clone()).collect()
    }
}

mod cards;
pub use cards::*;
pub mod live;

#[cfg(test)]
mod tests;
