// SPDX-License-Identifier: GPL-3.0-only

//! trace.log's file work, on its own thread: the tracer's lock and the window's thread only
//! queue a line. The writer appends, rolls trace.log over through the one shared rotation
//! (`log_file::rotate`: older copies trace.log.1 to .N, N from Options › Logs, 01 S149, S249),
//! starts a new or emptied trace.log with its date line, and keeps the numbers the Trace tab
//! shows (size, which files exist) in atomics the window reads without touching the disk.
//!
//! Flush, Clear and Stop never wait to get into the line queue: each is noted with the number
//! of lines queued before it and done once the writer has taken that many, so a caller returns
//! at once even while a slow disk keeps the queue full. Only a caller on a worker waits
//! (bounded) for the answer ([`Writer::flush`], [`Tracer::file_sync`]); the window's thread
//! gets the answer in a callback. The program's quit asks the thread to stop (its
//! [`StopFn`](crate::threads::StopFn)): it writes what was queued before the stop, closes
//! trace.log and ends, within [`STOP_LIMIT`].
//!
//! Before tracing is first on there is no writer (01 S149: trace.log is not opened before
//! then), so the numbers come from a metadata read on a short thread of its own
//! ([`Facts::read_later`]), and Clear Log empties the file there too ([`clear_alone`]).

use super::state::open_append;
use super::*;
use crate::log_file::{self, limits, RotateRetry};
use crate::threads::Registry;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};

/// Lines queued for the writer; a stalled disk drops lines past this instead of blocking a tap.
const QUEUE: usize = 20_000;
/// How long a caller on a worker waits for a flush or a clear.
pub(super) const WAIT: Duration = Duration::from_secs(5);
/// How long the stop at quit may write what is queued: well under the quit's wait for the
/// program's threads (2 s). Lines still queued after it are not written.
pub(super) const STOP_LIMIT: Duration = Duration::from_secs(1);
/// Without a writer the sizes are read again at most this often (the tab asks 4 times a
/// second; nothing in the program writes the files then).
pub(super) const FACTS_AGAIN: Duration = Duration::from_secs(1);
const NONE: u64 = u64::MAX;
const STOPPED: &str = "the trace file writer has stopped";

/// What the Trace tab shows of the files, as the writer last saw them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileFacts {
    pub size: u64,
    pub main_is_file: bool,
    pub older_is_file: bool,
    pub older_size: Option<u64>,
}

/// The numbers of trace.log and trace.log.1, kept for the tracer's whole life: read by the
/// writer once it runs, before that by [`Facts::read_later`]. Never read on the asker's thread.
pub(super) struct Facts {
    size: AtomicU64,
    main: AtomicBool,
    older: AtomicBool,
    older_size: AtomicU64,
    /// A read is queued or running.
    reading: AtomicBool,
    /// When the last read without a writer was started (milliseconds on the tracer's clock,
    /// plus one; 0: never, or the files changed since).
    read_at: AtomicU64,
}

impl Default for Facts {
    fn default() -> Self {
        Self {
            size: AtomicU64::new(0),
            main: AtomicBool::new(false),
            older: AtomicBool::new(false),
            older_size: AtomicU64::new(NONE),
            reading: AtomicBool::new(false),
            read_at: AtomicU64::new(0),
        }
    }
}

impl Facts {
    pub(super) fn get(&self) -> FileFacts {
        let older_size = self.older_size.load(Ordering::Relaxed);
        FileFacts {
            size: self.size.load(Ordering::Relaxed),
            main_is_file: self.main.load(Ordering::Relaxed),
            older_is_file: self.older.load(Ordering::Relaxed),
            older_size: (older_size != NONE).then_some(older_size),
        }
    }

    /// Both files' metadata (the older one is the newest copy, trace.log.1); neither file is
    /// opened.
    fn read(&self, path: &Path) {
        let main = std::fs::metadata(path).ok();
        let older = std::fs::metadata(log_file::numbered(path, 1)).ok();
        self.size.store(
            main.as_ref().map_or(0, std::fs::Metadata::len),
            Ordering::Relaxed,
        );
        self.main
            .store(main.is_some_and(|m| m.is_file()), Ordering::Relaxed);
        self.older.store(
            older.as_ref().is_some_and(std::fs::Metadata::is_file),
            Ordering::Relaxed,
        );
        self.older_size
            .store(older.map_or(NONE, |m| m.len()), Ordering::Relaxed);
    }

    /// With no writer: reads `path` and its older copy on a short thread, at most once per
    /// [`FACTS_AGAIN`] (`now` on the tracer's clock) and never two at once. Returns at once.
    pub(super) fn read_later(
        self: &Arc<Self>,
        path: PathBuf,
        now: Duration,
        threads: &'static Registry,
    ) {
        let now_ms = u64::try_from(now.as_millis())
            .unwrap_or(u64::MAX - 1)
            .saturating_add(1);
        let last = self.read_at.load(Ordering::Acquire);
        let again = u64::try_from(FACTS_AGAIN.as_millis()).unwrap_or(u64::MAX);
        if last != 0 && now_ms < last.saturating_add(again) {
            return;
        }
        if self.reading.swap(true, Ordering::AcqRel) {
            return;
        }
        self.read_at.store(now_ms, Ordering::Release);
        let facts = Arc::clone(self);
        let started = threads.start(
            "trace file sizes",
            move || {
                facts.read(&path);
                facts.reading.store(false, Ordering::Release);
            },
            None,
        );
        if let Err(error) = started {
            self.reading.store(false, Ordering::Release);
            log::error!(target: "system", "Could not read the trace file sizes: {error}");
        }
    }

    /// The files changed: the next ask reads them again.
    pub(super) fn changed(&self) {
        self.read_at.store(0, Ordering::Release);
    }
}

/// What a flush or a clear answers with: `Ok` when done, else why not. Runs on the writer's
/// thread (or the one that found the writer gone).
pub(super) type Reply = Box<dyn FnOnce(Result<(), String>) + Send>;

enum Control {
    Flush(Reply),
    Clear(Reply),
    /// The quit: written what was queued before it, the writer ends; by `by` (real time) at
    /// the latest.
    Stop {
        by: Duration,
    },
}

impl Control {
    fn refuse(self) {
        match self {
            Self::Flush(reply) | Self::Clear(reply) => reply(Err(STOPPED.to_owned())),
            Self::Stop { .. } => {}
        }
    }
}

#[derive(Default)]
struct Controls {
    /// In the order asked, each with the lines queued before it.
    asked: VecDeque<(u64, Control)>,
    /// The writer has ended: a control asked now is refused at once.
    ended: bool,
}

/// What the writer and the handles share, besides the line queue.
#[derive(Default)]
pub(super) struct Queue {
    /// Lines put in the queue so far.
    sent: AtomicU64,
    /// Lines the writer has taken from it (written, or lost while no file could be opened).
    taken: AtomicU64,
    controls: Mutex<Controls>,
    /// Rollovers tried (tests).
    #[cfg(test)]
    rotations: AtomicU64,
    /// Held by a test, the writer waits before each job it takes (tests: lines stay queued).
    #[cfg(test)]
    pub(super) hold: Mutex<()>,
}

impl Queue {
    /// Notes `control` behind the lines queued so far and wakes the writer; never waits. When
    /// the queue is full no wake is needed: the writer looks at the controls after every line.
    fn ask(&self, tx: Option<&SyncSender<Job>>, control: Control) {
        {
            let mut controls = lock(&self.controls);
            if !controls.ended {
                let after = self.sent.load(Ordering::Acquire);
                controls.asked.push_back((after, control));
                drop(controls);
                if let Some(tx) = tx {
                    let _ = tx.try_send(Job::Wake);
                }
                return;
            }
        }
        control.refuse();
    }

    /// The next control that is due: the first one once its lines are taken; `Stop` as well
    /// when a stop's time is up (the lines still queued are left).
    fn next(&self) -> Option<Control> {
        let taken = self.taken.load(Ordering::Acquire);
        let mut controls = lock(&self.controls);
        let after = controls.asked.front()?.0;
        if after <= taken {
            return controls.asked.pop_front().map(|(_, control)| control);
        }
        let now = SystemClock.monotonic();
        controls
            .asked
            .iter()
            .any(|(_, c)| matches!(c, Control::Stop { by } if *by <= now))
            .then_some(Control::Stop { by: now })
    }

    /// The writer ended: every control still waiting is refused, and so is any asked later.
    fn end(&self) {
        let left: Vec<Control> = {
            let mut controls = lock(&self.controls);
            controls.ended = true;
            controls.asked.drain(..).map(|(_, c)| c).collect()
        };
        for control in left {
            control.refuse();
        }
    }
}

enum Job {
    /// A line and its local date (`YYYY-MM-DD`), for the date line a new or emptied file
    /// starts with.
    Line {
        text: String,
        day: String,
    },
    /// A control was asked (see [`Queue::ask`]).
    Wake,
    Stats,
}

/// The handle the tracer's state holds (cheap to clone).
#[derive(Clone)]
pub(super) struct Writer {
    /// Shared so the stop request can hold it weakly: a writer whose tracer is gone still ends
    /// when its queue closes.
    tx: Arc<SyncSender<Job>>,
    queue: Arc<Queue>,
    facts: Arc<Facts>,
}

/// Where the writer reads the size limit from (set when the settings are attached).
pub(super) type ConfigSlot = Arc<Mutex<Option<Arc<Config>>>>;

/// Everything [`Writer::start`] needs from the tracer's state.
pub(super) struct Start {
    pub(super) dir: PathBuf,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) config: ConfigSlot,
    pub(super) facts: Arc<Facts>,
    pub(super) threads: &'static Registry,
}

impl Writer {
    pub(super) fn start(start: Start) -> Option<Self> {
        let Start {
            dir,
            clock,
            config,
            facts,
            threads,
        } = start;
        let (tx, rx) = sync_channel(QUEUE);
        let tx = Arc::new(tx);
        let queue = Arc::new(Queue::default());
        let work = Work {
            path: dir.join(FILE_NAME),
            dir,
            file: None,
            size: 0,
            retry: RotateRetry::default(),
            clock,
            config,
            facts: Arc::clone(&facts),
            queue: Arc::clone(&queue),
        };
        let stop: crate::threads::StopFn = {
            let (queue, tx) = (Arc::clone(&queue), Arc::downgrade(&tx));
            Box::new(move || {
                let by = SystemClock.monotonic() + STOP_LIMIT;
                queue.ask(tx.upgrade().as_deref(), Control::Stop { by });
            })
        };
        match threads.start("trace file", move || work.run(&rx), Some(stop)) {
            Ok(_) => Some(Self { tx, queue, facts }),
            Err(error) => {
                log::error!(target: "system", "Could not start the trace file writer: {error}");
                None
            }
        }
    }

    /// False once the writer has ended (stopped at quit).
    pub(super) fn running(&self) -> bool {
        !lock(&self.queue.controls).ended
    }

    /// Queues `text`, a line of the local date `day` (`YYYY-MM-DD`); never waits.
    pub(super) fn line(&self, text: &str, day: &str) {
        let job = Job::Line {
            text: text.to_owned(),
            day: day.to_owned(),
        };
        if self.tx.try_send(job).is_ok() {
            self.queue.sent.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Waits (up to [`WAIT`]) until every line queued before the call is on disk and the
    /// numbers are fresh. For callers on a worker only.
    pub(super) fn flush(&self) {
        let (done, wait) = sync_channel(1);
        self.queue.ask(
            Some(&self.tx),
            Control::Flush(Box::new(move |_| {
                let _ = done.send(());
            })),
        );
        let _ = wait.recv_timeout(WAIT);
    }

    /// Empties trace.log once every line queued before the call is written; `done` gets the
    /// result. Never waits.
    pub(super) fn clear_then(&self, done: Reply) {
        self.queue.ask(Some(&self.tx), Control::Clear(done));
    }

    /// The cached numbers; asks the writer to read them again (without waiting).
    pub(super) fn facts(&self) -> FileFacts {
        if !self.facts.reading.swap(true, Ordering::AcqRel) && self.tx.try_send(Job::Stats).is_err()
        {
            self.facts.reading.store(false, Ordering::Release);
        }
        self.facts.get()
    }

    #[cfg(test)]
    pub(super) fn rotations(&self) -> u64 {
        self.queue.rotations.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(super) fn queue(&self) -> Arc<Queue> {
        Arc::clone(&self.queue)
    }
}

/// Clear Log with no writer (tracing not on yet in this run): a short thread empties trace.log
/// when it exists (never makes one) and reads the sizes again; `done` gets the result there.
pub(super) fn clear_alone(
    path: PathBuf,
    facts: Arc<Facts>,
    threads: &'static Registry,
    done: Reply,
) {
    // The reply is shared with the start's failure path, which answers it when no thread runs.
    let reply = Arc::new(Mutex::new(Some(done)));
    let answer = Arc::clone(&reply);
    let started = threads.start(
        "trace file clear",
        move || {
            let result = if path.exists() {
                File::create(&path)
                    .map(drop)
                    .map_err(|e| format!("{}: {e}", path.display()))
            } else {
                Ok(())
            };
            facts.read(&path);
            facts.changed();
            let done = lock(&answer).take();
            if let Some(done) = done {
                done(result);
            }
        },
        None,
    );
    if let Err(error) = started {
        let done = lock(&reply).take();
        if let Some(done) = done {
            done(Err(format!("the trace file could not be emptied: {error}")));
        }
    }
}

/// Ends the queue when the writer's thread ends.
struct EndQueue(Arc<Queue>);

impl Drop for EndQueue {
    fn drop(&mut self) {
        self.0.end();
    }
}

struct Work {
    dir: PathBuf,
    path: PathBuf,
    file: Option<File>,
    size: u64,
    /// The wait after a refused rollover, the same as every other log's (01 S249).
    retry: RotateRetry,
    clock: Arc<dyn Clock>,
    config: ConfigSlot,
    facts: Arc<Facts>,
    queue: Arc<Queue>,
}

impl Work {
    fn run(mut self, rx: &Receiver<Job>) {
        // However the thread ends (a panic too), the controls still waiting are answered.
        let _end = EndQueue(Arc::clone(&self.queue));
        if std::fs::create_dir_all(&self.dir).is_err() {
            log::error!(target: "system", "Could not open the trace file");
        }
        self.reopen();
        self.stats();
        loop {
            if self.controls() {
                break;
            }
            match rx.recv_timeout(Duration::from_secs(3600)) {
                Ok(job) => {
                    #[cfg(test)]
                    drop(lock(&self.queue.hold));
                    self.job(job);
                }
                Err(RecvTimeoutError::Timeout) => {}
                // Every handle is gone (and the queue is empty): what was asked last is done.
                Err(RecvTimeoutError::Disconnected) => {
                    self.controls();
                    break;
                }
            }
        }
        // trace.log is closed before the thread ends; a control asked from now on is refused.
        self.file = None;
    }

    /// Runs the controls that are due, in the order asked; true when the writer must stop.
    fn controls(&mut self) -> bool {
        while let Some(control) = self.queue.next() {
            match control {
                Control::Flush(done) => {
                    self.stats();
                    done(Ok(()));
                }
                Control::Clear(done) => {
                    let result = self.clear();
                    self.stats();
                    done(result);
                }
                Control::Stop { .. } => return true,
            }
        }
        false
    }

    fn job(&mut self, job: Job) {
        match job {
            Job::Line { text, day } => {
                self.write(&text, &day);
                self.queue.taken.fetch_add(1, Ordering::AcqRel);
            }
            Job::Wake => {}
            Job::Stats => {
                self.facts.reading.store(false, Ordering::Release);
                self.stats();
            }
        }
    }

    fn reopen(&mut self) {
        match open_append(&self.path) {
            Ok((file, size)) => {
                self.file = Some(file);
                self.size = size;
            }
            Err(error) => {
                log::error!(target: "system", "Could not open the trace file: {error}");
            }
        }
    }

    /// One Options › Logs number through its owner (01 S248), read at each use; its default
    /// before the settings are given.
    fn setting(&self, setting: limits::Setting) -> i64 {
        let config = lock(&self.config).clone();
        config
            .as_ref()
            .map_or(setting.default, |config| setting.read(config))
    }

    /// trace.log's own size (**Trace file (trace.log) up to (MB)**).
    fn max_bytes(&self) -> u64 {
        u64::try_from(self.setting(limits::TRACE_MAX_MB)).unwrap_or(0) * limits::MB
    }

    /// The older copies kept (**Older copies to keep of each log**, the same as every log's).
    fn copies(&self) -> u32 {
        u32::try_from(self.setting(limits::COPIES)).unwrap_or(1)
    }

    fn write(&mut self, text: &str, day: &str) {
        // The rotation check adds the line's length in characters (and its newline) to
        // the file's size.
        let bytes = text.chars().count() as u64 + 1;
        if self.file.is_none() {
            self.reopen();
        }
        let max = self.max_bytes();
        let now = self.clock.monotonic();
        if max > 0 && self.file.is_some() && self.size + bytes >= max && self.retry.may_try(now) {
            self.rotate(now);
        }
        // A new or emptied trace.log (a rollover, Clear Log) starts with its first line's date,
        // so every file says which day it covers; a date line is not written twice.
        if self.size == 0 {
            let date = date_line(day);
            if text != date {
                self.append(&date);
            }
        }
        self.append(text);
        self.facts.size.store(self.size, Ordering::Relaxed);
        self.facts.main.store(true, Ordering::Relaxed);
    }

    /// Appends one line; the old program's text mode wrote its newline as CR LF on Windows.
    fn append(&mut self, text: &str) {
        let written = if cfg!(windows) {
            format!("{text}\r\n")
        } else {
            format!("{text}\n")
        };
        if let Some(file) = self.file.as_mut() {
            if file.write_all(written.as_bytes()).is_ok() {
                self.size += written.len() as u64;
            }
        }
    }

    /// Rolls trace.log over through the one shared rotation (01 S249): trace.log becomes
    /// trace.log.1, each older copy moves up one and the copy past the number kept is lost; a
    /// new file starts. When trace.log cannot be moved (another program has it open) nothing
    /// changes and no copy is lost: it keeps growing and the next try waits
    /// [`log_file::RETRY`], as every other log's does.
    fn rotate(&mut self, now: Duration) {
        #[cfg(test)]
        self.queue.rotations.fetch_add(1, Ordering::Relaxed);
        self.file = None;
        let outcome = log_file::rotate(&self.path, self.copies());
        if let Err(error) = &outcome {
            log::error!(target: "system", "Could not roll trace.log over: {error}");
        }
        self.retry.tried(&outcome, now);
        self.reopen();
    }

    fn clear(&mut self) -> Result<(), String> {
        self.file = None;
        self.size = 0;
        let result = if self.path.exists() {
            File::create(&self.path)
                .map(drop)
                .map_err(|e| format!("{}: {e}", self.path.display()))
        } else {
            Ok(())
        };
        self.facts.size.store(0, Ordering::Relaxed);
        result
    }

    fn stats(&self) {
        self.facts.read(&self.path);
    }
}

#[cfg(test)]
mod tests;
