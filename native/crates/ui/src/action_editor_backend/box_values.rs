// SPDX-License-Identifier: GPL-3.0-only

//! The values a box shows as text and edits right on the chart (16 S67, S83-S92, S324-S328; proposal C, the user's
//! answers of 2026-12-24 08:55; contract `claude/plans/2026-12-24-binding-flow-edit-on-chart-contract.md` 3.3).
//!
//! - Each kind declares its values in its own file (`ActionDeclaration::box_values`); the control box's are
//!   [`control::control_values`]. Nothing here lists a kind's values again: the readers go by the declared keys.
//! - [`lines_of`] reads a box's lines from its element only (draw time: no draft, no editor), so the chart stays
//!   cheap.
//! - [`RustEditorBackend::value_choices`], [`RustEditorBackend::check_value`] and [`RustEditorBackend::set_value`]
//!   work on an open editor's box draft, through each kind's own write (`simple_write`, `SendOscCalls::write`,
//!   `MapToXboxCalls::set_target`, `ConditionCalls::set_operator`): the rules and checks the settings window uses.
//!   Nothing reaches the box until the draft is committed (05 S21).
//! - A shared value (an OSC target's address, a Logical Device input's name) is not a box setting: [`check_shared`]
//!   checks the typed text with its owner's own check and gives the [`SharedEdit`] the flow editor makes (S325).
//! - The words an output shows ("vJoy 1 · Button 6") are the row chips' (`binding_summary::action_destination`),
//!   split into parts, never new words.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{json, Value};

use gremlin_core::action_registry::{self, BoxValue, SharedItem, ValueEditor};
use gremlin_core::event::InputType;
use gremlin_core::flow_insert::shared_edit::SharedEdit;
use gremlin_core::health::used_twice::UsedTwice;
use gremlin_core::health::{Facts, Row};
use gremlin_core::logical_rows::LogicalRow;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::owners::Doc;
use gremlin_core::profile_xml::{Element, Profile};
use gremlin_core::usages::shared_items::SharedRef;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;

use super::{CallCx, RustEditorBackend};
use crate::editor_error::EditorError;

pub mod control;
mod logical;
mod modes;
mod osc;
mod outputs;
mod table;

#[cfg(test)]
mod tests;

// The control box's values (3.11) by the one path its callers use.
pub use control::{control_check, control_choices, control_lines, control_values, control_write};

/// How two values on one line are joined (C-4): the row chips' joiner, drawn in the note grey.
pub const JOINER: &str = gremlin_core::binding_summary::CHIP_JOINER;

/// One part of a box's text line: a value (a click edits it) or a joining word (grey, not clickable).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValuePart {
    /// The declared key; None for a joining word ("Switch to", " · ").
    pub key: Option<&'static str>,
    pub text: String,
    /// Red: the part names something that can't be sent (a vJoy output not claimed, an OSC target that is gone);
    /// the box's existing "can't send" mark stays the one error mark.
    pub cant_send: bool,
}

impl ValuePart {
    pub fn value(key: &'static str, text: impl Into<String>) -> Self {
        Self {
            key: Some(key),
            text: text.into(),
            cant_send: false,
        }
    }

    pub fn word(text: impl Into<String>) -> Self {
        Self {
            key: None,
            text: text.into(),
            cant_send: false,
        }
    }
}

/// A line's text as drawn: its parts one after the other.
pub fn joined(line: &[ValuePart]) -> String {
    line.iter().map(|p| p.text.as_str()).collect()
}

/// What the readers ask, read once before the profile's lock (R7): the usage facts (vJoy claims and the driver's
/// ids, the row chips' names), the vJoy devices that have an output module, OSC's targets as every reader sees them
/// (the pending list when one waits, else the file's: D-OWNERS 7.1), the Logical Device's rows, and the outputs in
/// use with the rows they were found in (`health::used_twice::outputs_in_use` over `health::rows_of`, 6.2).
#[derive(Clone, Default)]
pub struct ValueFacts {
    /// None: nothing known yet (no device read, nothing claimed).
    pub facts: Option<Arc<dyn UsageFacts + Send + Sync>>,
    /// The vJoy devices that have an output module, in number order (the Map to vJoy window's `vjoy_devices`).
    pub vjoy_devices: Vec<u32>,
    pub osc_targets: Vec<Doc>,
    pub logical: Vec<LogicalRow>,
    pub rows: Vec<Row>,
    pub in_use: Arc<Vec<UsedTwice>>,
}

impl ValueFacts {
    /// The usage facts, or [`NO_FACTS`] while none are known.
    pub fn usage(&self) -> &dyn UsageFacts {
        match &self.facts {
            Some(facts) => &**facts,
            None => &NO_FACTS,
        }
    }
}

/// The facts while the program has none to give: nothing plugged in, claimed or listed.
pub struct NoFacts;

/// The one [`NoFacts`].
pub static NO_FACTS: NoFacts = NoFacts;

impl Facts for NoFacts {
    fn plugged(&self, _: &str, _: &str) -> bool {
        false
    }
    fn device_name(&self, _: &str, held: &str) -> String {
        held.to_owned()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        0
    }
    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for NoFacts {}

/// What a box's lines know of the binding it is drawn for: the profile, and its control's device (a Condition's
/// test of that device names the control alone, as picture 03 does).
#[derive(Clone, Copy)]
pub struct Own<'a> {
    pub profile: &'a Profile,
    pub device: Option<&'a str>,
}

/// The state of one row of a value's list (3.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceState {
    Normal,
    /// Another control sends to it in a mode this box runs in (Health's Used twice rule): grey, still choosable.
    Used,
    /// The output module doesn't claim it: dimmed, "(not claimed)" in red, not choosable.
    NotClaimed,
    /// "New Mode..." (C-7).
    New,
}

/// One row of a value's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// What `box.value.set` takes as `to`.
    pub value: Value,
    /// "Button 2", "Combat", "New Mode...".
    pub text: String,
    /// The small grey words after a used row: "used by Test Stick · Button 3" (C-5b); "" for none.
    pub note: String,
    pub state: ChoiceState,
    /// The tooltip (3.6); "" for none.
    pub tip: String,
    /// The box's value now.
    pub ticked: bool,
}

impl Choice {
    pub fn normal(value: Value, text: impl Into<String>, ticked: bool) -> Self {
        Self {
            value,
            text: text.into(),
            note: String::new(),
            state: ChoiceState::Normal,
            tip: String::new(),
            ticked,
        }
    }
}

/// The values a kind declares, in line order (none for a kind the registry doesn't declare).
pub fn declared(tag: &str) -> &'static [BoxValue] {
    action_registry::get(tag).map_or(&[], |d| d.box_values)
}

/// One declared value of a kind.
pub fn declared_value(tag: &str, key: &str) -> Result<&'static BoxValue, EditorError> {
    declared(tag)
        .iter()
        .find(|v| v.key == key)
        .ok_or_else(|| EditorError::NoSuchPart(format!("'{tag}' has no value '{key}'")))
}

/// The shared item a kind's value belongs to (an OSC target's address, a Logical Device input's name, Change Mode's
/// mode), read from the kind's declared [`BoxValue::shared`]; None for a value of the box's own. The one reader every
/// caller asks (the chart's lines, the flow editor's value path), so no list of shared values is kept elsewhere.
pub fn shared_of(kind: &str, key: &str) -> Option<SharedItem> {
    declared(kind).iter().find(|v| v.key == key)?.shared
}

/// The box's own shared item for its value `key`, with the item's shown name (3.7), on top of [`shared_of`]: a Send
/// OSC box's target (by id), the Logical Device input a box sends to (by uid), Change Mode's mode. None for a value
/// of the box's own, Reply to sender, or an item the box names that isn't there.
pub fn shared_item_of(
    action: &Element,
    key: &str,
    facts: &ValueFacts,
) -> Option<(SharedRef, String)> {
    match shared_of(action.attribute("type").unwrap_or_default(), key)? {
        SharedItem::OscTarget => osc::shared_target(action, facts),
        SharedItem::LogicalInput => logical::shared_input(action, facts),
        SharedItem::Mode => modes::shared_mode(action),
    }
}

/// One value's words on its line, with the joining words that belong to it.
#[derive(Clone, Debug)]
pub(crate) struct Seg {
    pub line: u8,
    pub parts: Vec<ValuePart>,
}

impl Seg {
    /// The value's text on its declared line.
    pub fn of(value: &BoxValue, text: impl Into<String>) -> Self {
        Self {
            line: value.line,
            parts: vec![ValuePart::value(value.key, text)],
        }
    }

    /// The value part red ("can't send").
    pub fn red(mut self, cant_send: bool) -> Self {
        for part in self.parts.iter_mut().filter(|p| p.key.is_some()) {
            part.cant_send = cant_send;
        }
        self
    }

    /// A joining word before the value ("Switch" + " to " + "Combat").
    pub fn after(mut self, word: impl Into<String>) -> Self {
        self.parts.insert(0, ValuePart::word(word));
        self
    }
}

/// The segments of a kind's values, by line, into lines: two values on a line are joined by [`JOINER`] unless a
/// joining word already stands between them. An empty line is left out.
pub(crate) fn join_lines(segs: &[Seg]) -> Vec<Vec<ValuePart>> {
    let mut lines = Vec::new();
    for n in 1..=3u8 {
        let mut line: Vec<ValuePart> = Vec::new();
        for seg in segs.iter().filter(|s| s.line == n && !s.parts.is_empty()) {
            let glued = line.last().is_some_and(|p| p.key.is_none())
                || seg.parts.first().is_some_and(|p| p.key.is_none());
            if !line.is_empty() && !glued {
                line.push(ValuePart::word(JOINER));
            }
            line.extend(seg.parts.iter().cloned());
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// Draw time (16 S67): the box's lines, from its element only. A value that doesn't apply now (Wait's count when it
/// doesn't repeat by count, Map to Mouse's button in Motion) isn't shown; an empty text isn't drawn (it is reached by
/// Tab, F2 or the settings window, as the control box's Note).
pub fn lines_of(action: &Element, facts: &ValueFacts, own: Own<'_>) -> Vec<Vec<ValuePart>> {
    let tag = action.attribute("type").unwrap_or_default();
    join_lines(&segments(tag, action, facts, own))
}

fn segments(tag: &str, action: &Element, facts: &ValueFacts, own: Own<'_>) -> Vec<Seg> {
    let values = declared(tag);
    match tag {
        "map-to-vjoy" | "map-to-xbox" | "map-to-mouse" => outputs::segments(values, action, facts),
        "send-osc" => osc::segments(values, action, facts),
        "map-to-logical-device" => logical::segments(values, action, facts),
        "change-mode" | "condition" => modes::segments(values, action, facts, own),
        _ => table::segments(values, action, facts),
    }
}

/// A shared value's typed text checked by its owner's own check, as it is typed (C-3's red frame) and again at Enter
/// (3.7): Ok the edit to make, Err the owner's own sentence.
pub fn check_shared(
    item: &SharedRef,
    key: &str,
    text: &str,
    facts: &ValueFacts,
) -> Result<SharedEdit, String> {
    match item {
        SharedRef::OscTarget(id) if key == "target_address" => osc::check_address(id, text, facts),
        SharedRef::LogicalInput(uid) if key == "name" => logical::name_edit(uid, text, facts),
        _ => Err(format!("'{key}' is not a shared value of this item.")),
    }
}

/// A Number value's text: `scale` times the stored value with `decimals` after the point, then `unit` ("250 ms").
pub fn number_text(editor: &ValueEditor, stored: f64) -> String {
    match editor {
        ValueEditor::Number {
            decimals,
            scale,
            unit,
            ..
        } => {
            let shown = stored * scale;
            // No "-0.00".
            let shown = if shown == 0.0 { 0.0 } else { shown };
            format!("{shown:.*}{unit}", usize::from(*decimals))
        }
        _ => stored.to_string(),
    }
}

/// A typed number in the value's shown units ("300", "300 ms") as the stored value, kept inside the form's range.
pub fn number_of(editor: &ValueEditor, text: &str) -> Result<f64, String> {
    let ValueEditor::Number {
        min,
        max,
        scale,
        unit,
        decimals,
        ..
    } = editor
    else {
        return Err("This value is not a number.".to_owned());
    };
    let trimmed = text.trim();
    let bare = trimmed.strip_suffix(unit.trim()).unwrap_or(trimmed).trim();
    let shown: f64 = bare.parse().map_err(|_| {
        let digits = usize::from(*decimals);
        format!(
            "Type a number from {:.*} to {:.*}.",
            digits,
            min * scale,
            digits,
            max * scale
        )
    })?;
    if !shown.is_finite() || *scale == 0.0 {
        return Err("Type a number.".to_owned());
    }
    Ok((shown / scale).clamp(*min, *max))
}

/// What a typed Number that can't be read is answered (a draft word).
const TYPE_A_NUMBER: &str = "Type a number.";

impl RustEditorBackend {
    /// The list of a List value, the form's own choices (each family's), with their states (3.6).
    pub fn value_choices(
        &self,
        cx: &CallCx<'_>,
        key: &str,
        facts: &ValueFacts,
    ) -> Result<Vec<Choice>, EditorError> {
        let value = declared_value(&cx.record.tag, key)?;
        if value.editor != ValueEditor::List {
            return Err(EditorError::WrongType(format!("'{key}' is not a list")));
        }
        match cx.record.tag.as_str() {
            "map-to-vjoy" | "map-to-xbox" => outputs::choices(cx, value, facts),
            "send-osc" => osc::choices(cx, value, facts),
            "map-to-logical-device" => logical::choices(cx, value, facts),
            "change-mode" | "condition" => modes::choices(cx, value),
            _ => table::choices(cx, value),
        }
    }

    /// The check a typed text of the box's own value gets as it is typed (C-3's red frame): the stored value the text
    /// means (a Number kept inside its range), or the owner's own sentence. `set_value` takes the same typed text.
    pub fn check_value(&self, cx: &CallCx<'_>, key: &str, text: &str) -> Result<Value, String> {
        let value = declared_value(&cx.record.tag, key).map_err(|e| e.to_string())?;
        if value.shared.is_some() {
            return Err(format!("'{key}' is shared: it is checked by its owner."));
        }
        match value.editor {
            ValueEditor::Number { .. } => {
                number_of(&value.editor, text).map(|n| table::number_json(&cx.record.tag, key, n))
            }
            ValueEditor::Text if cx.record.tag == "send-osc" => osc::check_text(key, text),
            ValueEditor::Text => Ok(json!(text)),
            ValueEditor::List | ValueEditor::Card => {
                Err(format!("'{key}' is not typed: pick it from its list."))
            }
        }
    }

    /// The change into the editor's box draft, through the kind's own write: the same rules and checks the window
    /// uses. A shared value goes through [`check_shared`] and the flow editor's shared path instead; a Card is the
    /// settings window's. `facts` are the list's (read before the lock, R7): a vJoy output the module doesn't claim
    /// is refused with its tooltip's sentence, as the list shows it (answer 6): [`outputs::write`] is the one owner of
    /// that refusal, so no caller checks it again.
    ///
    /// A Number's `to` is the typed text as shown ("250 ms", "0.05") or a JSON number in the shown units; it goes
    /// through [`number_of`] (the unit stripped, divided by `scale`, kept inside `min..=max` in stored units), and
    /// text that is no number is refused with "Type a number.".
    /// New Mode... (3.4): Change Mode's box takes a mode the same step makes (the caller's `make_mode_for_box`), so
    /// the known-mode check of [`Self::set_value`] doesn't apply.
    pub fn set_new_mode(&self, cx: &CallCx<'_>, name: &str) -> Result<(), EditorError> {
        modes::write_new_mode(self, cx, name)
    }

    pub fn set_value(
        &self,
        cx: &CallCx<'_>,
        key: &str,
        to: &Value,
        facts: &ValueFacts,
    ) -> Result<(), EditorError> {
        let value = declared_value(&cx.record.tag, key)?;
        if value.shared.is_some() && value.editor != ValueEditor::List {
            return Err(EditorError::Refused(format!(
                "'{key}' is shared: it changes every box that uses it."
            )));
        }
        if value.editor == ValueEditor::Card {
            return Err(EditorError::Refused(format!(
                "'{key}' is edited in the box's settings."
            )));
        }
        let stored;
        let to = if matches!(value.editor, ValueEditor::Number { .. }) {
            let text = match to {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(EditorError::BadValue(TYPE_A_NUMBER.to_owned())),
            };
            let n = number_of(&value.editor, &text)
                .map_err(|_| EditorError::BadValue(TYPE_A_NUMBER.to_owned()))?;
            stored = table::number_json(&cx.record.tag, key, n);
            &stored
        } else {
            to
        };
        match cx.record.tag.as_str() {
            "map-to-vjoy" | "map-to-xbox" => outputs::write(self, cx, value, to, facts),
            "send-osc" => osc::write(cx, value, to),
            "map-to-logical-device" => logical::write(self, cx, value, to, facts),
            "change-mode" | "condition" => modes::write(self, cx, value, to),
            _ => table::write(self, cx, value, to),
        }
    }
}
