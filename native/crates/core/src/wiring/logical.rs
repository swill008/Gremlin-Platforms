// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device: its file rows, controls and the values it holds.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::state::neutral;
use crate::event::{InputType, InputValue};
use crate::output::ButtonHolds;
use crate::pyfloat::python_float;
use crate::sync::lock;

/// Why a Logical Device file row was not kept.
pub(super) enum LoadRefusal {
    /// A row load error: its text as is.
    Value(&'static str),
    /// A `GremlinError`: its text logs when made; the note shows it bare (27 a).
    Gremlin(crate::error::ErrorText),
    /// A `ValueError` with a text made for the row.
    Text(String),
    /// A uid (in the canonical case) an earlier row has: `from_rows` names the reason
    /// (`logical_rows::same_uid_reason`).
    SameUid(String),
}

impl LoadRefusal {
    pub(super) fn shown(&self) -> String {
        match self {
            Self::Value(t) => (*t).to_owned(),
            Self::Text(t) => t.clone(),
            Self::SameUid(_) => crate::logical_rows::SAME_UID_REASON.to_owned(),
            // The note says the reason in plain words, as the OSC note does.
            Self::Gremlin(t) => t.as_str().to_owned(),
        }
    }
}

/// One file row as `LogicalRows._load_entry` + `create` read it; `labels` gains the new
/// control's label only when the row is kept.
pub(super) fn load_row(
    row: &serde_json::Value,
    kept: &[LogicalControl],
    claimed: &[(InputType, i64)],
    labels: &mut HashMap<String, (InputType, u32)>,
    names: &mut HashMap<(InputType, u32), (String, bool)>,
) -> std::result::Result<(LogicalControl, Option<String>), LoadRefusal> {
    use serde_json::Value as J;
    let J::Object(entry) = row else {
        return Err(LoadRefusal::Value("not a control"));
    };
    let input_type = match entry.get("type") {
        Some(J::String(name)) => {
            // `to_enum` lower-cases but doesn't trim.
            let ty = (name.trim() == name)
                .then(|| {
                    // Quiet: the one ERROR line is the refusal's below.
                    let _quiet = crate::error::Quiet::enter();
                    InputType::from_name(name).ok()
                })
                .flatten()
                .ok_or_else(|| {
                    LoadRefusal::Gremlin(crate::error::ErrorText::made(
                        "the type isn't one the program knows",
                    ))
                })?;
            if !matches!(
                ty,
                InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
            ) {
                return Err(LoadRefusal::Value("unknown control type"));
            }
            ty
        }
        _ => return Err(LoadRefusal::Value("unknown control type")),
    };
    let not_number = LoadRefusal::Value("the control number isn't a number");
    let value: f64 = match entry.get("id") {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        // Surrounding whitespace is allowed.
        Some(J::String(text)) => python_float(text).ok_or(not_number)?,
        _ => return Err(LoadRefusal::Value("no control number")),
    };
    if !value.is_finite() {
        return Err(LoadRefusal::Value("the control number isn't a number"));
    }
    if value.fract() != 0.0 || value < 1.0 {
        return Err(LoadRefusal::Value(
            "the control number isn't a whole number from 1",
        ));
    }
    // The old program kept any size of whole number; control numbers here are u32 (the profile
    // and event types are too), so a larger one can't be held (RUST-LD-BIGID).
    if value > f64::from(u32::MAX) {
        return Err(LoadRefusal::Value(
            "the control number is too large for this program",
        ));
    }
    let mut texts: [String; 4] = Default::default();
    for (slot, key) in texts
        .iter_mut()
        .zip(["label", "user-label", "group", "uid"])
    {
        match entry.get(key) {
            None | Some(J::Null) => {}
            // C3: a uid in the one canonical case, as the actions hold it.
            Some(J::String(text)) if key == "uid" => {
                *slot = crate::pack_refs::canonical_logical_uid(text);
            }
            Some(J::String(text)) => slot.clone_from(text),
            Some(_) => return Err(LoadRefusal::Text(format!("{key} isn't text"))),
        }
    }
    let [label, user_label, _, uid] = texts;
    if !uid.is_empty() && kept.iter().any(|c| c.uid == uid) {
        return Err(LoadRefusal::SameUid(uid));
    }
    if !label.is_empty() && labels.contains_key(&label) {
        return Err(LoadRefusal::Gremlin(crate::error::ErrorText::made(
            format!("An input named {label} already exists"),
        )));
    }
    // The number: the editor's rule, from its one owner (C2, `osc_rows::number_at_load`), so
    // the two never disagree.
    #[allow(clippy::cast_possible_truncation)]
    let own = value as i64;
    let chosen = crate::osc_rows::number_at_load(
        input_type,
        Some(own),
        |n| {
            kept.iter()
                .any(|c| c.input_type == input_type && i64::from(c.id) == n)
        },
        claimed,
    );
    let moved =
        (chosen != own).then(|| crate::logical_rows::moved_name(&label, input_type, own, chosen));
    let id = u32::try_from(chosen).unwrap_or(u32::MAX);
    let label = if label.is_empty() {
        let word = match input_type {
            InputType::JoystickAxis => "Axis",
            InputType::JoystickButton => "Button",
            _ => "Hat",
        };
        let base = format!("{word} {id}");
        let (mut name, mut copy) = (base.clone(), 1);
        while labels.contains_key(&name) {
            copy += 1;
            name = format!("{base} ({copy})");
        }
        name
    } else {
        label
    };
    labels.insert(label, (input_type, id));
    // `second_name` (the user's name, when it says more than the system name) and
    // `hide_system` (only with a second name).
    let user_label = user_label.trim().to_owned();
    let second = !user_label.is_empty() && user_label != system_name(input_type, id);
    let hidden = matches!(entry.get("hide-system"), Some(J::Bool(true)));
    names.insert(
        (input_type, id),
        (
            if second { user_label } else { String::new() },
            hidden && second,
        ),
    );
    Ok((
        LogicalControl {
            input_type,
            id,
            uid,
        },
        moved,
    ))
}

/// One Logical Device control (`LogicalRows.Input`): its type, number and permanent uid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalControl {
    pub input_type: InputType,
    pub id: u32,
    pub uid: String,
}

/// The Logical Device's controls and their values. A shared handle: clones see the same values, so
/// Map to Logical Device's writes are what Condition reads. The app hands in the controls of the
/// Logical Device module file (D-04-LD-FILE).
#[derive(Clone, Default)]
pub struct LogicalDevice {
    pub(super) controls: Arc<Vec<LogicalControl>>,
    pub(super) values: LogicalValues,
    /// Label -> control, set by [`LogicalDevice::with_labels`].
    labels: Arc<HashMap<String, (InputType, u32)>>,
    /// Per control, the user's name (empty: none) and the hide-system flag, as the module file
    /// gives them (`second_name`, `hide_system`); only [`LogicalDevice::from_rows`] sets them.
    pub(super) names: Arc<HashMap<(InputType, u32), (String, bool)>>,
    /// Who holds each button down through Map to Logical Device.
    holds: Arc<Mutex<ButtonHolds>>,
}

/// The Logical Device's live values, one map shared by the rows' owner
/// (`core::logical_device`) and every Run device made from it.
pub type LogicalValues = Arc<Mutex<HashMap<(InputType, u32), InputValue>>>;

/// `Input.system_name`: "Button 3".
pub(super) fn system_name(input_type: InputType, id: u32) -> String {
    let word = match input_type {
        InputType::JoystickAxis => "Axis",
        InputType::JoystickButton => "Button",
        _ => "Hat",
    };
    format!("{word} {id}")
}

impl LogicalDevice {
    pub fn new(controls: Vec<LogicalControl>) -> Self {
        Self {
            controls: Arc::new(controls),
            values: Arc::default(),
            labels: Arc::default(),
            names: Arc::default(),
            holds: Arc::default(),
        }
    }

    /// The Run's device over the rows' owner: its controls, labels and names as the
    /// rows hold them now, its values the owner's own map, so what the Run writes the
    /// Logical page reads and a Stop's reset reaches both.
    pub fn from_parts(
        controls: Vec<LogicalControl>,
        labels: HashMap<String, (InputType, u32)>,
        names: HashMap<(InputType, u32), (String, bool)>,
        values: LogicalValues,
    ) -> Self {
        Self {
            controls: Arc::new(controls),
            values,
            labels: Arc::new(labels),
            names: Arc::new(names),
            holds: Arc::default(),
        }
    }

    /// `Input.choice_label`: "Button 3 — Fire", the user's name alone when the system name is
    /// hidden, the system name when there is no user name.
    pub fn choice_label(&self, input_type: InputType, id: u32) -> String {
        let system = system_name(input_type, id);
        match self.names.get(&(input_type, id)) {
            Some((second, hidden)) if !second.is_empty() => {
                if *hidden {
                    second.clone()
                } else {
                    format!("{system} — {second}")
                }
            }
            _ => system,
        }
    }

    /// The controls' labels from the module file, one per control in order (None or ""
    /// when the file gives none), as `create` makes them: the given label, else
    /// "{Type} {number}" with the lowest free " (2)", " (3)"... when that name is taken. A
    /// given label already taken names nothing (that control is refused).
    #[must_use]
    pub fn with_labels(mut self, given: &[Option<String>]) -> Self {
        let mut labels: HashMap<String, (InputType, u32)> = HashMap::new();
        for (control, label) in self.controls.iter().zip(given) {
            let key = (control.input_type, control.id);
            match label.as_deref().filter(|l| !l.is_empty()) {
                Some(label) => {
                    labels.entry(label.to_owned()).or_insert(key);
                }
                None => {
                    let word = match control.input_type {
                        InputType::JoystickAxis => "Axis",
                        InputType::JoystickButton => "Button",
                        _ => "Hat",
                    };
                    let base = format!("{word} {}", control.id);
                    let (mut label, mut copy) = (base.clone(), 1);
                    while labels.contains_key(&label) {
                        copy += 1;
                        label = format!("{base} ({copy})");
                    }
                    labels.insert(label, key);
                }
            }
        }
        self.labels = Arc::new(labels);
        self
    }

    /// The Logical Device from the module file's control rows, one at a time and in order
    /// as `LogicalRows.load_dict` does: a row that can't be read, or
    /// refuses (a label already taken, a uid already there), is skipped and named in the
    /// returned warnings (also logged, at the `system` target); a number a row kept before
    /// has takes the editor's number (`osc_rows::number_at_load`, C2), and the ones moved
    /// are named in one more warning (`logical_rows::renumbered_warning`); no label is
    /// "Button 3" with the lowest free " (2)", " (3)"...
    pub fn from_rows(rows: &[serde_json::Value]) -> (Self, Vec<String>) {
        let mut controls: Vec<LogicalControl> = Vec::new();
        let mut labels: HashMap<String, (InputType, u32)> = HashMap::new();
        let mut names = HashMap::new();
        let mut warnings = Vec::new();
        let mut kept = Vec::new();
        let mut moved = Vec::new();
        let claimed = crate::logical_rows::claimed_numbers(rows);
        for (index, row) in rows.iter().enumerate() {
            match load_row(row, &controls, &claimed, &mut labels, &mut names) {
                Ok((control, line)) => {
                    controls.push(control);
                    kept.push(index);
                    moved.extend(line);
                }
                Err(error) => {
                    use crate::logical_rows::{first_with_uid, same_uid_reason, skipped_line};
                    let reason = match &error {
                        LoadRefusal::SameUid(uid) => {
                            same_uid_reason(row, first_with_uid(rows, &kept, uid))
                        }
                        other => other.shown(),
                    };
                    let warning = skipped_line(index, row, &reason);
                    log::warn!(target: "system", "{warning}");
                    warnings.push(warning);
                }
            }
        }
        // C2: the controls given a new number, in the editor's one line.
        if let Some(warning) = crate::logical_rows::renumbered_warning(&moved) {
            log::warn!(target: "system", "{warning}");
            warnings.push(warning);
        }
        let ld = Self {
            controls: Arc::new(controls),
            values: Arc::default(),
            labels: Arc::new(labels),
            names: Arc::new(names),
            holds: Arc::default(),
        };
        (ld, warnings)
    }

    /// The control with this label (`device[label]`); None when no control has it.
    pub fn by_label(&self, label: &str) -> Option<(InputType, u32)> {
        self.labels.get(label).copied()
    }

    /// A control's value by its uid, else its label; None: there is none.
    pub fn value_by_name(&self, key: &str) -> Option<InputValue> {
        let (input_type, id) = match self.controls.iter().find(|c| c.uid == key) {
            Some(control) => (control.input_type, control.id),
            None => self.by_label(key)?,
        };
        self.value(input_type, id)
    }

    pub fn controls(&self) -> &[LogicalControl] {
        &self.controls
    }

    pub fn exists(&self, input_type: InputType, id: u32) -> bool {
        self.controls
            .iter()
            .any(|c| c.input_type == input_type && c.id == id)
    }

    /// `resolve_logical_reference`: a uid wins, and one the device lacks is missing (never
    /// re-targeted by number); no uid, the type and number when such a control exists.
    pub fn resolve(&self, uid: &str, input_type: InputType, id: u32) -> Option<(InputType, u32)> {
        if !uid.is_empty() {
            return self
                .controls
                .iter()
                .find(|c| c.uid == uid)
                .map(|c| (c.input_type, c.id));
        }
        self.exists(input_type, id).then_some((input_type, id))
    }

    /// The control's value now (neutral until written); None when there is no such control.
    pub fn value(&self, input_type: InputType, id: u32) -> Option<InputValue> {
        if !self.exists(input_type, id) {
            return None;
        }
        Some(
            lock(&self.values)
                .get(&(input_type, id))
                .copied()
                .unwrap_or(neutral(input_type)),
        )
    }

    /// `Input.update`: sets the control directly; a button let go here forgets who held it.
    pub fn update(&self, input_type: InputType, id: u32, value: InputValue) {
        if value == InputValue::Button(false) {
            lock(&self.holds).overrule(Self::HOLDS, id);
        }
        lock(&self.values).insert((input_type, id), value);
    }

    /// The device number [`ButtonHolds`] keeps this device's buttons under (it has only one).
    const HOLDS: u32 = 0;

    /// Map to Logical Device's button: `source` (one action on its input) holds it or lets
    /// go; the button lets go with its last holder. False when another input still holds it:
    /// nothing changes and nothing is sent.
    pub fn hold_button(&self, id: u32, source: u64, pressed: bool) -> bool {
        {
            let mut holds = lock(&self.holds);
            if pressed {
                holds.press(Self::HOLDS, id, source, true);
            } else if !holds.release(Self::HOLDS, id, source) {
                return false;
            }
        }
        lock(&self.values).insert((InputType::JoystickButton, id), InputValue::Button(pressed));
        true
    }

    /// Forgets every hold; the buttons stay as they are.
    pub fn forget_holds(&self) {
        lock(&self.holds).clear();
    }

    /// Every control back to rest, at Stop (`reset_values`, decision R1, 06 S85).
    pub fn reset_values(&self) {
        self.forget_holds();
        lock(&self.values).clear();
    }
}
