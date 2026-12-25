// SPDX-License-Identifier: GPL-3.0-only

//! Editing a box's values right on the chart (16 S83-S92, S324-S328; the user's proposal C,
//! 2026-12-24; contract 3.4): the one open in-place editor ([`ValueEdit`]), the list, the check
//! as it is typed, and the change itself as one named step on the profile's one Undo list.
//!
//! A value of the box itself goes through the same draft the settings window uses: a draft of
//! the one box (`open_box_draft`), the kind's own write into it (`box_values`' `set_value`, the
//! form's rules and checks), then one step that commits it (`commit_box_draft`: its fingerprint
//! check, 16 S87; fewer points take their connections, 16 S23; nothing changed is no step, 05
//! S24). A shared item's value (an OSC target's address, a Logical Device input's name; 16 S325)
//! is changed in memory by its owner and kept on the Undo list as a page step (3.7). New Mode...
//! makes the mode and picks it in one step (3.4). The control box's values are
//! [`super::control_values`]'s.
//!
//! Answers: `value_edit`, `value_choices` and `value_check` answer JSON; `value_set` and
//! `value_cancel` answer "" when done, else the sentence. A box or value that isn't there is
//! `{"error", "code"}` in every call (`not_found`, `bad_args`). No env call is made inside
//! `with_profile` (R7): the facts are read first, and the family writes take the lock
//! themselves.

use std::sync::Arc;

use gremlin_core::action_registry::{self, BoxValue, SharedItem, ValueEditor};
use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::modes::clean_mode_name;
use gremlin_core::profile_model::{box_name, DraftId, PagePart, Refusal, StepKind, StepPlace};
use gremlin_core::usages::shared_items::{boxes_using, SharedRef};
use serde_json::{json, Value};

use super::{FlowEditor, NO_PROFILE};
use crate::action_editor_backend::box_values::{self, Choice, ChoiceState, ValueFacts};
use crate::action_editor_backend::{CallCx, RustEditorBackend};
use crate::backends::flow_shared;
use crate::editor_error::EditorError;

/// `flowEditor.box.value.cancel` with nothing open (contract 4).
pub const NO_VALUE_OPEN: &str = "No box's value is open.";
/// New Mode... with no name (`add_mode`'s own words, 04 S40).
pub const MODE_NEEDS_NAME: &str = "A mode needs a name.";
/// New Mode... with a name another mode has (Manage Modes' own words, 04 S40).
pub const NAME_TAKEN: &str = "That name is taken.";
/// The program has no editors' backend yet (before it is set up, or after the end).
const NO_BACKEND: &str = "The action editors aren't ready yet.";
/// The program has no shared items' owner installed (3.8).
const NO_SHARED_WORLD: &str = "The shared settings aren't ready yet.";

/// The one open in-place editor (one at a time; 3.4).
#[derive(Clone, Debug)]
pub struct ValueEdit {
    pub box_id: String,
    pub key: &'static str,
    pub editor: ValueEditor,
    /// Some for a shared item edited as one item (3.7): every box that uses it changes.
    pub shared: Option<SharedRef>,
    /// The profile the editor was opened on (05 S26: another profile opening cancels it).
    pub profile: Option<u64>,
}

/// A value named by a call: the box, its declared value, its shown text and, for a shared item,
/// the item with its name.
pub(super) struct Found {
    pub box_id: String,
    pub box_name: String,
    /// The box is a control box (a start, 3.11).
    pub control: bool,
    pub value: BoxValue,
    pub text: String,
    pub shared: Option<(SharedRef, String)>,
}

/// A naming error, answered as `{"error", "code"}` (13 S170).
pub(super) struct Named {
    pub sentence: String,
    pub code: &'static str,
}

impl Named {
    pub(super) fn json(&self) -> String {
        json!({"error": self.sentence, "code": self.code}).to_string()
    }
}

/// An open one-value draft and its editor (3.4 step 3).
pub(super) struct Session {
    pub backend: Arc<RustEditorBackend>,
    pub draft: DraftId,
    pub handle: u64,
}

/// The editor's word for QML and the control API (contract 4).
pub fn editor_word(editor: ValueEditor) -> &'static str {
    match editor {
        ValueEditor::List => "list",
        ValueEditor::Number { .. } => "number",
        ValueEditor::Text => "text",
        ValueEditor::Card => "card",
    }
}

/// The shared item's word in chart_json and the control API (3.5).
pub fn item_word(item: &SharedRef) -> &'static str {
    match item {
        SharedRef::OscTarget(_) => "oscTarget",
        SharedRef::LogicalInput(_) => "logicalInput",
        SharedRef::Mode(_) => "mode",
    }
}

/// The shared item's id in chart_json (3.5).
pub fn item_id(item: &SharedRef) -> &str {
    match item {
        SharedRef::OscTarget(id) | SharedRef::LogicalInput(id) | SharedRef::Mode(id) => id,
    }
}

/// An item that is edited as one item on the box (3.7). A mode is not: picking another mode
/// changes this box only, and a mode is renamed in Manage Modes, never on the box (3.10 n).
fn edited_as_shared(item: SharedItem) -> bool {
    !matches!(item, SharedItem::Mode)
}

/// "a, b and c" (3.10 q).
pub(super) fn joined(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The typed text a `to` carries: a string as it is, anything else as JSON text.
pub(super) fn text_of(to: &Value) -> String {
    to.as_str().map_or_else(|| to.to_string(), str::to_owned)
}

/// The words of a choice's state (contract 4).
pub fn state_word(state: &ChoiceState) -> &'static str {
    match state {
        ChoiceState::Normal => "normal",
        ChoiceState::Used => "used",
        ChoiceState::NotClaimed => "notClaimed",
        ChoiceState::New => "new",
    }
}

/// A list's choices as the control API answers them (contract 4).
pub fn choices_json(choices: &[Choice]) -> Value {
    let rows: Vec<Value> = choices
        .iter()
        .map(|c| {
            json!({
                "value": c.value,
                "text": c.text,
                "note": c.note,
                "state": state_word(&c.state),
                "tip": c.tip,
                "selected": c.ticked,
            })
        })
        .collect();
    json!({ "choices": rows })
}

/// "1 connection will be removed." (the Chain's and Hat as Buttons' own words, 05 S49).
fn lost_words(lost: u32) -> String {
    if lost == 1 {
        "1 connection will be removed.".to_owned()
    } else {
        format!("{lost} connections will be removed.")
    }
}

impl FlowEditor {
    // ---- naming a value (13 S170) ---------------------------------------------------------

    /// The box's or control box's value `key` ("" the first); its shown text from the lines the
    /// chart draws (`box_values`, the one reader).
    pub(super) fn value_named(
        &self,
        box_id: &str,
        key: &str,
        facts: &ValueFacts,
    ) -> Result<Found, Named> {
        let usage = self.known();
        let found = self.read(|m| {
            let doc = m.document();
            if let Some((input, binding)) = super::chart::starts_by_id(doc).get(box_id).copied() {
                let lines = box_values::control_lines(input, binding);
                let names = super::chart::Names::new(doc, usage.facts());
                return super::control_values::control_value(
                    box_id,
                    &names.input_label(input),
                    &lines,
                    key,
                );
            }
            let Some(action) = doc.action(box_id) else {
                return Err(Named {
                    sentence: format!("No box is named {box_id}."),
                    code: "not_found",
                });
            };
            let kind = action.attribute("type").unwrap_or_default();
            let declared = action_registry::get(kind).map_or(&[][..], |d| d.box_values);
            let name = box_name(action);
            let value = if key.is_empty() {
                declared.first()
            } else {
                declared.iter().find(|v| v.key == key)
            };
            let Some(value) = value.copied() else {
                let keys: Vec<&str> = declared.iter().map(|v| v.key).collect();
                return Err(Named {
                    sentence: format!(
                        "{name} has no value {key}. Its values are {}.",
                        joined(&keys)
                    ),
                    code: "bad_args",
                });
            };
            let device = FlowGraph::of(doc)
                .starts_reaching(box_id)
                .into_iter()
                .next()
                .map(|s| s.device);
            let own = box_values::Own {
                profile: doc,
                device: device.as_deref(),
            };
            let text = box_values::lines_of(action, facts, own)
                .iter()
                .flatten()
                .filter(|p| p.key == Some(value.key))
                .map(|p| p.text.as_str())
                .collect::<String>();
            let shared = value
                .shared
                .and_then(|_| box_values::shared_item_of(action, value.key, facts));
            Ok(Found {
                box_id: box_id.to_owned(),
                box_name: name,
                control: false,
                value,
                text,
                shared,
            })
        });
        found.unwrap_or_else(|| {
            Err(Named {
                sentence: NO_PROFILE.to_owned(),
                code: "not_found",
            })
        })
    }

    /// How many boxes use a shared item ("used by 3 boxes", 3.7), from EDIT-CORE's one walk.
    pub(super) fn used_by(&self, item: &SharedRef) -> usize {
        let known = self.known();
        self.read(|m| boxes_using(m.document(), known.facts(), item).len())
            .unwrap_or(0)
    }

    // ---- the one-value draft (3.4 steps 3 and 5) ------------------------------------------

    fn backend(&self) -> Result<Arc<RustEditorBackend>, String> {
        self.env
            .editor_backend()
            .ok_or_else(|| NO_BACKEND.to_owned())
    }

    /// Opens a draft of the one box and its editor. Each lock is the callee's own (R7).
    pub(super) fn open_session(&self, box_id: &str) -> Result<Session, String> {
        let backend = self.backend()?;
        let draft = self
            .read(|m| m.open_box_draft(box_id))
            .unwrap_or_else(|| Err(Refusal(NO_PROFILE.to_owned())))
            .map_err(|r| r.0)?;
        match backend.open_box_editor(draft) {
            Some(handle) => Ok(Session {
                backend,
                draft,
                handle,
            }),
            None => {
                self.end_draft(draft);
                Err(format!("No box is named {box_id}."))
            }
        }
    }

    /// `f` on the session's editor.
    pub(super) fn on_session<T>(
        &self,
        session: &Session,
        f: impl FnOnce(&CallCx<'_>) -> Result<T, EditorError>,
    ) -> Result<T, String> {
        match session.backend.on_editor(session.handle, f) {
            Ok(Some(answer)) => Ok(answer),
            Ok(None) => Err("That box isn't in the profile.".to_owned()),
            Err(e) => Err(e.detail().to_owned()),
        }
    }

    /// The editor closes; the draft is discarded unless it is still to be committed.
    pub(super) fn close_session(&self, session: &Session, discard: bool) {
        session.backend.close_editor(session.handle);
        if discard {
            self.end_draft(session.draft);
        }
    }

    /// The draft goes. A box's own drafts no longer open leave the settings open only while the
    /// window's one dialog is (`close_box_draft` counts drafts, and the control box's dialog has
    /// none: without this an in-place edit beside it would let Undo run, 16 S84).
    pub(super) fn end_draft(&self, draft: DraftId) {
        self.read(|m| m.discard_box_draft(draft));
        self.keep_settings_open();
    }

    /// Settings stay open while the window's dialog is (16 S84).
    pub(super) fn keep_settings_open(&self) {
        if self.dialog.is_some() {
            self.read(|m| m.set_settings_open(true));
        }
    }

    // ---- the calls (contract 3.4, 4) -------------------------------------------------------

    /// `flowEditor.box.value.edit` (the click, F2): opens the in-place editor on the value
    /// ("" the box's first). A Card value opens the settings window instead, as
    /// `flowEditor.box.edit` does (E3). Refused while running (16 S92, 13 S175).
    pub fn value_edit(&mut self, box_id: &str, key: &str) -> String {
        if self.env.run_state().running {
            let sentence = self.refuse(Refusal::running().0);
            return json!({ "refused": sentence }).to_string();
        }
        let facts = self.env.value_facts();
        let found = match self.value_named(box_id, key, &facts) {
            Ok(found) => found,
            Err(named) => return named.json(),
        };
        if found.control {
            if let Some(answer) = self.control_window_open(&found.box_id) {
                // 3.10 p: its own window holds its edits until OK; it comes to the front.
                self.out.push(super::Out::OpenSettings(answer));
                let sentence = self.refuse(super::control_values::CONTROL_OPEN.to_owned());
                return json!({ "refused": sentence }).to_string();
            }
        }
        // One editor at a time: another open one is cancelled as Esc does (3.10 l).
        self.value_edit = None;
        if found.value.editor == ValueEditor::Card {
            let settings = self.edit_box(&found.box_id);
            return json!({
                "value": found.value.key,
                "editor": "card",
                "text": found.text,
                "settings": serde_json::from_str::<Value>(&settings).unwrap_or(Value::String(settings)),
            })
            .to_string();
        }
        let mut answer = json!({
            "value": found.value.key,
            "label": found.value.label,
            "editor": editor_word(found.value.editor),
            "text": found.text,
        });
        if let ValueEditor::Number {
            step,
            min,
            max,
            decimals,
            scale,
            unit,
        } = found.value.editor
        {
            answer["step"] = json!(step);
            answer["min"] = json!(min);
            answer["max"] = json!(max);
            answer["decimals"] = json!(decimals);
            answer["scale"] = json!(scale);
            answer["unit"] = json!(unit);
        }
        let mut shared = None;
        if let Some((item, name)) = &found.shared {
            answer["shared"] = json!({
                "item": item_word(item),
                "id": item_id(item),
                "name": name,
                "usedBy": self.used_by(item),
            });
            if found.value.shared.is_some_and(edited_as_shared) {
                shared = Some(item.clone());
            }
        }
        let profile = self.read(|m| m.id());
        self.value_edit = Some(ValueEdit {
            box_id: found.box_id,
            key: found.value.key,
            editor: found.value.editor,
            shared,
            profile,
        });
        self.refusal.clear();
        answer.to_string()
    }

    /// The open in-place editor, if any.
    pub fn open_value(&self) -> Option<&ValueEdit> {
        self.value_edit.as_ref()
    }

    /// `flowEditor.box.value.choices`: a List value's choices, the form's own (each family's),
    /// with their states (3.6). Looking: answered while running too (13 S169). Changes nothing.
    pub fn value_choices(&self, box_id: &str, key: &str) -> String {
        let facts = self.env.value_facts();
        let found = match self.value_named(box_id, key, &facts) {
            Ok(found) => found,
            Err(named) => return named.json(),
        };
        if found.value.editor != ValueEditor::List {
            return Named {
                sentence: format!("{} is not a list.", found.value.label),
                code: "bad_args",
            }
            .json();
        }
        let choices = if found.control {
            self.control_choices(&found)
        } else {
            self.box_choices(&found.box_id, found.value.key, &facts)
        };
        match choices {
            Ok(choices) => choices_json(&choices).to_string(),
            Err(sentence) => json!({ "refused": sentence }).to_string(),
        }
    }

    /// The box's choices for `key`, through a draft that is discarded at once.
    fn box_choices(
        &self,
        box_id: &str,
        key: &str,
        facts: &ValueFacts,
    ) -> Result<Vec<Choice>, String> {
        let session = self.open_session(box_id)?;
        let choices = self.on_session(&session, |cx| session.backend.value_choices(cx, key, facts));
        self.close_session(&session, true);
        choices
    }

    /// `flowEditor.box.value.check`: the typed text checked as it is typed (C-3's red frame):
    /// "" when it is right, else the owner's sentence (contract 3.4, as the in-place editor and
    /// the declared action read it); a box or value that isn't there is its `{error, code}`.
    /// Changes nothing.
    pub fn value_check(&self, box_id: &str, key: &str, text: &str) -> String {
        let facts = self.env.value_facts();
        let found = match self.value_named(box_id, key, &facts) {
            Ok(found) => found,
            Err(named) => return named.json(),
        };
        let checked = match (&found.shared, found.value.shared) {
            (Some((item, _)), Some(declared)) if edited_as_shared(declared) => {
                box_values::check_shared(item, found.value.key, text, &facts).map(|_| ())
            }
            _ if found.control => self.control_check(&found, text),
            _ => self.open_session(&found.box_id).and_then(|session| {
                let checked = self
                    .on_session(&session, |cx| {
                        Ok(session.backend.check_value(cx, found.value.key, text))
                    })
                    .and_then(|r| r.map(|_| ()));
                self.close_session(&session, true);
                checked
            }),
        };
        checked.err().unwrap_or_default()
    }

    /// `flowEditor.box.value.cancel` (Esc, 3.10 l): the editor closes and nothing changes.
    pub fn value_cancel(&mut self) -> String {
        if self.value_edit.take().is_none() {
            return self.refuse(NO_VALUE_OPEN.to_owned());
        }
        String::new()
    }

    /// The window goes, another profile opens or the program quits with a value open (05 S26,
    /// 3.10 l): cancelled as if Esc was pressed, with no question. Called by `closing` and
    /// `on_notice` (the lead's merge lines).
    pub fn cancel_open_value(&mut self) {
        self.value_edit = None;
    }

    /// The open value's box is no longer drawn (it was deleted, or its binding went): its editor
    /// closes as Esc does.
    /// A profileChanged told with a value open (05 S26, 3.10 l): cancelled as Esc does only when
    /// another profile opened (Load, New) or its box went; the same profile with the box still
    /// drawn keeps it.
    pub fn cancel_open_value_on_profile_change(&mut self) {
        let Some(open) = &self.value_edit else {
            return;
        };
        let opened_on = open.profile;
        if self.read(|m| m.id()) != opened_on {
            self.value_edit = None;
            return;
        }
        self.drop_value_if_gone();
    }

    pub fn drop_value_if_gone(&mut self) {
        let Some(open) = &self.value_edit else {
            return;
        };
        let id = open.box_id.clone();
        let there = self
            .read(|m| {
                let doc = m.document();
                doc.action(&id).is_some()
                    || super::chart::starts_by_id(doc).contains_key(id.as_str())
            })
            .unwrap_or(false);
        if !there {
            self.value_edit = None;
        }
    }

    /// `flowEditor.box.value.set` (Enter, a pick, a nudge kept): the change as one Undo step
    /// "Edit <box>: <label>" (16 S86); nothing changed, no step (05 S24). `to` is the typed
    /// text, a number, a choice's `value`, or `{"new": "<name>"}` for New Mode... `confirm` is
    /// the yes to the question a change that removes connections asks first (05 S46, S49).
    pub fn value_set(&mut self, box_id: &str, key: &str, to: &Value, confirm: bool) -> String {
        // 1. Refusals that change nothing first (S92).
        if self.env.run_state().running {
            return self.refuse(Refusal::running().0);
        }
        // 2. The facts, before the lock (R7).
        let facts = self.env.value_facts();
        let found = match self.value_named(box_id, key, &facts) {
            Ok(found) => found,
            Err(named) => return named.json(),
        };
        let answer = if found.control {
            self.control_set(&found, to, confirm)
        } else if found.value.editor == ValueEditor::Card {
            self.refuse(format!(
                "{} is changed in the box's settings.",
                found.value.label
            ))
        } else if let Some(name) = to.get("new").and_then(Value::as_str) {
            self.new_mode_set(&found, name)
        } else if let (Some((item, item_name)), Some(declared)) =
            (&found.shared, found.value.shared)
        {
            if edited_as_shared(declared) {
                self.shared_set(&found, item, item_name, to, &facts)
            } else {
                self.own_set(&found, to, confirm, &facts)
            }
        } else {
            self.own_set(&found, to, confirm, &facts)
        };
        if answer.is_empty() {
            self.close_value_after_set(&found);
        }
        answer
    }

    /// Enter keeps the value and closes its editor (3.10 a, d).
    fn close_value_after_set(&mut self, found: &Found) {
        if self
            .value_edit
            .as_ref()
            .is_some_and(|open| open.box_id == found.box_id && open.key == found.value.key)
        {
            self.value_edit = None;
        }
    }

    /// A value of the box itself (3.4 steps 3-5).
    fn own_set(&mut self, found: &Found, to: &Value, confirm: bool, facts: &ValueFacts) -> String {
        let session = match self.open_session(&found.box_id) {
            Ok(session) => session,
            Err(sentence) => return self.refuse(sentence),
        };
        let key = found.value.key;
        let written = self.on_session(&session, |cx| {
            session.backend.set_value(cx, key, to, facts)?;
            // 3.10 g: fewer points take their connections; the window's question first.
            let lost = cx.connections_lost_by(&cx.settings()?)?;
            if lost > 0 && !confirm {
                return Ok(Err(lost_words(lost)));
            }
            Ok(Ok(()))
        });
        self.close_session(&session, false);
        match written.and_then(|inner| inner) {
            Ok(()) => {}
            Err(sentence) => {
                self.end_draft(session.draft);
                return self.refuse(sentence);
            }
        }
        // 4. One step: the draft committed (16 S87's fingerprint check; 05 S24).
        let label = format!("Edit {}: {}", found.box_name, found.value.label);
        let draft = session.draft;
        let result = self.edit(StepKind::Settings, &label, |m| m.commit_box_draft(draft));
        // 5. Refused: the draft goes, nothing changed (16 S80).
        match result {
            Ok(_) => {
                self.keep_settings_open();
                String::new()
            }
            Err(refusal) => {
                self.end_draft(draft);
                refusal.0
            }
        }
    }

    /// New Mode... (3.4; question 4 a): the mode made at the top and picked, one step "New mode
    /// <name>"; Undo takes the box back, then the mode.
    fn new_mode_set(&mut self, found: &Found, name: &str) -> String {
        // question 4 a: New Mode... makes the mode on the box, refused as Manage Modes refuses.
        let name = clean_mode_name(name);
        if name.is_empty() {
            return self.refuse(MODE_NEEDS_NAME.to_owned());
        }
        if self.read(|m| m.name_taken(&name, "")).unwrap_or(false) {
            return self.refuse(NAME_TAKEN.to_owned());
        }
        let session = match self.open_session(&found.box_id) {
            Ok(session) => session,
            Err(sentence) => return self.refuse(sentence),
        };
        // The mode is made in the step below, so the box takes a name not made yet
        // (`set_new_mode`, without set_value's known-mode check).
        let written = self.on_session(&session, |cx| session.backend.set_new_mode(cx, &name));
        self.close_session(&session, false);
        if let Err(sentence) = written {
            self.end_draft(session.draft);
            return self.refuse(sentence);
        }
        let draft = session.draft;
        let label = format!("New mode {name}");
        let result = self.edit(StepKind::Settings, &label, |m| {
            m.make_mode_for_box(&name)?;
            m.commit_box_draft(draft)
        });
        match result {
            Ok(_) => {
                self.keep_settings_open();
                String::new()
            }
            Err(refusal) => {
                self.end_draft(draft);
                refusal.0
            }
        }
    }

    /// A shared item's value (3.7): checked by its owner's check, changed in memory by its owner,
    /// then one page step on the FlowEditor's one restore (6.1). Refused at the step: the
    /// restore puts the item back.
    fn shared_set(
        &mut self,
        found: &Found,
        item: &SharedRef,
        item_name: &str,
        to: &Value,
        facts: &ValueFacts,
    ) -> String {
        let edit = match box_values::check_shared(item, found.value.key, &text_of(to), facts) {
            Ok(edit) => edit,
            Err(sentence) => return self.refuse(sentence),
        };
        let Some(world) = flow_shared::installed() else {
            return self.refuse(NO_SHARED_WORLD.to_owned());
        };
        let change = match world.edit_shared(&edit) {
            Ok(change) => change,
            Err(sentence) => return self.refuse(sentence),
        };
        let (before, after) = (change.before.to_json(), change.after.to_json());
        if before == after {
            // Nothing changed: no step (05 S24).
            self.refusal.clear();
            return String::new();
        }
        let label = format!("Edit {item_name}: {}", found.value.label);
        let page = PagePart {
            device: None,
            modes: Vec::new(),
            before: before.clone(),
            after,
        };
        let restore = world.restore();
        // Not `self.edit`: a page step inside another step would be the outer step's, page
        // part lost (`record_step` inside a capture makes no step of its own).
        let result = self
            .read(|m| {
                m.set_page_restore(StepPlace::FlowEditor, Some(restore));
                m.record_step_with_page(
                    StepPlace::FlowEditor,
                    StepKind::Settings,
                    &label,
                    page,
                    |_| Ok(()),
                )
            })
            .unwrap_or_else(|| Err(Refusal(NO_PROFILE.to_owned())));
        match result {
            Ok(()) => {
                self.refusal.clear();
                self.changed_profile();
                String::new()
            }
            Err(refusal) => {
                let mut put_back = world.restore();
                put_back(&before);
                self.refuse(refusal.0)
            }
        }
    }

    /// The status bar's words while an in-place editor is open (C-5): "Editing: <box> · <value>
    /// (Enter keeps it, Esc cancels; one Undo step)"; None when none is open. Placed by
    /// `status.rs` (the lead's merge line).
    pub fn editing_words(&self) -> Option<String> {
        let open = self.value_edit.as_ref()?;
        let facts = self.env.value_facts();
        let found = self.value_named(&open.box_id, open.key, &facts).ok()?;
        Some(editing_words(&found.box_name, found.value.label))
    }
}

/// C-5's words: "Editing: Send OSC · Max (Enter keeps it, Esc cancels; one Undo step)".
pub fn editing_words(box_label: &str, value_label: &str) -> String {
    format!("Editing: {box_label} · {value_label} (Enter keeps it, Esc cancels; one Undo step)")
}
