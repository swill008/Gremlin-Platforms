// SPDX-License-Identifier: GPL-3.0-only

//! Ids, input/output kinds, and the claim a module file makes on a device.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::event::InputType;

// ---- Ids and claims -----------------------------------------------------------------------

/// Python `ids.guid_key`: lower case, no braces or dashes; compare with it, never save it.
pub fn guid_key(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .replace('-', "")
        .to_lowercase()
}

/// Python `ids.stored_guid_key`: upper case, no braces or dashes (the files' form).
pub fn stored_guid_key(value: &str) -> String {
    value.to_uppercase().replace(['{', '}', '-'], "")
}

/// What a claim covers (`claim.KINDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Button,
    Axis,
    Hat,
    Key,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Axis => "axis",
            Self::Hat => "hat",
            Self::Key => "key",
        }
    }
}

/// Python `claim.kind_of`: `None` for an input type no claim covers.
pub fn kind_of(input_type: InputType) -> Option<Kind> {
    match input_type {
        InputType::JoystickButton => Some(Kind::Button),
        InputType::JoystickAxis => Some(Kind::Axis),
        InputType::JoystickHat => Some(Kind::Hat),
        InputType::Keyboard => Some(Kind::Key),
        _ => None,
    }
}

/// Python `int(x)` for the values a hand-edited file may hold; `None` where it raises.
pub(super) fn py_int(value: &Value) -> Option<i64> {
    match value {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            // int(3.7) is 3; a float too big for i64 is not an id or a curve value.
            n.as_f64()
                .filter(|f| f.is_finite() && f.abs() < 9.0e18)
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Python `bool(x)`.
pub(super) fn py_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `claim._ints`: the positive whole numbers, in order.
pub(super) fn positive_ints(values: Option<&Value>) -> Vec<u32> {
    values
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(py_int)
                .filter(|&n| n > 0)
                .filter_map(|n| u32::try_from(n).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// A key as a Keyboard claim stores it: scan code, extended flag in bit 16 (`claim.key_id`).
pub fn key_id(scan_code: u32, extended: bool) -> u32 {
    (scan_code & 0xFFFF) | (u32::from(extended) << 16)
}

/// A module file's claim (`claim.read_claim`): which inputs (or outputs) it passes on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Claim {
    pub buttons: BTreeSet<u32>,
    pub axes: BTreeSet<u32>,
    pub hats: BTreeSet<u32>,
    /// Saved order (packed scan code and extended flag).
    pub keys: Vec<u32>,
    pub friendly: Map<String, Value>,
    /// A Keyboard module saved with no key ticked: none pass.
    pub keys_chosen: bool,
}

impl Claim {
    /// The `claim` of a module file; empty when it has none.
    pub fn read(doc: &Map<String, Value>) -> Self {
        let Some(raw) = doc.get("claim").and_then(Value::as_object) else {
            return Self::default();
        };
        Self {
            buttons: positive_ints(raw.get("buttons")).into_iter().collect(),
            axes: positive_ints(raw.get("axes")).into_iter().collect(),
            hats: positive_ints(raw.get("hats")).into_iter().collect(),
            keys: positive_ints(raw.get("keys")),
            friendly: raw
                .get("friendly")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            keys_chosen: raw.get("keysChosen").is_some_and(py_truthy),
        }
    }

    /// Claimed ids of one kind, sorted (`claim.claim_ids`).
    pub fn ids(&self, kind: Kind) -> BTreeSet<u32> {
        match kind {
            Kind::Button => self.buttons.clone(),
            Kind::Axis => self.axes.clone(),
            Kind::Hat => self.hats.clone(),
            Kind::Key => self.keys.iter().copied().collect(),
        }
    }

    /// `claim.claim_allows`.
    pub fn allows(&self, kind: Kind, id: u32) -> bool {
        match kind {
            Kind::Button => self.buttons.contains(&id),
            Kind::Axis => self.axes.contains(&id),
            Kind::Hat => self.hats.contains(&id),
            Kind::Key => self.keys.contains(&id),
        }
    }

    /// True when nothing at all is claimed (`claim.claim_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty()
            && self.axes.is_empty()
            && self.hats.is_empty()
            && self.keys.is_empty()
    }

    /// The user's name for a claimed input ("" when none; `claim.claim_friendly`) with no OSC
    /// rows known: an OSC claim (names by input uid, "osc:<uid>") reads as "".
    pub fn friendly(&self, kind: Kind, id: u32) -> String {
        self.friendly_with(kind, id, &|_, _| None)
    }

    /// `claim.claim_friendly`: an OSC claim keeps names only by input uid ("osc:<uid>",
    /// D-09-OSC-FILE, D-09-OSC-NAMEKEYS), its "button:N" keys are not read; `uid_of` is
    /// the OSC rows' `uid_of(type, number)` (`osc_rows.OscRows.uid_of`).
    pub fn friendly_with(
        &self,
        kind: Kind,
        id: u32,
        uid_of: &dyn Fn(Kind, u32) -> Option<String>,
    ) -> String {
        let name = |key: String| {
            self.friendly
                .get(&key)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .unwrap_or_default()
        };
        if self.friendly.keys().any(|k| k.starts_with("osc:")) {
            return match uid_of(kind, id).filter(|uid| !uid.is_empty()) {
                Some(uid) => name(format!("osc:{uid}")),
                None => String::new(),
            };
        }
        name(format!("{}:{id}", kind.name()))
    }
}

/// `claim.claim_allows_key`: no saved keys pass every key (what Configure shows) unless
/// saved with none ticked; a bare scan code from an older file still counts. No claim at
/// all passes every key too.
pub fn claim_allows_key(claim: Option<&Claim>, scan_code: u32, extended: bool) -> bool {
    let Some(claim) = claim else {
        return true;
    };
    if claim.keys.is_empty() {
        return !claim.keys_chosen;
    }
    let ident = key_id(scan_code, extended);
    claim.keys.contains(&ident) || claim.keys.contains(&(ident & 0xFFFF))
}
