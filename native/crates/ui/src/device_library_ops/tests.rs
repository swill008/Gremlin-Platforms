// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's changes, plans and steps driven by a test host: a fake backend, the
//! Qt thread as a task queue the test pumps, timers on a [`VirtualClock`]. Expected values
//! are the Python model's (`gremlin/ui/device_library_model.py`, `gremlin/library_undo.py`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, VirtualClock};
use serde_json::{json, Map, Value};

use super::work::followed;
use super::*;
use crate::device_library_window::BUSY_TEXT;

/// The owners: records every call; answers from tables.
#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<(String, Vec<Value>)>>,
    answers: Mutex<HashMap<String, Value>>,
    raise: Mutex<HashSet<String>>,
    missing: Mutex<HashSet<String>>,
    /// History's entries (`recorded_since`).
    entries: Mutex<Vec<Value>>,
    now: Mutex<f64>,
    groups: Mutex<u32>,
    /// token -> title of the groups begun and not ended.
    open_groups: Mutex<HashMap<String, String>>,
    changes: Mutex<u32>,
}

impl Fake {
    fn answer(&self, method: &str, value: Value) {
        self.answers
            .lock()
            .unwrap()
            .insert(method.to_owned(), value);
    }

    fn called(&self, method: &str) -> Vec<Vec<Value>> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, a)| a.clone())
            .collect()
    }

    fn order(&self, methods: &[&str]) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, _)| methods.contains(&m.as_str()))
            .map(|(m, _)| m.clone())
            .collect()
    }

    fn record(&self, kind: &str, title: &str) {
        let at = {
            let mut now = self.now.lock().unwrap();
            *now += 1.0;
            *now
        };
        let mut entries = self.entries.lock().unwrap();
        let id = entries.len() + 1;
        entries.push(json!({"id": format!("e{id}"), "kind": kind, "title": title, "at": at}));
    }
}

impl Backend for Fake {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, Failure> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), args.clone()));
        if self.raise.lock().unwrap().contains(method) {
            return Err(Failure::new(format!("{method} broke")));
        }
        Ok(match method {
            "has" => json!(!self
                .missing
                .lock()
                .unwrap()
                .contains(args[0].as_str().unwrap_or(""))),
            "started" => {
                let mut now = self.now.lock().unwrap();
                *now += 1.0;
                json!(*now)
            }
            "recorded_since" => {
                let since = args[0].as_f64().unwrap();
                Value::Array(
                    self.entries
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|e| e["at"].as_f64().unwrap() >= since)
                        .rev()
                        .cloned()
                        .collect(),
                )
            }
            "begin_group" => {
                let mut n = self.groups.lock().unwrap();
                *n += 1;
                let token = format!("g{n}");
                let title = args[0].as_str().unwrap_or("").to_owned();
                self.open_groups
                    .lock()
                    .unwrap()
                    .insert(token.clone(), title);
                json!(token)
            }
            "end_group" => {
                let token = args[0].as_str().unwrap_or("").to_owned();
                let title = self.open_groups.lock().unwrap().remove(&token);
                if let Some(title) = title {
                    // History writes a group's entry when it ends.
                    self.record("group", &title);
                }
                Value::Null
            }
            "last_change" => {
                let mut n = self.changes.lock().unwrap();
                *n += 1;
                json!({"change": *n})
            }
            "rename" | "reset_name" | "describe" | "keep" | "delete" => {
                self.record("library", &format!("{method} {}", args[0]));
                self.answers
                    .lock()
                    .unwrap()
                    .get(method)
                    .cloned()
                    .unwrap_or(json!({"ok": true}))
            }
            other => self
                .answers
                .lock()
                .unwrap()
                .get(other)
                .cloned()
                .unwrap_or_else(|| match other {
                    "devices" => json!([
                        {"key": "dev-1", "name": "Left stick", "state": "connected",
                         "guid": "{A}", "module": "left", "setups": [
                            {"key": "set-1", "name": "Saved one", "origin": "user"}]},
                        {"key": "dev-2", "name": "Right stick", "state": "connected",
                         "guid": "{B}", "module": "right", "setups": []}
                    ]),
                    "settings" => json!({"keep": 10, "default_parts": [], "folder": ""}),
                    "size_bytes" => json!(2048),
                    "search" | "saved_profiles_using" | "tidy_preview" => json!([]),
                    "open_profile_row" | "inputs" | "photo" | "device_photo" | "note_seen"
                    | "set_settings" | "forget" | "responsive_enter" | "responsive_exit" => {
                        Value::Null
                    }
                    _ => json!({"ok": true}),
                }),
        })
    }
}

enum Task {
    Main(Job),
    Finish(String, i64, Value, bool),
    Plan(String, u64),
    Group(String),
    Size(i64),
}

type Queue = Arc<Mutex<VecDeque<Task>>>;

struct TestHost {
    ops: RefCell<Ops>,
    be: Arc<Fake>,
    clock: VirtualClock,
    queue: Queue,
    /// Background work waiting to run (the test runs it, as a program thread would).
    threads: Vec<Job>,
    signals: Vec<&'static str>,
    refresh_later: std::rc::Rc<std::cell::Cell<bool>>,
    /// `devices` calls made when each busyChanged went out.
    busy_seen: Vec<usize>,
    results: Vec<Value>,
    /// The window closed: queued work is dropped (a deleted model takes nothing).
    closed: Arc<AtomicBool>,
}

impl TestHost {
    fn new() -> TestHost {
        TestHost {
            ops: RefCell::new(Ops::new()),
            be: Arc::new(Fake::default()),
            clock: VirtualClock::starting_now(),
            queue: Arc::new(Mutex::new(VecDeque::new())),
            threads: Vec::new(),
            signals: Vec::new(),
            refresh_later: std::rc::Rc::new(std::cell::Cell::new(false)),
            busy_seen: Vec::new(),
            results: Vec::new(),
            closed: Arc::new(AtomicBool::new(false)),
        }
    }

    fn push(queue: &Queue, closed: &AtomicBool, task: Task) {
        if !closed.load(Ordering::SeqCst) {
            queue.lock().unwrap().push_back(task);
        }
    }

    /// Runs the queued tasks (the event loop), only those `pick` takes.
    fn pump_where(&mut self, pick: impl Fn(&Task) -> bool) {
        loop {
            let task = {
                let mut queue = self.queue.lock().unwrap();
                let Some(at) = queue.iter().position(&pick) else {
                    break;
                };
                queue.remove(at).unwrap()
            };
            match task {
                Task::Main(job) => run_main(self, job),
                Task::Finish(op, ticket, value, change) => {
                    finish(self, &op, ticket, &value, change)
                }
                Task::Plan(op, generation) => plan_timeout(self, &op, generation),
                Task::Group(token) => group_timeout(self, &token),
                Task::Size(value) => take_size(self, value),
            }
        }
    }

    fn pump(&mut self) {
        self.pump_where(|_| true);
    }

    /// The program threads finish; their values are queued back.
    fn run_threads(&mut self) {
        for job in std::mem::take(&mut self.threads) {
            let value = job.execute(self.be.as_ref());
            Self::push(
                &self.queue,
                &self.closed,
                Task::Finish(job.op.clone(), job.ticket, value, job.change),
            );
        }
    }

    fn step(&mut self, ms: u64) {
        self.clock.step(Duration::from_millis(ms));
    }

    fn with<T>(&mut self, f: impl FnOnce(&mut Ops, &dyn Backend) -> T) -> T {
        with(self, f).unwrap()
    }

    fn results_of(&self, op: &str) -> Vec<Value> {
        self.results
            .iter()
            .filter(|r| r["op"] == json!(op))
            .cloned()
            .collect()
    }

    fn copy(&mut self) -> i64 {
        self.with(|ops, be| {
            let work = call("copy", vec![json!("set-1"), json!("Right stick")]);
            ops.start(
                be,
                "copy",
                work,
                true,
                true,
                &[],
                "Copied Saved one to Right stick",
            )
            .unwrap()
        })
    }
}

impl Host for TestHost {
    fn ops(&self) -> &RefCell<Ops> {
        &self.ops
    }

    fn refresh_later(&self) -> &std::cell::Cell<bool> {
        &self.refresh_later
    }

    fn backend(&self) -> Arc<dyn Backend> {
        Arc::clone(&self.be) as Arc<dyn Backend>
    }

    fn perform(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Changed => self.signals.push("changed"),
                Effect::RevisionChanged => self.signals.push("revisionChanged"),
                Effect::StatusChanged => self.signals.push("statusChanged"),
                Effect::BusyChanged => {
                    self.busy_seen.push(self.be.called("devices").len());
                    self.signals.push("busyChanged");
                }
                Effect::StepsChanged => self.signals.push("stepsChanged"),
                Effect::PlanningChanged => self.signals.push("planningChanged"),
                Effect::Result(v) => self.results.push(v),
                Effect::Main(job) => Self::push(&self.queue, &self.closed, Task::Main(job)),
                Effect::Thread(job) => self.threads.push(job),
                Effect::PlanTimer {
                    op,
                    generation,
                    delay_ms,
                } => {
                    let (queue, closed) = (Arc::clone(&self.queue), Arc::clone(&self.closed));
                    let _ = self.clock.call_after(
                        "plan",
                        Duration::from_millis(delay_ms),
                        Box::new(move || Self::push(&queue, &closed, Task::Plan(op, generation))),
                    );
                }
                Effect::GroupTimer { token } => {
                    let (queue, closed) = (Arc::clone(&self.queue), Arc::clone(&self.closed));
                    let _ = self.clock.call_after(
                        "group",
                        Duration::from_millis(GROUP_LIMIT_MS),
                        Box::new(move || Self::push(&queue, &closed, Task::Group(token))),
                    );
                }
                Effect::Measure => {
                    let value = measure(self.be.as_ref());
                    Self::push(&self.queue, &self.closed, Task::Size(value));
                }
            }
        }
    }
}

/// History's Clear reaches every live Steps: the tests here run one at a time.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn ready() -> TestHost {
    let mut host = TestHost::new();
    host.with(|ops, be| ops.refresh(be));
    host.pump();
    host.signals.clear();
    host
}

// | One change at a time

#[test]
fn a_change_is_refused_while_another_runs_and_a_rename_waits_too() {
    let _serial = serial();
    let mut host = ready();
    let first = host.copy();
    assert_eq!(first, 1);
    assert!(host.ops.borrow().busy());
    let second = host.copy();
    assert_eq!(second, 0, "refused: 0");
    assert_eq!(host.results.last().unwrap()["error"], json!(BUSY_TEXT));
    assert!(!now(&mut host, "rename", |ops, be| ops
        .rename(be, "set-1", "New")));
    assert_eq!(host.results.last().unwrap()["op"], json!("rename"));
    assert_eq!(host.results.last().unwrap()["error"], json!(BUSY_TEXT));
    // No refresh while the change runs.
    let before = host.be.called("devices").len();
    host.with(|ops, be| ops.refresh(be));
    assert_eq!(host.be.called("devices").len(), before);
    host.pump();
    assert!(!host.ops.borrow().busy());
    // Refreshed once it is done; the Result carries the ticket.
    assert_eq!(host.be.called("devices").len(), before + 1);
    let done = host.results_of("copy");
    assert_eq!(done.last().unwrap()["ticket"], json!(1));
    assert_eq!(done.last().unwrap()["ok"], json!(true));
}

#[test]
fn finish_signals_in_pythons_order() {
    let _serial = serial();
    let mut host = ready();
    host.copy();
    host.signals.clear();
    host.pump();
    // busyChanged, the step (stepsChanged), the refresh (changed), then the Result.
    assert_eq!(
        host.signals[..3],
        ["busyChanged", "stepsChanged", "changed"]
    );
    assert_eq!(host.results.last().unwrap()["op"], json!("copy"));
    // The copy ran inside responsive() as one History group named by its title.
    assert_eq!(
        host.be.order(&[
            "responsive_enter",
            "begin_group",
            "copy",
            "end_group",
            "responsive_exit"
        ]),
        vec![
            "responsive_enter",
            "begin_group",
            "copy",
            "end_group",
            "responsive_exit"
        ]
    );
    assert_eq!(
        host.be.called("begin_group")[0],
        vec![json!("Copied Saved one to Right stick")]
    );
}

#[test]
fn tickets_are_shared_by_changes_plans_and_background_work() {
    let _serial = serial();
    let mut host = ready();
    let plan = host.with(|ops, _| ops.plan("planCopy", "plan_copy", vec![]));
    let copy = host.copy();
    let profiles = host.with(|ops, be| ops.profiles_using(be, &[json!("{A}")], true));
    assert_eq!((plan, copy, profiles), (1, 2, 3));
}

#[test]
fn a_raising_change_is_an_error_result_and_no_step() {
    let _serial = serial();
    let mut host = ready();
    host.be.raise.lock().unwrap().insert("copy".to_owned());
    host.copy();
    host.pump();
    let res = host.results_of("copy").pop().unwrap();
    assert_eq!(res["ok"], json!(false));
    assert_eq!(res["error"], json!("copy broke"));
    assert_eq!(
        host.ops.borrow().steps.undo_text(),
        "Undo Copied Saved one to Right stick"
    );
}

// | Plans

#[test]
fn replans_settle_and_only_the_newest_runs_once() {
    let _serial = serial();
    let mut host = ready();
    for n in 0..3 {
        host.with(|ops, _| ops.plan("planCopy", "plan_copy", vec![json!(n)]));
        host.step(100);
        host.pump();
    }
    assert!(
        host.be.called("plan_copy").is_empty(),
        "the ticks have not settled"
    );
    assert!(host.ops.borrow().planning());
    host.step(60);
    host.pump();
    assert_eq!(host.be.called("plan_copy"), vec![vec![json!(2)]]);
    let res = host.results_of("planCopy");
    assert_eq!(res.len(), 1);
    assert_eq!(res[0]["ticket"], json!(3));
    assert!(!host.ops.borrow().planning());
    let planning: Vec<_> = host
        .signals
        .iter()
        .filter(|s| **s == "planningChanged")
        .collect();
    assert_eq!(planning.len(), 2, "on when asked, off when done");
}

#[test]
fn a_plan_due_during_a_change_runs_after_it() {
    let _serial = serial();
    let mut host = ready();
    host.with(|ops, _| ops.plan("planCopy", "plan_copy", vec![]));
    host.copy();
    host.step(200);
    // The settle timer fires while the change runs: the plan waits.
    host.pump_where(|t| matches!(t, Task::Plan(..)));
    assert!(host.be.called("plan_copy").is_empty());
    assert!(host.ops.borrow().planning());
    host.pump();
    assert_eq!(
        host.be.order(&["copy", "plan_copy"]),
        vec!["copy", "plan_copy"]
    );
    let ops: Vec<Value> = host.results.iter().map(|r| r["op"].clone()).collect();
    assert_eq!(ops, vec![json!("copy"), json!("planCopy")]);
}

#[test]
fn a_plan_asked_for_again_while_it_runs_runs_after_it() {
    let _serial = serial();
    let mut host = ready();
    host.with(|ops, _| ops.plan("planSwap", "plan_swap", vec![json!("a")]));
    host.step(200);
    // The first is taken out and marked running; a newer one is asked for meanwhile.
    let job = host.with(|ops, _| ops.begin_plan("planSwap")).unwrap();
    host.with(|ops, _| ops.plan("planSwap", "plan_swap", vec![json!("b")]));
    assert!(
        host.with(|ops, _| ops.begin_plan("planSwap")).is_none(),
        "one at a time"
    );
    let value = job.execute(host.be.as_ref());
    // Its timer is still running: the newer one waits for it.
    assert!(!host.with(|ops, _| ops.take_plan("planSwap", job.ticket, &value)));
    host.step(200);
    host.pump();
    let tickets: Vec<Value> = host
        .results_of("planSwap")
        .iter()
        .map(|r| r["ticket"].clone())
        .collect();
    assert_eq!(tickets, vec![json!(1), json!(2)]);
    assert!(!host.ops.borrow().planning());
}

#[test]
fn a_plan_that_raises_or_answers_no_map_comes_back_as_a_map() {
    let _serial = serial();
    let mut host = ready();
    host.be
        .raise
        .lock()
        .unwrap()
        .insert("plan_output".to_owned());
    host.with(|ops, _| ops.plan("planOutput", "plan_output", vec![]));
    host.be.answer("plan_swap", json!(0));
    host.with(|ops, _| ops.plan("planSwap", "plan_swap", vec![]));
    host.step(200);
    host.pump();
    let out = host.results_of("planOutput").pop().unwrap();
    assert_eq!(
        (out["ok"].clone(), out["error"].clone()),
        (json!(false), json!("plan_output broke"))
    );
    let swap = host.results_of("planSwap").pop().unwrap();
    assert_eq!(swap["ok"], json!(false));
    assert_eq!(swap["warnings"], json!([]));
}

/// 10 S78-S79: a read the window waits for (contents, map, compare, look at a file) needs no
/// settle: it runs at the next turn of the event loop, and only the newest ticket of its op
/// answers. Old code: no such read; a plan waited 150 ms.
#[test]
fn a_read_runs_without_a_settle_and_only_the_newest_answers() {
    let _serial = serial();
    let mut host = ready();
    let first = host.with(|ops, _| ops.read("contents", "contents", vec![json!("set-1")]));
    let second = host.with(|ops, _| ops.read("contents", "contents", vec![json!("set-2")]));
    let other = host.with(|ops, _| ops.read("compare", "compare", vec![json!("a"), json!("b")]));
    assert_eq!((first, second, other), (1, 2, 3));
    // A plan still waits for its ticks; the reads do not.
    host.with(|ops, _| ops.plan("planActive", "plan_active", vec![json!("set-1")]));
    host.step(1);
    host.pump();
    assert_eq!(host.be.called("contents"), vec![vec![json!("set-2")]]);
    assert_eq!(host.be.called("compare").len(), 1);
    assert!(host.be.called("plan_active").is_empty());
    assert_eq!(host.results_of("contents").len(), 1);
    assert_eq!(host.results_of("contents")[0]["ticket"], json!(2));
    assert_eq!(host.results_of("compare")[0]["ticket"], json!(3));
    host.step(PLAN_SETTLE_MS);
    host.pump();
    assert_eq!(host.be.called("plan_active").len(), 1);
}

/// A read asked for while a change runs waits for it (as a plan does).
#[test]
fn a_read_asked_during_a_change_answers_after_it() {
    let _serial = serial();
    let mut host = ready();
    host.copy();
    host.with(|ops, _| ops.read("contents", "contents", vec![json!("set-1")]));
    host.step(1);
    host.pump_where(|t| matches!(t, Task::Plan(..)));
    assert!(host.be.called("contents").is_empty());
    host.pump();
    assert_eq!(host.be.called("contents").len(), 1);
    assert_eq!(host.results_of("contents").len(), 1);
}

/// 10 S73: a configuration's name can be emptied (its date shows then); a device's can't.
/// Old code: any name was refused when empty.
#[test]
fn a_configuration_can_be_renamed_to_nothing_a_device_cannot() {
    let _serial = serial();
    let mut host = ready();
    assert!(!now(&mut host, "rename", |ops, be| ops.rename(be, "dev-1", "  ")));
    let refused = host.results_of("rename").pop().unwrap();
    assert_eq!(refused["ok"], json!(false));
    assert!(host.be.called("rename").is_empty());
    assert!(now(&mut host, "rename", |ops, be| ops.rename(be, "set-1", "  ")));
    assert_eq!(
        host.be.called("rename"),
        vec![vec![json!("set-1"), json!("")]]
    );
}

/// The edits of a stick come from the owners by `edited` (S82).
#[test]
fn the_list_asks_the_owners_which_active_one_was_edited() {
    let _serial = serial();
    let mut host = ready();
    host.be.answer(
        "devices",
        json!([{"key": "dev-1", "name": "Left stick", "state": "connected", "guid": "{A}",
                "module": "left", "active": "set-1", "setups": [
                    {"key": "set-1", "name": "Saved one", "title": "Saved one", "origin": "user",
                     "own": true}]}]),
    );
    host.be
        .answer("edited", json!({"setup": "set-1", "bindings": true}));
    host.with(|ops, be| {
        ops.refresh(be);
        ops.lib.toggle_open("dev-1", &mut BackendReads(be));
    });
    let row = host
        .ops
        .borrow()
        .lib
        .rows
        .iter()
        .find(|r| r["key"] == json!("set-1"))
        .cloned()
        .unwrap();
    assert_eq!(row["edited"], json!(true));
    assert_eq!(host.be.called("edited"), vec![vec![json!("dev-1")]]);
}

/// 10 review: `revision` rises only when the list was read again with something new (or a
/// caller says the stick or the profile may have changed); `changed` is not sent for a read
/// that found nothing new, and the size reaches the status line through its own signal.
/// Old code: every read sent `changed` (twice, with the size) and there was no revision.
#[test]
fn a_read_that_finds_the_same_lists_does_not_raise_the_revision() {
    let _serial = serial();
    let mut host = ready();
    assert_eq!(host.ops.borrow().revision(), 1);
    host.signals.clear();
    host.with(|ops, be| ops.refresh(be));
    assert_eq!(host.ops.borrow().revision(), 1);
    assert!(!host.signals.contains(&"changed"));
    assert!(!host.signals.contains(&"revisionChanged"));
    // A caller that says the stick or the open profile may have changed.
    host.with(|ops, _| ops.mark_stale());
    host.with(|ops, be| ops.refresh(be));
    assert_eq!(host.ops.borrow().revision(), 2);
    assert!(host.signals.contains(&"revisionChanged"));
    // New lists count by themselves.
    host.be.answer("devices", json!([]));
    host.with(|ops, be| ops.refresh(be));
    assert_eq!(host.ops.borrow().revision(), 3);
    // The size is a status change only.
    host.pump();
    host.signals.clear();
    host.with(|ops, _| ops.take_size(5));
    assert_eq!(host.signals, ["statusChanged"]);
}

/// The end of a change reads the list as new even when the lists look the same.
#[test]
fn the_end_of_a_change_raises_the_revision() {
    let _serial = serial();
    let mut host = ready();
    let before = host.ops.borrow().revision();
    host.copy();
    host.pump();
    assert_eq!(host.ops.borrow().revision(), before + 1);
}

/// An import onto a stick the list no longer has is refused, never made a separate device.
#[test]
fn an_import_onto_a_missing_stick_is_refused() {
    let _serial = serial();
    let mut host = ready();
    assert!(host.with(|ops, _| ops.refuse_missing_stick("gone")));
    let res = host.results_of("import").pop().unwrap();
    assert_eq!(res["ok"], json!(false));
    assert_eq!(
        res["error"],
        json!("That stick isn't in the Device Library any more. Choose another one.")
    );
    assert!(!host.with(|ops, _| ops.refuse_missing_stick("dev-1")));
    assert!(!host.with(|ops, _| ops.refuse_missing_stick("")));
}

// | The window closes while work runs

#[test]
fn work_finishing_after_the_window_closed_is_dropped() {
    let _serial = serial();
    let mut host = ready();
    let ticket = host.with(|ops, be| ops.profiles_using(be, &[json!("{A}")], false));
    assert_eq!(ticket, 1);
    host.closed.store(true, Ordering::SeqCst);
    // The thread ends by itself; nothing reaches the closed window.
    host.run_threads();
    host.pump();
    assert!(host.results_of("profiles").is_empty());
    assert_eq!(host.be.called("saved_profiles_using").len(), 1);
}

#[test]
fn profiles_using_reads_the_open_row_here_and_the_saved_ones_in_the_background() {
    let _serial = serial();
    let mut host = ready();
    host.be.answer(
        "open_profile_row",
        json!({"path": "C:/p/DCS.xml", "name": "DCS.xml", "open": true, "actions": 0}),
    );
    host.be.answer(
        "saved_profiles_using",
        json!([{"path": "C:/p/Elite.xml", "name": "Elite.xml", "open": false, "actions": 2}]),
    );
    host.with(|ops, be| ops.profiles_using(be, &[json!("{A}"), json!("")], true));
    assert!(
        host.be.called("saved_profiles_using").is_empty(),
        "not yet: background"
    );
    assert_eq!(
        host.be.called("open_profile_row")[0],
        vec![json!(["{A}"]), json!(true)]
    );
    host.run_threads();
    host.pump();
    let res = host.results_of("profiles").pop().unwrap();
    let names: Vec<Value> = res["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].clone())
        .collect();
    assert_eq!(names, vec![json!("DCS.xml"), json!("Elite.xml")]);
    assert_eq!(
        host.be.called("saved_profiles_using")[0][1],
        json!("C:/p/DCS.xml")
    );
    // Not a change: never busy.
    assert!(!host.signals.contains(&"busyChanged"));
}

// | Undo and Redo (S53)

#[test]
fn undo_is_refused_during_a_change_and_the_steps_stay() {
    let _serial = serial();
    let mut host = ready();
    assert!(now(&mut host, "rename", |ops, be| ops
        .rename(be, "set-1", "  New  ")));
    assert_eq!(
        host.be.called("rename")[0],
        vec![json!("set-1"), json!("New")]
    );
    let undo_text = host.ops.borrow().steps.undo_text();
    assert_eq!(undo_text, "Undo rename \"set-1\"");
    host.copy();
    assert_eq!(host.with(|ops, be| ops.undo(be, false).unwrap()), 0);
    assert_eq!(host.results.last().unwrap()["error"], json!(BUSY_TEXT));
    host.pump();
    assert!(host.be.called("put_back").is_empty());
}

#[test]
fn an_action_undoes_from_its_autosaves_and_redoes_by_running_again() {
    let _serial = serial();
    let mut host = ready();
    host.copy();
    host.pump();
    assert_eq!(
        host.ops.borrow().steps.undo_text(),
        "Undo Copied Saved one to Right stick"
    );
    let ticket = host.with(|ops, be| ops.undo(be, false).unwrap());
    assert!(ticket > 0);
    host.pump();
    // undo_change with the change kept when the copy ended, as one History entry.
    assert_eq!(
        host.be.called("undo_change"),
        vec![vec![json!({"change": 1})]]
    );
    assert!(host
        .be
        .called("begin_group")
        .contains(&vec![json!("Undid Copied Saved one to Right stick")]));
    assert_eq!(
        host.ops.borrow().steps.redo_text(),
        "Redo Copied Saved one to Right stick"
    );
    assert!(host.signals.contains(&"stepsChanged"));
    host.with(|ops, be| ops.undo(be, true).unwrap());
    host.pump();
    assert_eq!(host.be.called("copy").len(), 2, "Redo runs it again");
    // Redo kept the newer change for the next Undo.
    host.with(|ops, be| ops.undo(be, false).unwrap());
    host.pump();
    assert_eq!(host.be.called("undo_change")[1], vec![json!({"change": 2})]);
}

/// 10 S41 (question 8 a): an Undo that asks first (files saved again since the change) comes
/// to the window with its question and keeps the step; Undo after a yes passes `true`. Fails
/// on the old code: there was no `undo_anyway` (this does not compile on it).
#[test]
fn an_undo_that_asks_keeps_its_step_and_a_yes_undoes_anyway() {
    let _serial = serial();
    let mut host = ready();
    host.copy();
    host.pump();
    host.be.answer(
        "undo_change",
        json!({"ok": false, "ask": "Undo the Copy?", "error": "These files changed."}),
    );
    host.with(|ops, be| ops.undo(be, false).unwrap());
    host.pump();
    let res = host.results_of("undo").last().unwrap().clone();
    assert_eq!(res["ask"], json!("Undo the Copy?"));
    assert_eq!(res["error"], json!("These files changed."));
    assert_eq!(
        host.ops.borrow().steps.undo_text(),
        "Undo Copied Saved one to Right stick"
    );
    host.be.answer("undo_change", json!({"ok": true}));
    host.with(|ops, be| ops.undo_anyway(be).unwrap());
    host.pump();
    assert_eq!(
        host.be.called("undo_change")[1],
        vec![json!({"change": 1}), json!(true)]
    );
    assert_eq!(
        host.ops.borrow().steps.redo_text(),
        "Redo Copied Saved one to Right stick"
    );
}

/// LIB-UNDO-SAVE-AS (10 S41): a Redo runs again in the profiles its Undo changed, under the
/// names they have now. Fails on the old code: it ran again on the names the window started
/// with, so a profile saved under another name was missed and a file the change was never in
/// was changed.
#[test]
fn redo_runs_again_on_the_profiles_the_undo_changed() {
    let be = Fake::default();
    be.answers
        .lock()
        .unwrap()
        .insert("follow_profiles".to_owned(), json!(["b.xml", "c.xml"]));
    let (n, e, old) = (json!("x"), json!([]), json!(["a.xml"]));
    let undone = Some((json!(["b.xml"]), json!({"at": "t"})));
    let copy = [&n, &n, &n, &e, &old, &e];
    let output = [&n, &n, &e, &n, &old];
    let swap = [&e, &e, &e, &old];
    // Make Active finds its profiles itself, so they go with its choices (10 S48, S81); what
    // was chosen about the edits stays. Old code: it ran again into whatever profile was open.
    let make_active = call(
        "make_active",
        vec![n.clone(), json!({"createLogical": true}), json!("new")],
    );
    let Work::Call { args: got, .. } = followed(&be, make_active, &undone) else {
        panic!("Make Active is one call");
    };
    assert_eq!(
        got[1],
        json!({"createLogical": true, "profiles": ["b.xml", "c.xml"]})
    );
    assert_eq!(got[2], json!("new"));
    for (method, args, at) in [
        ("copy", &copy[..], 4),
        ("change_output", &output[..], 4),
        ("swap", &swap[..], 3),
    ] {
        let args: Vec<Value> = args.iter().map(|v| (*v).clone()).collect();
        let Work::Call { args: got, .. } = followed(&be, call(method, args.clone()), &undone)
        else {
            panic!("{method} is one call");
        };
        assert_eq!(got[at], json!(["b.xml", "c.xml"]), "{method}");
        assert_eq!(
            be.called("follow_profiles").last().unwrap(),
            &vec![json!(["b.xml"]), json!({"at": "t"})]
        );
        // An Undo that named no profiles: as the window asked.
        let Work::Call { args: same, .. } = followed(&be, call(method, args.clone()), &None) else {
            panic!("{method} is one call");
        };
        assert_eq!(same, args);
    }
}

#[test]
fn without_undo_change_the_copy_owner_undoes_its_last() {
    let _serial = serial();
    let mut host = ready();
    host.be
        .missing
        .lock()
        .unwrap()
        .insert("undo_change".to_owned());
    host.copy();
    host.pump();
    host.with(|ops, be| ops.undo(be, false).unwrap());
    host.pump();
    assert_eq!(host.be.called("undo_last").len(), 1);
}

#[test]
fn nothing_to_undo_starts_nothing() {
    let _serial = serial();
    let mut host = ready();
    assert_eq!(host.with(|ops, be| ops.undo(be, false).unwrap()), 0);
    assert_eq!(host.with(|ops, be| ops.undo(be, true).unwrap()), 0);
    assert!(host.results.is_empty());
}

#[test]
fn history_cleared_empties_every_live_steps_and_tells_it() {
    let _serial = serial();
    let steps = Steps::new();
    let told = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&told);
    steps.set_on_cleared(Box::new(move || flag.store(true, Ordering::SeqCst)));
    let be = Fake::default();
    be.record("library", "Renamed");
    assert!(steps.note(&be, 0.0, "", None, None).unwrap());
    assert_eq!(steps.undo_text(), "Undo Renamed");
    history_cleared();
    assert_eq!(steps.undo_text(), "");
    assert!(told.load(Ordering::SeqCst));
}

#[test]
fn a_step_takes_its_groups_title_and_nothing_recorded_is_no_step() {
    let _serial = serial();
    let be = Fake::default();
    let steps = Steps::new();
    assert!(!steps.note(&be, 0.0, "", None, None).unwrap());
    be.record("modules", "Edited  a\tmodule");
    be.record("group", "Removed   Left stick\nfrom the Device Library");
    assert!(steps.note(&be, 0.0, "", None, None).unwrap());
    assert_eq!(
        steps.undo_text(),
        "Undo Removed Left stick from the Device Library"
    );
    // Undo puts back History's entries, newest first, by id.
    let out = steps.undo(&be, false).unwrap();
    assert_eq!(out["ok"], json!(true));
    assert_eq!(
        be.called("put_back")[0],
        vec![
            json!(["e2", "e1"]),
            json!("before"),
            json!("Removed Left stick from the Device Library")
        ]
    );
    assert_eq!(
        steps.redo_text(),
        "Redo Removed Left stick from the Device Library"
    );
    // A failed undo leaves the step where it was.
    be.answer("put_back", json!({"ok": false, "error": "gone"}));
    assert_eq!(steps.redo(&be).unwrap()["ok"], json!(false));
    assert_eq!(steps.undo_text(), "");
    assert!(!steps.redo_text().is_empty());
}

// | Remove from Library: one History entry (S51-S52)

#[test]
fn a_remove_groups_until_its_result_and_forgets_what_it_removed() {
    let _serial = serial();
    let mut host = ready();
    host.be.answer(
        "removal_plan",
        json!({"shown": "Left stick", "name": "left"}),
    );
    host.be
        .answer("remove_device", json!({"ok": true, "removed": ["dev-1"]}));
    host.with(|ops, be| ops.begin_remove(be, &[json!("dev-1")]).unwrap());
    assert_eq!(host.ops.borrow().group(), "g1");
    assert_eq!(
        host.be.called("begin_group")[0],
        vec![json!("Removed Left stick from the Device Library")]
    );
    let ticket = host.with(|ops, be| {
        let work = ops.removing(
            call("remove_device", vec![json!("dev-1")]),
            vec!["dev-1".into()],
        );
        ops.start(be, "remove", work, true, true, &["dev-1".into()], "")
            .unwrap()
    });
    assert_eq!(ticket, 1);
    host.pump();
    assert_eq!(host.ops.borrow().group(), "");
    assert_eq!(host.be.called("end_group"), vec![vec![json!("g1")]]);
    assert_eq!(
        host.be.called("forget"),
        vec![vec![json!("Left stick"), json!("{A}")]]
    );
    assert_eq!(
        host.ops.borrow().steps.undo_text(),
        "Undo Removed Left stick from the Device Library"
    );
}

#[test]
fn a_group_never_ended_ends_after_its_limit_and_a_stale_one_is_ignored() {
    let _serial = serial();
    let mut host = ready();
    host.with(|ops, be| ops.begin_clear_setup(be, "dev-2").unwrap());
    assert_eq!(
        host.be.called("begin_group")[0],
        vec![json!("Cleared the setup of a device")]
    );
    host.step(GROUP_LIMIT_MS - 1);
    host.pump();
    assert_eq!(host.ops.borrow().group(), "g1");
    host.step(1);
    host.pump();
    assert_eq!(host.ops.borrow().group(), "");
    assert_eq!(host.be.called("end_group").len(), 1);
    // A second group, ended by hand; the first's late timer can't end it.
    host.with(|ops, be| ops.begin_remove(be, &[json!("a"), json!("b")]).unwrap());
    assert_eq!(
        host.be.called("begin_group")[1],
        vec![json!("Removed 2 devices from the Device Library")]
    );
    host.with(|ops, be| ops.end(be, "g1").unwrap());
    assert_eq!(host.ops.borrow().group(), "g2");
    host.with(|ops, be| ops.end_remove(be).unwrap());
    assert_eq!(host.be.called("end_group").len(), 2);
}

#[test]
fn without_history_a_remove_starts_no_group() {
    let _serial = serial();
    let mut host = ready();
    host.be.missing.lock().unwrap().insert("history".to_owned());
    host.with(|ops, be| ops.begin_remove(be, &[json!("dev-1")]).unwrap());
    assert!(host.be.called("begin_group").is_empty());
    host.copy();
    host.pump();
    assert!(
        host.be.called("begin_group").is_empty(),
        "no group around the copy either"
    );
}

// | The size measure (S4)

#[test]
fn refreshes_while_measuring_measure_once_more_after() {
    let _serial = serial();
    let mut host = TestHost::new();
    host.with(|ops, be| ops.refresh(be));
    host.with(|ops, be| ops.refresh(be));
    host.with(|ops, be| ops.refresh(be));
    assert_eq!(host.be.called("size_bytes").len(), 1);
    host.pump();
    assert_eq!(
        host.be.called("size_bytes").len(),
        2,
        "one more for the refreshes meanwhile"
    );
    assert!(host
        .ops
        .borrow()
        .lib
        .status_text()
        .ends_with("Library: 2.0 KB"));
}

#[test]
fn a_size_that_cant_be_read_shows_none() {
    let _serial = serial();
    let mut host = TestHost::new();
    host.be
        .raise
        .lock()
        .unwrap()
        .insert("size_bytes".to_owned());
    host.with(|ops, be| ops.refresh(be));
    host.pump();
    assert!(!host.ops.borrow().lib.status_text().contains("Library:"));
}

// | Python's order and Python's raises (h14 parts 2-3b)

#[test]
fn a_refresh_asked_for_inside_a_step_runs_at_its_end() {
    let _serial = serial();
    let mut host = ready();
    let before = host.be.called("devices").len();
    let later = std::rc::Rc::clone(&host.refresh_later);
    // As an owner that sends deviceNamesChanged while the model calls it.
    host.with(|_, _| later.set(true));
    assert_eq!(host.be.called("devices").len(), before + 1);
    assert!(!host.refresh_later.get());
    assert!(host.signals.contains(&"changed"));
}

#[test]
fn a_busy_handler_sees_the_list_before_its_refresh() {
    let _serial = serial();
    let mut host = ready();
    host.copy();
    let before = host.be.called("devices").len();
    host.pump();
    // busyChanged went out (on and off) before the finish's refresh read the list.
    assert_eq!(host.busy_seen, vec![before, before]);
    assert_eq!(host.be.called("devices").len(), before + 1);
}

#[test]
fn a_start_time_that_raises_leaves_the_change_busy_as_python_did() {
    let _serial = serial();
    let mut host = ready();
    host.be.raise.lock().unwrap().insert("started".to_owned());
    let out = host.with(|ops, be| ops.start(be, "copy", call("copy", vec![]), true, true, &[], ""));
    let failure = out.unwrap_err();
    assert_eq!(failure.printed(), "Exception: started broke");
    assert!(host.ops.borrow().busy());
    host.pump();
    assert!(host.be.called("copy").is_empty(), "nothing ran");
    // A quick write raises before it writes.
    host.be.raise.lock().unwrap().clear();
    let mut fresh = ready();
    fresh.be.raise.lock().unwrap().insert("started".to_owned());
    assert!(!now(&mut fresh, "rename", |ops, be| ops.rename(be, "set-1", "N")));
    assert!(fresh.be.called("rename").is_empty());
    assert!(fresh.results.is_empty());
}

#[test]
fn a_group_end_that_raises_stops_the_finish_there() {
    let _serial = serial();
    let mut host = ready();
    host.with(|ops, be| ops.begin_remove(be, &[json!("dev-1")]).unwrap());
    let work = call("remove_device", vec![json!("dev-1")]);
    host.with(|ops, be| ops.start(be, "remove", work, true, true, &[], "").unwrap());
    host.be.raise.lock().unwrap().insert("end_group".to_owned());
    host.pump();
    // `_finish` raised at endRemove: busy stays on, no Result, the group is let go.
    assert!(host.ops.borrow().busy());
    assert!(host.results_of("remove").is_empty());
    assert_eq!(host.ops.borrow().group(), "");
}

#[test]
fn a_group_start_that_raises_leaves_no_group() {
    let _serial = serial();
    let mut host = ready();
    host.be
        .raise
        .lock()
        .unwrap()
        .insert("begin_group".to_owned());
    let failure = host
        .with(|ops, be| ops.begin_clear_setup(be, "dev-1"))
        .unwrap_err();
    assert_eq!(failure.printed(), "Exception: begin_group broke");
    assert_eq!(host.ops.borrow().group(), "");
}

#[test]
fn a_responsive_scope_that_raises() {
    let _serial = serial();
    let mut host = ready();
    host.be
        .raise
        .lock()
        .unwrap()
        .insert("responsive_enter".to_owned());
    // A change: on_main stops before the work (busy stays on, as in Python).
    host.copy();
    host.pump();
    assert!(host.be.called("copy").is_empty());
    assert!(host.ops.borrow().busy());
    // A plan: the scope's raise is the plan's failure (Python's try caught it).
    let mut planned = ready();
    planned
        .be
        .raise
        .lock()
        .unwrap()
        .insert("responsive_enter".to_owned());
    planned.with(|ops, _| ops.plan("planCopy", "plan_copy", vec![]));
    planned.step(200);
    planned.pump();
    let res = planned.results_of("planCopy").pop().unwrap();
    assert_eq!(res["error"], json!("responsive_enter broke"));
    assert!(planned.be.called("plan_copy").is_empty());
}

#[test]
fn slot_input_raises_pythons_exceptions() {
    let _serial = serial();
    let printed = |r: Result<Map<String, Value>, Failure>| r.unwrap_err().printed();
    assert_eq!(
        printed(clean_settings(&json!({"keep": "abc"}))),
        "ValueError: invalid literal for int() with base 10: 'abc'"
    );
    assert_eq!(
        printed(clean_settings(&json!({"keep": null}))),
        "TypeError: int() argument must be a string, a bytes-like object or a real number, not 'NoneType'"
    );
    assert_eq!(
        printed(clean_settings(&json!({"keep": [1]}))),
        "TypeError: int() argument must be a string, a bytes-like object or a real number, not 'list'"
    );
    assert_eq!(
        printed(clean_settings(&json!({"default_parts": 5}))),
        "TypeError: 'int' object is not iterable"
    );
    assert_eq!(
        printed(clean_settings(&json!({"default_parts": null}))),
        "TypeError: 'NoneType' object is not iterable"
    );
    // A string iterates its characters, a dict its keys; "keep" at least 1.
    let ok = clean_settings(&json!({"keep": "0", "default_parts": "setup", "folder": 0})).unwrap();
    assert_eq!(
        Value::Object(ok),
        json!({"keep": 1, "default_parts": [], "folder": ""})
    );
    let ok = clean_settings(&json!({"default_parts": {"setup": 1, "x": 2}})).unwrap();
    assert_eq!(ok["default_parts"], json!(["setup"]));
    assert_eq!(
        moves(&json!({"x": 2})).unwrap_err().printed(),
        "ValueError: invalid literal for int() with base 10: 'x'"
    );
    assert_eq!(
        moves(&json!({"1": "1.5"})).unwrap_err().printed(),
        "ValueError: invalid literal for int() with base 10: '1.5'"
    );
    assert_eq!(
        moves(&json!({"1": 2.0, " 3": "4"})).unwrap(),
        vec![(1, 2), (3, 4)]
    );
    assert_eq!(
        export_dest("C:/").unwrap_err().printed(),
        "ValueError: WindowsPath('C:/') has an empty name"
    );
    assert_eq!(
        export_dest("").unwrap_err().printed(),
        "ValueError: WindowsPath('.') has an empty name"
    );
}
