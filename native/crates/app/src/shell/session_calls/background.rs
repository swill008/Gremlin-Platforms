// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: a replay outside test mode runs in the background (answer 8 a, 2026-12-22). The
//! call answers at once; `session.replay {status: true}` (a read, so `wait.until` may poll it)
//! follows it to the end. The inputs go through `input.simulate` at their recorded times,
//! each call taking the one-call lock for itself only, so other callers go on meanwhile.
//! Every button, hat and key it left pressed is let go at the end, when the Run stops, when
//! the program closes (the thread's stop) and on any error.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::control::{CallError, Code, ControlApi};
use gremlin_core::session_file::Entry;
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use serde_json::{json, Value};

use super::{down_of, input_args, quiet, stopped, Held};

/// How often a wait between two inputs checks that the Run is still going.
const RUN_CHECK: Duration = Duration::from_millis(250);

/// Whether a Run is going (`Parts::run_active`).
pub(super) type RunActive = Arc<dyn Fn() -> bool + Send + Sync>;

/// The replay running in the background, or the last one.
#[derive(Default)]
pub(super) struct Background {
    job: Mutex<Option<Arc<Job>>>,
}

struct Job {
    path: String,
    /// The input events in the recording.
    total: usize,
    stop: Arc<Event>,
    progress: Mutex<Progress>,
}

#[derive(Default)]
struct Progress {
    running: bool,
    replayed: u64,
    released: u64,
    /// What stopped it, with how far it got and what was let go.
    error: Option<CallError>,
}

impl Background {
    /// Starts the inputs-only replay of `entries` on its own thread; `busy` while one runs.
    pub(super) fn start(
        &self,
        api: Arc<ControlApi>,
        run_active: RunActive,
        path: &str,
        entries: Vec<Entry>,
    ) -> Result<Value, CallError> {
        let mut slot = lock(&self.job);
        if slot.as_ref().is_some_and(|job| lock(&job.progress).running) {
            return Err(CallError::new(
                "A replay is running; session.replay {status: true} follows it.",
                Code::Busy,
            ));
        }
        let total = entries
            .iter()
            .filter(|e| matches!(e, Entry::Input { .. }))
            .count();
        let job = Arc::new(Job {
            path: path.to_owned(),
            total,
            stop: Arc::new(Event::new()),
            progress: Mutex::new(Progress {
                running: true,
                ..Progress::default()
            }),
        });
        let runner = Arc::clone(&job);
        threads::start(
            "Session replay",
            move || runner.run(&api, &run_active, &entries),
            Some(threads::stop_on(&job.stop)),
        )
        .map_err(|e| CallError::failed(format!("The replay could not start: {e}")))?;
        *slot = Some(job);
        Ok(json!({"running": true, "mode": "inputs", "path": path, "total": total}))
    }

    /// `session.replay {status: true}`: the replay running now, or the last one.
    pub(super) fn status(&self) -> Value {
        let job = lock(&self.job).clone();
        let Some(job) = job else {
            return json!({
                "running": false,
                "path": null,
                "mode": null,
                "replayed": 0,
                "total": 0,
                "released": 0,
                "error": null,
            });
        };
        let progress = lock(&job.progress);
        let error = progress.error.as_ref().map_or(
            Value::Null,
            |e| json!({"code": e.code.as_str(), "text": e.text}),
        );
        json!({
            "running": progress.running,
            "path": job.path,
            "mode": "inputs",
            "replayed": progress.replayed,
            "total": job.total,
            "released": progress.released,
            "error": error,
        })
    }
}

impl Job {
    /// The input events at their recorded times; everything left pressed is let go at the
    /// end, also after a stop or an error.
    fn run(&self, api: &ControlApi, run_active: &RunActive, entries: &[Entry]) {
        let began = api.clock().monotonic();
        let mut held = Held::default();
        let mut failure = None;
        for entry in entries {
            let Entry::Input {
                t_ms,
                device,
                control,
                value,
            } = entry
            else {
                continue;
            };
            let due = began + Duration::from_millis(*t_ms);
            let step = self.wait(api, run_active, due).and_then(|()| {
                let (args, pressed) = input_args(device, control, *value)?;
                if pressed.kind == "key" {
                    // A test-mode recording's key: input.simulate takes sticks only.
                    return Ok(false);
                }
                let down = down_of(&args);
                quiet(api, "input.simulate", &args)?;
                held.note(pressed, down);
                Ok(true)
            });
            match step {
                Ok(true) => lock(&self.progress).replayed += 1,
                Ok(false) => {}
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }
        let released = held.release(api, "input.simulate");
        let (replayed, code) = {
            let mut progress = lock(&self.progress);
            let replayed = progress.replayed;
            let error = failure.map(|e| stopped(&e, replayed, self.total, released));
            let code = error.as_ref().map(|e| e.code.as_str());
            progress.released = released;
            progress.error = error;
            progress.running = false;
            (replayed, code)
        };
        let ended = code.map_or_else(String::new, |code| format!(" ({code})"));
        log::info!(
            target: "system",
            "session.replay: {} ended: {replayed} of {} input(s) replayed, {released} let go{ended}.",
            self.path,
            self.total,
        );
    }

    /// Waits on the API's clock until `due`; an error when the replay is stopped (the program
    /// is closing) or the Run has stopped.
    fn wait(
        &self,
        api: &ControlApi,
        run_active: &RunActive,
        due: Duration,
    ) -> Result<(), CallError> {
        let clock = api.clock();
        loop {
            if self.stop.is_set() {
                return Err(CallError::new("The replay was stopped.", Code::NotReady));
            }
            if !(run_active)() {
                return Err(CallError::new(
                    "The profile stopped running.",
                    Code::NotReady,
                ));
            }
            let now = clock.monotonic();
            if now >= due {
                return Ok(());
            }
            clock.wait_timeout(&self.stop, (due - now).min(RUN_CHECK));
        }
    }
}
