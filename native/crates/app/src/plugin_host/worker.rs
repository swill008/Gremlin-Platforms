// SPDX-License-Identifier: GPL-3.0-only

//! One plugin's own thread (15 S7; CONTRACT sections 2 and 3): the DLL is loaded, asked for
//! its interface version and started there, then its calls run one at a time from a queue,
//! never on the Qt thread and never two at once. Each step has the manifest's time limit,
//! kept by a clock timer: a step over it answers the window with the timeout reply, marks the
//! plugin not answering (the host turns it off for the next start) and nothing more is sent
//! to it. Around every step the in-call marker is written and removed, so a crash inside the
//! plugin turns it off at the next start.
//!
//! The main thread never waits here: [`Worker::call`] and [`Worker::stop`] only queue.

use std::collections::VecDeque;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::log::panic_text;
use gremlin_core::plugins::{InCallMarker, PluginLibrary, Reply, Request, INTERFACE_VERSION};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use gremlin_ui::plugins_port::Answer;
use serde_json::Value;

use super::Loader;

/// How long the thread waits for work before it looks at its queue again (a bound, not a
/// poll the work depends on: a queued call wakes it at once).
const IDLE_WAIT: Duration = Duration::from_secs(1);

/// What a worker tells its host (on the worker's thread or the deadline timer's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WorkerEvent {
    /// Loaded, version checked and `start` answered: calls go through.
    Started,
    /// The DLL speaks another interface version: nothing else was called.
    NeedsUpdate { has: u32 },
    /// It could not be loaded or started; the sentence for the user.
    Failed(String),
    /// A step ran over its time limit (named): no further calls.
    NotAnswering { step: String },
    /// `stop` and the shutdown were sent; the thread ends.
    Stopped,
}

/// What a worker is told when it starts.
pub(crate) struct WorkerSetup {
    pub id: String,
    pub dll: PathBuf,
    /// The manifest's time limit per call.
    pub timeout: Duration,
    /// The user's plugins folder: the in-call markers go there.
    pub markers: PathBuf,
    /// The plugin's own data folder (`start`'s `dataFolder`).
    pub data_folder: PathBuf,
    pub test_mode: bool,
    pub program_version: String,
    pub loader: Arc<dyn Loader>,
    pub clock: Arc<dyn Clock>,
    pub events: EventSink,
}

/// Where a worker tells the host what happened (plugin id, event).
pub type EventSink = Arc<dyn Fn(&str, WorkerEvent) + Send + Sync>;

struct Job {
    request: Request,
    answer: Answer,
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    stopping: bool,
}

/// The program's request ids for its own calls (`start`, `stop`); a window's calls bring theirs.
fn next_own_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1_000_000_000);
    NEXT.fetch_add(1, Ordering::SeqCst)
}

/// One plugin's thread and queue.
pub(crate) struct Worker {
    setup: WorkerSetup,
    me: Weak<Worker>,
    queue: Mutex<Queue>,
    wake: Event,
    /// False once a step ran over its limit (or the thread ended): nothing more is sent.
    answering: AtomicBool,
    /// Calls queued or running.
    pending: AtomicUsize,
    /// The running call's answer, taken by whichever comes first: the reply or the deadline.
    current: Mutex<Option<(u64, Answer)>>,
}

impl Worker {
    /// Starts the plugin's thread; the DLL is loaded there.
    pub(crate) fn start(setup: WorkerSetup) -> Result<Arc<Worker>, String> {
        let name = format!("plugin {}", setup.id);
        let worker = Arc::new_cyclic(|me| Worker {
            setup,
            me: me.clone(),
            queue: Mutex::new(Queue::default()),
            wake: Event::new(),
            answering: AtomicBool::new(true),
            pending: AtomicUsize::new(0),
            current: Mutex::new(None),
        });
        let running = Arc::clone(&worker);
        let stopper = Arc::downgrade(&worker);
        threads::start(
            &name,
            move || running.run(),
            Some(Box::new(move || {
                if let Some(w) = stopper.upgrade() {
                    w.stop();
                }
            })),
        )
        .map_err(|e| e.to_string())?;
        Ok(worker)
    }

    /// Queues a call; `answer` always gets one reply (the plugin's, the timeout's, or why it
    /// wasn't sent).
    pub(crate) fn call(&self, request: Request, answer: Answer) {
        let id = request.id;
        if !self.answering.load(Ordering::SeqCst) {
            answer(not_sent(id).to_json());
            return;
        }
        {
            let mut queue = lock(&self.queue);
            if queue.stopping {
                drop(queue);
                answer(not_sent(id).to_json());
                return;
            }
            self.pending.fetch_add(1, Ordering::SeqCst);
            queue.jobs.push_back(Job { request, answer });
        }
        self.wake.set();
    }

    /// Asks the thread to send `stop`, shut the plugin down and end; returns at once.
    pub(crate) fn stop(&self) {
        lock(&self.queue).stopping = true;
        self.wake.set();
    }

    /// True while a call waits for its answer.
    pub(crate) fn busy(&self) -> bool {
        self.pending.load(Ordering::SeqCst) > 0
    }

    pub(crate) fn answering(&self) -> bool {
        self.answering.load(Ordering::SeqCst)
    }

    fn tell(&self, event: WorkerEvent) {
        (self.setup.events)(&self.setup.id, event);
    }

    /// The thread: load, version, `start`, then the queue until asked to stop.
    fn run(self: Arc<Self>) {
        let loader = Arc::clone(&self.setup.loader);
        let dll = self.setup.dll.clone();
        let library = match self.within_limit("load", move || loader.load(&dll)) {
            Some(Ok(library)) => library,
            Some(Err(text)) => {
                self.end_failed(&text);
                return;
            }
            None => {
                self.end_queue();
                return;
            }
        };
        let Some(version) = self.within_limit("interface version", || library.interface_version())
        else {
            self.abandon(library);
            return;
        };
        if version != INTERFACE_VERSION {
            ::log::warn!(
                target: "system",
                "Plugin {}: made for interface {version}, Gremlin has {INTERFACE_VERSION}",
                self.setup.id
            );
            self.end_queue();
            self.tell(WorkerEvent::NeedsUpdate { has: version });
            return;
        }
        let start = Request::start(
            next_own_id(),
            &self.setup.data_folder,
            self.setup.test_mode,
            &self.setup.program_version,
        );
        match self.send(&*library, start, None) {
            Some(reply) if reply.is_ok() => self.tell(WorkerEvent::Started),
            Some(reply) => {
                let text = match reply.outcome {
                    Err(e) => e.text,
                    Ok(_) => String::new(),
                };
                let _ = self.within_limit("shutdown", || library.shutdown());
                self.end_failed(&format!("The plugin did not start: {text}"));
                return;
            }
            None => {
                self.abandon(library);
                return;
            }
        }
        loop {
            self.wake.clear();
            let (job, stopping) = {
                let mut queue = lock(&self.queue);
                (queue.jobs.pop_front(), queue.stopping)
            };
            match job {
                Some(job) => {
                    let _ = self.send(&*library, job.request, Some(job.answer));
                    self.pending.fetch_sub(1, Ordering::SeqCst);
                    if !self.answering() {
                        self.abandon(library);
                        return;
                    }
                }
                None if stopping => break,
                None => {
                    let _ = self.wake.wait_timeout(IDLE_WAIT);
                }
            }
        }
        self.end_queue();
        if self
            .send(&*library, Request::stop(next_own_id()), None)
            .is_none()
        {
            self.abandon(library);
            return;
        }
        if self
            .within_limit("shutdown", || library.shutdown())
            .is_none()
        {
            self.abandon(library);
            return;
        }
        self.answering.store(false, Ordering::SeqCst);
        drop(library);
        self.tell(WorkerEvent::Stopped);
    }

    /// One request, timed; the answer (if any) gets the reply. None: it ran over its limit
    /// (the deadline answered) or panicked.
    fn send(
        &self,
        library: &dyn PluginLibrary,
        request: Request,
        answer: Option<Answer>,
    ) -> Option<Reply> {
        let id = request.id;
        let text = match request.to_json() {
            Ok(text) => text,
            Err(error) => {
                if let Some(answer) = answer {
                    answer(Reply::error(id, "bad_request", &error).to_json());
                }
                return Some(Reply::error(id, "bad_request", &error));
            }
        };
        *lock(&self.current) = answer.map(|a| (id, a));
        let began = self.setup.clock.monotonic();
        let result = self.within_limit(&request.method, || library.call(&text));
        let took = self.setup.clock.monotonic().saturating_sub(began);
        ::log::debug!(
            target: "system",
            "Plugin {}: {} (request {id}) took {} ms",
            self.setup.id,
            request.method,
            took.as_millis()
        );
        let reply = match result? {
            Ok(text) => Reply::parse(&text, Some(id)).unwrap_or_else(|error| {
                ::log::warn!(target: "system", "Plugin {}: {error}", self.setup.id);
                Reply::error(id, "bad_reply", &error)
            }),
            Err(error) => {
                ::log::warn!(target: "system", "Plugin {}: {} failed: {error}", self.setup.id, request.method);
                Reply::error(id, "failed", &error)
            }
        };
        let taken = lock(&self.current).take();
        if let Some((_, answer)) = taken {
            answer(reply.to_json());
        }
        Some(reply)
    }

    /// Runs one step inside the in-call marker and the time limit. None when the limit ran
    /// out first (the timer said so) or the step panicked.
    fn within_limit<T>(&self, step: &str, f: impl FnOnce() -> T) -> Option<T> {
        let done = Arc::new(AtomicBool::new(false));
        let timer = {
            let done = Arc::clone(&done);
            let me = self.me.clone();
            let step = step.to_owned();
            self.setup.clock.call_after(
                "plugin call limit",
                self.setup.timeout,
                Box::new(move || {
                    if !done.swap(true, Ordering::SeqCst) {
                        if let Some(worker) = me.upgrade() {
                            worker.ran_over(&step);
                        }
                    }
                }),
            )
        };
        let marker = match InCallMarker::begin(&self.setup.markers, &self.setup.id) {
            Ok(marker) => Some(marker),
            Err(error) => {
                ::log::warn!(target: "system", "Plugin {}: the in-call marker: {error}", self.setup.id);
                None
            }
        };
        let out = panic::catch_unwind(AssertUnwindSafe(f));
        let first = !done.swap(true, Ordering::SeqCst);
        if first {
            timer.cancel();
            // A step that came back late keeps its marker until here: the plugin is off at the
            // next start in any case (the host turned it off when the limit ran out).
            drop(marker);
        } else {
            drop(marker);
            return None;
        }
        match out {
            Ok(value) => Some(value),
            Err(payload) => {
                let text = panic_text(payload.as_ref());
                ::log::error!(target: "system", "Plugin {}: {step} panicked: {text}", self.setup.id);
                self.answering.store(false, Ordering::SeqCst);
                self.tell(WorkerEvent::Failed(format!("The plugin failed: {text}")));
                let current = lock(&self.current).take();
                if let Some((id, answer)) = current {
                    answer(Reply::error(id, "failed", "The plugin failed.").to_json());
                }
                None
            }
        }
    }

    /// The deadline: the window gets the timeout reply, the plugin is not answering.
    fn ran_over(&self, step: &str) {
        self.answering.store(false, Ordering::SeqCst);
        ::log::warn!(
            target: "system",
            "Plugin {}: {step} did not answer within {} ms; no further calls",
            self.setup.id,
            self.setup.timeout.as_millis()
        );
        self.end_queue();
        // The host knows first, so the window's answer finds the plugin marked already.
        self.tell(WorkerEvent::NotAnswering {
            step: step.to_owned(),
        });
        let current = lock(&self.current).take();
        if let Some((id, answer)) = current {
            answer(Reply::timeout(id).to_json());
        }
    }

    /// Every queued call is answered "not sent"; nothing more is taken.
    fn end_queue(&self) {
        let jobs: Vec<Job> = {
            let mut queue = lock(&self.queue);
            queue.stopping = true;
            queue.jobs.drain(..).collect()
        };
        for job in jobs {
            self.pending.fetch_sub(1, Ordering::SeqCst);
            (job.answer)(not_sent(job.request.id).to_json());
        }
    }

    fn end_failed(&self, text: &str) {
        ::log::warn!(target: "system", "Plugin {}: {text}", self.setup.id);
        self.answering.store(false, Ordering::SeqCst);
        self.end_queue();
        self.tell(WorkerEvent::Failed(text.to_owned()));
    }

    /// A plugin that stopped answering (or failed) is never called again and never unloaded:
    /// it may still run code of its own (CONTRACT section 2, "never unload while a call runs").
    fn abandon(&self, library: Box<dyn PluginLibrary>) {
        self.answering.store(false, Ordering::SeqCst);
        self.end_queue();
        std::mem::forget(library);
    }
}

/// The reply to a call that was not sent: the plugin is off or not answering.
fn not_sent(id: u64) -> Reply {
    Reply::error(
        id,
        "not_answering",
        "The plugin is not answering. It is off from the next start; turn it on again in Plugins… to try again.",
    )
}

/// `args` as a JSON object (`{}` for anything else).
pub(crate) fn args_of(text: &str) -> Value {
    match serde_json::from_str::<Value>(text) {
        Ok(value @ Value::Object(_)) => value,
        _ => Value::Object(serde_json::Map::new()),
    }
}
