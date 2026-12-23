// SPDX-License-Identifier: GPL-3.0-only

//! trace.log's file work, on its own thread: the tracer's lock and the window's thread only
//! queue a line. The writer appends, rolls trace.log over into trace.log.1 and keeps the
//! numbers the Trace tab shows (size, which files exist) in atomics the window reads without
//! touching the disk. A reader that must see every line written before it asked waits (bounded)
//! for the queue first ([`Tracer::file_sync`], off the window's thread).

use super::state::{older_path, open_append};
use super::*;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};

/// Lines queued for the writer; a stalled disk drops lines past this instead of blocking a tap.
const QUEUE: usize = 20_000;
/// How long a reader or a Clear waits for the writer.
const WAIT: Duration = Duration::from_secs(5);
/// After a rollover that could not move trace.log aside (another program holds it open), the
/// next try comes this much later, never on every line.
pub(super) const ROTATE_BACKOFF: Duration = Duration::from_secs(60);
const NONE: u64 = u64::MAX;

/// What the Trace tab shows of the files, as the writer last saw them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileFacts {
    pub size: u64,
    pub main_is_file: bool,
    pub older_is_file: bool,
    pub older_size: Option<u64>,
}

#[derive(Default)]
struct Shared {
    size: AtomicU64,
    main: AtomicBool,
    older: AtomicBool,
    older_size: AtomicU64,
    /// A stats refresh is already queued.
    stats_queued: AtomicBool,
    /// Rollovers tried (tests).
    #[cfg(test)]
    rotations: AtomicU64,
}

enum Job {
    Line(String),
    Clear(SyncSender<Result<(), String>>),
    Flush(SyncSender<()>),
    Stats,
}

/// The handle the tracer's state holds (cheap to clone).
#[derive(Clone)]
pub(super) struct Writer {
    tx: SyncSender<Job>,
    shared: Arc<Shared>,
}

/// Where the writer reads the size limit from (set when the settings are attached).
pub(super) type ConfigSlot = Arc<Mutex<Option<Arc<Config>>>>;

impl Writer {
    pub(super) fn start(dir: PathBuf, clock: Arc<dyn Clock>, config: ConfigSlot) -> Option<Self> {
        let (tx, rx) = sync_channel(QUEUE);
        let shared = Arc::new(Shared::default());
        shared.older_size.store(NONE, Ordering::Relaxed);
        let work = Work {
            path: dir.join(FILE_NAME),
            dir,
            file: None,
            size: 0,
            retry_at: None,
            clock,
            config,
            shared: Arc::clone(&shared),
        };
        match crate::threads::start("trace file", move || work.run(&rx), None) {
            Ok(_) => Some(Self { tx, shared }),
            Err(error) => {
                log::error!(target: "system", "Could not start the trace file writer: {error}");
                None
            }
        }
    }

    pub(super) fn line(&self, text: &str) {
        let _ = self.tx.try_send(Job::Line(text.to_owned()));
    }

    /// Waits until every queued line is on disk (and the numbers are fresh).
    pub(super) fn flush(&self) {
        let (done, wait) = sync_channel(1);
        if self.tx.send(Job::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(WAIT);
        }
    }

    pub(super) fn clear(&self) -> Result<(), String> {
        let (done, wait) = sync_channel(1);
        self.tx
            .send(Job::Clear(done))
            .map_err(|_| "the trace file writer has stopped".to_owned())?;
        wait.recv_timeout(WAIT)
            .unwrap_or_else(|_| Err("the trace file writer did not answer".to_owned()))
    }

    /// The cached numbers; asks the writer to read them again (without waiting).
    pub(super) fn facts(&self) -> FileFacts {
        if !self.shared.stats_queued.swap(true, Ordering::AcqRel)
            && self.tx.try_send(Job::Stats).is_err()
        {
            self.shared.stats_queued.store(false, Ordering::Release);
        }
        let older_size = self.shared.older_size.load(Ordering::Relaxed);
        FileFacts {
            size: self.shared.size.load(Ordering::Relaxed),
            main_is_file: self.shared.main.load(Ordering::Relaxed),
            older_is_file: self.shared.older.load(Ordering::Relaxed),
            older_size: (older_size != NONE).then_some(older_size),
        }
    }

    #[cfg(test)]
    pub(super) fn rotations(&self) -> u64 {
        self.shared.rotations.load(Ordering::Relaxed)
    }
}

struct Work {
    dir: PathBuf,
    path: PathBuf,
    file: Option<File>,
    size: u64,
    retry_at: Option<Duration>,
    clock: Arc<dyn Clock>,
    config: ConfigSlot,
    shared: Arc<Shared>,
}

impl Work {
    fn run(mut self, rx: &Receiver<Job>) {
        if std::fs::create_dir_all(&self.dir).is_err() {
            log::error!(target: "system", "Could not open the trace file");
        }
        self.reopen();
        self.stats();
        loop {
            match rx.recv_timeout(Duration::from_secs(3600)) {
                Ok(job) => self.job(job),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn job(&mut self, job: Job) {
        match job {
            Job::Line(text) => self.write(&text),
            Job::Clear(done) => {
                let _ = done.send(self.clear());
            }
            Job::Flush(done) => {
                self.stats();
                let _ = done.send(());
            }
            Job::Stats => {
                self.shared.stats_queued.store(false, Ordering::Release);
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

    fn max_bytes(&self) -> u64 {
        let setting = crate::log_file::limits::TRACE_MAX_MB;
        let config = lock(&self.config).clone();
        let mb = config
            .as_ref()
            .map_or(setting.default, |config| setting.read(config));
        u64::try_from(mb).unwrap_or(0) * 1024 * 1024
    }

    fn write(&mut self, text: &str) {
        // The rotation check adds the line's length in characters (and its newline) to
        // the file's size; its text mode writes the newline as CR LF on Windows.
        let bytes = text.chars().count() as u64 + 1;
        let written = if cfg!(windows) {
            format!("{text}\r\n")
        } else {
            format!("{text}\n")
        };
        if self.file.is_none() {
            self.reopen();
        }
        let max = self.max_bytes();
        let now = self.clock.monotonic();
        if max > 0
            && self.file.is_some()
            && self.size + bytes >= max
            && self.retry_at.is_none_or(|at| now >= at)
        {
            self.rotate(now);
        }
        if let Some(file) = self.file.as_mut() {
            if file.write_all(written.as_bytes()).is_ok() {
                self.size += written.len() as u64;
            }
        }
        self.shared.size.store(self.size, Ordering::Relaxed);
        self.shared.main.store(true, Ordering::Relaxed);
    }

    /// Moves trace.log aside as trace.log.1 (a rename replaces the older copy in one step, so
    /// nothing is deleted when the move fails) and starts a new file. When trace.log cannot be
    /// moved (another program has it open), it keeps growing and the next try waits.
    fn rotate(&mut self, now: Duration) {
        #[cfg(test)]
        self.shared.rotations.fetch_add(1, Ordering::Relaxed);
        self.file = None;
        match std::fs::rename(&self.path, older_path(&self.path)) {
            Ok(()) => self.retry_at = None,
            Err(error) => {
                self.retry_at = Some(now + ROTATE_BACKOFF);
                log::error!(target: "system", "Could not roll trace.log over: {error}");
            }
        }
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
        self.shared.size.store(0, Ordering::Relaxed);
        result
    }

    fn stats(&self) {
        let main = std::fs::metadata(&self.path).ok();
        let older = std::fs::metadata(older_path(&self.path)).ok();
        self.shared.size.store(
            main.as_ref().map_or(0, std::fs::Metadata::len),
            Ordering::Relaxed,
        );
        self.shared
            .main
            .store(main.is_some_and(|m| m.is_file()), Ordering::Relaxed);
        self.shared.older.store(
            older.as_ref().is_some_and(std::fs::Metadata::is_file),
            Ordering::Relaxed,
        );
        self.shared
            .older_size
            .store(older.map_or(NONE, |m| m.len()), Ordering::Relaxed);
    }
}
