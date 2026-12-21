// SPDX-License-Identifier: GPL-3.0-only

//! The Update window's rules (01 S115-S118, S121, S133, S183): what the model shows for the
//! check, the offer, the download, the install and a failed update. Moved from
//! `gremlin/ui/update_model.py`; the decisions themselves (release parsing, version
//! compare, the check, the download verdict, the pending install) are `gremlin_core::updater`.
//! Everything that touches the outside world comes through [`UpdateBackend`], which is
//! installed once (`set_update_backend`): the settings, the HTTP calls (no HTTP
//! client is in the workspace, so Python's `urllib` fetches and downloads), starting the
//! installer and opening the release page. No Qt: the QObject is `update_model.rs`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use gremlin_core::updater::FoundRelease;
use gremlin_core::updater::{
    self, CheckInput, CheckOutcome, DownloadDecision, InstallKind, PendingStore, Release,
    ReleaseFetcher, SetupRunner, TransferEnd,
};

use crate::notes;

/// Reports the bytes received so far (any thread).
pub type Progress = Arc<dyn Fn(u64) + Send + Sync>;
/// True once the user cancelled the download (any thread).
pub type Cancelled = Arc<dyn Fn() -> bool + Send + Sync>;

/// What the Update window needs from the rest of the program.
pub trait UpdateBackend: Send + Sync {
    /// The running version (`version.json`).
    fn running_version(&self) -> String;
    /// "installed", "portable" or "source" (Python `updater.install_kind`).
    fn install_kind(&self) -> String;
    /// The folder the installer is downloaded to.
    fn updates_dir(&self) -> PathBuf;
    /// GREMLIN_OFFLINE is set: nothing goes out.
    fn offline(&self) -> bool;
    /// `global/general/check-for-updates`.
    fn check_for_updates(&self) -> bool;
    /// The hidden `global/internal/update-feed-url`.
    fn feed_url(&self) -> String;
    /// `global/internal/skipped-update-version`.
    fn skipped_version(&self) -> String;
    fn set_skipped_version(&self, version: &str);
    /// `global/internal/last-run-version`.
    fn last_run_version(&self) -> String;
    fn set_last_run_version(&self, version: &str);
    /// The update being installed: `(update-pending-version, update-pending-setup)`.
    fn pending(&self) -> (String, String);
    fn set_pending(&self, version: &str, setup: &str);
    /// Writes the settings now (the program ends right after the installer starts).
    fn save_now(&self);
    /// GET `url` with the GitHub headers, giving up after `timeout`; the error text is the
    /// transport's.
    fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String>;
    /// GET `url` into the file `part`, calling `progress(bytes so far)`, stopping when
    /// `cancelled()` turns true, and giving up after `stall` without data.
    fn download(
        &self,
        url: &str,
        part: &Path,
        stall: Duration,
        progress: Progress,
        cancelled: Cancelled,
    ) -> TransferEnd;
    /// Starts the installer detached; true when it started.
    fn start_detached(&self, program: &Path, args: &[String], cwd: &Path) -> bool;
    /// Opens a page in the user's browser.
    fn open_url(&self, url: &str);
}

static BACKEND: Mutex<Option<Arc<dyn UpdateBackend>>> = Mutex::new(None);

/// Installs the program's side (Python at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn UpdateBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before Python installs one.
pub fn backend() -> Option<Arc<dyn UpdateBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// At most this many found releases are kept (the releases list the check reads has 30).
const MAX_FOUND: usize = 30;

type FoundListener = Arc<dyn Fn() + Send + Sync>;

/// The releases newer than the running version that the update checks of this session found,
/// newest first (01 S203c), and who wants to hear when they change. Process-wide
/// ([`found_releases`], [`on_found_releases_changed`]): the What's New window reads it, the
/// Update window's checks fill it from the data they already fetched.
pub struct FoundReleases {
    list: Mutex<Vec<FoundRelease>>,
    listeners: Mutex<Vec<FoundListener>>,
}

impl FoundReleases {
    const fn new() -> Self {
        Self {
            list: Mutex::new(Vec::new()),
            listeners: Mutex::new(Vec::new()),
        }
    }

    fn get(&self) -> Vec<FoundRelease> {
        self.list.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn on_changed(&self, listener: FoundListener) {
        self.listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(listener);
    }

    /// Keeps `found` as the list and tells the listeners, unless it is empty (a check that
    /// asked for no notes found nothing new to say) or the same as before. The listeners are
    /// called on the calling thread, with no lock held.
    fn replace(&self, mut found: Vec<FoundRelease>) {
        found.truncate(MAX_FOUND);
        if found.is_empty() {
            return;
        }
        {
            let mut list = self.list.lock().unwrap_or_else(|e| e.into_inner());
            if *list == found {
                return;
            }
            *list = found;
        }
        let listeners = self
            .listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for listener in listeners {
            listener();
        }
    }
}

static FOUND: FoundReleases = FoundReleases::new();

/// Every release newer than the running version that an update check found during this
/// session, newest first, each with its date and notes; empty when no check found one.
pub fn found_releases() -> Vec<FoundRelease> {
    FOUND.get()
}

/// Calls `f` after each check that changes [`found_releases`], on the thread that finished the
/// check (any thread).
pub fn on_found_releases_changed(f: Box<dyn Fn() + Send + Sync>) {
    FOUND.on_changed(Arc::from(f));
}

/// Where the Update window is, published for the control API's `updates.status` (the model
/// is a Qt object on the main thread; this copy can be read from any thread).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusSnapshot {
    /// The window's phase name (`Phase::name`).
    pub phase: String,
    /// The offered version, "" when none.
    pub latest_version: String,
    pub can_install: bool,
    pub received: u64,
    /// The offered setup file's size in bytes; 0 when no size is known.
    pub total: u64,
    /// The version of the last update that did not finish, "" when none.
    pub failed_version: String,
    pub error: String,
}

static STATUS: Mutex<Option<StatusSnapshot>> = Mutex::new(None);

/// The Update model's state after each change (written by the model's sync).
pub fn publish_status(snapshot: StatusSnapshot) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(snapshot);
}

/// The last published Update window state; `None` before the model exists.
pub fn status_snapshot() -> Option<StatusSnapshot> {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The verified installer waiting for the program to end (it outlives the QML engine:
/// `main()` starts it after the event loop returned).
#[derive(Default)]
struct Install {
    on_exit: bool,
    ready: Option<PathBuf>,
    version: String,
}

static INSTALL: Mutex<Install> = Mutex::new(Install {
    on_exit: false,
    ready: None,
    version: String::new(),
});

fn install() -> std::sync::MutexGuard<'static, Install> {
    INSTALL.lock().unwrap_or_else(|e| e.into_inner())
}

/// A new model starts with nothing verified.
pub fn reset_install() {
    *install() = Install::default();
}

/// QML's choice for the quit: install the verified download when the program ends (only
/// with a verified download).
pub fn set_install_on_exit(on_exit: bool) {
    let mut state = install();
    state.on_exit = on_exit && state.ready.is_some();
}

struct Runner<'a>(&'a dyn UpdateBackend);

impl SetupRunner for Runner<'_> {
    fn start_detached(&self, program: &Path, args: &[String], cwd: &Path) -> bool {
        self.0.start_detached(program, args, cwd)
    }
}

struct Store<'a>(&'a dyn UpdateBackend);

impl PendingStore for Store<'_> {
    fn set_pending(&mut self, version: &str, setup: &str) {
        self.0.set_pending(version, setup);
    }
    fn save_now(&mut self) {
        self.0.save_now();
    }
}

/// Starts the verified installer; `main()` calls it after the program shut down. False
/// when the user did not ask for it, there is no verified download, or it did not start.
pub fn start_pending_install(backend: &dyn UpdateBackend) -> bool {
    let (on_exit, ready, version) = {
        let state = install();
        (state.on_exit, state.ready.clone(), state.version.clone())
    };
    let started = updater::start_pending_install(
        &Runner(backend),
        &mut Store(backend),
        on_exit,
        ready.as_deref(),
        &version,
    );
    if let (true, Some(path)) = (on_exit, ready) {
        if path.is_file() {
            log::info!(target: "system", "Update: starting {} (started: {started})", path.display());
        }
    }
    started
}

/// Where the Update window is (the QML `state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    /// Downloaded and verified.
    Ready,
    Error,
    /// The last update did not finish; the previous version was put back.
    Failed,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Checking => "checking",
            Phase::UpToDate => "upToDate",
            Phase::Available => "available",
            Phase::Downloading => "downloading",
            Phase::Ready => "ready",
            Phase::Error => "error",
            Phase::Failed => "failed",
        }
    }
}

/// What a step asks the QML side to do.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    /// `offerUpdate`: open the Update window.
    pub offer: bool,
    /// Start the download now (Try Again found the failed version).
    pub download: bool,
    /// `installRequested`: quit and install.
    pub install_requested: bool,
}

/// A check to run off the main thread: [`CheckJob::run`].
#[derive(Debug, Clone)]
pub struct CheckJob {
    running: String,
    skipped: String,
    feed: String,
    manual: bool,
    /// The version whose notes are kept (no list is asked for), or "".
    kept: String,
    retry: bool,
    failed_version: String,
    kind: InstallKind,
}

struct Fetch<'a>(&'a dyn UpdateBackend);

impl ReleaseFetcher for Fetch<'_> {
    fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
        self.0.fetch(url, timeout)
    }
}

impl CheckJob {
    /// The check and the notes list (blocking: a worker thread runs it).
    pub fn run(&self, backend: &dyn UpdateBackend) -> CheckOutcome {
        updater::check(
            &Fetch(backend),
            &CheckInput {
                running: &self.running,
                skipped: &self.skipped,
                manual: self.manual,
                offline: false,
                configured_feed: &self.feed,
                kept_notes_for: &self.kept,
                retry: self.retry,
                failed_version: &self.failed_version,
                kind: self.kind,
            },
        )
    }
}

/// What starting a check did.
#[derive(Debug)]
pub enum Begin {
    /// Already checking or downloading: nothing happened.
    Nothing,
    /// Decided at once (offline).
    Done(Effects),
    /// Run this on a worker thread, then hand the outcome to [`UpdateState::finish_check`].
    Run(CheckJob),
}

/// A download to run off the main thread.
#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub url: String,
    pub part: PathBuf,
    pub target: PathBuf,
    pub folder: PathBuf,
    size: u64,
    sha256: String,
}

impl DownloadJob {
    /// The transfer, then whether the part file is the one GitHub reported (blocking: a
    /// worker thread runs it).
    pub fn run(
        &self,
        backend: &dyn UpdateBackend,
        progress: Progress,
        cancelled: Cancelled,
    ) -> (TransferEnd, bool) {
        let end = backend.download(
            &self.url,
            &self.part,
            updater::DOWNLOAD_STALL,
            progress,
            cancelled,
        );
        let matches = end == TransferEnd::Finished
            && updater::file_matches(&self.part, self.size, &self.sha256);
        (end, matches)
    }
}

/// What starting a download did.
#[derive(Debug)]
pub enum DownloadStart {
    Nothing,
    Done(Effects),
    Run(DownloadJob),
}

/// The Update window's state.
pub struct UpdateState {
    pub phase: Phase,
    pub error: String,
    pub release: Option<Release>,
    pub failed_version: String,
    pub failed_log: String,
    /// What's new of the offered version(s), HTML (01 S133).
    pub notes: String,
    pub received: u64,
    pub running: String,
    kind: String,
    manual: bool,
    /// Try Again after a failed update: install as soon as the check finds that version.
    retry: bool,
    /// The notes kept for the session: (newest version, HTML) (D-01-UPDATE-NOTES-CACHE).
    notes_cache: Option<(String, String)>,
    /// Where the releases a check finds are kept for the What's New window (01 S203c).
    found: &'static FoundReleases,
}

impl UpdateState {
    pub fn new(running: String, kind: String) -> Self {
        Self {
            phase: Phase::Idle,
            error: String::new(),
            release: None,
            failed_version: String::new(),
            failed_log: String::new(),
            notes: String::new(),
            received: 0,
            running,
            kind,
            manual: false,
            retry: false,
            notes_cache: None,
            found: &FOUND,
        }
    }

    /// "installed", "portable" or "source".
    pub fn kind(&self) -> &str {
        &self.kind
    }

    fn install_kind(&self) -> InstallKind {
        if self.kind == "installed" {
            InstallKind::Installed
        } else {
            InstallKind::Portable
        }
    }

    /// True when this copy can update itself to the offered release.
    pub fn can_install(&self) -> bool {
        updater::can_install(self.install_kind(), self.release.as_ref())
    }

    pub fn latest_version(&self) -> String {
        self.release
            .as_ref()
            .map_or_else(String::new, |r| r.version.clone())
    }

    pub fn release_page_url(&self) -> String {
        self.release.as_ref().map_or_else(
            || updater::RELEASES_PAGE_URL.to_string(),
            |r| r.page_url.clone(),
        )
    }

    /// 0 to 1.
    pub fn progress(&self) -> f64 {
        match self.release.as_ref().and_then(|r| r.setup.as_ref()) {
            Some(setup) => (self.received as f64 / setup.size.max(1) as f64).min(1.0),
            None => 0.0,
        }
    }

    fn set_phase(&mut self, phase: Phase) {
        if phase != Phase::Error {
            self.error.clear();
        }
        self.phase = phase;
    }

    fn fail(&mut self, text: &str) -> Effects {
        log::warn!(target: "system", "Update: {text}");
        self.error = text.to_string();
        self.set_phase(Phase::Error);
        // A start-up check stays quiet; only a check the user asked for says why.
        Effects {
            offer: self.manual,
            ..Effects::default()
        }
    }

    // --- checking ---------------------------------------------------------------------

    /// Run once the main window is up: say so after an update, then check if the user wants
    /// start-up checks.
    pub fn startup(&mut self, backend: &dyn UpdateBackend) -> Begin {
        if self.note_failed_update(backend) {
            return Begin::Done(Effects {
                offer: true,
                ..Effects::default()
            });
        }
        self.note_finished_update(backend);
        if updater::check_at_startup(backend.check_for_updates()) {
            return self.begin_check(backend, false);
        }
        Begin::Nothing
    }

    pub fn begin_check(&mut self, backend: &dyn UpdateBackend, manual: bool) -> Begin {
        if matches!(self.phase, Phase::Checking | Phase::Downloading) {
            return Begin::Nothing;
        }
        self.manual = manual;
        self.notes.clear();
        // Tests and off-screen checks set this: nothing goes out.
        if backend.offline() {
            // A failed check ends a Try Again (update_model.py:229 kept it: a later plain
            // check would have downloaded without asking).
            self.retry = false;
            return Begin::Done(self.fail(updater::OFFLINE_TEXT));
        }
        self.set_phase(Phase::Checking);
        Begin::Run(CheckJob {
            kept: self
                .notes_cache
                .as_ref()
                .map_or_else(String::new, |(v, _)| v.clone()),
            retry: self.retry,
            failed_version: self.failed_version.clone(),
            kind: self.install_kind(),
            running: self.running.clone(),
            skipped: backend.skipped_version(),
            feed: backend.feed_url(),
            manual,
        })
    }

    /// The worker's answer.
    pub fn finish_check(&mut self, outcome: CheckOutcome) -> Effects {
        match outcome {
            CheckOutcome::Failed(text) => {
                self.retry = false;
                self.fail(&text)
            }
            CheckOutcome::UpToDate(release) => {
                self.release = Some(release);
                self.retry = false;
                self.set_phase(Phase::UpToDate);
                Effects::default()
            }
            CheckOutcome::Offer {
                release,
                found,
                from_list,
            } => {
                let retry = std::mem::take(&mut self.retry);
                let download = updater::is_retry_target(
                    retry,
                    &release,
                    &self.failed_version,
                    self.install_kind(),
                );
                self.release = Some(release);
                if download {
                    return Effects {
                        download: true,
                        ..Effects::default()
                    };
                }
                let entries: Vec<(String, String)> = found
                    .iter()
                    .map(|f| (f.version.clone(), f.notes.clone()))
                    .collect();
                self.found.replace(found);
                self.offer(&entries, from_list)
            }
        }
    }

    /// The window is filled once and never refilled while open: the notes are kept for the
    /// session, and a later check shows them at once (D-01-UPDATE-NOTES-CACHE).
    /// Only notes that came from the releases list are kept.
    fn offer(&mut self, entries: &[(String, String)], from_list: bool) -> Effects {
        let version = self.latest_version();
        self.notes = match &self.notes_cache {
            Some((v, html)) if *v == version => html.clone(),
            _ => {
                let html = notes::notes_html(entries);
                if from_list {
                    self.notes_cache = Some((version, html.clone()));
                }
                html
            }
        };
        self.set_phase(Phase::Available);
        Effects {
            offer: true,
            ..Effects::default()
        }
    }

    // --- user choices -----------------------------------------------------------------

    pub fn skip_version(&self, backend: &dyn UpdateBackend) {
        if let Some(release) = &self.release {
            backend.set_skipped_version(&release.version);
        }
    }

    pub fn begin_download(&mut self, backend: &dyn UpdateBackend) -> DownloadStart {
        if !self.can_install() || self.phase == Phase::Downloading {
            return DownloadStart::Nothing;
        }
        let Some(setup) = self.release.as_ref().and_then(|r| r.setup.clone()) else {
            return DownloadStart::Nothing;
        };
        let folder = backend.updates_dir();
        if let Err(e) = std::fs::create_dir_all(&folder) {
            let text = format!(
                "The program couldn't save the download to {}: {e}. Nothing was installed.",
                folder.display()
            );
            return DownloadStart::Done(self.fail(&text));
        }
        let target = folder.join(&setup.name);
        if updater::file_matches(&target, setup.size, &setup.sha256) {
            return DownloadStart::Done(self.ready(&target));
        }
        if std::fs::File::create(target.with_extension("part")).is_err() {
            let text = format!("The program couldn't write to {}. Check that you can save files there, then try again.", folder.display());
            return DownloadStart::Done(self.fail(&text));
        }
        self.received = 0;
        self.set_phase(Phase::Downloading);
        DownloadStart::Run(DownloadJob {
            url: setup.url,
            part: target.with_extension("part"),
            target,
            folder,
            size: setup.size,
            sha256: setup.sha256,
        })
    }

    pub fn on_progress(&mut self, received: u64) {
        self.received = received;
    }

    /// The worker's answer: `matches` is whether the part file is the reported one.
    pub fn finish_download(
        &mut self,
        job: &DownloadJob,
        end: &TransferEnd,
        matches: bool,
    ) -> Effects {
        match updater::download_decision(end, matches, &job.folder) {
            DownloadDecision::Cancelled => {
                let _ = std::fs::remove_file(&job.part);
                self.set_phase(Phase::Available);
                Effects::default()
            }
            DownloadDecision::Fail(text) => {
                let _ = std::fs::remove_file(&job.part);
                self.fail(&text)
            }
            DownloadDecision::Ready => {
                let moved = match std::fs::remove_file(&job.target) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                    _ => std::fs::rename(&job.part, &job.target),
                };
                match moved {
                    Ok(()) => self.ready(&job.target),
                    Err(e) => {
                        let _ = std::fs::remove_file(&job.part);
                        let text = format!(
                            "The program couldn't save the download to {}: {e}. Nothing was installed.",
                            job.folder.display()
                        );
                        self.fail(&text)
                    }
                }
            }
        }
    }

    fn ready(&mut self, path: &Path) -> Effects {
        {
            let mut state = install();
            state.ready = Some(path.to_path_buf());
            state.version = self.latest_version();
        }
        self.set_phase(Phase::Ready);
        Effects {
            install_requested: true,
            ..Effects::default()
        }
    }

    /// Try Again after a failed update: check, then download (or reuse the verified
    /// download) and install that version.
    pub fn retry_update(&mut self, backend: &dyn UpdateBackend) -> Begin {
        if self.phase != Phase::Failed {
            return Begin::Nothing;
        }
        self.retry = true;
        self.begin_check(backend, true)
    }

    /// Ask again to quit and install (after a cancelled quit).
    pub fn install_again(&self) -> Effects {
        Effects {
            install_requested: self.phase == Phase::Ready,
            ..Effects::default()
        }
    }

    // --- after a start (01 S121, S183) ------------------------------------------------

    /// After an update that did not finish (setup put the previous version back): the
    /// window says so, with Try Again. True if it did.
    fn note_failed_update(&mut self, backend: &dyn UpdateBackend) -> bool {
        let (pending, setup) = backend.pending();
        if pending.is_empty() {
            return false;
        }
        backend.set_pending("", "");
        let Some(failed) = updater::note_failed_update(&pending, &setup, &self.running) else {
            return false;
        };
        log::warn!(
            target: "system",
            "Update: the update to {} did not finish; still {}",
            failed.version,
            self.running
        );
        self.failed_version = failed.version;
        self.failed_log = failed.log;
        self.set_phase(Phase::Failed);
        true
    }

    /// After an update: delete the old installers once (no notice; S183).
    fn note_finished_update(&self, backend: &dyn UpdateBackend) {
        let previous = backend.last_run_version();
        if previous == self.running {
            return;
        }
        backend.set_last_run_version(&self.running);
        if !updater::should_clean_leftovers(&previous, &self.running) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(backend.updates_dir()) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_file() && updater::is_leftover_installer(&name) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /// Opens the release page (the offered release's, or the list of releases).
    pub fn open_release_page(&self, backend: &dyn UpdateBackend) {
        backend.open_url(&self.release_page_url());
    }
}

#[cfg(test)]
mod tests;
