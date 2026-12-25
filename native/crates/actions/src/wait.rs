// SPDX-License-Identifier: GPL-3.0-only

//! The Wait box (16 S29-S39): what reaches it goes on along its one point after the wait time,
//! on the input thread's own Run timers, so nothing else is held up meanwhile (S30, 06 S100).
//!
//! With no loop of connections through it, a Wait box is a plain delay (S31): each press and
//! release goes on after the wait time, in the order they came, and its Repeat is greyed. On a
//! loop through it, a press starts the loop: each round sends that press on after the wait time,
//! and the round coming back to the box starts the next wait (S32). Repeat says when the loop
//! ends, in Macro's words (06 S65): **Hold** at the release of the control whose press started it,
//! also after a mode change (S33); **Count** after that many rounds in all (S34); **Toggle** at the
//! next press that reaches the box (S35). A press that reaches a running loop is ignored under
//! Hold, stops it under Toggle and is queued under Count (S38). A round that doesn't come back
//! ends the loop (S37). Stop ends every loop and no Wait timer fires after it (S36, 06 S30).
//!
//! A round comes back when the box is reached again while it sends that round: the engine runs
//! each connection to its end before the next (16 S19), and the input thread handles no other
//! input meanwhile, so whatever reaches the box then came round the loop. A round held up in a
//! timed box of the loop (a Tempo, a second Wait box) counts as not back.
//!
//! The boxes after a looped Wait box get the press once per round and the release once: the
//! release of the control that started the loop goes on when the loop has ended and that release
//! has come, so what the rounds pressed is let go (06 S38). Every send is made from a Run timer
//! (`emit_from`), never from `process`, so a round that comes back finds the box free.

pub(crate) mod rule;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::action_registry::WAIT;
use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputKey, Value};
use gremlin_core::flow::{FlowGraph, OUT};
use gremlin_core::profile_xml::Element;
use gremlin_core::run_scope::{ActionTimer, AtStop};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, Activation, BoxIndex, BuildContext,
};

use crate::props::hat_pressed;
use rule::{Repeat, Settings};

/// The release that ends a loop goes on at once: on the next timer pass, not from `process`.
const AT_ONCE: Duration = Duration::ZERO;

// ---- What a box keeps -----------------------------------------------------------------------

/// The loop under way at a looped Wait box.
struct Loop {
    /// The box, for its sends from the Run timers.
    from: BoxIndex,
    /// The control whose press started the loop (the first press while none ran): only its
    /// release ends Hold (S33).
    owner: InputKey,
    /// The press each round sends on.
    press: (Event, Value),
    /// The owner's release, once it came: Count and Toggle send it on at the loop's end.
    release: Option<(Event, Value)>,
    /// Under Count, the rounds still to play; a press while it runs adds a count (S38).
    rounds_left: u32,
    /// The wait before the next round, while one is set.
    timer: Option<ActionTimer>,
    /// Tells this loop's round timer from a stale one.
    token: u64,
    /// The box sends a round now: what reaches it meanwhile came round the loop.
    in_round: bool,
    /// The round under way has come back to the box.
    came_back: bool,
}

/// One box's memory (16 S10): every connection into the box shares it.
#[derive(Default)]
struct State {
    /// The Run (`run_scope.number`) this state belongs to: a new Run starts with no loop (S36).
    run: u64,
    /// Bumped at every Stop and new Run: a timer set before does nothing.
    generation: u64,
    next_token: u64,
    looping: Option<Loop>,
    /// The controls whose press went on (or waits to) and whose release hasn't: their release
    /// must still reach the box after a mode change (06 S38), and goes on when it does.
    owes_release: HashSet<InputKey>,
}

impl State {
    /// A press of a new Run finds nothing under way from the Run before.
    fn sync(&mut self, run: u64) {
        if self.run != run {
            self.run = run;
            self.clear();
        }
    }

    /// Ends everything at once (Stop, a new Run).
    fn clear(&mut self) {
        if let Some(timer) = self.looping.take().and_then(|ended| ended.timer) {
            timer.cancel();
        }
        self.owes_release.clear();
        self.generation += 1;
    }

    fn token(&mut self) -> u64 {
        self.next_token += 1;
        self.next_token
    }

    /// The loop ends (S33-S37): no further round. The owner's release goes on now when it came
    /// and a round pressed something; when it hasn't come, it goes on when it does (still owed).
    fn end_loop(&mut self) -> Option<(Event, Value)> {
        let ended = self.looping.take()?;
        if let Some(timer) = &ended.timer {
            timer.cancel();
        }
        let release = ended.release?;
        self.owes_release.remove(&ended.owner).then_some(release)
    }
}

type Shared = Arc<Mutex<State>>;

// ---- The run object -------------------------------------------------------------------------

/// One run object per box (16 S10), whatever number of connections bring it something.
struct WaitBox {
    settings: Settings,
    /// A loop of connections passes through the box; without one it is a plain delay (S31).
    on_loop: bool,
    shared: Shared,
}

impl Action for WaitBox {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if self.on_loop {
            self.arrive_on_loop(event, value, ctx)
        } else {
            self.delay(event, value, ctx)
        }
    }

    /// True while a loop runs or a release must still reach the box: the binding stays pending
    /// across a mode change, so that release comes here (06 S38, 16 S33).
    fn waits_for_end(&self) -> bool {
        let state = lock(&self.shared);
        state.looping.is_some() || !state.owes_release.is_empty()
    }

    /// Stop: every loop ends at once and no Wait timer fires after (S36).
    fn reset(&mut self) {
        lock(&self.shared).clear();
    }
}

impl WaitBox {
    /// A plain delay (S31): this press or release goes on after the wait time.
    fn delay(&self, event: &Event, value: &Value, ctx: &mut ActionContext<'_>) -> bool {
        let generation = {
            let mut state = lock(&self.shared);
            state.sync(ctx.run_scope().number());
            if hat_pressed(value.current) {
                state.owes_release.insert(event.key());
            } else {
                state.owes_release.remove(&event.key());
            }
            state.generation
        };
        let from = ctx.current_box();
        send_later(
            &self.shared,
            ctx,
            self.settings.wait,
            Sent {
                from,
                generation,
                event: event.clone(),
                value: *value,
            },
        );
        true
    }

    /// What reaches a box a loop passes through: the round coming back, a press that starts a
    /// loop or meets a running one (S38), or a release.
    fn arrive_on_loop(&self, event: &Event, value: &Value, ctx: &mut ActionContext<'_>) -> bool {
        let key = event.key();
        let pressed = hat_pressed(value.current);
        let mut state = lock(&self.shared);
        state.sync(ctx.run_scope().number());
        let generation = state.generation;
        let repeat = self.settings.repeat;
        let at_once = |release: (Event, Value), from: BoxIndex| Sent {
            from,
            generation,
            event: release.0,
            value: release.1,
        };
        let Some(running) = state.looping.as_mut() else {
            if pressed {
                self.start_loop(&mut state, event, value, ctx);
                return true;
            }
            if !state.owes_release.remove(&key) {
                return false;
            }
            drop(state);
            let from = ctx.current_box();
            send_later(
                &self.shared,
                ctx,
                AT_ONCE,
                at_once((event.clone(), *value), from),
            );
            return true;
        };
        if running.in_round {
            // Only the round itself can reach the box now: a press is the round back (S32, S37),
            // a release one of the boxes of the loop made.
            running.came_back |= pressed;
            return pressed;
        }
        let from = running.from;
        let release = if pressed {
            match repeat {
                // Ignored: only the owner's release ends Hold (S38).
                Repeat::Hold => return false,
                // Queued: the rounds play once more after the current ones (S38).
                Repeat::Count => {
                    running.rounds_left = running.rounds_left.saturating_add(self.settings.count);
                    return true;
                }
                // Any press that reaches the box stops a Toggle loop (S33, S38).
                Repeat::Toggle => state.end_loop(),
            }
        } else if key == running.owner {
            running.release = Some((event.clone(), *value));
            if repeat != Repeat::Hold {
                // Count and Toggle go on; the release goes on at the loop's end.
                return true;
            }
            // The owner's release ends Hold, also after a mode change (S33, 06 S38).
            state.end_loop()
        } else if state.owes_release.remove(&key) {
            // An earlier loop's control, let go now.
            Some((event.clone(), *value))
        } else {
            return false;
        };
        drop(state);
        if let Some(release) = release {
            send_later(&self.shared, ctx, AT_ONCE, at_once(release, from));
        }
        true
    }

    /// The first press while no loop runs starts one and owns it (S33); the first round comes
    /// after the wait time.
    fn start_loop(
        &self,
        state: &mut State,
        event: &Event,
        value: &Value,
        ctx: &mut ActionContext<'_>,
    ) {
        let token = state.token();
        let from = ctx.current_box();
        let timer = round_timer(
            &self.shared,
            ctx,
            Round {
                from,
                generation: state.generation,
                token,
                settings: self.settings,
            },
        );
        state.looping = Some(Loop {
            from,
            owner: event.key(),
            press: (event.clone(), *value),
            release: None,
            rounds_left: self.settings.count,
            timer: Some(timer),
            token,
            in_round: false,
            came_back: false,
        });
        if self.settings.repeat == Repeat::Hold {
            // Its starting control's release still ends it while the profile is paused (S39).
            ctx.keep_release_while_paused();
        }
    }
}

// ---- Sends from the Run timers --------------------------------------------------------------

/// One press or release to send on along the box's point.
struct Sent {
    from: BoxIndex,
    generation: u64,
    event: Event,
    value: Value,
}

/// Sends `sent` on after `delay`, with the properties passed down now (they travel with what
/// the box sends, as they would without a Wait box). Stop cancels it (S36).
fn send_later(shared: &Shared, ctx: &ActionContext<'_>, delay: Duration, sent: Sent) {
    let shared = Arc::clone(shared);
    ctx.timer_keeping_properties("wait", delay, AtStop::Cancel, move |ctx| {
        // The lock is let go before the send: the send may come round to this box.
        let current = lock(&shared).generation == sent.generation;
        if current {
            ctx.emit_from(sent.from, OUT, &sent.event, &sent.value);
        }
    });
}

/// What a round timer plays.
#[derive(Clone, Copy)]
struct Round {
    from: BoxIndex,
    generation: u64,
    token: u64,
    settings: Settings,
}

/// The wait before a round. A round set from a round timer keeps that timer's Logical Device
/// chain, which is the chain of the event that started the loop: the rounds of one loop never
/// add up to the 8 hops (06 S94a).
fn round_timer(shared: &Shared, ctx: &ActionContext<'_>, round: Round) -> ActionTimer {
    let shared = Arc::clone(shared);
    ctx.timer_keeping_properties(
        "wait round",
        round.settings.wait,
        AtStop::Cancel,
        move |ctx| {
            play_round(&shared, round, ctx);
        },
    )
}

/// One round (S32): the loop's press goes on. When it came back to the box, the next wait
/// starts, unless Repeat says the loop is over; when it didn't, the loop ends (S37).
fn play_round(shared: &Shared, round: Round, ctx: &mut ActionContext<'_>) {
    let (event, value) = {
        let mut state = lock(shared);
        if state.generation != round.generation {
            return;
        }
        let Some(running) = state.looping.as_mut().filter(|l| l.token == round.token) else {
            return;
        };
        running.timer = None;
        running.in_round = true;
        running.came_back = false;
        running.rounds_left = running.rounds_left.saturating_sub(1);
        let owner = running.owner.clone();
        let press = running.press.clone();
        state.owes_release.insert(owner);
        press
    };
    ctx.emit_from(round.from, OUT, &event, &value);
    let mut state = lock(shared);
    if state.generation != round.generation {
        return;
    }
    let Some(running) = state.looping.as_mut().filter(|l| l.token == round.token) else {
        return;
    };
    running.in_round = false;
    let over = !running.came_back
        || match round.settings.repeat {
            Repeat::Hold => running.release.is_some(),
            Repeat::Count => running.rounds_left == 0,
            Repeat::Toggle => false,
        };
    if over {
        let release = state.end_loop();
        drop(state);
        if let Some((event, value)) = release {
            let sent = Sent {
                from: round.from,
                generation: round.generation,
                event,
                value,
            };
            send_later(shared, ctx, AT_ONCE, sent);
        }
        return;
    }
    let token = state.token();
    let timer = round_timer(shared, ctx, Round { token, ..round });
    if let Some(running) = state.looping.as_mut() {
        running.token = token;
        running.timer = Some(timer);
    }
}

// ---- Building -------------------------------------------------------------------------------

/// The Wait boxes a loop of connections passes through, worked out once per wiring.
#[derive(Default)]
struct OnLoops(OnceLock<HashSet<String>>);

/// The Wait boxes a loop of connections passes through: what each sends on comes back to it.
/// Without one a Wait box is a plain delay and its form greys Repeat (16 S31). The one rule is
/// the graph's loop returns: a Wait box is on a loop when a connection leaving it is one, as the
/// Run's rounds read it (16 S108). The chart's loop mark is the layout's (`Laid::loop_backs`).
fn loop_waits(graph: &FlowGraph) -> HashSet<String> {
    let returns = graph.loop_returns();
    graph
        .boxes()
        .iter()
        .filter(|id| {
            graph.kind(id) == Some(WAIT) && graph.outs(id).iter().any(|c| returns.contains(&c.id))
        })
        .cloned()
        .collect()
}

fn on_a_loop_here(ctx: &BuildContext<'_>, id: &str) -> bool {
    ctx.slot::<OnLoops>()
        .0
        .get_or_init(|| loop_waits(&FlowGraph::of(ctx.profile())))
        .contains(id)
}

/// The run object; an unfinished box (a wait under 10 ms, S29) is left out of the Run.
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    // Every action has one; the box reads press and release itself.
    Activation::from_element(element)?;
    let Ok(settings) = rule::read(element) else {
        return Ok(None);
    };
    let on_loop = element
        .attribute("id")
        .is_some_and(|id| on_a_loop_here(ctx, id));
    Ok(Some(Box::new(WaitBox {
        settings,
        on_loop,
        shared: Shared::default(),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register(WAIT, build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "wait",
        name: "Wait",
        short_name: "Wait",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::Out,
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: true,
        what_it_does: "Waits, then continues, once or several times.",
        form: "action_plugins/wait/WaitAction.qml",
        icon: "\u{f41f}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "wait_ms",
                label: "Wait time",
                line: 1,
                editor: ValueEditor::Number {
                    step: 10.0,
                    min: 10.0,
                    max: 3600000.0,
                    decimals: 0,
                    scale: 1.0,
                    unit: " ms",
                },
                shared: None,
            },
            BoxValue {
                key: "repeat_mode",
                label: "Repeat",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "repeat_count",
                label: "Rounds",
                line: 1,
                editor: ValueEditor::Number {
                    step: 1.0,
                    min: 1.0,
                    max: 1000.0,
                    decimals: 0,
                    scale: 1.0,
                    unit: "",
                },
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests;
