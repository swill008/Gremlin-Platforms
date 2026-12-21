// SPDX-License-Identifier: GPL-3.0-only

//! Home's Undo / Redo steps: the open step block, recording a step, applying one, the labels.

use super::*;

/// A `_home_step` block open in the model ([`Home::open_step`]); an inner block has no
/// `before` and records nothing.
#[derive(Debug, Default)]
pub struct OpenStep {
    label: String,
    picture: bool,
    image: Option<(String, String, String)>,
    before: Option<Map<String, Value>>,
}

impl Home {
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

    pub(super) fn push_step(
        &mut self,
        label: &str,
        before: &Map<String, Value>,
        after: &Map<String, Value>,
    ) {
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
