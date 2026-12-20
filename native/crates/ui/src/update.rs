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
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// The install state is process-wide: tests that touch it take turns.
    static TURN: Mutex<()> = Mutex::new(());

    /// Fails on the old code: the window's phase was only inside the Qt model, so nothing
    /// outside the main thread could read it (`updates.status`).
    #[test]
    fn the_window_state_is_published_for_other_threads() {
        let snapshot = StatusSnapshot {
            phase: "available".to_owned(),
            latest_version: "2.0.9".to_owned(),
            can_install: true,
            received: 12,
            total: 300,
            failed_version: String::new(),
            error: String::new(),
        };
        publish_status(snapshot.clone());
        assert_eq!(status_snapshot(), Some(snapshot));
    }

    const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[derive(Default)]
    struct Fake {
        dir: PathBuf,
        offline: bool,
        skipped: Mutex<String>,
        last_run: Mutex<String>,
        pending: Mutex<(String, String)>,
        saved: Mutex<u32>,
        replies: Mutex<HashMap<String, Result<Vec<u8>, String>>>,
        fetched: Mutex<Vec<String>>,
        download_end: Mutex<Option<(TransferEnd, Vec<u8>)>>,
        started: Mutex<Vec<(PathBuf, Vec<String>)>>,
        can_start: bool,
        opened: Mutex<Vec<String>>,
        check_at_start: bool,
    }

    impl UpdateBackend for Fake {
        fn running_version(&self) -> String {
            "1.0.0".into()
        }
        fn install_kind(&self) -> String {
            "installed".into()
        }
        fn updates_dir(&self) -> PathBuf {
            self.dir.clone()
        }
        fn offline(&self) -> bool {
            self.offline
        }
        fn check_for_updates(&self) -> bool {
            self.check_at_start
        }
        fn feed_url(&self) -> String {
            String::new()
        }
        fn skipped_version(&self) -> String {
            self.skipped.lock().unwrap().clone()
        }
        fn set_skipped_version(&self, version: &str) {
            *self.skipped.lock().unwrap() = version.into();
        }
        fn last_run_version(&self) -> String {
            self.last_run.lock().unwrap().clone()
        }
        fn set_last_run_version(&self, version: &str) {
            *self.last_run.lock().unwrap() = version.into();
        }
        fn pending(&self) -> (String, String) {
            self.pending.lock().unwrap().clone()
        }
        fn set_pending(&self, version: &str, setup: &str) {
            *self.pending.lock().unwrap() = (version.into(), setup.into());
        }
        fn save_now(&self) {
            *self.saved.lock().unwrap() += 1;
        }
        fn fetch(&self, url: &str, _timeout: Duration) -> Result<Vec<u8>, String> {
            self.fetched.lock().unwrap().push(url.into());
            self.replies
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .unwrap_or_else(|| Err("no reply".into()))
        }
        fn download(
            &self,
            _url: &str,
            part: &Path,
            _stall: Duration,
            progress: Progress,
            cancelled: Cancelled,
        ) -> TransferEnd {
            let (end, bytes) = self.download_end.lock().unwrap().clone().unwrap();
            std::fs::write(part, &bytes).unwrap();
            progress(bytes.len() as u64);
            if cancelled() {
                return TransferEnd::Cancelled;
            }
            end
        }
        fn start_detached(&self, program: &Path, args: &[String], _cwd: &Path) -> bool {
            self.started
                .lock()
                .unwrap()
                .push((program.to_path_buf(), args.to_vec()));
            self.can_start
        }
        fn open_url(&self, url: &str) {
            self.opened.lock().unwrap().push(url.into());
        }
    }

    fn quiet() -> Progress {
        Arc::new(|_| {})
    }

    fn never() -> Cancelled {
        Arc::new(|| false)
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gremlin_update_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn release_json(version: &str, size: usize, sha: &str) -> Vec<u8> {
        serde_json::json!({
            "tag_name": format!("R2-{version}"),
            "html_url": "https://github.com/x/y/releases/tag/t",
            "body": format!("## What's new in {version}

### New
- shiny
"),
            "assets": [{
                "name": updater::setup_name(version),
                "browser_download_url": "https://github.com/x/y/releases/download/t/s.exe",
                "size": size,
                "digest": format!("sha256:{sha}"),
            }],
        })
        .to_string()
        .into_bytes()
    }

    fn fake(tag: &str) -> Fake {
        Fake {
            dir: temp_dir(tag),
            can_start: true,
            ..Fake::default()
        }
    }

    fn state() -> UpdateState {
        UpdateState::new("1.0.0".into(), "installed".into())
    }

    fn run(begin: Begin, backend: &Fake) -> Option<CheckOutcome> {
        match begin {
            Begin::Run(job) => Some(job.run(backend)),
            _ => None,
        }
    }

    #[test]
    fn offline_check_fails_at_once_and_goes_nowhere() {
        let backend = Fake {
            offline: true,
            ..fake("offline")
        };
        let mut st = state();
        let Begin::Done(effects) = st.begin_check(&backend, true) else {
            panic!("offline decides at once");
        };
        assert_eq!(st.phase, Phase::Error);
        assert_eq!(st.error, updater::OFFLINE_TEXT);
        assert!(effects.offer, "a manual check says why");
        assert!(backend.fetched.lock().unwrap().is_empty());
        // A start-up check stays quiet.
        let Begin::Done(quiet) = st.begin_check(&backend, false) else {
            panic!();
        };
        assert!(!quiet.offer);
    }

    #[test]
    fn a_newer_release_is_offered_with_its_notes() {
        let backend = fake("offer");
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(release_json("1.0.1", 10, DIGEST)));
        let mut st = state();
        let outcome = run(st.begin_check(&backend, false), &backend).unwrap();
        assert_eq!(st.phase, Phase::Checking);
        let effects = st.finish_check(outcome);
        assert!(effects.offer);
        assert_eq!(st.phase, Phase::Available);
        assert_eq!(st.latest_version(), "1.0.1");
        assert!(st.notes.contains("shiny"), "{}", st.notes);
        assert!(st.can_install());
        // The window only starts one check at a time.
        assert!(matches!(st.begin_check(&backend, true), Begin::Run(_)));
        assert!(matches!(st.begin_check(&backend, true), Begin::Nothing));
    }

    fn list_url() -> String {
        updater::notes_url(&updater::feed_url(""))
    }

    fn list_json(version: &str) -> Vec<u8> {
        serde_json::json!([{
            "tag_name": format!("R2-{version}"),
            "body": format!("## What's new in {version}

### New
- listed
"),
        }])
        .to_string()
        .into_bytes()
    }

    #[test]
    fn notes_from_the_list_are_kept_for_the_session() {
        let backend = fake("cache");
        let mut st = state();
        let bytes = release_json("1.0.1", 10, DIGEST);
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(bytes.clone()));
        backend
            .replies
            .lock()
            .unwrap()
            .insert(list_url(), Ok(list_json("1.0.1")));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        let first = st.notes.clone();
        assert!(first.contains("listed"), "{first}");
        assert_eq!(backend.fetched.lock().unwrap().len(), 2);
        // The same version again: the kept notes show, and the list is not asked for.
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert_eq!(st.notes, first);
        assert_eq!(backend.fetched.lock().unwrap().len(), 3, "only the check");
        // Another version is fetched afresh.
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(release_json("1.0.2", 10, DIGEST)));
        backend
            .replies
            .lock()
            .unwrap()
            .insert(list_url(), Ok(list_json("1.0.2")));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert!(st.notes.contains("listed") && backend.fetched.lock().unwrap().len() == 5);
    }

    /// A state whose found releases go to a list of its own, so tests do not share the process's.
    fn state_with_own_found() -> (UpdateState, &'static FoundReleases) {
        let sink: &'static FoundReleases = Box::leak(Box::new(FoundReleases::new()));
        let mut st = state();
        st.found = sink;
        (st, sink)
    }

    fn dated(version: &str, day: &str) -> serde_json::Value {
        let mut doc: serde_json::Value =
            serde_json::from_slice(&release_json(version, 10, DIGEST)).unwrap();
        doc["published_at"] = serde_json::json!(format!("{day}T09:30:00Z"));
        doc
    }

    #[test]
    fn a_check_keeps_every_newer_release_with_its_date_for_the_whats_new_window() {
        // 01 S203c: the releases the check found (the skipped ones too), newest first, with the
        // date from the data it already fetched (two requests, none of the window's own), and a
        // notice only when the list changes. Fails on the old code: nothing was kept.
        let backend = fake("found");
        let (mut st, sink) = state_with_own_found();
        let calls = Arc::new(Mutex::new(0u32));
        let seen = Arc::clone(&calls);
        sink.on_changed(Arc::new(move || *seen.lock().unwrap() += 1));
        assert!(sink.get().is_empty());
        let list = serde_json::json!([dated("1.0.2", "2026-12-06"), dated("1.0.1", "2026-11-30"),]);
        backend.replies.lock().unwrap().insert(
            updater::feed_url(""),
            Ok(dated("1.0.2", "2026-12-06").to_string().into_bytes()),
        );
        backend
            .replies
            .lock()
            .unwrap()
            .insert(list_url(), Ok(list.to_string().into_bytes()));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        let found = sink.get();
        let shown: Vec<(&str, Option<&str>)> = found
            .iter()
            .map(|f| (f.version.as_str(), f.date.as_deref()))
            .collect();
        assert_eq!(
            shown,
            vec![("1.0.2", Some("2026-12-06")), ("1.0.1", Some("2026-11-30"))]
        );
        assert!(found[0].notes.contains("shiny"), "{}", found[0].notes);
        assert_eq!(backend.fetched.lock().unwrap().len(), 2);
        assert_eq!(*calls.lock().unwrap(), 1);
        // The same version again: the notes are kept, no list is asked for, nothing changes.
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert_eq!(sink.get(), found);
        assert_eq!(*calls.lock().unwrap(), 1, "no notice for no change");
        // A newer release replaces the list and says so.
        backend.replies.lock().unwrap().insert(
            updater::feed_url(""),
            Ok(dated("1.0.3", "2026-12-10").to_string().into_bytes()),
        );
        let list = serde_json::json!([
            dated("1.0.3", "2026-12-10"),
            dated("1.0.2", "2026-12-06"),
            dated("1.0.1", "2026-11-30"),
        ]);
        backend
            .replies
            .lock()
            .unwrap()
            .insert(list_url(), Ok(list.to_string().into_bytes()));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        let versions: Vec<String> = sink.get().into_iter().map(|f| f.version).collect();
        assert_eq!(versions, ["1.0.3", "1.0.2", "1.0.1"]);
        assert_eq!(*calls.lock().unwrap(), 2);
    }

    #[test]
    fn a_check_with_nothing_to_offer_leaves_the_found_releases_alone() {
        // Up to date, or a failed check: the list and its listeners are not touched.
        let backend = fake("found-none");
        let (mut st, sink) = state_with_own_found();
        let calls = Arc::new(Mutex::new(0u32));
        let seen = Arc::clone(&calls);
        sink.on_changed(Arc::new(move || *seen.lock().unwrap() += 1));
        backend.replies.lock().unwrap().insert(
            updater::feed_url(""),
            Ok(dated("1.0.0", "2026-10-01").to_string().into_bytes()),
        );
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert_eq!(st.phase, Phase::UpToDate);
        st.finish_check(CheckOutcome::Failed("no".into()));
        assert!(sink.get().is_empty());
        assert_eq!(*calls.lock().unwrap(), 0);
    }

    #[test]
    fn the_found_releases_are_bounded_and_the_public_names_are_the_contract() {
        let sink = FoundReleases::new();
        let many: Vec<FoundRelease> = (0..MAX_FOUND + 10)
            .map(|n| FoundRelease {
                version: format!("1.0.{n}"),
                date: None,
                notes: String::new(),
            })
            .collect();
        sink.replace(many);
        assert_eq!(sink.get().len(), MAX_FOUND);
        sink.replace(Vec::new());
        assert_eq!(
            sink.get().len(),
            MAX_FOUND,
            "an empty answer keeps the list"
        );
        let _: fn() -> Vec<FoundRelease> = found_releases;
        let _: fn(Box<dyn Fn() + Send + Sync>) = on_found_releases_changed;
    }

    #[test]
    fn the_releases_own_notes_are_not_kept() {
        let backend = fake("ownnotes");
        let mut st = state();
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(release_json("1.0.1", 10, DIGEST)));
        // No list answers: the own notes, and the list is asked for again next time.
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert!(st.notes.contains("shiny"));
        backend
            .replies
            .lock()
            .unwrap()
            .insert(list_url(), Ok(list_json("1.0.1")));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert!(st.notes.contains("listed"), "{}", st.notes);
    }

    #[test]
    fn a_plain_check_after_a_failed_try_again_offers_and_does_not_download() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = b"fixed".to_vec();
        let backend = fake("retrybug");
        let setup = backend.dir.join("Gremlin-Platforms-R2-1.0.1-Setup.exe");
        *backend.pending.lock().unwrap() = ("1.0.1".into(), setup.to_string_lossy().into_owned());
        let mut st = state();
        assert!(matches!(st.startup(&backend), Begin::Done(_)));
        assert_eq!(st.phase, Phase::Failed);
        // Try Again, and its check fails (no reply).
        let outcome = run(st.retry_update(&backend), &backend).unwrap();
        st.finish_check(outcome);
        assert_eq!(st.phase, Phase::Error);
        // A later plain check finds the same version: it is offered, not downloaded.
        backend.replies.lock().unwrap().insert(
            updater::feed_url(""),
            Ok(release_json("1.0.1", bytes.len(), &sha_of(&bytes))),
        );
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        let effects = st.finish_check(outcome);
        assert!(!effects.download, "a plain check never downloads by itself");
        assert!(effects.offer);
        assert_eq!(st.phase, Phase::Available);
    }

    #[test]
    fn a_part_file_that_cannot_be_opened_says_so() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let backend = fake("noopen");
        let mut st = offered(&backend, b"abc", &sha_of(b"abc"));
        // A folder sits where the part file goes.
        let part = backend
            .dir
            .join(updater::setup_name("1.0.1"))
            .with_extension("part");
        std::fs::create_dir_all(&part).unwrap();
        assert!(matches!(
            st.begin_download(&backend),
            DownloadStart::Done(_)
        ));
        assert_eq!(st.phase, Phase::Error);
        assert_eq!(
            st.error,
            format!("The program couldn't write to {}. Check that you can save files there, then try again.", backend.dir.display())
        );
    }

    #[test]
    fn up_to_date_failures_and_skipped_versions() {
        let backend = fake("states");
        let mut st = state();
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(release_json("1.0.0", 10, DIGEST)));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        assert!(!st.finish_check(outcome).offer);
        assert_eq!(st.phase, Phase::UpToDate);

        backend.replies.lock().unwrap().clear();
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        let effects = st.finish_check(outcome);
        assert!(effects.offer);
        assert_eq!(st.phase, Phase::Error);
        assert_eq!(st.error, "Could not reach GitHub: no reply");

        // A start-up check stays quiet about a skipped version; skipping is remembered.
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(release_json("1.0.2", 10, DIGEST)));
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        st.skip_version(&backend);
        assert_eq!(*backend.skipped.lock().unwrap(), "1.0.2");
        let outcome = run(st.begin_check(&backend, false), &backend).unwrap();
        assert!(!st.finish_check(outcome).offer);
        assert_eq!(st.phase, Phase::UpToDate);
    }

    #[test]
    fn a_portable_copy_cannot_install() {
        let backend = fake("portable");
        backend
            .replies
            .lock()
            .unwrap()
            .insert(updater::feed_url(""), Ok(release_json("1.0.1", 10, DIGEST)));
        let mut st = UpdateState::new("1.0.0".into(), "portable".into());
        let outcome = run(st.begin_check(&backend, true), &backend).unwrap();
        st.finish_check(outcome);
        assert_eq!(st.phase, Phase::Available);
        assert!(!st.can_install());
        assert!(matches!(
            st.begin_download(&backend),
            DownloadStart::Nothing
        ));
        st.open_release_page(&backend);
        assert_eq!(
            *backend.opened.lock().unwrap(),
            vec!["https://github.com/x/y/releases/tag/t".to_string()]
        );
    }

    fn offered(backend: &Fake, bytes: &[u8], sha: &str) -> UpdateState {
        let mut st = state();
        backend.replies.lock().unwrap().insert(
            updater::feed_url(""),
            Ok(release_json("1.0.1", bytes.len(), sha)),
        );
        let outcome = run(st.begin_check(backend, true), backend).unwrap();
        st.finish_check(outcome);
        st
    }

    fn sha_of(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn a_verified_download_is_ready_and_installs_on_exit() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let backend = fake("download");
        let bytes = b"installer".to_vec();
        let mut st = offered(&backend, &bytes, &sha_of(&bytes));
        *backend.download_end.lock().unwrap() = Some((TransferEnd::Finished, bytes));
        let DownloadStart::Run(job) = st.begin_download(&backend) else {
            panic!("a download starts");
        };
        assert_eq!(st.phase, Phase::Downloading);
        assert!(matches!(
            st.begin_download(&backend),
            DownloadStart::Nothing
        ));
        let seen = Arc::new(Mutex::new(0u64));
        let sink = Arc::clone(&seen);
        let (end, matches) = job.run(
            &backend,
            Arc::new(move |n| *sink.lock().unwrap() = n),
            never(),
        );
        assert_eq!(*seen.lock().unwrap(), 9);
        st.on_progress(9);
        assert!(st.progress() > 0.99);
        let effects = st.finish_download(&job, &end, matches);
        assert!(effects.install_requested);
        assert_eq!(st.phase, Phase::Ready);
        assert!(job.target.is_file() && !job.part.exists());

        // Nothing installs until the quit asks for it.
        assert!(!start_pending_install(&backend));
        set_install_on_exit(true);
        assert!(start_pending_install(&backend));
        let started = backend.started.lock().unwrap();
        assert_eq!(started[0].0, job.target);
        assert!(started[0].1.contains(&"/LAUNCH=1".to_string()));
        assert!(started[0].1.contains(&format!(
            "/LOG={}",
            job.target.with_extension("log").display()
        )));
        assert_eq!(backend.pending.lock().unwrap().0, "1.0.1");
        assert!(*backend.saved.lock().unwrap() >= 1);
        drop(started);
        // A cancelled quit clears the install.
        set_install_on_exit(false);
        assert!(!start_pending_install(&backend));
        assert!(st.install_again().install_requested);
    }

    #[test]
    fn reset_install_clears_install_on_exit_and_the_verified_download() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut state = install();
            state.ready = Some(PathBuf::from("setup.exe"));
            state.version = "9.9.9".to_string();
        }
        set_install_on_exit(true);
        assert!(install().on_exit);
        reset_install();
        let state = install();
        assert!(!state.on_exit && state.ready.is_none() && state.version.is_empty());
    }

    #[test]
    fn an_installer_that_does_not_start_clears_the_marks() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let backend = Fake {
            can_start: false,
            ..fake("nostart")
        };
        let bytes = b"x".to_vec();
        let mut st = offered(&backend, &bytes, &sha_of(&bytes));
        *backend.download_end.lock().unwrap() = Some((TransferEnd::Finished, bytes));
        let DownloadStart::Run(job) = st.begin_download(&backend) else {
            panic!();
        };
        let (end, matches) = job.run(&backend, quiet(), never());
        st.finish_download(&job, &end, matches);
        set_install_on_exit(true);
        assert!(!start_pending_install(&backend));
        assert_eq!(
            *backend.pending.lock().unwrap(),
            (String::new(), String::new())
        );
        set_install_on_exit(false);
    }

    #[test]
    fn a_bad_checksum_or_a_cancel_deletes_the_part_file() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let backend = fake("badsum");
        let mut st = offered(&backend, b"abc", &sha_of(b"abc"));
        *backend.download_end.lock().unwrap() = Some((TransferEnd::Finished, b"abd".to_vec()));
        let DownloadStart::Run(job) = st.begin_download(&backend) else {
            panic!();
        };
        let (end, matches) = job.run(&backend, quiet(), never());
        assert!(!matches);
        let effects = st.finish_download(&job, &end, matches);
        assert_eq!(st.phase, Phase::Error);
        assert!(st.error.contains("does not match the checksum"));
        assert!(effects.offer, "the check was manual");
        assert!(!job.part.exists() && !job.target.exists());

        // Cancel: the transfer checks `cancelled`; back to available.
        let mut st = offered(&backend, b"abc", &sha_of(b"abc"));
        let DownloadStart::Run(job) = st.begin_download(&backend) else {
            panic!();
        };
        let (end, matches) = job.run(&backend, quiet(), Arc::new(|| true));
        assert_eq!(end, TransferEnd::Cancelled);
        st.finish_download(&job, &end, matches);
        assert_eq!(st.phase, Phase::Available);
        assert!(!job.part.exists());
        // A write error says so.
        let mut st = offered(&backend, b"abc", &sha_of(b"abc"));
        let DownloadStart::Run(job) = st.begin_download(&backend) else {
            panic!();
        };
        st.finish_download(
            &job,
            &TransferEnd::WriteError("the disk may be full".into()),
            false,
        );
        assert!(
            st.error.contains("the disk may be full") && st.error.contains("Nothing was installed")
        );
    }

    #[test]
    fn a_verified_file_already_there_is_reused() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let backend = fake("reuse");
        let bytes = b"already here".to_vec();
        let mut st = offered(&backend, &bytes, &sha_of(&bytes));
        std::fs::write(backend.dir.join(updater::setup_name("1.0.1")), &bytes).unwrap();
        let DownloadStart::Done(effects) = st.begin_download(&backend) else {
            panic!("no download needed");
        };
        assert!(effects.install_requested);
        assert_eq!(st.phase, Phase::Ready);
        set_install_on_exit(false);
    }

    #[test]
    fn a_failed_update_is_noted_once_and_try_again_installs_that_version() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let backend = fake("failed");
        let setup = backend.dir.join("Gremlin-Platforms-R2-1.0.1-Setup.exe");
        *backend.pending.lock().unwrap() = ("1.0.1".into(), setup.to_string_lossy().into_owned());
        let mut st = state();
        let Begin::Done(effects) = st.startup(&backend) else {
            panic!("the failed update decides at once");
        };
        assert!(effects.offer);
        assert_eq!(st.phase, Phase::Failed);
        assert_eq!(st.failed_version, "1.0.1");
        assert_eq!(PathBuf::from(&st.failed_log), setup.with_extension("log"));
        assert_eq!(
            *backend.pending.lock().unwrap(),
            (String::new(), String::new())
        );

        // Try Again: a manual check, then the download starts without asking.
        let bytes = b"fixed".to_vec();
        backend.replies.lock().unwrap().insert(
            updater::feed_url(""),
            Ok(release_json("1.0.1", bytes.len(), &sha_of(&bytes))),
        );
        let outcome = run(st.retry_update(&backend), &backend).unwrap();
        let effects = st.finish_check(outcome);
        assert!(effects.download && !effects.offer);
        // Not failed any more: Try Again does nothing outside the failed state.
        assert!(matches!(st.retry_update(&backend), Begin::Nothing));
    }

    #[test]
    fn a_pending_version_that_is_not_newer_is_not_a_failure() {
        let backend = fake("notnewer");
        *backend.pending.lock().unwrap() = ("1.0.0".into(), String::new());
        let mut st = state();
        assert!(matches!(st.startup(&backend), Begin::Nothing));
        assert_eq!(st.phase, Phase::Idle);
        assert_eq!(
            *backend.pending.lock().unwrap(),
            (String::new(), String::new())
        );
    }

    #[test]
    fn startup_cleans_old_installers_once_and_checks_only_when_wanted() {
        let backend = Fake {
            check_at_start: true,
            ..fake("cleanup")
        };
        std::fs::write(backend.dir.join("old-Setup.exe"), b"x").unwrap();
        std::fs::write(backend.dir.join("old-Setup.log"), b"log").unwrap();
        *backend.last_run.lock().unwrap() = "0.0.1".into();
        let mut st = state();
        assert!(matches!(st.startup(&backend), Begin::Run(_)));
        assert!(!backend.dir.join("old-Setup.exe").exists());
        assert!(backend.dir.join("old-Setup.log").exists());
        assert_eq!(*backend.last_run.lock().unwrap(), "1.0.0");

        // A first run is not an update; nothing is deleted.
        std::fs::write(backend.dir.join("keep-Setup.exe"), b"x").unwrap();
        *backend.last_run.lock().unwrap() = String::new();
        let quiet = Fake {
            check_at_start: false,
            dir: backend.dir.clone(),
            ..Fake::default()
        };
        *quiet.last_run.lock().unwrap() = String::new();
        let mut st = state();
        assert!(matches!(st.startup(&quiet), Begin::Nothing));
        assert!(backend.dir.join("keep-Setup.exe").exists());
        assert_eq!(*quiet.last_run.lock().unwrap(), "1.0.0");
    }
}
