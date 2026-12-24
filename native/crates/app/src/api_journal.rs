// SPDX-License-Identifier: GPL-3.0-only

//! The control API's own Undo and Redo (13, control API batch 1, answer 7a): the binding
//! changes the API made (`bindings.add` / `set` / `remove` / `move`, `profile.import`), one
//! step per call (`bindings.connect` / `disconnect` too, 13 S187, S188). Built as the plugin
//! Applier's Undo is (`plugin_host::apply`): a step keeps the change the model captured
//! (`capture_change`): the inputs and boxes it touched, each as it was before and after, and
//! plays one side back with `play_journal_change`, so Undo and Redo put back exactly those and
//! remove nothing else by a rule (13 S188; 16 S8, S9), but a box the play lets go of (held by
//! nothing after it) goes too and comes back with the other play (16 S91). A side whose inputs
//! or boxes were changed since is refused, nothing played, and the step stays (16 S90: "That
//! change couldn't be put back."; 05 S39).
//!
//! - A step belongs to the profile it was made in (`ProfileModel::id`); another profile
//!   open refuses it, and [`Journal::forget_other_profiles`] drops it.
//! - While the profile runs, or a settings dialog of the Binding Flow Editor has edits not
//!   applied, Undo and Redo are refused and the step is kept (04 S49; 13 S58 (4)).
//! - A new change clears Redo. At most [`STEPS`] steps are kept.
//! - The journal never reaches a window's own Undo (the pages', Search's, Manage Modes').
//! - A step may also hold the profile's settings as they were before and after
//!   (`profile.settings`, answer 4 of batch 2); a mode renamed or deleted, by any window or
//!   call, carries into the steps: the model tells the journal (`OutsideSteps`; S2:
//!   [`Journal::follow_mode`]: the keys, the inputs, the boxes' mode tests, lanes and Change
//!   Mode targets; a delete: the person's list's rule, `DeleteJudge`).
//! - A step may also carry its own play-back ([`Replay`]) for a change kept outside the
//!   profile's inputs and settings (`scripts.set`: a script's variables, a script added or
//!   renamed); it runs after the profile's checks, with the profile let go.

use std::sync::{Arc, Mutex};

use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::profile_model::modes::rename_mode_in_whole_box;
use gremlin_core::profile_model::{DeleteJudge, ModelChange, OutsideSteps, Settings, LAST_ACTIVE};
use gremlin_core::profile_xml::Element;
use gremlin_core::sync::lock;

use crate::binding_builder::{NO_PROFILE, PANE_OPEN, RUNNING};

/// 05 S39 for the lists kept outside the profile (this journal, the plugin Applier's Undo), the
/// one rule with the person's own list (review-undo-four S3): a step that couldn't be played
/// stays when the model refused its put-back (`refused`: "That change couldn't be put back.",
/// 16 S90, or a mode that is gone), while the profile runs or a dialog holds edits (it plays
/// once that ends), and when another profile is open (13 S70: "refused `not_ready` and kept";
/// the list forgets that profile's steps when it opens another, `forget_other_profiles`). The
/// named drops: no profile open (NO_PROFILE), and a step's own play-back (a script's) that
/// failed (nothing of the profile played: such a step has no change).
pub(crate) fn step_stays(text: &str, refused: bool) -> bool {
    refused
        || text == RUNNING
        || text == PANE_OPEN
        || text == OTHER_PROFILE
        || text == crate::plugin_host::apply::OTHER_PROFILE
}

/// Steps kept.
pub(crate) const STEPS: usize = 50;
pub(crate) const NOTHING_TO_UNDO: &str = "There is no change made through the API to undo.";
pub(crate) const NOTHING_TO_REDO: &str = "There is no change made through the API to redo.";
pub(crate) const OTHER_PROFILE: &str =
    "Another profile is open now; the API's changes can't be undone in it.";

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
    /// The inputs and boxes it changed, before and after (None: a settings or replay step).
    pub change: Option<ModelChange>,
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

/// S2 (review-undo-four, the lead: one owner for mode renames and deletes): the model tells the
/// journal of every mode renamed or deleted, whichever window or call did it (Manage Modes'
/// window, the API, a plugin), once the journal took a step from it
/// (`data_calls::helpers::finish_step`). A delete judges the steps by the person's list's rule
/// (`DeleteJudge`: the parts that name the mode or that the delete changed go, then the parts
/// that would connect to a box that won't be there, newest first), and a step left with nothing
/// goes. Settings steps stay: a Startup Mode that is gone is Last Active when they play. The
/// journal's stacks are locked inside the model's lock (no path takes them the other way).
impl OutsideSteps for Journal {
    fn mode_renamed(&self, _profile: u64, old: &str, new: &str) {
        self.follow_mode(old, new);
    }

    fn mode_deleted(&self, profile: u64, _mode: &str, judge: &DeleteJudge<'_>) {
        let mut stacks = lock(&self.stacks);
        let Stacks { undo, redo } = &mut *stacks;
        for (steps, is_redo) in [(undo, false), (redo, true)] {
            let changes = steps
                .iter_mut()
                .rev()
                .map(|s| {
                    if s.profile == profile {
                        s.change.as_mut()
                    } else {
                        None
                    }
                })
                .collect();
            let mut stays = judge.judge(changes, is_redo).into_iter().rev();
            steps.retain(|_| stays.next().unwrap_or(true));
        }
    }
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
        let Some(mut step) = popped else {
            return Err(if back {
                NOTHING_TO_UNDO
            } else {
                NOTHING_TO_REDO
            }
            .to_owned());
        };
        let mut outcome: Result<(), String> = Err(NO_PROFILE.to_owned());
        let mut refused = false;
        open.with(&mut |model| {
            let Some(model) = model else { return };
            outcome = if model.id() != step.profile {
                Err(OTHER_PROFILE.to_owned())
            } else if model.edits_locked() {
                Err(RUNNING.to_owned())
            } else if model.settings_have_edits() {
                Err(PANE_OPEN.to_owned())
            } else {
                let played = step
                    .change
                    .as_mut()
                    .map_or(Ok(()), |change| model.play_journal_change(change, back))
                    .map_err(|refusal| {
                        refused = true;
                        refusal.0
                    });
                played.map(|()| {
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
                // 05 S39: the one rule of the lists (`step_stays`).
                if step_stays(&text, refused) {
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

    /// A mode was renamed: the steps' inputs, boxes (their mode tests, lanes and Change Mode
    /// targets) and settings follow it (04 S44), so Undo and Redo still find the mode.
    pub(crate) fn follow_mode(&self, old: &str, new: &str) {
        let mut stacks = lock(&self.stacks);
        let Stacks { undo, redo } = &mut *stacks;
        for step in undo.iter_mut().chain(redo.iter_mut()) {
            if let Some(change) = &mut step.change {
                change.rename_mode(old, new, &|action: &mut Element| {
                    rename_mode_in_whole_box(action, old, new);
                });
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
    use gremlin_core::flow::OUT;
    use gremlin_core::library_profiles::OpenSlot;
    use gremlin_core::profile_model::{CreateEnv, InputKey, ModeEdit, ProfileModel};

    use super::*;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn slot(running: &Arc<AtomicBool>) -> OpenSlot {
        crate::test_registry::ensure_registry();
        let mut model = ProfileModel::new();
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        let flag = Arc::clone(running);
        model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
        model
            .edit_modes(&ModeEdit::Add {
                name: "Flight".to_owned(),
            })
            .unwrap();
        OpenSlot::new(Some(model))
    }

    fn vjoy() -> CreateEnv {
        CreateEnv {
            vjoy_first: Some((1, Some(1))),
            ..CreateEnv::default()
        }
    }

    fn button(id: i64, mode: &str) -> InputKey {
        InputKey::new(STICK, InputType::JoystickButton, id, mode)
    }

    /// Adds a binding to button `id` in `mode`, one Map to vJoy box connected from its start,
    /// as a journal step. The start and the box.
    fn add_in(slot: &OpenSlot, journal: &Journal, id: i64, mode: &str) -> (String, String) {
        let key = button(id, mode);
        let mut guard = lock(&slot.profile);
        let model = guard.as_mut().unwrap();
        let (made, change) = model.capture_change(|m| {
            let start = m.add_start(&key, InputType::JoystickButton).unwrap();
            let (made, _) = m
                .add_box_after(&start, OUT, "map-to-vjoy", &vjoy())
                .unwrap();
            (start, made)
        });
        journal.push(Step {
            profile: model.id(),
            text: format!("Add a binding to button {id}"),
            change: Some(change),
            settings: None,
            replay: None,
        });
        made
    }

    fn add(slot: &OpenSlot, journal: &Journal, id: i64) -> (String, String) {
        add_in(slot, journal, id, "Default")
    }

    fn with<T>(slot: &OpenSlot, f: impl FnOnce(&ProfileModel) -> T) -> T {
        f(lock(&slot.profile).as_ref().unwrap())
    }

    fn text(slot: &OpenSlot) -> String {
        with(slot, ProfileModel::xml_text_keeping_unfinished)
    }

    /// Answer 7a: Undo puts the profile back as it was and Redo as it was after: the start and
    /// its box go and come back with the same ids. Fails on the old code: a step held whole
    /// inputs (`Touched`), not the model's captured change, so it has no `change`.
    #[test]
    fn undo_and_redo_give_the_texts_before_and_after() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let empty = text(&slot);
        let (start, made) = add(&slot, &journal, 3);
        let added = text(&slot);
        assert_ne!(empty, added);
        assert_eq!(journal.undo(&slot).unwrap(), "Add a binding to button 3");
        assert_eq!(text(&slot), empty);
        assert!(with(&slot, |m| m.action(&made).is_none()));
        assert_eq!(
            journal.texts(),
            (vec![], vec!["Add a binding to button 3".to_owned()])
        );
        assert_eq!(journal.redo(&slot).unwrap(), "Add a binding to button 3");
        assert_eq!(text(&slot), added);
        assert_eq!(with(&slot, |m| m.starts_of(&button(3, "Default"))), [start]);
        assert!(with(&slot, |m| m.action(&made).is_some()));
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

    /// 13 S58 (4): while a box's settings dialog holds edits not applied, Undo and Redo are
    /// refused with the Applier's sentence and the step is kept; once the dialog closes they
    /// play. Fails on the old code: the journal never read the settings dialogs, so Undo changed
    /// the profile under an open dialog.
    #[test]
    fn a_settings_dialog_with_edits_holds_undo_and_redo() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let (_, made) = add(&slot, &journal, 3);
        let draft = {
            let mut guard = lock(&slot.profile);
            let model = guard.as_mut().unwrap();
            let draft = model.open_box_draft(&made).unwrap();
            let mut held = model.draft_settings(draft).unwrap().clone();
            crate::binding_builder::set_property(&mut held, "action-label", "string", "held");
            model.set_draft_settings(draft, held);
            draft
        };
        assert_eq!(journal.undo(&slot).unwrap_err(), PANE_OPEN);
        assert!(
            with(&slot, |m| m.action(&made).is_some()),
            "nothing changed"
        );
        assert_eq!(journal.texts().0.len(), 1, "the step is kept");
        lock(&slot.profile)
            .as_mut()
            .unwrap()
            .discard_box_draft(draft);
        journal.undo(&slot).unwrap();
        assert!(with(&slot, |m| m.action(&made).is_none()));
    }

    /// 13 S70: a step of another profile is refused `not_ready` and kept, and forgotten when the
    /// journal forgets that profile. Fails on the old code: the refused step was dropped.
    #[test]
    fn another_profile_refuses_and_forgets_the_steps() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        add(&slot, &journal, 1);
        let mut other = ProfileModel::new();
        other.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        *lock(&slot.profile) = Some(other);
        assert_eq!(journal.undo(&slot).unwrap_err(), OTHER_PROFILE);
        // 13 S70: refused `not_ready` and kept (review-undo-four N5).
        assert_eq!(journal.texts().0, ["Add a binding to button 1"]);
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
            change: None,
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

    /// The journal, told by the model it took a step from (as `data_calls::helpers::finish_step`
    /// sets it).
    fn watched(slot: &OpenSlot, journal: &Arc<Journal>) {
        let weak: std::sync::Weak<dyn OutsideSteps> = Arc::downgrade(journal) as _;
        lock(&slot.profile)
            .as_mut()
            .unwrap()
            .watch_outside_steps(weak);
    }

    /// A rename of a mode reaches the steps' keys, inputs and boxes and the settings, so Undo
    /// still finds the binding; a deleted mode takes the steps that name it. Both come from the
    /// model, which tells the journal (S2: one owner, whichever window or call made them). Fails
    /// on the old code: a step held `Touched` inputs, not a `change` that follows the rename.
    #[test]
    fn a_renamed_mode_is_followed_and_a_deleted_one_forgotten() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Arc::new(Journal::default());
        watched(&slot, &journal);
        let (_, made) = add_in(&slot, &journal, 3, "Flight");
        let settings = Settings {
            startup_mode: "Flight".to_owned(),
            ..Default::default()
        };
        {
            let profile = with(&slot, ProfileModel::id);
            journal.push(Step {
                profile,
                text: "settings".to_owned(),
                change: None,
                settings: Some((settings.clone(), settings)),
                replay: None,
            });
        }
        lock(&slot.profile)
            .as_mut()
            .unwrap()
            .rename_mode("Flight", "Air")
            .unwrap();
        {
            let stacks = lock(&journal.stacks);
            let (before, after) = stacks.undo[1].settings.as_ref().unwrap();
            assert_eq!(
                (before.startup_mode.as_str(), after.startup_mode.as_str()),
                ("Air", "Air")
            );
            assert_eq!(stacks.undo[0].change.as_ref().unwrap().modes(), ["Air"]);
        }
        journal.undo(&slot).unwrap();
        journal.undo(&slot).unwrap();
        assert!(with(&slot, |m| m.action(&made).is_none()));
        assert!(with(&slot, |m| m.starts_of(&button(3, "Air")).is_empty()));
        journal.redo(&slot).unwrap();
        journal.redo(&slot).unwrap();
        assert!(with(&slot, |m| m.action(&made).is_some()));

        lock(&slot.profile)
            .as_mut()
            .unwrap()
            .delete_mode("Air")
            .unwrap();
        assert_eq!(journal.texts().0, ["settings"]);
    }

    /// S2 (review-undo-four F3): a mode deleted in the Manage Modes window (its ModeHierarchy
    /// plays `edit_modes`, not the API's `modes.remove`) reaches the journal through the model,
    /// so the API's step on that mode's input goes instead of being refused on every Undo.
    /// Fails on the old code: only `modes.remove` told the journal, and the step stayed, refused.
    #[test]
    fn a_mode_deleted_in_the_manage_modes_window_reaches_the_journal() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Arc::new(Journal::default());
        watched(&slot, &journal);
        add_in(&slot, &journal, 3, "Flight");
        lock(&slot.profile)
            .as_mut()
            .unwrap()
            .edit_modes(&ModeEdit::Delete {
                name: "Flight".to_owned(),
                led_to: None,
            })
            .unwrap();
        assert!(journal.texts().0.is_empty(), "the step went with the mode");
        assert_eq!(journal.undo(&slot).unwrap_err(), NOTHING_TO_UNDO);
    }

    /// 04 S44 (addendum 2.5 Q3): a held step's Change Mode target follows a rename of the mode
    /// it targets, so Undo still finds the box as the profile has it, and Undo and Redo play.
    /// Fails on the old code: the journal held whole inputs (`Touched`), no `ModelChange`, and a
    /// box rename of mode tests and lanes alone (`actions::rename_mode_in_box`) leaves the held
    /// target on the old name, so the box reads "changed since".
    #[test]
    fn a_journal_steps_change_mode_target_follows_a_rename() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let key = button(5, "Default");
        let made = {
            let mut guard = lock(&slot.profile);
            let model = guard.as_mut().unwrap();
            let (made, change) = model.capture_change(|m| {
                let start = m.add_start(&key, InputType::JoystickButton).unwrap();
                let (made, _) = m
                    .add_box_after(&start, OUT, "change-mode", &CreateEnv::default())
                    .unwrap();
                let mut settings = gremlin_core::flow::settings_of(m.action(&made).unwrap());
                let first = m.first_mode();
                gremlin_core::profile_model::actions::rename_target_modes(
                    &mut settings,
                    &first,
                    "Flight",
                );
                m.set_box_settings(&made, &settings).unwrap();
                made
            });
            journal.push(Step {
                profile: model.id(),
                text: "Add Change Mode".to_owned(),
                change: Some(change),
                settings: None,
                replay: None,
            });
            made
        };
        let target = |slot: &OpenSlot| {
            with(slot, |m| {
                // Borrowed from the model, not a local copy, which the chain's temporaries
                // would outlive at the block's end (E0597).
                let action = m.action(&made)?;
                action
                    .elements()
                    .find(|e| e.tag == "target-mode")
                    .and_then(|t| gremlin_core::action_write::first_property(t, "name"))
                    .and_then(|p| p.child("value"))
                    .and_then(Element::text)
            })
        };
        assert_eq!(target(&slot).as_deref(), Some("Flight"));
        lock(&slot.profile)
            .as_mut()
            .unwrap()
            .rename_mode("Flight", "Air")
            .unwrap();
        assert_eq!(target(&slot).as_deref(), Some("Air"));
        journal.follow_mode("Flight", "Air");
        journal.undo(&slot).unwrap();
        assert_eq!(target(&slot), None, "the box went with Undo");
        journal.redo(&slot).unwrap();
        assert_eq!(target(&slot).as_deref(), Some("Air"));
    }

    /// 13 S188, C-3: a step keeps the boxes it touched. A disconnect leaves the box after it
    /// with nothing reaching it; Undo and Redo play exactly that connection, and the box stays
    /// in the library through both. Fails on the old code: a step had no `change` (whole
    /// inputs were put back, and a box only the input's snapshot held was not kept).
    #[test]
    fn a_step_keeps_the_boxes_it_touched() {
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let key = InputKey::new(STICK, InputType::JoystickAxis, 1, "Default");
        let (curve, after, connection) = {
            let mut guard = lock(&slot.profile);
            let m = guard.as_mut().unwrap();
            let start = m.add_start(&key, InputType::JoystickAxis).unwrap();
            let (curve, _) = m
                .add_box_after(&start, OUT, "response-curve", &vjoy())
                .unwrap();
            let (after, connection) = m
                .add_box_after(&curve, OUT, "map-to-vjoy", &vjoy())
                .unwrap();
            (curve, after, connection)
        };
        let library = with(&slot, |m| m.library().len());
        {
            let mut guard = lock(&slot.profile);
            let model = guard.as_mut().unwrap();
            let (done, change) = model.capture_change(|m| m.disconnect(&connection));
            done.unwrap();
            journal.push(Step {
                profile: model.id(),
                text: "Disconnect".to_owned(),
                change: Some(change),
                settings: None,
                replay: None,
            });
        }
        let kept =
            |slot: &OpenSlot| with(slot, |m| (m.library().len(), m.action(&after).is_some()));
        assert_eq!(kept(&slot), (library, true));
        journal.undo(&slot).unwrap();
        assert_eq!(kept(&slot), (library, true));
        let reached = with(&slot, |m| {
            gremlin_core::flow::connections_of(m.action(&curve).unwrap())
                .iter()
                .any(|c| c.id == connection && c.to == after)
        });
        assert!(reached, "Undo put the connection back");
        journal.redo(&slot).unwrap();
        assert_eq!(kept(&slot), (library, true));
    }

    /// 05 S39 (F4, the API journal's side, cdiag-d5): an API step whose box the person's own
    /// edit changed since is refused ("That change couldn't be put back.", 16 S90) and STAYS;
    /// once the editor's Undo takes its edit back, the API's Undo plays and the box goes. Fails
    /// on the old code: the refused step was dropped, so the second API Undo had nothing to
    /// undo and the box stayed.
    #[test]
    fn a_refused_step_stays_and_plays_once_the_editor_undoes_its_edit() {
        use gremlin_core::profile_model::{StepKind, StepPlace, UndoOutcome, CANT_PUT_BACK};
        let running = Arc::new(AtomicBool::new(false));
        let slot = slot(&running);
        let journal = Journal::default();
        let (_start, made) = add(&slot, &journal, 3);
        {
            let mut guard = lock(&slot.profile);
            let m = guard.as_mut().unwrap();
            m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit", |m| {
                let mut settings = gremlin_core::flow::settings_of(m.action(&made).unwrap());
                settings
                    .children
                    .push(gremlin_core::profile_xml::Node::Element(
                        gremlin_core::profile_model::actions::property("string", "note", "by hand"),
                    ));
                m.set_box_settings(&made, &settings)
            })
            .unwrap();
        }
        assert_eq!(journal.undo(&slot).unwrap_err(), CANT_PUT_BACK);
        assert_eq!(
            journal.texts().0,
            vec!["Add a binding to button 3".to_owned()],
            "it stays"
        );
        let editor = lock(&slot.profile).as_mut().unwrap().binding_undo();
        assert_eq!(editor, Ok(Some(UndoOutcome::Model)));
        assert_eq!(journal.undo(&slot).unwrap(), "Add a binding to button 3");
        assert!(with(&slot, |m| m.action(&made).is_none()));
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
            change: None,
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
