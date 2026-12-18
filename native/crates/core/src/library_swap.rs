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
    /// `device_class.can("swap", ident)` (a device id, normalised).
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
                return OpResult::fail(failed).with_autosave_keys(&autosaves);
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

impl OpResult {
    fn with_autosave_keys(mut self, keys: &[String]) -> OpResult {
        self.autosaves = keys.to_vec();
        self
    }
}

/// Mirrors `test_device_library_LW_swap.py`. The module files and the profile in
/// `library_copy/testdata/` are what Python's `library_swap.swap` wrote for the same two
/// sticks and the same profile.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::library_copy::support::*;
    use crate::library_copy::DiskProfiles;
    use crate::sync::lock;
    use std::collections::HashSet;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Mutex;

    const LEFT_IN: &str = include_str!("library_copy/testdata/swap_left_in.json");
    const RIGHT_IN: &str = include_str!("library_copy/testdata/swap_right_in.json");
    const LEFT_OUT: &str = include_str!("library_copy/testdata/swap_left_out.json");
    const RIGHT_OUT: &str = include_str!("library_copy/testdata/swap_right_out.json");
    const PROFILE_IN: &[u8] = include_bytes!("library_copy/testdata/swap_in.xml");
    const PROFILE_OUT: &[u8] = include_bytes!("library_copy/testdata/swap_profile.xml");
    const SWAP_JSON: &str = include_str!("library_copy/testdata/swap.json");

    const LEFT: (&str, &str) = ("Left stick", LEFT_ID);
    const RIGHT: (&str, &str) = ("Right stick", RIGHT_ID);

    fn stick(s: (&str, &str)) -> Stick {
        (s.0.to_owned(), s.1.to_owned())
    }

    fn all() -> Vec<String> {
        [
            "setup",
            "device_map",
            "appearance",
            "calibration",
            "bindings",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    }

    fn controls(buttons: &[i64], axes: &[i64], hats: &[i64]) -> Controls {
        Controls::from([
            ("button".to_owned(), buttons.iter().copied().collect()),
            ("axis".to_owned(), axes.iter().copied().collect()),
            ("hat".to_owned(), hats.iter().copied().collect()),
        ])
    }

    /// The module store over a folder: `<root>/<stick name>/module.json` and `pictures/`.
    struct FakeStore {
        root: PathBuf,
        has: Vec<(String, Controls)>,
        refs: Vec<DeviceRef>,
        cant_swap: HashSet<String>,
        fail_second_write: Mutex<bool>,
        writes: Mutex<usize>,
    }

    impl FakeStore {
        fn new(dir: &Dir) -> FakeStore {
            FakeStore {
                root: dir.0.join("modules"),
                has: vec![
                    (
                        LEFT_ID.to_owned(),
                        controls(&[1, 2, 3, 4, 5], &[1, 2, 3], &[1]),
                    ),
                    (
                        RIGHT_ID.to_owned(),
                        controls(&[1, 2, 3, 4, 5, 6], &[1, 2], &[1]),
                    ),
                ],
                refs: Vec::new(),
                cant_swap: HashSet::new(),
                fail_second_write: Mutex::new(false),
                writes: Mutex::new(0),
            }
        }
        fn file(&self, name: &str) -> PathBuf {
            self.root.join(name).join("module.json")
        }
        fn put(&self, name: &str, text: &str) {
            let p = self.file(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        fn picture(&self, name: &str, file: &str, data: &[u8]) {
            let dir = self.root.join(name).join("pictures");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(file), data).unwrap();
        }
        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.file(name)).unwrap()
        }
    }

    impl SwapStore for FakeStore {
        fn controls(&self, guid: &str) -> Option<Controls> {
            self.has
                .iter()
                .find(|(g, _)| g == guid)
                .map(|(_, c)| c.clone())
        }
        fn can_swap(&self, uid: &str) -> bool {
            !self.cant_swap.contains(uid)
        }
        fn refused_word(&self, _uid: &str) -> String {
            "the Keyboard".to_owned()
        }
        fn module_path(&self, name: &str, _guid: &str) -> String {
            self.file(name).to_string_lossy().into_owned()
        }
        fn read_module(&self, name: &str, _guid: &str) -> Option<Vec<u8>> {
            fs::read(self.file(name)).ok()
        }
        fn damage_of(&self, name: &str, _guid: &str) -> String {
            match fs::read_to_string(self.file(name)) {
                Ok(t) if serde_json::from_str::<Value>(&t).is_err() => "not JSON".to_owned(),
                _ => String::new(),
            }
        }
        fn write_module(
            &self,
            name: &str,
            _guid: &str,
            doc: &Map<String, Value>,
        ) -> io::Result<()> {
            let mut n = lock(&self.writes);
            *n += 1;
            if *n == 2 && *lock(&self.fail_second_write) {
                return Err(io::Error::other("disk full"));
            }
            self.put(name, &serde_json::to_string_pretty(doc).unwrap());
            Ok(())
        }
        fn restore_module(&self, name: &str, _guid: &str, data: Option<&[u8]>) -> io::Result<()> {
            match data {
                Some(bytes) => fs::write(self.file(name), bytes),
                None => fs::remove_file(self.file(name)).or(Ok(())),
            }
        }
        fn pictures(&self, name: &str, _guid: &str) -> Vec<String> {
            let mut v: Vec<String> = fs::read_dir(self.root.join(name).join("pictures"))
                .map(|d| {
                    d.flatten()
                        .map(|e| format!("pictures/{}", e.file_name().to_string_lossy()))
                        .collect()
                })
                .unwrap_or_default();
            v.sort();
            v
        }
        fn picture_exists(&self, name: &str, _guid: &str, rel: &str) -> bool {
            self.root.join(name).join(rel).is_file()
        }
        fn copy_pictures(
            &self,
            from: (&str, &str),
            refs: &[String],
            to: (&str, &str),
        ) -> io::Result<BTreeMap<String, String>> {
            let mut moved = BTreeMap::new();
            let dest = self.root.join(to.0).join("pictures");
            fs::create_dir_all(&dest)?;
            for r in refs {
                let data = fs::read(self.root.join(from.0).join(r))?;
                let file = r.rsplit('/').next().unwrap().to_owned();
                let (stem, ext) = file.rsplit_once('.').unwrap_or((&file, ""));
                let mut name = file.clone();
                let mut n = 1;
                loop {
                    match fs::read(dest.join(&name)) {
                        Ok(there) if there == data => break,
                        Ok(_) => {
                            n += 1;
                            name = format!("{stem}_{n}.{ext}");
                        }
                        Err(_) => {
                            fs::write(dest.join(&name), &data)?;
                            break;
                        }
                    }
                }
                moved.insert(r.clone(), format!("pictures/{name}"));
            }
            Ok(moved)
        }
        fn remove_picture(&self, name: &str, _guid: &str, rel: &str) -> io::Result<()> {
            fs::remove_file(self.root.join(name).join(rel))
        }
        fn device_references(&self, _profile: &ProfileModel) -> Vec<DeviceRef> {
            self.refs.clone()
        }
    }

    struct Rig<'a> {
        lib: &'a Library,
        profiles: DiskProfiles,
        build: FakeBuild<'a>,
        store: FakeStore,
    }

    impl<'a> Rig<'a> {
        fn new(lib: &'a Library, dir: &Dir) -> Rig<'a> {
            let store = FakeStore::new(dir);
            store.put("Left stick", LEFT_IN);
            store.put("Right stick", RIGHT_IN);
            store.picture("Left stick", "photo.jpg", b"left photo");
            store.picture("Right stick", "map.png", b"right map");
            Rig {
                lib,
                profiles: DiskProfiles::default(),
                build: FakeBuild::new(lib),
                store,
            }
        }
        fn swapper(&self) -> Swapper<'_> {
            Swapper {
                lib: self.lib,
                profiles: &self.profiles,
                build: &self.build,
                store: &self.store,
            }
        }
    }

    fn as_json(text: &str) -> String {
        serde_json::to_string(&serde_json::from_str::<Value>(text).unwrap()).unwrap()
    }

    fn write(dir: &Dir, name: &str, bytes: &[u8]) -> String {
        let p = dir.path(name);
        fs::write(&p, bytes).unwrap();
        p
    }

    fn strings(v: &Value) -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect()
    }

    fn not_references(list: Vec<String>) -> Vec<String> {
        list.into_iter()
            .filter(|w| !w.contains(" refers to "))
            .collect()
    }

    // ---- the swap, as Python does it (test_swap_exchanges_parts_and_bindings) ----

    #[test]
    fn swap_exchanges_parts_and_bindings_as_python_does() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let path = write(&dir, "sw1.xml", PROFILE_IN);
        let want: Value = serde_json::from_str(SWAP_JSON).unwrap();
        let plan = rig.swapper().plan_swap(
            &stick(LEFT),
            &stick(RIGHT),
            &all(),
            std::slice::from_ref(&path),
        );
        assert!(plan.ok);
        assert_eq!(
            plan.warnings,
            not_references(strings(&want["plan_warnings"]))
        );
        assert!(rig.build.calls().is_empty(), "a plan changes nothing");
        let r = rig.swapper().swap(
            &stick(LEFT),
            &stick(RIGHT),
            &all(),
            std::slice::from_ref(&path),
        );
        assert!(r.ok, "{}", r.error);
        // Both autosaved first, each naming the other (S17, S28).
        let calls = rig.build.calls();
        assert_eq!(
            calls.iter().map(|c| c.reason.as_str()).collect::<Vec<_>>(),
            vec![
                "Autosave: before Swap with Right stick",
                "Autosave: before Swap with Left stick"
            ]
        );
        assert!(calls
            .iter()
            .all(|c| c.trigger == "swap" && c.profiles == vec![path.clone()]));
        assert_eq!(r.autosaves.len(), 2);
        // The module files, the pictures and the profile are Python's.
        assert_eq!(as_json(&rig.store.read("Left stick")), as_json(LEFT_OUT));
        assert_eq!(as_json(&rig.store.read("Right stick")), as_json(RIGHT_OUT));
        assert_eq!(
            rig.store.pictures("Left stick", LEFT_ID),
            strings(&want["left_pictures"])
                .iter()
                .map(|f| format!("pictures/{f}"))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            rig.store.pictures("Right stick", RIGHT_ID),
            strings(&want["right_pictures"])
                .iter()
                .map(|f| format!("pictures/{f}"))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            fs::read(rig.store.root.join("Right stick/pictures/photo.jpg")).unwrap(),
            b"left photo"
        );
        assert_eq!(
            fs::read(rig.store.root.join("Left stick/pictures/map.png")).unwrap(),
            b"right map"
        );
        assert_eq!(fs::read(&path).unwrap(), PROFILE_OUT);
        assert_eq!(
            not_references(r.warnings.clone()),
            not_references(strings(&want["result"]["warnings"]))
        );
        assert_eq!(r.notes, strings(&want["result"]["notes"]));
        assert_eq!(r.label, "Swap Left stick with Right stick");
        assert_eq!(
            r.changed.len() + r.failed.len(),
            0,
            "Swap reports through notes, not changed"
        );
        // What Undo needs.
        let last = lib.last_change().unwrap();
        assert_eq!(last["op"], "swap");
        assert_eq!(last["label"], want["last"][0][2]);
        let detail = &last["detail"];
        assert_eq!(detail["first"], serde_json::json!(["Left stick", LEFT_ID]));
        assert_eq!(
            detail["second"],
            serde_json::json!(["Right stick", RIGHT_ID])
        );
        assert_eq!(detail["parts"], want["last"][0][3]["parts"]);
        assert_eq!(detail["profiles"], serde_json::json!([path]));
        assert_eq!(detail["has"], want["last"][0][3]["has"]);
    }

    #[test]
    fn swap_bindings_only_leaves_the_module_files() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let path = write(&dir, "sw1.xml", PROFILE_IN);
        let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
        let r = rig.swapper().swap(
            &stick(LEFT),
            &stick(RIGHT),
            &["bindings".to_owned()],
            std::slice::from_ref(&path),
        );
        assert!(r.ok, "{}", r.error);
        assert_eq!(
            (rig.store.read("Left stick"), rig.store.read("Right stick")),
            before
        );
        assert_eq!(fs::read(&path).unwrap(), PROFILE_OUT);
    }

    #[test]
    fn a_profile_that_cant_be_read_is_named_and_the_others_still_change() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let saved = write(&dir, "saved.xml", PROFILE_IN);
        let missing = dir.path("missing.xml");
        let r = rig.swapper().swap(
            &stick(LEFT),
            &stick(RIGHT),
            &["bindings".to_owned()],
            &[saved.clone(), missing.clone()],
        );
        assert!(r.ok);
        assert!(
            r.warnings.iter().any(|w| w.contains("missing.xml")),
            "{:?}",
            r.warnings
        );
        assert!(!std::path::Path::new(&missing).exists());
        assert_eq!(fs::read(&saved).unwrap(), PROFILE_OUT);
        let last = lib.last_change().unwrap();
        assert_eq!(last["detail"]["profiles"], serde_json::json!([saved]));
    }

    #[test]
    fn swap_refuses_what_is_not_two_connected_sticks() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib, &dir);
        let keyboard = "00000000-0000-0000-0000-000000000001";
        rig.store.cant_swap.insert(keyboard.to_owned());
        let unplugged = (
            "Unplugged".to_owned(),
            "99999999-9999-9999-9999-999999999999".to_owned(),
        );
        let cases: Vec<(Stick, &str)> = vec![
            (
                ("Keyboard".to_owned(), keyboard.to_owned()),
                "You can't swap the Keyboard.",
            ),
            (stick(LEFT), "Pick two different sticks to swap."),
            (
                unplugged,
                "Unplugged isn't connected: both sticks must be plugged in to swap.",
            ),
            (
                ("Nameless".to_owned(), "nope".to_owned()),
                "Nameless has no device id, so only a stick that's plugged in right now can be swapped.",
            ),
        ];
        for (other, error) in cases {
            let r = rig.swapper().swap(&stick(LEFT), &other, &all(), &[]);
            assert!(!r.ok);
            assert_eq!(r.error, error);
            assert!(rig.build.calls().is_empty());
            assert!(
                !rig.swapper()
                    .plan_swap(&stick(LEFT), &other, &all(), &[])
                    .ok
            );
        }
        let r = rig
            .swapper()
            .swap(&("".to_owned(), "".to_owned()), &stick(RIGHT), &all(), &[]);
        assert_eq!(
            r.error,
            "This device has no device id, so only a stick that's plugged in right now can be swapped."
        );
    }

    /// 10 S71. Old code: both module files were swapped and the open profile refused.
    #[test]
    fn swap_is_refused_while_the_profile_runs() {
        use crate::library_copy::{BatchResult, ChangeFn};
        struct Running(DiskProfiles);
        impl ProfilePort for Running {
            fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
                self.0.read(path, f)
            }
            fn batch(&self, p: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
                self.0.batch(p, label, change)
            }
            fn exists(&self, stored: &str) -> bool {
                self.0.exists(stored)
            }
            fn running(&self) -> bool {
                true
            }
        }
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let path = write(&dir, "sw1.xml", PROFILE_IN);
        let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
        let profiles = Running(DiskProfiles::default());
        let r = Swapper {
            lib: &lib,
            profiles: &profiles,
            build: &rig.build,
            store: &rig.store,
        }
        .swap(
            &stick(LEFT),
            &stick(RIGHT),
            &all(),
            std::slice::from_ref(&path),
        );
        assert_eq!((r.ok, r.error.as_str()), (false, "The profile is running."));
        assert!(rig.build.calls().is_empty(), "no autosave was kept");
        assert_eq!(
            (rig.store.read("Left stick"), rig.store.read("Right stick")),
            before
        );
        assert_eq!(fs::read(&path).unwrap(), PROFILE_IN);
    }

    #[test]
    fn swap_is_refused_when_an_autosave_fails() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let path = write(&dir, "sw1.xml", PROFILE_IN);
        lock(&rig.build.fail).push("Right stick".to_owned());
        let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
        let r = rig.swapper().swap(
            &stick(LEFT),
            &stick(RIGHT),
            &all(),
            std::slice::from_ref(&path),
        );
        assert!(!r.ok);
        assert_eq!(
            r.error,
            "The autosave of Right stick couldn't be kept (disk full), so nothing was swapped."
        );
        assert_eq!(
            (rig.store.read("Left stick"), rig.store.read("Right stick")),
            before
        );
        assert_eq!(fs::read(&path).unwrap(), PROFILE_IN);
        assert!(lib.last_change().is_none());
    }

    #[test]
    fn swap_is_refused_on_a_damaged_module_file() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let path = write(&dir, "sw1.xml", PROFILE_IN);
        rig.store.put("Right stick", "{ not json");
        let left = rig.store.read("Left stick");
        let r = rig.swapper().swap(
            &stick(LEFT),
            &stick(RIGHT),
            &all(),
            std::slice::from_ref(&path),
        );
        assert!(!r.ok);
        assert_eq!(
            r.error,
            "Right stick's module file is damaged and can't be read, so nothing was swapped."
        );
        assert_eq!(rig.store.read("Left stick"), left);
        assert_eq!(fs::read(&path).unwrap(), PROFILE_IN);
        assert!(lib.last_change().is_none());
    }

    #[test]
    fn no_profile_changed_puts_the_module_files_back() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
        let missing = dir.path("missing.xml");
        let r = rig
            .swapper()
            .swap(&stick(LEFT), &stick(RIGHT), &all(), &[missing]);
        assert!(!r.ok);
        assert_eq!(
            r.error,
            "Swap Left stick with Right stick: no profile could be changed. Nothing was swapped."
        );
        assert_eq!(
            (rig.store.read("Left stick"), rig.store.read("Right stick")),
            before
        );
        // The picture the swap copied in is taken out again.
        assert_eq!(
            rig.store.pictures("Left stick", LEFT_ID),
            vec!["pictures/photo.jpg"]
        );
        assert_eq!(
            rig.store.pictures("Right stick", RIGHT_ID),
            vec!["pictures/map.png"]
        );
        assert!(lib.last_change().is_none());
    }

    #[test]
    fn a_failed_module_write_puts_back_what_was_written() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        *lock(&rig.store.fail_second_write) = true;
        let before = (rig.store.read("Left stick"), rig.store.read("Right stick"));
        let r = rig.swapper().swap(&stick(LEFT), &stick(RIGHT), &all(), &[]);
        assert!(!r.ok);
        assert_eq!(
            r.error,
            "The module files couldn't be written (disk full), so nothing was swapped."
        );
        assert_eq!(
            (rig.store.read("Left stick"), rig.store.read("Right stick")),
            before
        );
        assert_eq!(
            rig.store.pictures("Right stick", RIGHT_ID),
            vec!["pictures/map.png"]
        );
    }

    #[test]
    fn controls_one_stick_lacks_stay_and_references_are_listed() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let mut rig = Rig::new(&lib, &dir);
        rig.store.refs = vec![
            DeviceRef {
                label: "Condition".into(),
                device: LEFT_ID.into(),
                kind: "button".into(),
                number: 12,
            },
            DeviceRef {
                label: "Condition".into(),
                device: LEFT_ID.into(),
                kind: "button".into(),
                number: 12,
            },
            DeviceRef {
                label: "Script mine".into(),
                device: RIGHT_ID.into(),
                kind: "button".into(),
                number: 3,
            },
        ];
        let path = write(&dir, "sw1.xml", PROFILE_IN);
        let plan = rig.swapper().plan_swap(
            &stick(LEFT),
            &stick(RIGHT),
            &["bindings".to_owned()],
            &[path],
        );
        // Left's Button 12 isn't on Right; Right's Button 3 is on Left: listed once, only the first.
        let refs: Vec<&String> = plan
            .warnings
            .iter()
            .filter(|w| w.contains(" refers to "))
            .collect();
        assert_eq!(
            refs,
            vec!["Condition in sw1 refers to Left stick Button 12; Right stick has no Button 12. The reference moves with the swap and isn't changed: check it."]
        );
    }

    #[test]
    fn the_same_module_file_for_both_is_left_alone() {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib, &dir);
        let same = |_: &str| -> String { String::new() };
        let _ = same;
        // One name for both sticks: one module file.
        rig.store.put("Left stick", LEFT_IN);
        let before = rig.store.read("Left stick");
        let r = rig.swapper().swap(
            &("Left stick".to_owned(), LEFT_ID.to_owned()),
            &("Left stick".to_owned(), RIGHT_ID.to_owned()),
            &["setup".to_owned()],
            &[],
        );
        assert!(r.ok, "{}", r.error);
        assert_eq!(rig.store.read("Left stick"), before);
        assert_eq!(*lock(&rig.store.writes), 0);
    }

    #[test]
    fn normal_ref_and_the_picture_refs_follow_store() {
        assert_eq!(normal_ref("pictures/a.png"), "pictures/a.png");
        assert_eq!(normal_ref("old\\b.png"), "pictures/b.png");
        assert_eq!(normal_ref("file:///x/y.png"), "file:///x/y.png");
        assert_eq!(normal_ref("C:\\x\\y.png"), "C:\\x\\y.png");
        assert_eq!(normal_ref("  "), "");
        let doc: Map<String, Value> = serde_json::from_str(
            r#"{"nodes":[{"shape":"image","src":" pictures/a.png "},{"kind":"image","src":"pictures/b.png"},{"kind":"draw","src":"x"},{"group":[{"shape":"image","src":"pictures/a.png"}]}]}"#,
        )
        .unwrap();
        assert_eq!(named_refs(&doc), vec!["pictures/a.png", "pictures/b.png"]);
        let mut v = Value::Object(doc);
        rewrite_refs(
            &mut v,
            &BTreeMap::from([("pictures/a.png".to_owned(), "pictures/a_2.png".to_owned())]),
        );
        assert!(v.to_string().contains("pictures/a_2.png"));
        assert!(v.to_string().contains("pictures/b.png"));
    }
}
