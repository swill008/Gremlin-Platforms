// SPDX-License-Identifier: GPL-3.0-only

//! The control API's own Undo and Redo (13, control API batch 1, answer 7a): the binding
//! changes the API made (`bindings.add` / `set` / `remove` / `move`, `profile.import`), one
//! step per call. Built as the plugin Applier's Undo is (`plugin_host::apply`): each input a
//! step touched is kept as it was before (the pages' `input_snapshot_keeping_empty` /
//! `put_input` pair), and also as it was after, so Redo can put the change back.
//!
//! - A step belongs to the profile it was made in (`ProfileModel::id`); another profile
//!   open refuses it, and [`Journal::forget_other_profiles`] drops it.
//! - While the profile runs Undo and Redo are refused and the step is kept (04 S49).
//! - A new change clears Redo. At most [`STEPS`] steps are kept.
//! - The journal never reaches a window's own Undo (the pages', Search's, Manage Modes').
//! - A step may also hold the profile's settings as they were before and after
//!   (`profile.settings`, answer 4 of batch 2); a mode renamed or deleted through the API
//!   carries into the steps ([`Journal::follow_mode`], [`Journal::forget_mode`]).
//! - A step may also carry its own play-back ([`Replay`]) for a change kept outside the
//!   profile's inputs and settings (`scripts.set`: a script's variables, a script added or
//!   renamed); it runs after the profile's checks, with the profile let go.

use std::sync::{Arc, Mutex};

use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::profile_model::modes::rename_mode_in_copy;
use gremlin_core::profile_model::{InputKey, InputSnapshot, Settings, LAST_ACTIVE};
use gremlin_core::sync::lock;

use crate::binding_builder::{NO_PROFILE, RUNNING};

/// Steps kept.
pub(crate) const STEPS: usize = 50;
pub(crate) const NOTHING_TO_UNDO: &str = "There is no change made through the API to undo.";
pub(crate) const NOTHING_TO_REDO: &str = "There is no change made through the API to redo.";
pub(crate) const OTHER_PROFILE: &str =
    "Another profile is open now; the API's changes can't be undone in it.";

/// One input a step touched: as it was before and after (None: not in the profile).
#[derive(Debug, Clone)]
pub(crate) struct Touched {
    pub key: InputKey,
    pub before: Option<InputSnapshot>,
    pub after: Option<InputSnapshot>,
}

/// A step's own play-back: `true` takes the change back, `false` puts it back again. Runs
/// with the profile let go (the owner it calls lends the profile itself); the reason when
/// it couldn't.
#[derive(Clone)]
pub(crate) struct Replay(pub Arc<dyn Fn(bool) -> Result<(), String> + Send + Sync>);

impl std::fmt::Debug for Replay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Replay")
    }
}

/// One change made through the API.
#[derive(Debug, Clone)]
pub(crate) struct Step {
    /// The profile it was made in (`ProfileModel::id`).
    pub profile: u64,
    /// What it did, e.g. "Add Map to Keyboard to button 3 in Default".
    pub text: String,
    pub inputs: Vec<Touched>,
    /// The profile's settings (before, after) when the step changed them.
    pub settings: Option<(Settings, Settings)>,
    /// A change outside the inputs and settings, played by its owner.
    pub replay: Option<Replay>,
}

#[derive(Default)]
struct Stacks {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

/// The API's Undo and Redo steps.
#[derive(Default)]
pub(crate) struct Journal {
    stacks: Mutex<Stacks>,
}

impl Journal {
    /// A new change: Redo is cleared, the oldest step goes past [`STEPS`].
    pub(crate) fn push(&self, step: Step) {
        let mut stacks = lock(&self.stacks);
        stacks.redo.clear();
        stacks.undo.push(step);
        if stacks.undo.len() > STEPS {
            stacks.undo.remove(0);
        }
    }

    /// Takes the newest step back. The step's text, or why it couldn't.
    pub(crate) fn undo(&self, open: &dyn OpenProfile) -> Result<String, String> {
        self.replay(open, true)
    }

    /// Plays the step undone last again.
    pub(crate) fn redo(&self, open: &dyn OpenProfile) -> Result<String, String> {
        self.replay(open, false)
    }

    fn replay(&self, open: &dyn OpenProfile, back: bool) -> Result<String, String> {
        let popped = {
            let mut stacks = lock(&self.stacks);
            if back {
                stacks.undo.pop()
            } else {
                stacks.redo.pop()
            }
        };
        let Some(step) = popped else {
            return Err(if back {
                NOTHING_TO_UNDO
            } else {
                NOTHING_TO_REDO
            }
            .to_owned());
        };
        let mut outcome: Result<(), String> = Err(NO_PROFILE.to_owned());
        open.with(&mut |model| {
            let Some(model) = model else { return };
            outcome = if model.id() != step.profile {
                Err(OTHER_PROFILE.to_owned())
            } else if model.edits_locked() {
                Err(RUNNING.to_owned())
            } else {
                let put = |model: &mut gremlin_core::profile_model::ProfileModel,
                           t: &Touched|
                 -> Result<(), String> {
                    let snapshot = if back { &t.before } else { &t.after };
                    model
                        .put_input(&t.key, snapshot.as_ref(), false)
                        .map_err(|e| e.to_string())
                };
                let inputs = if back {
                    step.inputs.iter().rev().try_for_each(|t| put(model, t))
                } else {
                    step.inputs.iter().try_for_each(|t| put(model, t))
                };
                inputs.map(|()| {
                    if let Some((before, after)) = &step.settings {
                        let mut wanted = if back { before } else { after }.clone();
                        // A Startup Mode that is gone since is Last Active, as a load says.
                        if wanted.startup_mode != LAST_ACTIVE
                            && !model.mode_exists(&wanted.startup_mode)
                        {
                            wanted.startup_mode = LAST_ACTIVE.to_owned();
                        }
                        model.edit_settings(|s| *s = wanted);
                    }
                })
            };
        });
        // A change kept outside the profile's inputs (a script) is played by its owner, with
        // the profile let go.
        let outcome = outcome.and_then(|()| step.replay.as_ref().map_or(Ok(()), |r| (r.0)(back)));
        match outcome {
            Ok(()) => {
                open.announce();
                let text = step.text.clone();
                let mut stacks = lock(&self.stacks);
                if back {
                    stacks.redo.push(step);
                } else {
                    stacks.undo.push(step);
                }
                Ok(text)
            }
            Err(text) => {
                // A refusal while running keeps the step for later (the profile may stop).
                if text == RUNNING {
                    let mut stacks = lock(&self.stacks);
                    if back {
                        stacks.undo.push(step);
                    } else {
                        stacks.redo.push(step);
                    }
                }
                Err(text)
            }
        }
    }

    /// The steps' texts, newest first: (undo, redo).
    pub(crate) fn texts(&self) -> (Vec<String>, Vec<String>) {
        let stacks = lock(&self.stacks);
        let list = |steps: &[Step]| steps.iter().rev().map(|s| s.text.clone()).collect();
        (list(&stacks.undo), list(&stacks.redo))
    }

    /// A mode was renamed: the steps' inputs, kept actions (Change Mode targets) and
    /// settings follow it (04 S44), so Undo and Redo still find the mode.
    pub(crate) fn follow_mode(&self, old: &str, new: &str) {
        let mut stacks = lock(&self.stacks);
        let Stacks { undo, redo } = &mut *stacks;
        for step in undo.iter_mut().chain(redo.iter_mut()) {
            for t in &mut step.inputs {
                if t.key.mode == old {
                    new.clone_into(&mut t.key.mode);
                }
                for side in [&mut t.before, &mut t.after].into_iter().flatten() {
                    for action in &mut side.actions {
                        if let Some(text) = rename_mode_in_copy(action, old, new) {
                            *action = text;
                        }
                    }
                }
            }
            if let Some((before, after)) = &mut step.settings {
                for s in [before, after] {
                    if s.startup_mode == old {
                        new.clone_into(&mut s.startup_mode);
                    }
                }
            }
        }
    }

    /// A mode was deleted: the steps that touched its inputs go (the Manage Modes Undo
    /// brings the mode back, not the API's steps). Settings steps stay: a Startup Mode
    /// that is gone is Last Active when they play.
    pub(crate) fn forget_mode(&self, name: &str) {
        let mut stacks = lock(&self.stacks);
        let keep = |s: &Step| !s.inputs.iter().any(|t| t.key.mode == name);
        stacks.undo.retain(keep);
        stacks.redo.retain(keep);
    }

    /// Every step goes (a change the journal can't follow was made, e.g. a Device Pack import).
    pub(crate) fn forget_all(&self) {
        let mut stacks = lock(&self.stacks);
        stacks.undo.clear();
        stacks.redo.clear();
    }

    /// The open profile changed to another one: the old one's steps go.
    pub(crate) fn forget_other_profiles(&self, current: Option<u64>) {
        let mut stacks = lock(&self.stacks);
        stacks.undo.retain(|s| Some(s.profile) == current);
        stacks.redo.retain(|s| Some(s.profile) == current);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]

    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use gremlin_core::event::InputType;
    use gremlin_core::library_profiles::OpenSlot;
    use gremlin_core::profile_model::ProfileModel;

    use super::*;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn slot(running: &Arc<AtomicBool>) -> OpenSlot {
        let mut model = ProfileModel::new();
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        let flag = Arc::clone(running);
        model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
        OpenSlot::new(Some(model))
    }

    /// Adds an empty binding to button `id` as a journal step.
    fn add(slot: &OpenSlot, journal: &Journal, id: i64) {
        let key = InputKey::new(STICK, InputType::JoystickButton, id, "Default");
        let mut guard = lock(&slot.profile);
        let model = guard.as_mut().unwrap();
        let before = model.input_snapshot_keeping_empty(&key);
        let _ = model.add_binding(&key);
        let after = model.input_snapshot_keeping_empty(&key);
        journal.push(Step {
            profile: model.id(),
            text: format!("Add a binding to button {id}"),
            inputs: vec![Touched { key, before, after }],
            settings: None,
            replay: None,
        });
    }

    fn text(slot: &OpenSlot) -> String {
        lock(&slot.profile).as_ref().unwrap().xml_text()
    }

    /// Answer 7a: Undo puts the profile back as it was and Redo as it was after. Fails on
    /// the old code: there was no API journal (the plugin Applier's Undo has no Redo).
    #[test]
    fn undo_and_redo_give_the_texts_before_and_after() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let empty = text(&slot);
        add(&slot, &journal, 3);
        let added = text(&slot);
        assert_ne!(empty, added);
        assert_eq!(journal.undo(&slot).unwrap(), "Add a binding to button 3");
        assert_eq!(text(&slot), empty);
        assert_eq!(
            journal.texts(),
            (vec![], vec!["Add a binding to button 3".to_owned()])
        );
        assert_eq!(journal.redo(&slot).unwrap(), "Add a binding to button 3");
        assert_eq!(text(&slot), added);
        assert_eq!(journal.redo(&slot).unwrap_err(), NOTHING_TO_REDO);
    }

    /// While the profile runs Undo is refused and the step stays; a new change clears Redo.
    #[test]
    fn running_keeps_the_step_and_a_new_change_clears_redo() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        add(&slot, &journal, 1);
        running.store(true, Ordering::SeqCst);
        assert_eq!(journal.undo(&slot).unwrap_err(), RUNNING);
        running.store(false, Ordering::SeqCst);
        journal.undo(&slot).unwrap();
        add(&slot, &journal, 2);
        assert!(journal.texts().1.is_empty());
        assert_eq!(journal.undo(&slot).unwrap(), "Add a binding to button 2");
        assert_eq!(journal.undo(&slot).unwrap_err(), NOTHING_TO_UNDO);
    }

    /// A step of another profile is refused and then forgotten.
    #[test]
    fn another_profile_refuses_and_forgets_the_steps() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        add(&slot, &journal, 1);
        *lock(&slot.profile) = Some(ProfileModel::new());
        assert_eq!(journal.undo(&slot).unwrap_err(), OTHER_PROFILE);
        add(&slot, &journal, 2);
        let current = lock(&slot.profile).as_ref().map(ProfileModel::id);
        journal.forget_other_profiles(current);
        assert_eq!(journal.texts().0, ["Add a binding to button 2"]);
    }

    /// Changes a setting as a journal step (the settings before and after).
    fn change_delay(slot: &OpenSlot, journal: &Journal, seconds: f64) {
        let mut guard = lock(&slot.profile);
        let model = guard.as_mut().unwrap();
        let before = model.settings().clone();
        model.edit_settings(|s| s.macro_default_delay = Some(seconds));
        let after = model.settings().clone();
        journal.push(Step {
            profile: model.id(),
            text: "Change the profile's settings (macro delay)".to_owned(),
            inputs: Vec::new(),
            settings: Some((before, after)),
            replay: None,
        });
    }

    /// A settings step: Undo puts the settings (and the profile's text) back, Redo again.
    /// Fails on the old code: a step held inputs only.
    #[test]
    fn a_settings_step_undoes_and_redoes() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let start = text(&slot);
        change_delay(&slot, &journal, 0.4);
        let changed = text(&slot);
        assert_ne!(start, changed);
        journal.undo(&slot).unwrap();
        assert_eq!(text(&slot), start);
        journal.redo(&slot).unwrap();
        assert_eq!(text(&slot), changed);
    }

    /// A rename of a mode reaches the steps' keys, kept Change Mode actions and the settings;
    /// a deleted mode takes the steps that touched it.
    #[test]
    fn a_renamed_mode_is_followed_and_a_deleted_one_forgotten() {
        let running = Arc::new(AtomicBool::new(false));
        let _slot = slot(&running);
        let journal = Journal::default();
        let key = InputKey::new(STICK, InputType::JoystickButton, 3, "Flight");
        let kept = InputSnapshot {
            input: "<input/>".to_owned(),
            actions: Vec::new(),
        };
        let settings = gremlin_core::profile_model::Settings {
            startup_mode: "Flight".to_owned(),
            ..Default::default()
        };
        journal.push(Step {
            profile: 1,
            text: "step".to_owned(),
            inputs: vec![Touched {
                key,
                before: None,
                after: Some(kept),
            }],
            settings: Some((settings.clone(), settings)),
            replay: None,
        });
        journal.follow_mode("Flight", "Air");
        {
            let stacks = lock(&journal.stacks);
            let step = &stacks.undo[0];
            assert_eq!(step.inputs[0].key.mode, "Air");
            let (before, after) = step.settings.as_ref().unwrap();
            assert_eq!(
                (before.startup_mode.as_str(), after.startup_mode.as_str()),
                ("Air", "Air")
            );
        }
        journal.forget_mode("Other");
        assert_eq!(journal.texts().0.len(), 1);
        journal.forget_mode("Air");
        assert!(journal.texts().0.is_empty());
    }

    /// A step's own play-back runs on Undo (true) and Redo (false), after the profile's
    /// checks; while running it isn't run and the step is kept. Fails on the old code: a
    /// step had no `replay` (scripts.set wasn't journalled, S111).
    #[test]
    fn a_replay_step_plays_back_and_forth() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let played = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&played);
        let profile = lock(&slot.profile).as_ref().unwrap().id();
        journal.push(Step {
            profile,
            text: "Set script variables".to_owned(),
            inputs: Vec::new(),
            settings: None,
            replay: Some(Replay(Arc::new(move |back| {
                lock(&seen).push(back);
                Ok(())
            }))),
        });
        running.store(true, Ordering::SeqCst);
        assert_eq!(journal.undo(&slot).unwrap_err(), RUNNING);
        assert!(lock(&played).is_empty());
        running.store(false, Ordering::SeqCst);
        journal.undo(&slot).unwrap();
        journal.redo(&slot).unwrap();
        assert_eq!(*lock(&played), [true, false]);
    }
}
