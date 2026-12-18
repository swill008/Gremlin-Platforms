// SPDX-License-Identifier: GPL-3.0-only

//! The one owner of every downloaded voice file (Voice Settings; contract section 8.2,
//! spec page 09 S183-S185). Piper and Kokoro voices and the neural runtime all come through
//! here; nothing else in the program downloads, hashes or unpacks them.
//!
//! Files live in `<root>\<part id>\` (root = `<data folder>\voices`). A part is fetched into
//! `<root>\download\<name>.part`, checked against its pinned size and SHA-256, put together in
//! `<part folder>.new` (a .tar.bz2 is unpacked there, nothing outside it can be written) and
//! only then renamed into place after a `.ready.json` marker is written. A cancelled or failed
//! part leaves no `.part` file and no `.new` folder; parts that were completed before it stay
//! (each is whole and checked). A part with no pinned size or checksum is refused before
//! anything is fetched.
//!
//! The transport is the [`Fetch`] seam: the program passes its `HttpClient` (proxies, offline
//! flag, redirects), tests pass a fake, so no test touches a network.
//!
//! Threads: one program thread "voice download" per running manifest; every wait is the
//! transport's own stall timeout, and [`VoiceDownloads::cancel`] only sets a flag.

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::threads;
use gremlin_core::updater::TransferEnd;
use gremlin_core::voice::{Part, Payload, VoiceManifest};
use sha2::{Digest, Sha256};

use crate::http::HttpClient;

/// No data for this long ends a transfer (contract 8.2).
const STALL: Duration = Duration::from_secs(30);
/// Progress events are sent after this many new bytes (and at the end of each part).
const PROGRESS_STEP: u64 = 256 * 1024;
const BUFFER: usize = 64 * 1024;
/// More than this unpacked from one archive is refused (a broken or hostile archive).
const MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;
const READY_FILE: &str = ".ready.json";
const DOWNLOAD_DIR: &str = "download";
const ALREADY_RUNNING: &str = "A download is already running.";

/// How one file is fetched: the program's `HttpClient`, or a fake in tests.
pub trait Fetch: Send + Sync {
    /// Into the file `part`; `progress(bytes so far)` after each chunk; ends when
    /// `cancelled()` turns true or after `stall` without data.
    fn download(
        &self,
        url: &str,
        part: &Path,
        stall: Duration,
        progress: &dyn Fn(u64),
        cancelled: &dyn Fn() -> bool,
    ) -> TransferEnd;
}

impl Fetch for HttpClient {
    fn download(
        &self,
        url: &str,
        part: &Path,
        stall: Duration,
        progress: &dyn Fn(u64),
        cancelled: &dyn Fn() -> bool,
    ) -> TransferEnd {
        HttpClient::download(self, url, part, stall, progress, cancelled)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DownloadEvent {
    Progress { done: u64, total: u64 },
    Finished,
    Cancelled,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanItem {
    pub part_id: String,
    pub host: String,
    pub size: u64,
    pub licence: String,
}

/// What a download would fetch. `refused` names the first part that cannot be fetched.
#[derive(Clone, Debug, PartialEq)]
pub struct DownloadPlan {
    pub items: Vec<PlanItem>,
    pub total: u64,
    pub refused: Option<String>,
}

/// Why one part ended early.
enum PartEnd {
    Cancelled,
    Failed(String),
}

/// One owner for every voice file (Piper and Kokoro). Files live in `<data folder>\voices\`.
pub struct VoiceDownloads {
    root: PathBuf,
    fetch: Arc<dyn Fetch>,
    running: AtomicBool,
    cancel: AtomicBool,
}

/// Clears the running flag when the worker ends, even on a panic.
struct RunGuard(Arc<VoiceDownloads>);

impl Drop for RunGuard {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::SeqCst);
    }
}

impl VoiceDownloads {
    /// `root` = `<data>\voices`.
    pub fn new(root: PathBuf, http: HttpClient) -> Arc<Self> {
        Self::with_fetch(root, Arc::new(http))
    }

    /// The same with another transport (tests).
    pub fn with_fetch(root: PathBuf, fetch: Arc<dyn Fetch>) -> Arc<Self> {
        Arc::new(Self {
            root,
            fetch,
            running: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        })
    }

    /// `<root>\<part.id with \>`.
    pub fn part_dir(&self, part: &Part) -> PathBuf {
        let mut dir = self.root.clone();
        dir.extend(part.id.split('/'));
        dir
    }

    /// Ready = the folder's `.ready.json` names this part's sha256 and size, and its files are
    /// there (no re-hash).
    pub fn is_ready(&self, part: &Part) -> bool {
        if part.sha256.is_empty() {
            return false;
        }
        let dir = self.part_dir(part);
        let Ok(text) = fs::read_to_string(dir.join(READY_FILE)) else {
            return false;
        };
        let Ok(marker) = serde_json::from_str::<serde_json::Value>(&text) else {
            return false;
        };
        let named = marker["sha256"].as_str() == Some(part.sha256)
            && marker["size"].as_u64() == Some(part.size);
        named
            && match part.payload {
                Payload::File => dir.join(part.name).is_file(),
                Payload::TarBz2 { expect, .. } => expect.iter().all(|e| dir.join(e).exists()),
            }
    }

    /// Bytes of the manifest's parts that are not on the PC.
    pub fn missing_bytes(&self, manifest: &VoiceManifest) -> u64 {
        manifest
            .parts
            .iter()
            .copied()
            .filter(|p| !self.is_ready(p))
            .map(|p| p.size)
            .sum()
    }

    /// What a download of this manifest would fetch (parts already ready are left out).
    pub fn plan(&self, manifest: &VoiceManifest) -> DownloadPlan {
        let mut items = Vec::new();
        let mut refused = None;
        for part in manifest.parts.iter().copied() {
            if self.is_ready(part) {
                continue;
            }
            if refused.is_none() {
                refused = refusal(part);
            }
            items.push(PlanItem {
                part_id: part.id.to_owned(),
                host: VoiceManifest::host(part).to_owned(),
                size: part.size,
                licence: part.licence.to_owned(),
            });
        }
        let total = items.iter().map(|i| i.size).sum();
        DownloadPlan {
            items,
            total,
            refused,
        }
    }

    /// Starts the download on a program thread ("voice download"); one at a time. `Err` when a
    /// download is running, when a part is not pinned (nothing is fetched), or when the thread
    /// cannot start. Events come from that thread; the last one is `Finished`, `Cancelled` or
    /// `Failed`, and a new download can start as soon as it arrives.
    pub fn start(
        self: &Arc<Self>,
        manifest: VoiceManifest,
        events: Arc<dyn Fn(DownloadEvent) + Send + Sync>,
    ) -> Result<(), String> {
        if let Some(reason) = self.plan(&manifest).refused {
            return Err(reason);
        }
        if self
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(ALREADY_RUNNING.to_owned());
        }
        self.cancel.store(false, Ordering::SeqCst);
        let worker = Arc::clone(self);
        let stopper = Arc::clone(self);
        threads::start(
            "voice download",
            move || worker.work(&manifest, &events),
            Some(Box::new(move || stopper.cancel())),
        )
        .map(|_| ())
        .map_err(|e| {
            self.running.store(false, Ordering::SeqCst);
            e.to_string()
        })
    }

    /// Asks the running download to stop; returns at once.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Deletes these parts' folders (refused while a download runs, or while a phrase of that
    /// engine is being made: the caller stops speech first). Folders left empty are removed.
    pub fn remove(&self, parts: &[&'static Part]) -> Result<(), String> {
        if self.is_running() {
            return Err(ALREADY_RUNNING.to_owned());
        }
        let mut errors = Vec::new();
        for part in parts {
            let dir = self.part_dir(part);
            for target in [new_dir(&dir), dir.clone()] {
                match fs::remove_dir_all(&target) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => errors.push(format!("{}: {e}", part.id)),
                }
            }
            self.prune_empty_parents(&dir);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    // ---- the worker -------------------------------------------------------------------

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// The thread's body: runs the manifest, frees the running flag, then sends the last event.
    fn work(
        self: &Arc<Self>,
        manifest: &VoiceManifest,
        events: &Arc<dyn Fn(DownloadEvent) + Send + Sync>,
    ) {
        let guard = RunGuard(Arc::clone(self));
        let end = panic::catch_unwind(AssertUnwindSafe(|| self.run(manifest, &**events)))
            .unwrap_or_else(|_| {
                self.remove_download_dir();
                DownloadEvent::Failed("The download stopped unexpectedly. Try again.".to_owned())
            });
        drop(guard);
        (**events)(end);
    }

    /// Fetches every part that is not ready; returns the last event.
    fn run(&self, manifest: &VoiceManifest, events: &dyn Fn(DownloadEvent)) -> DownloadEvent {
        let todo: Vec<&Part> = manifest
            .parts
            .iter()
            .copied()
            .filter(|p| !self.is_ready(p))
            .collect();
        let total: u64 = todo.iter().map(|p| p.size).sum();
        let last = Cell::new(0_u64);
        let report = |done: u64, force: bool| {
            let done = done.min(total);
            if total > 0
                && (force || done == total || done.saturating_sub(last.get()) >= PROGRESS_STEP)
            {
                last.set(done);
                events(DownloadEvent::Progress { done, total });
            }
        };
        report(0, true);
        let mut base = 0_u64;
        let mut end = DownloadEvent::Finished;
        for part in todo {
            if self.is_cancelled() {
                end = DownloadEvent::Cancelled;
                break;
            }
            match self.fetch_part(part, base, &report) {
                Ok(()) => base += part.size,
                Err(stop) => {
                    self.discard(part);
                    end = match stop {
                        PartEnd::Cancelled => DownloadEvent::Cancelled,
                        PartEnd::Failed(text) => DownloadEvent::Failed(text),
                    };
                    break;
                }
            }
        }
        self.remove_download_dir();
        end
    }

    fn fetch_part(
        &self,
        part: &Part,
        base: u64,
        report: &dyn Fn(u64, bool),
    ) -> Result<(), PartEnd> {
        let folder = self.root.join(DOWNLOAD_DIR);
        fs::create_dir_all(&folder)
            .map_err(io_fail(part, "the program can't make the download folder"))?;
        let file = folder.join(format!("{}.part", part.name));
        let _ = fs::remove_file(&file);
        let end = self.fetch.download(
            part.url,
            &file,
            STALL,
            &|got| report(base + got, false),
            &|| self.is_cancelled(),
        );
        match end {
            TransferEnd::Finished => {}
            TransferEnd::Cancelled => return Err(PartEnd::Cancelled),
            TransferEnd::NetworkError(text) | TransferEnd::WriteError(text) => {
                return Err(PartEnd::Failed(format!("{}: {text}", part.name)));
            }
        }
        self.verify(&file, part)?;
        self.install(&file, part)?;
        report(base + part.size, true);
        Ok(())
    }

    /// Size and SHA-256 of the fetched file against the pins.
    fn verify(&self, file: &Path, part: &Part) -> Result<(), PartEnd> {
        let mismatch = || {
            PartEnd::Failed(format!(
                "{}: the checksum doesn't match, so it was refused",
                part.name
            ))
        };
        let mut reader =
            File::open(file).map_err(io_fail(part, "the program can't read the download"))?;
        let mut hasher = Sha256::new();
        let mut size = 0_u64;
        let mut buf = vec![0_u8; BUFFER];
        loop {
            if self.is_cancelled() {
                return Err(PartEnd::Cancelled);
            }
            let n = reader
                .read(&mut buf)
                .map_err(io_fail(part, "the program can't read the download"))?;
            if n == 0 {
                break;
            }
            size += n as u64;
            hasher.update(&buf[..n]);
        }
        if size != part.size || hex(&hasher.finalize()) != part.sha256.to_ascii_lowercase() {
            return Err(mismatch());
        }
        Ok(())
    }

    /// Builds `<part folder>.new` from the checked file and renames it into place.
    fn install(&self, file: &Path, part: &Part) -> Result<(), PartEnd> {
        let dir = self.part_dir(part);
        let new = new_dir(&dir);
        let _ = fs::remove_dir_all(&new);
        fs::create_dir_all(&new).map_err(io_fail(part, "the program can't make the folder"))?;
        match part.payload {
            Payload::File => {
                fs::rename(file, new.join(part.name))
                    .map_err(io_fail(part, "the program can't keep the download"))?;
            }
            Payload::TarBz2 { strip, expect } => {
                self.unpack(file, &new, strip, part)?;
                for wanted in expect {
                    if !new.join(wanted).exists() {
                        return Err(PartEnd::Failed(format!(
                            "{}: archive is missing {wanted}; refused",
                            part.name
                        )));
                    }
                }
            }
        }
        let marker = serde_json::json!({ "sha256": part.sha256, "size": part.size });
        fs::write(new.join(READY_FILE), marker.to_string())
            .map_err(io_fail(part, "the program can't write the marker"))?;
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(io_fail(part, "the program can't replace the old folder"))?;
        }
        fs::rename(&new, &dir).map_err(io_fail(
            part,
            "the program can't move the folder into place",
        ))?;
        let _ = fs::remove_file(file);
        Ok(())
    }

    /// Unpacks a .tar.bz2 into `dest`, dropping the `strip` top folder. Only files and folders
    /// are made; any path outside `dest`, link or device entry refuses the whole archive.
    fn unpack(&self, archive: &Path, dest: &Path, strip: &str, part: &Part) -> Result<(), PartEnd> {
        let broken = |e: io::Error| {
            PartEnd::Failed(format!("{}: the program can't unpack it: {e}", part.name))
        };
        let file = File::open(archive).map_err(broken)?;
        let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(BufReader::new(file)));
        let mut written = 0_u64;
        for entry in tar.entries().map_err(broken)? {
            if self.is_cancelled() {
                return Err(PartEnd::Cancelled);
            }
            let mut entry = entry.map_err(broken)?;
            let kind = entry.header().entry_type();
            if kind == tar::EntryType::XGlobalHeader {
                continue;
            }
            let path = entry.path().map_err(broken)?.into_owned();
            let unsafe_entry = || {
                PartEnd::Failed(format!(
                    "{}: unsafe archive entry '{}'; refused",
                    part.name,
                    path.display()
                ))
            };
            if !(kind.is_file() || kind.is_dir()) {
                return Err(unsafe_entry());
            }
            let Some(relative) = relative_path(&path, strip).ok_or_else(unsafe_entry)? else {
                continue;
            };
            let target = dest.join(relative);
            if kind.is_dir() {
                fs::create_dir_all(&target).map_err(broken)?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(broken)?;
            }
            let mut out = File::create(&target).map_err(broken)?;
            self.copy_entry(&mut entry, &mut out, &mut written, part)?;
        }
        Ok(())
    }

    fn copy_entry(
        &self,
        from: &mut dyn Read,
        to: &mut File,
        written: &mut u64,
        part: &Part,
    ) -> Result<(), PartEnd> {
        let mut buf = vec![0_u8; BUFFER];
        loop {
            if self.is_cancelled() {
                return Err(PartEnd::Cancelled);
            }
            let n = from
                .read(&mut buf)
                .map_err(io_fail(part, "the program can't unpack it"))?;
            if n == 0 {
                return Ok(());
            }
            *written += n as u64;
            if *written > MAX_UNPACKED {
                return Err(PartEnd::Failed(format!(
                    "{}: archive unpacks to more than the allowed size; refused",
                    part.name
                )));
            }
            to.write_all(&buf[..n])
                .map_err(io_fail(part, "the program can't write the unpacked file"))?;
        }
    }

    /// A part that did not finish leaves nothing: no `.part` file, no `.new` folder.
    fn discard(&self, part: &Part) {
        let _ = fs::remove_file(
            self.root
                .join(DOWNLOAD_DIR)
                .join(format!("{}.part", part.name)),
        );
        let _ = fs::remove_dir_all(new_dir(&self.part_dir(part)));
    }

    fn remove_download_dir(&self) {
        let _ = fs::remove_dir_all(self.root.join(DOWNLOAD_DIR));
    }

    /// Removes folders emptied by a removal, up to (not including) the root.
    fn prune_empty_parents(&self, dir: &Path) {
        let mut current = dir.parent();
        while let Some(parent) = current {
            if parent == self.root || !parent.starts_with(&self.root) {
                break;
            }
            if fs::remove_dir(parent).is_err() {
                break;
            }
            current = parent.parent();
        }
    }
}

/// Why a part cannot be fetched at all (checked before anything is fetched).
fn refusal(part: &Part) -> Option<String> {
    if part.size == 0 || part.sha256.is_empty() {
        return Some(format!("{}: not available yet", part.id));
    }
    let https = part
        .url
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("https://"));
    if !https {
        return Some(format!(
            "{}: the address isn't https, so it was refused",
            part.id
        ));
    }
    if !plain_name(part.name) || !part.id.split('/').all(plain_name) {
        return Some(format!("{}: unsafe file name; refused", part.id));
    }
    None
}

/// A file or folder name that cannot leave its folder.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':'])
}

/// The archive path below the part folder: `None` outside it or unsafe, `Some(None)` for the
/// stripped top folder itself.
fn relative_path(path: &Path, strip: &str) -> Option<Option<PathBuf>> {
    let mut names: Vec<OsString> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(name) => {
                if name.to_string_lossy().contains(':') {
                    return None;
                }
                names.push(name.to_owned());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if !strip.is_empty() {
        if names.first().map(OsString::as_os_str) != Some(OsStr::new(strip)) {
            return None;
        }
        names.remove(0);
    }
    if names.is_empty() {
        return Some(None);
    }
    Some(Some(names.iter().collect()))
}

fn new_dir(dir: &Path) -> PathBuf {
    let mut text = dir.as_os_str().to_owned();
    text.push(".new");
    PathBuf::from(text)
}

fn io_fail<'a>(part: &'a Part, what: &'a str) -> impl Fn(io::Error) -> PartEnd + 'a {
    move |e| PartEnd::Failed(format!("{}: {what}: {e}", part.name))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
