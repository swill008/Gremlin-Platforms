// SPDX-License-Identifier: GPL-3.0-only

//! The several-box window (16 S83 for 2 or more boxes; contract 3.9; question 3 a): one window
//! over the selected boxes, its fields the kind's declared values that are not Card and not a
//! shared item, "(mixed)" where the boxes differ (C-8), and Label and Activate on press /
//! release. It opens one draft per box at once (each with its fingerprint, as a box's window
//! does) and holds them in the window's one dialog; OK writes the changed fields into those
//! drafts and commits every one as ONE step "Edit 3 boxes", so a box changed elsewhere after
//! the window opened refuses the whole step (16 S87). A "(mixed)" field nobody touched writes
//! nothing: each box keeps its own value.

use gremlin_core::action_registry::{self, ValueEditor};
use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::{box_name, DraftId, Refusal, StepKind};
use gremlin_core::profile_xml::Element;
use serde_json::{json, Value};

use super::values::{choices_json, editor_word, Session};
use super::{Dialog, FlowEditor, Out, NO_PROFILE};
use crate::action_editor_backend::box_values::{self, Own, ValueFacts};
use crate::action_editor_backend::fields;

/// The several-box window's form (question 3 a).
pub const FORM: &str = "qml/FlowBoxesSettings.qml";
/// The answer's key of the Label row, and the Activate rows' `boxes_set` keys (contract 4).
pub const LABEL: &str = "label";
pub const ON_PRESS: &str = "activateOnPress";
pub const ON_RELEASE: &str = "activateOnRelease";
/// Fewer than two boxes (new words for the words table).
pub const TWO_OR_MORE: &str = "Pick 2 or more boxes to edit their settings together.";
/// No several-box window open (as `box_ok`'s "No settings dialog … is open.").
pub const NO_BOXES_OPEN: &str = "No settings dialog of several boxes is open.";
/// OK with both Activate rows clear (new words for the words table).
pub const ACTIVATE_ONE: &str = "A box runs on press, on release, or both.";

/// C-8's words: "Selected: 3 boxes (Send OSC)"; boxes of different kinds: "Selected: 3 boxes".
pub fn selected_words(n: usize, kind: Option<&str>) -> String {
    match kind {
        Some(kind) => format!("Selected: {n} boxes ({kind})"),
        None => format!("Selected: {n} boxes"),
    }
}

/// The window's title (16 S83 as changed): "Edit Settings of 3 Boxes · Send OSC".
pub fn title(n: usize, kind: Option<&str>) -> String {
    match kind {
        Some(kind) => format!("Edit Settings of {n} Boxes · {kind}"),
        None => format!("Edit Settings of {n} Boxes"),
    }
}

/// A box's stored activation (`activation-mode`): (on press, on release); None for a kind with
/// no activation.
fn activation_of(action: &Element) -> Option<(bool, bool)> {
    // Its property is of the activation-mode type (core's one reader), not a string.
    let stored = gremlin_core::action_write::read_activation_mode(action)?;
    Some(match stored {
        "press" => (true, false),
        "release" => (false, true),
        _ => (true, true),
    })
}

/// The `ActionActivationMode` name the base write takes.
fn activation_name(press: bool, release: bool) -> Option<&'static str> {
    match (press, release) {
        (true, true) => Some("Both"),
        (true, false) => Some("Press"),
        (false, true) => Some("Release"),
        (false, false) => None,
    }
}

/// One value per box: the value when all agree, else `"mixed": true` (C-8).
fn agreed(values: &[Value]) -> Value {
    match values.split_first() {
        Some((first, rest)) if rest.iter().all(|v| v == first) => json!({ "value": first }),
        _ => json!({ "mixed": true }),
    }
}

impl FlowEditor {
    /// The status bar's words with 2 or more boxes selected (C-8); None otherwise. Placed by
    /// `status.rs` (the lead's merge line).
    pub fn selected_words(&self) -> Option<String> {
        let boxes = self.selection().boxes.clone();
        if boxes.len() < 2 {
            return None;
        }
        let kinds = self
            .read(|m| {
                let doc = m.document();
                boxes
                    .iter()
                    .map(|id| {
                        doc.action(id)
                            .and_then(|a| a.attribute("type"))
                            .map(str::to_owned)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let kind = match kinds.split_first() {
            Some((Some(first), rest)) if rest.iter().all(|k| k.as_deref() == Some(first)) => {
                Some(action_registry::shown_name(first))
            }
            _ => None,
        };
        Some(selected_words(boxes.len(), kind.as_deref()))
    }

    /// `flowEditor.boxes.edit` (question 3 a): the boxes named (the selection when none are)
    /// in one window. With another window open it answers that one again, as `edit_box` does.
    pub fn boxes_edit(&mut self, ids: &[String]) -> String {
        if let Some(open) = &self.dialog {
            let answer = open.answer().to_owned();
            self.out.push(Out::OpenSettings(answer.clone()));
            return answer;
        }
        let ids: Vec<String> = if ids.is_empty() {
            self.selection().boxes.clone()
        } else {
            ids.to_vec()
        };
        if ids.len() < 2 {
            let sentence = self.refuse(TWO_OR_MORE.to_owned());
            return json!({ "refused": sentence }).to_string();
        }
        // One draft per box, at once; one that can't be opened refuses the whole call.
        let opened = self
            .read(|m| {
                let mut held: Vec<(String, DraftId)> = Vec::new();
                for id in &ids {
                    let is_start = FlowGraph::of(m.document())
                        .starts()
                        .iter()
                        .any(|s| s.start == *id);
                    let draft = if is_start {
                        Err(Refusal(format!("No box is named {id}.")))
                    } else {
                        m.open_box_draft(id)
                    };
                    match draft {
                        Ok(draft) => held.push((id.clone(), draft)),
                        Err(refusal) => {
                            for (_, draft) in &held {
                                m.discard_box_draft(*draft);
                            }
                            return Err(refusal);
                        }
                    }
                }
                Ok(held)
            })
            .unwrap_or_else(|| Err(Refusal(NO_PROFILE.to_owned())));
        let held = match opened {
            Ok(held) => held,
            Err(refusal) => {
                self.keep_settings_open();
                let sentence = self.refuse(refusal.0);
                return json!({ "refused": sentence }).to_string();
            }
        };
        let facts = self.env.value_facts();
        let answer = self.boxes_answer(&held, &facts);
        let kind = answer["kind"].as_str().unwrap_or_default().to_owned();
        let profile = self.read(|m| m.id()).unwrap_or_default();
        let text = answer.to_string();
        self.dialog = Some(Dialog::Boxes {
            boxes: held,
            kind,
            answer: text.clone(),
            profile,
        });
        self.out.push(Out::OpenSettings(text.clone()));
        self.refusal.clear();
        text
    }

    /// 3.9's answer: `{form, title, boxes, kind, fields, label, activation, draft: 0}`.
    fn boxes_answer(&self, held: &[(String, DraftId)], facts: &ValueFacts) -> Value {
        let ids: Vec<&str> = held.iter().map(|(id, _)| id.as_str()).collect();
        let read = self.read(|m| {
            let doc = m.document();
            let actions: Vec<&Element> = ids.iter().filter_map(|id| doc.action(id)).collect();
            let kinds: Vec<&str> = actions
                .iter()
                .map(|a| a.attribute("type").unwrap_or_default())
                .collect();
            let one_kind = kinds
                .split_first()
                .filter(|(first, rest)| rest.iter().all(|k| k == *first))
                .map(|(first, _)| (*first).to_owned());
            let mut fields_json = Vec::new();
            if let Some(kind) = &one_kind {
                let declared = action_registry::get(kind).map_or(&[][..], |d| d.box_values);
                for value in declared
                    .iter()
                    .filter(|v| v.editor != ValueEditor::Card && v.shared.is_none())
                {
                    let texts: Vec<Value> = actions
                        .iter()
                        .map(|a| {
                            let own = Own {
                                profile: doc,
                                device: None,
                            };
                            let text: String = box_values::lines_of(a, facts, own)
                                .iter()
                                .flatten()
                                .filter(|p| p.key == Some(value.key))
                                .map(|p| p.text.as_str())
                                .collect();
                            json!(text)
                        })
                        .collect();
                    let mut field = agreed(&texts);
                    field["key"] = json!(value.key);
                    field["label"] = json!(value.label);
                    field["editor"] = json!(editor_word(value.editor));
                    fields_json.push(field);
                }
            }
            let labels: Vec<Value> = actions.iter().map(|a| json!(fields::label(a))).collect();
            let activations: Option<Vec<(bool, bool)>> =
                actions.iter().map(|a| activation_of(a)).collect();
            let activation = activations.map(|all| {
                let press: Vec<Value> = all.iter().map(|(p, _)| json!(p)).collect();
                let release: Vec<Value> = all.iter().map(|(_, r)| json!(r)).collect();
                json!({ "press": agreed(&press), "release": agreed(&release) })
            });
            let shown = one_kind.as_deref().map(action_registry::shown_name);
            json!({
                "form": FORM,
                "title": title(actions.len(), shown.as_deref()),
                "boxes": ids,
                "names": actions.iter().map(|a| box_name(a)).collect::<Vec<_>>(),
                "kind": one_kind.unwrap_or_default(),
                "fields": fields_json,
                "label": agreed(&labels),
                "activation": activation.unwrap_or(Value::Null),
                "draft": 0,
            })
        });
        let mut answer = read.unwrap_or_else(|| json!({}));
        // A List field's choices, from the first box's held draft (no draft is opened here).
        if let Some((_, first_draft)) = held.first() {
            if let Some(fields_json) = answer["fields"].as_array_mut() {
                for field in fields_json.iter_mut().filter(|f| f["editor"] == "list") {
                    let key = field["key"].as_str().unwrap_or_default().to_owned();
                    if let Ok(choices) = self.held_choices(*first_draft, &key, facts) {
                        field["choices"] = choices;
                    }
                }
            }
        }
        answer
    }

    /// A List's choices through a held draft's editor.
    fn held_choices(&self, draft: DraftId, key: &str, facts: &ValueFacts) -> Result<Value, String> {
        let session = self.held_session(draft)?;
        let choices = self.on_session(&session, |cx| session.backend.value_choices(cx, key, facts));
        self.close_session(&session, false);
        choices.map(|c| choices_json(&c)["choices"].clone())
    }

    /// An editor over a draft the window holds (it stays open when the editor closes).
    fn held_session(&self, draft: DraftId) -> Result<Session, String> {
        let backend = self
            .env
            .editor_backend()
            .ok_or_else(|| "The action editors aren't ready yet.".to_owned())?;
        let handle = backend
            .open_box_editor(draft)
            .ok_or_else(|| "That action editor copy is closed.".to_owned())?;
        Ok(Session {
            backend,
            draft,
            handle,
        })
    }

    /// `flowEditor.boxes.set`: the window's copy of one field changes (`value` a declared key,
    /// `label`, `activateOnPress` or `activateOnRelease`); nothing is applied until OK.
    pub fn boxes_set(&mut self, key: &str, to: &Value) -> String {
        if self.env.run_state().running {
            return self.refuse(Refusal::running().0);
        }
        let Some(Dialog::Boxes { answer, .. }) = &mut self.dialog else {
            return self.refuse(NO_BOXES_OPEN.to_owned());
        };
        let Ok(mut json) = serde_json::from_str::<Value>(answer) else {
            return self.refuse(NO_BOXES_OPEN.to_owned());
        };
        let changed = json!({ "value": to, "changed": true });
        match key {
            LABEL => json[LABEL] = changed,
            ON_PRESS | ON_RELEASE if json["activation"].is_object() => {
                let side = if key == ON_PRESS { "press" } else { "release" };
                json["activation"][side] = changed;
            }
            _ => {
                let Some(field) = json["fields"]
                    .as_array_mut()
                    .and_then(|all| all.iter_mut().find(|f| f["key"] == key))
                else {
                    let sentence = format!("This window has no field {key}.");
                    return self.refuse(sentence);
                };
                let keep = ["key", "label", "editor", "choices"];
                let mut kept = serde_json::Map::new();
                for name in keep {
                    if let Some(v) = field.get(name) {
                        kept.insert(name.to_owned(), v.clone());
                    }
                }
                kept.insert("value".into(), to.clone());
                kept.insert("changed".into(), json!(true));
                *field = Value::Object(kept);
            }
        }
        *answer = json.to_string();
        self.refusal.clear();
        String::new()
    }

    /// The several-box window's OK (`flowEditor.box.ok`, the one dialog's OK): the changed
    /// fields written into the drafts opened at `boxes_edit`, then ONE step "Edit N boxes"
    /// committing every draft. Any refusal refuses the whole step, the profile as before, and
    /// the window stays open with the sentence.
    pub fn boxes_ok(&mut self) -> String {
        let Some(Dialog::Boxes { boxes, answer, .. }) = &self.dialog else {
            return self.refuse(NO_BOXES_OPEN.to_owned());
        };
        let boxes = boxes.clone();
        let json: Value = serde_json::from_str(answer).unwrap_or_default();
        if self.env.run_state().running {
            return self.refuse(Refusal::running().0);
        }
        // The facts, read before the lock (R7).
        let facts = self.env.value_facts();
        for (id, draft) in &boxes {
            if let Err(sentence) = self.write_held(id, *draft, &json, &facts) {
                return self.refuse(sentence);
            }
        }
        let label = format!("Edit {} boxes", boxes.len());
        let drafts: Vec<DraftId> = boxes.iter().map(|(_, d)| *d).collect();
        // Every draft checked before any is written (16 S87): boxes behind one start each hold
        // the other in what their draft is compared with.
        let result = self.edit(StepKind::Settings, &label, |m| {
            m.commit_box_drafts(&drafts).map(|_| ())
        });
        match result {
            Ok(()) => {
                self.dialog = None;
                self.out.push(Out::CloseSettings);
                String::new()
            }
            Err(refusal) => refusal.0,
        }
    }

    /// One held draft gets the window's changed fields, through the kind's own writes.
    fn write_held(
        &self,
        id: &str,
        draft: DraftId,
        json: &Value,
        facts: &ValueFacts,
    ) -> Result<(), String> {
        let own_activation = self
            .read(|m| m.document().action(id).and_then(activation_of))
            .flatten();
        let session = self.held_session(draft)?;
        let written = self.on_session(&session, |cx| {
            for field in json["fields"].as_array().into_iter().flatten() {
                if field["changed"] == true {
                    let key = field["key"].as_str().unwrap_or_default();
                    session.backend.set_value(cx, key, &field["value"], facts)?;
                }
            }
            Ok(())
        });
        let mut result = written;
        if result.is_ok() && json[LABEL]["changed"] == true {
            let text = json[LABEL]["value"].as_str().unwrap_or_default();
            result = session
                .backend
                .set_label(session.handle, text)
                .map(|_| ())
                .map_err(|e| e.detail().to_owned());
        }
        let activation = &json["activation"];
        let press_changed = activation["press"]["changed"] == true;
        let release_changed = activation["release"]["changed"] == true;
        if result.is_ok() && (press_changed || release_changed) {
            let (own_press, own_release) = own_activation.unwrap_or((true, true));
            let press = if press_changed {
                activation["press"]["value"].as_bool().unwrap_or(own_press)
            } else {
                own_press
            };
            let release = if release_changed {
                activation["release"]["value"]
                    .as_bool()
                    .unwrap_or(own_release)
            } else {
                own_release
            };
            result = match activation_name(press, release) {
                Some(name) => session
                    .backend
                    .set_activation(session.handle, name)
                    .map(|_| ())
                    .map_err(|e| e.detail().to_owned()),
                None => Err(ACTIVATE_ONE.to_owned()),
            };
        }
        self.close_session(&session, false);
        result
    }

    /// Cancel, the window closed, or the editor closing: every held draft goes (05 S27).
    /// `close_dialog`'s `Dialog::Boxes` arm (the lead's merge line) calls this.
    pub(super) fn discard_held(&self, boxes: &[(String, DraftId)]) {
        self.read(|m| {
            for (_, draft) in boxes {
                m.discard_box_draft(*draft);
            }
        });
    }
}
