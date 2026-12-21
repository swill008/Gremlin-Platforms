// SPDX-License-Identifier: GPL-3.0-only

//! Swap with Another Stick (10 F, S26-S29; `gremlin/library_swap.py`). No UI.
//!
//! Two connected sticks exchange the ticked parts. Module-file parts go through the
//! module store ([`SwapStore`]: each stick's device map pictures are copied into its
//! own folder, S61), bindings through [`ProfileModel::swap_devices`] on each ticked
//! profile ([`ProfilePort::batch`]). Both sticks get an autosave first
//! ([`BuildPort::autosave`]); Undo is `library_copy::Copier::undo_last` (S41).

use std::collections::BTreeMap;
use std::io;

use serde_json::{json, Map, Value};

use crate::event::InputType;
use crate::library::Library;
use crate::library_copy::{
    profile_name, uid, BatchAnswer, BuildPort, OpResult, ProfilePort, RUNNING,
};
use crate::profile_model::{Controls, ProfileModel};
use crate::references::{axis_name_in, control_word};

/// `(device name, device id text)`.
pub type Stick = (String, String);

const MODULE_PARTS: [&str; 4] = ["setup", "device_map", "appearance", "calibration"];
const KINDS: [&str; 3] = ["button", "axis", "hat"];
/// The Device Mapping Editor's keys in a module file: the map (both planes) and its view.
const MAP_KEYS: [&str; 2] = ["nodes", "ui"];
const APPEARANCE_KEYS: [&str; 1] = ["view"];
const PICTURES: &str = "pictures";

/// The note after a swap: what was swapped, with "1 input" for one.
pub(crate) fn swapped_text(inputs: usize, actions: usize, variables: usize) -> String {
    let input_word = if inputs == 1 { "input" } else { "inputs" };
    format!(
        "Swapped {inputs} {input_word}, {actions} actions and {variables} user script variables."
    )
}

fn kind_word(kind: &str) -> &'static str {
    match kind {
        "button" => "Button",
        "axis" => "Axis",
        _ => "Hat",
    }
}

fn bucket(kind: &str) -> &'static str {
    match kind {
        "button" => "buttons",
        "axis" => "axes",
        _ => "hats",
    }
}

pub use crate::health::DeviceRef;

/// What a swap puts back on a failure: a module file as it was (None: it had none), or a
/// picture the swap added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Before {
    Module {
        name: String,
        guid: String,
        data: Option<Vec<u8>>,
    },
    NewPicture {
        name: String,
        guid: String,
        rel: String,
    },
}

/// The module store and the device class, as Swap uses them.
pub trait SwapStore {
    /// `store.connected_input_ids(guid)`: what a connected stick has (None: not connected).
    fn controls(&self, guid: &str) -> Option<Controls>;
    /// `device_class::can(Can::Swap, ..)` (a device id, normalised).
    fn can_swap(&self, uid: &str) -> bool;
    /// `_refused_word`: "the Keyboard", "the Logical Device", "OSC", "vJoy"...
    fn refused_word(&self, uid: &str) -> String;
    /// `store.module_file(name, guid)` as text, to tell two sticks with one file apart.
    fn module_path(&self, name: &str, guid: &str) -> String;
    /// The module file's bytes (None: no file).
    fn read_module(&self, name: &str, guid: &str) -> Option<Vec<u8>>;
    /// `store.damage_of` (the file exists): "" when it is fine.
    fn damage_of(&self, name: &str, guid: &str) -> String;
    /// `store.write_json(module_file, doc)`.
    fn write_module(&self, name: &str, guid: &str, doc: &Map<String, Value>) -> io::Result<()>;
    /// Puts a module file back as it was: `Some(bytes)` replaces, `None` deletes.
    fn restore_module(&self, name: &str, guid: &str, data: Option<&[u8]>) -> io::Result<()>;
    /// The pictures in the stick's own `pictures/` folder (`pictures/<file>`).
    fn pictures(&self, name: &str, guid: &str) -> Vec<String>;
    /// `store.picture_path(dir, ref).is_file()`.
    fn picture_exists(&self, name: &str, guid: &str, rel: &str) -> bool;
    /// `store.copy_pictures(from_dir, refs, to_dir)`: `{old ref: new ref}`.
    fn copy_pictures(
        &self,
        from: (&str, &str),
        refs: &[String],
        to: (&str, &str),
    ) -> io::Result<BTreeMap<String, String>>;
    /// Removes a picture the swap added.
    fn remove_picture(&self, name: &str, guid: &str, rel: &str) -> io::Result<()>;
    /// `swap_devices.device_references(profile)`: [`crate::health::device_references`],
    /// the one owner of which controls an action points at.
    fn device_references(&self, profile: &ProfileModel) -> Vec<DeviceRef> {
        crate::health::device_references(profile)
    }
}

/// Everything Swap uses.
pub struct Swapper<'a> {
    pub lib: &'a Library,
    pub profiles: &'a dyn ProfilePort,
    pub build: &'a dyn BuildPort,
    pub store: &'a dyn SwapStore,
}

fn ints(value: Option<&Value>) -> Vec<i64> {
    let mut out = Vec::new();
    if let Some(Value::Array(a)) = value {
        for raw in a {
            let n = raw
                .as_i64()
                .or_else(|| raw.as_str().and_then(|s| s.trim().parse().ok()))
                .or_else(|| raw.as_f64().map(|f| f as i64));
            if let Some(n) = n.filter(|n| *n > 0) {
                out.push(n);
            }
        }
    }
    out
}

fn lacking(numbers: &BTreeMap<String, Vec<i64>>, other_has: &Controls) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    for kind in KINDS {
        let mut mine: Vec<i64> = numbers.get(kind).cloned().unwrap_or_default();
        mine.sort_unstable();
        mine.dedup();
        for n in mine {
            if !other_has.get(kind).is_some_and(|s| s.contains(&n)) {
                out.push((kind.to_owned(), n));
            }
        }
    }
    out
}

/// `doc`: the module file of the stick that has them (its own axis names).
fn list_controls(items: &[(String, i64)], doc: &Map<String, Value>) -> String {
    items
        .iter()
        .map(|(k, n)| {
            if k == "axis" {
                axis_name_in(doc, *n)
            } else {
                format!("{} {n}", kind_word(k))
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `_bound_controls`: the buttons, axes and hats of a device that have bindings.
fn bound_controls(profile: &ProfileModel, ident: &str) -> BTreeMap<String, Vec<i64>> {
    let mut found: BTreeMap<String, Vec<i64>> = KINDS
        .iter()
        .map(|k| ((*k).to_owned(), Vec::new()))
        .collect();
    for item in profile.inputs().filter(|i| i.device_id == ident) {
        if item.bindings.is_empty() {
            continue;
        }
        let kind = match InputType::from_name(&item.input_type) {
            Ok(InputType::JoystickButton) => "button",
            Ok(InputType::JoystickAxis) => "axis",
            Ok(InputType::JoystickHat) => "hat",
            _ => continue,
        };
        if let Some(n) = crate::pyfloat::python_int(&item.input_id) {
            if let Some(v) = found.get_mut(kind) {
                v.push(n);
            }
        }
    }
    found
}

/// `_claimed`: what a module file claims, and the axes it calibrates.
fn claimed(doc: &Map<String, Value>) -> BTreeMap<String, Vec<i64>> {
    let claim = doc.get("claim").and_then(Value::as_object);
    let mut out = BTreeMap::new();
    for kind in KINDS {
        out.insert(
            kind.to_owned(),
            ints(claim.and_then(|c| c.get(bucket(kind)))),
        );
    }
    if let Some(Value::Object(cal)) = doc.get("calibration") {
        let keys: Vec<Value> = cal.keys().map(|k| Value::String(k.clone())).collect();
        out.entry("axis".to_owned())
            .or_default()
            .extend(ints(Some(&Value::Array(keys))));
    }
    out
}

/// A copy of an object member (empty when it is missing or isn't an object).
fn obj_of(doc: &Map<String, Value>, key: &str) -> Map<String, Value> {
    doc.get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn shared_of(shared: &Controls, kind: &str) -> Vec<i64> {
    let mut v: Vec<i64> = shared
        .get(kind)
        .map(|s| s.iter().copied().collect())
        .unwrap_or_default();
    v.sort_unstable();
    v
}

/// `_exchange_setup`: checked controls and friendly names, for the controls both
/// sticks have.
fn exchange_setup(a: &mut Map<String, Value>, b: &mut Map<String, Value>, shared: &Controls) {
    let mut claim_a = obj_of(a, "claim");
    let mut claim_b = obj_of(b, "claim");
    let mut names_a = obj_of(&claim_a, "friendly");
    let mut names_b = obj_of(&claim_b, "friendly");
    // As Python assigns them first: a missing claim or friendly is made here.
    claim_a.insert("friendly".to_owned(), Value::Object(names_a.clone()));
    claim_b.insert("friendly".to_owned(), Value::Object(names_b.clone()));
    for kind in KINDS {
        let both = shared_of(shared, kind);
        let key = bucket(kind);
        let have_a = ints(claim_a.get(key));
        let have_b = ints(claim_b.get(key));
        let mut new_a: Vec<i64> = have_a
            .iter()
            .filter(|n| !both.contains(n))
            .chain(have_b.iter().filter(|n| both.contains(n)))
            .copied()
            .collect();
        let mut new_b: Vec<i64> = have_b
            .iter()
            .filter(|n| !both.contains(n))
            .chain(have_a.iter().filter(|n| both.contains(n)))
            .copied()
            .collect();
        new_a.sort_unstable();
        new_a.dedup();
        new_b.sort_unstable();
        new_b.dedup();
        claim_a.insert(key.to_owned(), json!(new_a));
        claim_b.insert(key.to_owned(), json!(new_b));
        for number in both {
            let name = format!("{kind}:{number}");
            let label_a = names_a.shift_remove(&name);
            let label_b = names_b.shift_remove(&name);
            if let Some(v) = label_b {
                names_a.insert(name.clone(), v);
            }
            if let Some(v) = label_a {
                names_b.insert(name, v);
            }
        }
    }
    claim_a.insert("friendly".to_owned(), Value::Object(names_a));
    claim_b.insert("friendly".to_owned(), Value::Object(names_b));
    a.insert("claim".to_owned(), Value::Object(claim_a));
    b.insert("claim".to_owned(), Value::Object(claim_b));
}

/// `_exchange_calibration`.
fn exchange_calibration(a: &mut Map<String, Value>, b: &mut Map<String, Value>, shared: &Controls) {
    let mut cal_a = a
        .get("calibration")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut cal_b = b
        .get("calibration")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for number in shared_of(shared, "axis") {
        let key = number.to_string();
        let va = cal_a.shift_remove(&key);
        let vb = cal_b.shift_remove(&key);
        if let Some(v) = vb {
            cal_a.insert(key.clone(), v);
        }
        if let Some(v) = va {
            cal_b.insert(key, v);
        }
    }
    a.insert("calibration".to_owned(), Value::Object(cal_a));
    b.insert("calibration".to_owned(), Value::Object(cal_b));
}

/// `_exchange_keys`.
fn exchange_keys(a: &mut Map<String, Value>, b: &mut Map<String, Value>, keys: &[&str]) {
    for key in keys {
        let va = a.shift_remove(*key);
        let vb = b.shift_remove(*key);
        if let Some(v) = vb {
            a.insert((*key).to_owned(), v);
        }
        if let Some(v) = va {
            b.insert((*key).to_owned(), v);
        }
    }
}

/// `store.normal_ref`: any stored picture reference as `pictures/<file name>`; a file:
/// URL or an absolute path stays as it is; "" stays "".
pub fn normal_ref(stored: &str) -> String {
    let text = stored.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_lowercase();
    let bytes = text.as_bytes();
    let absolute = text.starts_with('/')
        || text.starts_with('\\')
        || (bytes.len() > 2 && bytes[1] == b':' && (bytes[2] == b'/' || bytes[2] == b'\\'));
    if lower.starts_with("file:") || absolute {
        return text.to_owned();
    }
    let name = text.replace('\\', "/");
    let name = name.rsplit('/').next().unwrap_or("");
    if name.is_empty() {
        String::new()
    } else {
        format!("{PICTURES}/{name}")
    }
}

/// `store.named_refs` for a doc holding only the map: every picture layer's `src`.
/// (The device photo is made from the destination's own background and never copied, so
/// it is left out here; Python names it and `copy_pictures` skips it.)
fn named_refs(doc: &Map<String, Value>) -> Vec<String> {
    fn walk(value: &Value, refs: &mut Vec<String>) {
        match value {
            Value::Object(o) => {
                let image = o.get("shape").and_then(Value::as_str) == Some("image")
                    || o.get("kind").and_then(Value::as_str) == Some("image");
                if image {
                    if let Some(src) = o.get("src").and_then(Value::as_str) {
                        let src = src.trim();
                        if !src.is_empty() && !refs.contains(&src.to_owned()) {
                            refs.push(src.to_owned());
                        }
                    }
                }
                for inner in o.values() {
                    walk(inner, refs);
                }
            }
            Value::Array(a) => a.iter().for_each(|i| walk(i, refs)),
            _ => {}
        }
    }
    let mut refs = Vec::new();
    if let Some(nodes) = doc.get("nodes") {
        walk(nodes, &mut refs);
    }
    refs
}

/// `_rewrite_refs`: every picture reference (an "image" or "src", nested) in `moved`
/// names its new place.
fn rewrite_refs(value: &mut Value, moved: &BTreeMap<String, String>) {
    match value {
        Value::Object(o) => {
            for (key, item) in o.iter_mut() {
                if key == "image" || key == "src" {
                    if let Some(new) = item.as_str().and_then(|s| moved.get(s)) {
                        *item = Value::String(new.clone());
                        continue;
                    }
                }
                rewrite_refs(item, moved);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|i| rewrite_refs(i, moved)),
        _ => {}
    }
}

impl Swapper<'_> {
    fn controls_of(&self, guid: &str) -> Option<Controls> {
        self.store.controls(guid)
    }

    /// `_own`: the stick by its own name, which finds its module file.
    fn own(&self, stick: &Stick) -> Stick {
        let own = self.lib.own_name(&stick.0, &stick.1);
        (
            if own.is_empty() { stick.0.clone() } else { own },
            stick.1.clone(),
        )
    }

    /// `_shown`: the stick by the name the user sees.
    fn shown(&self, stick: &Stick) -> Stick {
        (self.lib.shown(&stick.0, &stick.1), stick.1.clone())
    }

    /// `_refusal`: why these two can't be swapped (S26, S29); "" when they can.
    fn refusal(&self, first: &Stick, second: &Stick) -> String {
        for (name, guid) in [first, second] {
            let Some(ident) = uid(guid) else {
                let who = if name.is_empty() { "This device" } else { name };
                return format!(
                    "{who} has no device id, so only a stick that's plugged in right now can be swapped."
                );
            };
            if !self.store.can_swap(&ident) {
                return format!("You can't swap {}.", self.store.refused_word(&ident));
            }
        }
        if uid(&first.1) == uid(&second.1) {
            return "Pick two different sticks to swap.".to_owned();
        }
        for (name, guid) in [first, second] {
            if self.controls_of(guid).is_none() {
                return format!("{name} isn't connected: both sticks must be plugged in to swap.");
            }
        }
        String::new()
    }

    fn module_doc(&self, name: &str, guid: &str) -> Map<String, Value> {
        self.store
            .read_module(name, guid)
            .and_then(|b| String::from_utf8(strip_bom(&b).to_vec()).ok())
            .and_then(|t| crate::pyjson::parse(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    /// `_reference_warnings` (S27, D-10-SWAP-REFS).
    fn reference_warnings(
        &self,
        profile: &ProfileModel,
        path: &str,
        first: &Stick,
        second: &Stick,
        has: &[(Stick, Controls)],
    ) -> Vec<String> {
        let by_id = [
            (uid(&first.1), first, second),
            (uid(&second.1), second, first),
        ];
        let has_of = |s: &Stick| has.iter().find(|(k, _)| k == s).map(|(_, c)| c.clone());
        let mut out: Vec<String> = Vec::new();
        for r in self.store.device_references(profile) {
            let Some((_, here, there)) = by_id
                .iter()
                .find(|(id, _, _)| id.as_deref() == Some(r.device.as_str()))
            else {
                continue;
            };
            if has_of(there).is_some_and(|c| {
                c.get(&r.kind)
                    .is_some_and(|s| i64::try_from(r.number).is_ok_and(|n| s.contains(&n)))
            }) {
                continue;
            }
            let control = control_word(&r.device, kind_word(&r.kind), &r.number.to_string());
            let text = format!(
                "{} in {} refers to {} {control}; {} has no {control}. The reference moves with the swap and isn't changed: check it.",
                r.label,
                profile_name(path),
                here.0,
                there.0
            );
            if !out.contains(&text) {
                out.push(text);
            }
        }
        out
    }

    /// `plan_swap` (S27): for both directions, the controls one stick has that the
    /// other lacks. Those stay where they were.
    pub fn plan_swap(
        &self,
        first: &Stick,
        second: &Stick,
        parts: &[String],
        profiles: &[String],
    ) -> OpResult {
        let refused = self.refusal(&self.shown(first), &self.shown(second));
        if !refused.is_empty() {
            return OpResult::fail(refused);
        }
        self.plan(first, second, parts, profiles)
    }

    fn plan(
        &self,
        first: &Stick,
        second: &Stick,
        parts: &[String],
        profiles: &[String],
    ) -> OpResult {
        let own = [self.own(first), self.own(second)];
        let first = self.shown(first);
        let second = self.shown(second);
        let mut out = OpResult::good();
        let has = [
            (
                first.clone(),
                self.controls_of(&first.1).unwrap_or_default(),
            ),
            (
                second.clone(),
                self.controls_of(&second.1).unwrap_or_default(),
            ),
        ];
        let pairs = [(0usize, 1usize), (1, 0)];
        let wants = |p: &str| parts.iter().any(|x| x == p);
        let sticks = [&first, &second];
        if wants("setup") || wants("calibration") {
            for (h, t) in pairs {
                let doc = self.module_doc(&own[h].0, &own[h].1);
                let missing = lacking(&claimed(&doc), &has[t].1);
                if !missing.is_empty() {
                    out.warnings.push(format!(
                        "{} has no {}: {}'s setup for them stays where it was.",
                        sticks[t].0,
                        list_controls(&missing, &doc),
                        sticks[h].0
                    ));
                }
            }
        }
        if wants("bindings") {
            for path in profiles {
                let mut warnings: Vec<String> = Vec::new();
                let read = self.profiles.read(path, &mut |profile| {
                    for (h, t) in pairs {
                        let Some(ident) = uid(&sticks[h].1) else {
                            continue;
                        };
                        let missing = lacking(&bound_controls(profile, &ident), &has[t].1);
                        if !missing.is_empty() {
                            warnings.push(format!(
                                "{} has no {}: {}'s bindings on them in {} stay where they were.",
                                sticks[t].0,
                                list_controls(&missing, &self.module_doc(&own[h].0, &own[h].1)),
                                sticks[h].0,
                                profile_name(path)
                            ));
                        }
                    }
                    warnings.extend(self.reference_warnings(profile, path, &first, &second, &has));
                });
                match read {
                    Err(why) => out.warnings.push(format!("{why} It won't change.")),
                    Ok(()) => out.warnings.extend(warnings),
                }
            }
        }
        out
    }

    /// `_move_pictures`: the pictures in `from` that `doc`'s device map names are copied
    /// into `to`'s own pictures (S61: never shared) and `doc` names them there. `added`
    /// gets each file this put in `to`'s folder.
    fn move_pictures(
        &self,
        doc: &mut Map<String, Value>,
        from: &Stick,
        to: &Stick,
        added: &mut Vec<Before>,
    ) -> io::Result<()> {
        let mut local: Vec<(String, String)> = Vec::new();
        for r in named_refs(doc) {
            let norm = normal_ref(&r);
            if !norm.starts_with(&format!("{PICTURES}/")) {
                continue;
            }
            if self.store.picture_exists(&from.0, &from.1, &norm) {
                local.push((r, norm));
            }
        }
        if local.is_empty() {
            return Ok(());
        }
        let there = self.store.pictures(&to.0, &to.1);
        let mut refs: Vec<String> = local.iter().map(|(_, n)| n.clone()).collect();
        refs.sort();
        refs.dedup();
        let moved = self
            .store
            .copy_pictures((&from.0, &from.1), &refs, (&to.0, &to.1))?;
        for rel in self.store.pictures(&to.0, &to.1) {
            if !there.contains(&rel) {
                added.push(Before::NewPicture {
                    name: to.0.clone(),
                    guid: to.1.clone(),
                    rel,
                });
            }
        }
        let map: BTreeMap<String, String> = local
            .iter()
            .map(|(r, norm)| {
                (
                    r.clone(),
                    moved.get(norm).cloned().unwrap_or_else(|| norm.clone()),
                )
            })
            .collect();
        let mut value = Value::Object(std::mem::take(doc));
        rewrite_refs(&mut value, &map);
        if let Value::Object(o) = value {
            *doc = o;
        }
        Ok(())
    }

    /// `_swapped_docs`: both module files after the exchange (the pictures already copied
    /// into each stick's own folder, listed in `added`); a reason when it can't be done.
    #[allow(clippy::type_complexity)]
    fn swapped_docs(
        &self,
        first: &Stick,
        second: &Stick,
        parts: &[String],
        shared: &Controls,
        added: &mut Vec<Before>,
    ) -> Result<(Map<String, Value>, Map<String, Value>), String> {
        for stick in [first, second] {
            let reason = if self.store.read_module(&stick.0, &stick.1).is_some() {
                self.store.damage_of(&stick.0, &stick.1)
            } else {
                String::new()
            };
            if !reason.is_empty() {
                return Err(format!(
                    "{}'s module file is damaged and can't be read, so nothing was swapped.",
                    stick.0
                ));
            }
        }
        let mut doc_a = self.module_doc(&first.0, &first.1);
        let mut doc_b = self.module_doc(&second.0, &second.1);
        let wants = |p: &str| parts.iter().any(|x| x == p);
        if wants("setup") {
            exchange_setup(&mut doc_a, &mut doc_b, shared);
            // The Device Bindings layout (groups, order) goes with the names (CF-Q1).
            exchange_keys(&mut doc_a, &mut doc_b, &["layout"]);
        }
        if wants("calibration") {
            exchange_calibration(&mut doc_a, &mut doc_b, shared);
        }
        if wants("appearance") {
            exchange_keys(&mut doc_a, &mut doc_b, &APPEARANCE_KEYS);
        }
        if wants("device_map") {
            let mut maps_a: Map<String, Value> = MAP_KEYS
                .iter()
                .filter_map(|k| doc_a.get(*k).map(|v| ((*k).to_owned(), v.clone())))
                .collect();
            let mut maps_b: Map<String, Value> = MAP_KEYS
                .iter()
                .filter_map(|k| doc_b.get(*k).map(|v| ((*k).to_owned(), v.clone())))
                .collect();
            let moved = self
                .move_pictures(&mut maps_a, first, second, added)
                .and_then(|()| self.move_pictures(&mut maps_b, second, first, added));
            if let Err(failed) = moved {
                put_back(self.store, added);
                added.clear();
                return Err(format!(
                    "A device map image couldn't be copied ({failed}), so nothing was swapped."
                ));
            }
            for key in MAP_KEYS {
                doc_a.shift_remove(key);
                doc_b.shift_remove(key);
            }
            doc_a.extend(maps_b);
            doc_b.extend(maps_a);
        }
        for (doc, (name, _)) in [(&mut doc_a, first), (&mut doc_b, second)] {
            doc.entry("kind")
                .or_insert_with(|| json!("control.hardware"));
            doc.entry("device").or_insert_with(|| json!(name));
        }
        Ok((doc_a, doc_b))
    }

    /// `_write_module_parts`: both module files (each stick's pictures copied into its own
    /// folder first); "" when done, else why not. `before` gets what each file held.
    fn write_module_parts(
        &self,
        first: &Stick,
        second: &Stick,
        parts: &[String],
        shared: &Controls,
        before: &mut Vec<Before>,
    ) -> String {
        if self.store.module_path(&first.0, &first.1)
            == self.store.module_path(&second.0, &second.1)
        {
            return String::new(); // one module file for both: its parts are already the same
        }
        let mut added: Vec<Before> = Vec::new();
        // Read before anything is written: the module files as they were.
        let kept: Vec<Before> = [first, second]
            .iter()
            .map(|s| Before::Module {
                name: s.0.clone(),
                guid: s.1.clone(),
                data: self.store.read_module(&s.0, &s.1),
            })
            .collect();
        let (doc_a, doc_b) = match self.swapped_docs(first, second, parts, shared, &mut added) {
            Ok(d) => d,
            Err(why) => return why,
        };
        before.extend(kept);
        // The pictures copied in: none of them was there before.
        before.extend(added);
        let written = self
            .store
            .write_module(&first.0, &first.1, &doc_a)
            .and_then(|()| self.store.write_module(&second.0, &second.1, &doc_b));
        if let Err(failed) = written {
            put_back(self.store, before);
            before.clear();
            return format!(
                "The module files couldn't be written ({failed}), so nothing was swapped."
            );
        }
        String::new()
    }

    /// `swap` (S26, S28): both sticks' autosaves first (a failure refuses, S20), then the
    /// ticked module-file parts, then the bindings in each ticked profile. Controls one
    /// stick lacks stay where they were (S27). When no profile could be changed, the
    /// module files go back and the swap is refused: nothing changed.
    pub fn swap(
        &self,
        first: &Stick,
        second: &Stick,
        parts: &[String],
        profiles: &[String],
    ) -> OpResult {
        if self.profiles.running() {
            return OpResult::fail(RUNNING);
        }
        let refused = self.refusal(&self.shown(first), &self.shown(second));
        if !refused.is_empty() {
            return OpResult::fail(refused);
        }
        let shown_first = self.shown(first).0;
        let shown_second = self.shown(second).0;
        let mut autosaves: Vec<String> = Vec::new();
        for (here, there, there_name, here_name) in [
            (first, second, &shown_second, &shown_first),
            (second, first, &shown_first, &shown_second),
        ] {
            let _ = there;
            let kept = self.build.autosave(
                &here.0,
                &here.1,
                "swap",
                &format!("Autosave: before Swap with {there_name}"),
                profiles,
            );
            if !kept.ok {
                let reason = if kept.error.is_empty() {
                    "it couldn't be written".to_owned()
                } else {
                    kept.error.clone()
                };
                return OpResult::fail(format!(
                    "The autosave of {here_name} couldn't be kept ({reason}), so nothing was swapped."
                ));
            }
            let mut keys: Vec<String> = kept.setups.iter().map(|s| s.key.clone()).collect();
            if keys.is_empty() {
                keys = kept.keys.clone();
            }
            autosaves.extend(keys);
        }
        let has_a = self.controls_of(&first.1).unwrap_or_default();
        let has_b = self.controls_of(&second.1).unwrap_or_default();
        let shared: Controls = KINDS
            .iter()
            .map(|k| {
                let a = has_a.get(*k).cloned().unwrap_or_default();
                let b = has_b.get(*k).cloned().unwrap_or_default();
                ((*k).to_owned(), a.intersection(&b).copied().collect())
            })
            .collect();
        let mut out = self.plan(first, second, parts, profiles);
        out.autosaves = autosaves.clone();
        let mut before: Vec<Before> = Vec::new();
        if parts.iter().any(|p| MODULE_PARTS.contains(&p.as_str())) {
            let failed = self.write_module_parts(
                &self.own(first),
                &self.own(second),
                parts,
                &shared,
                &mut before,
            );
            if !failed.is_empty() {
                return OpResult::fail(failed).with_autosaves(&autosaves);
            }
        }
        let label = format!("Swap {shown_first} with {shown_second}");
        let mut changed: Vec<String> = Vec::new();
        if parts.iter().any(|p| p == "bindings") && !profiles.is_empty() {
            let (Some(ident_a), Some(ident_b)) = (uid(&first.1), uid(&second.1)) else {
                return OpResult::fail("Pick two different sticks to swap.");
            };
            let applied =
                self.profiles
                    .batch(
                        profiles,
                        &label,
                        &mut |profile, _open| match profile.swap_devices(
                            &ident_a,
                            &ident_b,
                            Some((&has_a, &has_b)),
                        ) {
                            Ok(r) => {
                                let text = swapped_text(
                                    r.input_swaps,
                                    r.action_swaps,
                                    r.user_script_swaps,
                                );
                                let where_name = profile
                                    .fpath()
                                    .map(|f| profile_name(&f.to_string_lossy()))
                                    .unwrap_or_default();
                                BatchAnswer::notes(vec![if where_name.is_empty() {
                                    text
                                } else {
                                    format!("{where_name}: {text}")
                                }])
                            }
                            Err(e) => BatchAnswer::fail(e.to_string()),
                        },
                    );
            // The plan's read warnings are said again by the batch.
            out.warnings.retain(|w| !w.ends_with("It won't change."));
            out.warnings.extend(applied.warnings.iter().cloned());
            out.notes.extend(applied.notes.iter().cloned());
            changed = applied.changed.clone();
            if !applied.ok {
                // No profile changed (S26, S34): the module files go back, so nothing is
                // swapped and there is nothing to undo.
                let error = if applied.error.is_empty() {
                    "None of the ticked profiles could be changed.".to_owned()
                } else {
                    applied.error.clone()
                };
                if put_back(self.store, &before) {
                    let mut refused = OpResult::fail(format!("{error} Nothing was swapped."));
                    refused.warnings = out.warnings;
                    refused.autosaves = autosaves;
                    return refused;
                }
                out.ok = false;
                out.error = format!(
                    "{error} The module files couldn't all be put back: Undo puts them back."
                );
            }
        }
        // What Undo needs to swap back exactly (S28, S41): only the profiles this swap
        // changed.
        let listed = |c: &Controls| -> Value {
            let mut m = Map::new();
            // `_controls` builds `{"button", "axis", "hat"}` in that order, and the list's
            // text keeps it.
            let mut kinds: Vec<&String> = c.keys().collect();
            kinds.sort_by_key(|k| match k.as_str() {
                "button" => (0, String::new()),
                "axis" => (1, String::new()),
                "hat" => (2, String::new()),
                other => (3, other.to_owned()),
            });
            for k in kinds {
                let mut v: Vec<i64> = c[k].iter().copied().collect();
                v.sort_unstable();
                m.insert(k.clone(), json!(v));
            }
            Value::Object(m)
        };
        let detail = json!({
            "first": [first.0, first.1],
            "second": [second.0, second.1],
            "parts": parts,
            "profiles": changed,
            "has": [listed(&has_a), listed(&has_b)],
        });
        let rec = self.lib.set_last_change_open(
            "swap",
            &autosaves,
            &label,
            Some(detail),
            false,
            self.profiles.open_mark(),
        );
        if !rec.ok {
            out.warnings.push(format!(
                "The Device Library couldn't record the swap ({}).",
                rec.error
            ));
        }
        out.label = label;
        out
    }
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

/// `_put_back`: the module files and pictures as they were. False when a module file
/// couldn't be; a new picture that can't be removed yet only stays unused beside it.
pub fn put_back(store: &dyn SwapStore, before: &[Before]) -> bool {
    let mut whole = true;
    for item in before.iter().rev() {
        match item {
            Before::Module { name, guid, data } => {
                if store.restore_module(name, guid, data.as_deref()).is_err() {
                    whole = false;
                }
            }
            Before::NewPicture { name, guid, rel } => {
                let _ = store.remove_picture(name, guid, rel);
            }
        }
    }
    whole
}

#[cfg(test)]
mod tests;
