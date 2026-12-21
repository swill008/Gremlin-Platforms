// SPDX-License-Identifier: GPL-3.0-only

//! Finding, checking and installing a newer release: the decisions only.
//!
//! Port of `gremlin/updater.py` (release parsing, version compare, install
//! kind, SHA-256 check, setup arguments, feed URL rules) and the decision part
//! of `gremlin/ui/update_model.py` (check, release notes list, download result,
//! pending install, failed-update note). The network fetch, the download and
//! starting the installer are traits ([`ReleaseFetcher`], [`SetupRunner`],
//! [`PendingStore`], [`DirLister`]); this module opens no socket and starts no
//! process, so tests use fakes. Rendering the notes as HTML is the ui crate's
//! (`notes.rs`); the Update window's state and the session notes cache are the
//! UI's.
//!
//! Left out on purpose: the "source" install kind (the Rust program has no
//! running-from-source form; only installed and portable (zip) are kept). The Python code has
//! no check-interval setting: it checks once at start-up when
//! `check-for-updates` is on ([`check_at_startup`]), and on request.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::data_folder::DataFolders;

pub const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/swill008/Gremlin-Platforms/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/swill008/Gremlin-Platforms/releases";
/// Every release with its notes, newest first: one request covers the versions
/// between this copy and the latest.
pub const RELEASES_LIST_URL: &str =
    "https://api.github.com/repos/swill008/Gremlin-Platforms/releases?per_page=30";

/// update_model.py:31, :32, :35.
pub const CHECK_TIMEOUT: Duration = Duration::from_millis(10_000);
pub const DOWNLOAD_STALL: Duration = Duration::from_millis(30_000);
pub const NOTES_WAIT: Duration = Duration::from_millis(5_000);

/// Shown when GREMLIN_OFFLINE is set (update_model.py:202).
pub const OFFLINE_TEXT: &str = "Offline: the update check is turned off here.";
const NO_VERSION_TEXT: &str = "GitHub didn't report a release version.";

/// How this copy was installed. Python also has SOURCE; not ported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    /// The installer left its uninstaller next to the program.
    Installed,
    /// Unpacked from the zip: only told about the release.
    Portable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub page_url: String,
    pub setup: Option<Asset>,
    /// The release notes as GitHub has them (Markdown), or "".
    pub notes: String,
    /// The day GitHub published it, "YYYY-MM-DD" (`published_at`), when it says one.
    pub date: Option<String>,
}

/// A release newer than the running version that an update check found (01 S203c): what the
/// What's New window shows at the top of its list. Read from the data the check already
/// fetched; no request of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundRelease {
    pub version: String,
    /// "YYYY-MM-DD" from the release's `published_at`, when it says one.
    pub date: Option<String>,
    /// The release body (Markdown), or "".
    pub notes: String,
}

/// updater.py:57.
pub fn setup_name(version: &str) -> String {
    format!("Gremlin-Platforms-R2-{version}-Setup.exe")
}

// --- small Python-compatible helpers ---------------------------------------

/// Python truthiness of a JSON value (`doc.get("draft")` in an `if`).
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_none_or(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `str(doc.get(key) or "")` for the keys whose value must be text to be of
/// any use (a non-text value can never be an https URL, a digest with a colon
/// or a tag ending in X.Y.Z).
fn text(doc: &Value, key: &str) -> String {
    match doc.get(key) {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// The day of a release's `published_at` ("2026-12-06T10:11:12Z" gives "2026-12-06"); None when
/// it is missing or does not start with a date.
fn release_date(doc: &Value) -> Option<String> {
    let stamp = text(doc, "published_at");
    let day = stamp.get(..10)?;
    let shape_ok = day.bytes().enumerate().all(|(i, c)| match i {
        4 | 7 => c == b'-',
        _ => c.is_ascii_digit(),
    });
    let month: u32 = day.get(5..7)?.parse().ok()?;
    let date: u32 = day.get(8..10)?.parse().ok()?;
    (shape_ok && (1..=12).contains(&month) && (1..=31).contains(&date)).then(|| day.to_owned())
}

/// Python `int(x)` on a JSON value; None where Python raises.
fn py_int(value: Option<&Value>) -> Option<i128> {
    match value? {
        Value::Bool(b) => Some(i128::from(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(i128::from(i))
            } else if let Some(u) = n.as_u64() {
                Some(i128::from(u))
            } else {
                let f = n.as_f64()?;
                f.is_finite().then_some(f.trunc() as i128)
            }
        }
        Value::String(s) => parse_py_int(s),
        _ => None,
    }
}

/// Python `int(str)`: surrounding whitespace, one sign, ASCII digits.
fn parse_py_int(s: &str) -> Option<i128> {
    let s = s.trim();
    let (negative, digits) = match s.as_bytes().first()? {
        b'+' => (false, &s[1..]),
        b'-' => (true, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: i128 = digits.parse().ok()?;
    Some(if negative { -value } else { value })
}

// --- URLs -------------------------------------------------------------------

/// What Python's `urlparse` gives for scheme and hostname (lowercased); the
/// hostname is None when there is none.
fn scheme_and_host(url: &str) -> (String, Option<String>) {
    // urlsplit drops leading control characters and spaces, and tabs and
    // line breaks anywhere.
    let cleaned: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let mut rest = cleaned.as_str();
    let mut scheme = String::new();
    if let Some(i) = rest.find(':') {
        let head = &rest[..i];
        let mut chars = head.chars();
        let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
        if first_ok
            && head
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            scheme = head.to_ascii_lowercase();
            rest = &rest[i + 1..];
        }
    }
    let Some(after) = rest.strip_prefix("//") else {
        return (scheme, None);
    };
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let netloc = &after[..end];
    let hostport = netloc.rsplit_once('@').map_or(netloc, |(_, h)| h);
    let host = if let Some(inner) = hostport.strip_prefix('[') {
        inner.split(']').next().unwrap_or("")
    } else {
        hostport.split(':').next().unwrap_or("")
    };
    let host = (!host.is_empty()).then(|| host.to_ascii_lowercase());
    (scheme, host)
}

/// https anywhere, or http on this machine (a local test server). updater.py:208.
pub fn allowed_url(url: &str) -> bool {
    let (scheme, host) = scheme_and_host(url);
    if scheme == "https" {
        return host.is_some();
    }
    scheme == "http" && matches!(host.as_deref(), Some("localhost" | "127.0.0.1"))
}

/// The release feed: the hidden update-feed-url setting when it is allowed
/// (used for testing), otherwise GitHub. updater.py:216.
pub fn feed_url(configured: &str) -> String {
    let url = configured.trim();
    if !url.is_empty() && allowed_url(url) {
        url.to_string()
    } else {
        LATEST_RELEASE_URL.to_string()
    }
}

/// The releases list next to a "latest release" feed; "" when the feed is not
/// one (then only the latest release's own notes are shown). updater.py:138.
pub fn notes_url(feed: &str) -> String {
    if feed == LATEST_RELEASE_URL {
        return RELEASES_LIST_URL.to_string();
    }
    if let Some(base) = feed.strip_suffix("/latest") {
        if feed.ends_with("/releases/latest") && allowed_url(feed) {
            return format!("{base}?per_page=30");
        }
    }
    String::new()
}

// --- versions ---------------------------------------------------------------

/// The X.Y.Z at the end of a release tag (util.version_from_tag, util.py:1087).
pub fn version_from_tag(tag: &str) -> Option<String> {
    let tag = tag.trim();
    let b = tag.as_bytes();
    // Three dotted digit runs ending the text; the leftmost start wins, which
    // is the start of the maximal first run.
    let mut end = b.len();
    let mut starts = [0usize; 3];
    for slot in (0..3).rev() {
        let mut i = end;
        while i > 0 && b[i - 1].is_ascii_digit() {
            i -= 1;
        }
        if i == end {
            return None;
        }
        starts[slot] = i;
        if slot > 0 {
            if i == 0 || b[i - 1] != b'.' {
                return None;
            }
            end = i - 1;
        }
    }
    Some(tag[starts[0]..].to_string())
}

/// `tuple(int(part) for part in value.split("."))`; None when a part is not an
/// integer.
pub fn version_tuple(value: &str) -> Option<Vec<i128>> {
    value.split('.').map(parse_py_int).collect()
}

/// updater.py:156. Tuples of different length compare as Python tuples do
/// ("1.0.0" is newer than "1.0").
pub fn is_newer(latest: &str, running: &str) -> bool {
    match (version_tuple(latest), version_tuple(running)) {
        (Some(l), Some(r)) => l > r,
        _ => false,
    }
}

/// True when the user should be asked about this release: a start-up check
/// stays quiet about a skipped version; a check the user asked for always
/// reports a newer one. updater.py:162.
pub fn should_offer(latest: &str, running: &str, skipped: &str, manual: bool) -> bool {
    is_newer(latest, running) && (manual || latest != skipped)
}

/// Start-up checks happen only when `check-for-updates` is on
/// (update_model.py:190); there is no interval setting.
pub fn check_at_startup(check_for_updates: bool) -> bool {
    check_for_updates
}

// --- release JSON -----------------------------------------------------------

fn parse_asset(doc: &Value) -> Option<Asset> {
    let digest = text(doc, "digest");
    let (algorithm, value) = digest.split_once(':').unwrap_or((digest.as_str(), ""));
    if !algorithm.eq_ignore_ascii_case("sha256")
        || value.len() != 64
        || !value.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let url = text(doc, "browser_download_url");
    if !allowed_url(&url) {
        return None;
    }
    let size = py_int(doc.get("size"))?;
    if size <= 0 {
        return None;
    }
    Some(Asset {
        name: text(doc, "name"),
        url,
        size: u64::try_from(size).unwrap_or(u64::MAX),
        sha256: value.to_ascii_lowercase(),
    })
}

/// The release described by a GitHub "latest release" reply. None when the tag
/// has no X.Y.Z version. `setup` is None when the installer is missing or
/// GitHub gave no usable size, https URL or SHA-256 digest for it, so nothing
/// unverified is ever downloaded. updater.py:78.
pub fn parse_release(doc: &Value) -> Option<Release> {
    if !doc.is_object() {
        return None;
    }
    let version = version_from_tag(&text(doc, "tag_name"))?;
    let wanted = setup_name(&version);
    let setup = doc
        .get("assets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|e| e.is_object() && e.get("name").and_then(Value::as_str) == Some(wanted.as_str()))
        .and_then(parse_asset);
    let mut page_url = text(doc, "html_url");
    // Opened in the browser from the Update window: https only.
    if scheme_and_host(&page_url).0 != "https" {
        page_url = RELEASES_PAGE_URL.to_string();
    }
    Some(Release {
        version,
        page_url,
        setup,
        notes: text(doc, "body"),
        date: release_date(doc),
    })
}

/// `json.loads` then [`parse_release`]; None for bytes that are not JSON.
pub fn parse_release_bytes(bytes: &[u8]) -> Option<Release> {
    parse_release(&serde_json::from_slice::<Value>(bytes).ok()?)
}

/// Each published release newer than `running` and no newer than `latest`, newest first, with
/// its date and notes, from a GitHub releases list reply. Drafts and pre-releases are left
/// out. updater.py:103.
pub fn newer_releases(docs: &Value, running: &str, latest: &str) -> Vec<FoundRelease> {
    let Some(list) = docs.as_array() else {
        return Vec::new();
    };
    let mut found: Vec<FoundRelease> = Vec::new();
    for doc in list {
        if !doc.is_object() || truthy(doc.get("draft")) || truthy(doc.get("prerelease")) {
            continue;
        }
        let Some(version) = version_from_tag(&text(doc, "tag_name")) else {
            continue;
        };
        if !is_newer(&version, running) || is_newer(&version, latest) {
            continue;
        }
        if found.iter().any(|r| r.version == version) {
            continue; // dict.setdefault: the first one wins
        }
        found.push(FoundRelease {
            version,
            date: release_date(doc),
            notes: text(doc, "body"),
        });
    }
    found.sort_by(|a, b| {
        version_tuple(&b.version)
            .unwrap_or_default()
            .cmp(&version_tuple(&a.version).unwrap_or_default())
    });
    found
}

// --- install kind, checksum, installer arguments ----------------------------

/// Lists the file names in a folder (a fake in tests).
pub trait DirLister {
    fn file_names(&self, dir: &Path) -> Vec<String>;
}

/// The real folder listing.
pub struct StdDirLister;

impl DirLister for StdDirLister {
    fn file_names(&self, dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The installer leaves its uninstaller (`unins*.exe`) next to the program; a
/// portable copy has none. Windows file names compare without case.
/// updater.py:173 (minus the source kind).
pub fn install_kind(lister: &dyn DirLister, exe_dir: &Path) -> InstallKind {
    let found = lister.file_names(exe_dir).iter().any(|n| {
        let n = n.to_ascii_lowercase();
        n.starts_with("unins") && n.ends_with(".exe")
    });
    if found {
        InstallKind::Installed
    } else {
        InstallKind::Portable
    }
}

/// The byte count and lower-case SHA-256 of everything `reader` gives (streamed, 1 MiB at a time).
pub fn reader_digest(mut reader: impl std::io::Read) -> std::io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
    }
    Ok((total, hex::encode(hasher.finalize())))
}

/// True when the bytes read have exactly the size and SHA-256 reported.
fn digest_matches(reader: impl std::io::Read, size: u64, sha256: &str) -> bool {
    match reader_digest(reader) {
        Ok((total, hex)) => total == size && hex == sha256.to_ascii_lowercase(),
        Err(_) => false,
    }
}

/// True when the file has exactly the size and SHA-256 GitHub reported.
/// updater.py:183.
pub fn file_matches(path: &Path, size: u64, sha256: &str) -> bool {
    match std::fs::File::open(path) {
        Ok(f) => digest_matches(f, size, sha256),
        Err(_) => false,
    }
}

/// Where downloaded updates are kept: `updates` in the data folder (updater.py:223). The data
/// folder is [`DataFolders`]'s.
pub fn updates_dir(folders: &DataFolders) -> PathBuf {
    folders.updates_dir()
}

/// Arguments for a silent update: progress window only, no questions, start the
/// new version when done. With `log_path`, setup writes its log there.
/// updater.py:197.
pub fn setup_arguments(log_path: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/LAUNCH=1"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if let Some(p) = log_path.filter(|p| !p.is_empty()) {
        args.push(format!("/LOG={p}"));
    }
    args
}

// --- the check (update_model.py:194-300) ------------------------------------

/// The one network call the check makes: GET `url` with the GitHub headers
/// (`Accept: application/vnd.github+json`, `User-Agent: Gremlin-Platforms`),
/// giving up after `timeout`. The Err text is shown as "Could not reach
/// GitHub: <text>".
pub trait ReleaseFetcher {
    fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String>;
}

#[derive(Debug, Clone)]
pub struct CheckInput<'a> {
    /// The running version (version.json).
    pub running: &'a str,
    /// `skipped-update-version`.
    pub skipped: &'a str,
    /// True for a check the user asked for.
    pub manual: bool,
    /// GREMLIN_OFFLINE is set: nothing goes out.
    pub offline: bool,
    /// The hidden `update-feed-url` setting.
    pub configured_feed: &'a str,
    /// The version whose notes the window already keeps for the session: no list is
    /// asked for (update_model.py:249). "" for none.
    pub kept_notes_for: &'a str,
    /// Try Again after a failed update (update_model.py:229): [`is_retry_target`] with
    /// `failed_version` and `kind` decides that the release is downloaded at once, and then
    /// no notes are asked for.
    pub retry: bool,
    pub failed_version: &'a str,
    pub kind: InstallKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The check failed; a start-up check stays quiet, a manual one shows this.
    Failed(String),
    /// Nothing to offer (not newer, or skipped on a start-up check).
    UpToDate(Release),
    /// Ask the user; `found` are the releases newer than the running version up to this one,
    /// newest first, with dates and Markdown notes (the ui crate renders the notes and
    /// keeps them for the What's New window, 01 S203c). `from_list` is true when they came
    /// from the releases list (only those notes are kept for the session); `found` is empty
    /// when none were asked for (kept notes, or a Try Again download).
    Offer {
        release: Release,
        found: Vec<FoundRelease>,
        from_list: bool,
    },
}

/// Check for a newer release. With `offline` the fetcher is never called.
pub fn check(fetcher: &dyn ReleaseFetcher, input: &CheckInput) -> CheckOutcome {
    if input.offline {
        return CheckOutcome::Failed(OFFLINE_TEXT.to_string());
    }
    let feed = feed_url(input.configured_feed);
    let bytes = match fetcher.fetch(&feed, CHECK_TIMEOUT) {
        Ok(b) => b,
        Err(e) => return CheckOutcome::Failed(format!("Could not reach GitHub: {e}")),
    };
    let Some(release) = parse_release_bytes(&bytes) else {
        return CheckOutcome::Failed(NO_VERSION_TEXT.to_string());
    };
    if !should_offer(&release.version, input.running, input.skipped, input.manual) {
        return CheckOutcome::UpToDate(release);
    }
    if input.kept_notes_for == release.version
        || is_retry_target(input.retry, &release, input.failed_version, input.kind)
    {
        return CheckOutcome::Offer {
            release,
            found: Vec::new(),
            from_list: false,
        };
    }
    let (found, from_list) = fetch_notes(fetcher, input, &feed, &release);
    CheckOutcome::Offer {
        release,
        found,
        from_list,
    }
}

/// The notes of the offered version and of those in between, from the releases
/// list; the release's own when there is no list (offline, not a GitHub feed,
/// a failed or unreadable reply); true when they came from the list. update_model.py:243,
/// :329.
fn fetch_notes(
    fetcher: &dyn ReleaseFetcher,
    input: &CheckInput,
    feed: &str,
    release: &Release,
) -> (Vec<FoundRelease>, bool) {
    let own_entry = || FoundRelease {
        version: release.version.clone(),
        date: release.date.clone(),
        notes: release.notes.clone(),
    };
    let own = || (vec![own_entry()], false);
    let url = notes_url(feed);
    if url.is_empty() || input.offline {
        return own();
    }
    let Ok(bytes) = fetcher.fetch(&url, NOTES_WAIT) else {
        return own();
    };
    let Ok(docs) = serde_json::from_slice::<Value>(&bytes) else {
        return own();
    };
    let mut entries = newer_releases(&docs, input.running, &release.version);
    if !entries.iter().any(|r| r.version == release.version) {
        entries.insert(0, own_entry());
    }
    (entries, true)
}

/// True when this copy can update itself to the release (update_model.py:161).
pub fn can_install(kind: InstallKind, release: Option<&Release>) -> bool {
    kind == InstallKind::Installed && release.is_some_and(|r| r.setup.is_some())
}

/// Try Again after a failed update: download as soon as the check finds that
/// same version and this copy can install (update_model.py:230).
pub fn is_retry_target(
    retry: bool,
    release: &Release,
    failed_version: &str,
    kind: InstallKind,
) -> bool {
    retry && release.version == failed_version && can_install(kind, Some(release))
}

// --- the download (update_model.py:379-479) ---------------------------------

/// How the transfer into the ".part" file ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferEnd {
    Finished,
    /// The user cancelled.
    Cancelled,
    /// The network failed (text from the transport).
    NetworkError(String),
    /// Writing the file failed (disk full, ...); checked first.
    WriteError(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadDecision {
    /// Verified: move the part file over the final name and offer the install.
    Ready,
    /// Cancelled: delete the part file, back to "available".
    Cancelled,
    /// Delete the part file and show this text.
    Fail(String),
}

/// What to do with a finished transfer. `part_matches` is [`file_matches`] on
/// the part file against the reported size and SHA-256; `folder` is shown in
/// the write-error text. A download that does not match is never installed.
pub fn download_decision(end: &TransferEnd, part_matches: bool, folder: &Path) -> DownloadDecision {
    match end {
        TransferEnd::WriteError(why) => DownloadDecision::Fail(format!(
            "Could not save the download to {}: {why}. Nothing was installed.",
            folder.display()
        )),
        TransferEnd::Cancelled => DownloadDecision::Cancelled,
        TransferEnd::NetworkError(why) => DownloadDecision::Fail(format!("Download failed: {why}")),
        TransferEnd::Finished if !part_matches => DownloadDecision::Fail(
            "The download does not match the checksum GitHub reported, so it was deleted. \
             Nothing was installed."
                .to_string(),
        ),
        TransferEnd::Finished => DownloadDecision::Ready,
    }
}

// --- installing (update_model.py:507-546, :548-581) --------------------------

/// Starts the installer detached (a fake in tests); true when it started.
pub trait SetupRunner {
    fn start_detached(&self, program: &Path, args: &[String], cwd: &Path) -> bool;
}

/// The `update-pending-*` settings, saved at once (the program ends right
/// after the install starts).
pub trait PendingStore {
    fn set_pending(&mut self, version: &str, setup: &str);
    fn save_now(&mut self);
}

/// Start the verified installer after the program shut down. False when
/// install-on-exit was not asked for or the file is gone; when the installer
/// does not start the pending marks are cleared again.
pub fn start_pending_install(
    runner: &dyn SetupRunner,
    store: &mut dyn PendingStore,
    install_on_exit: bool,
    ready_path: Option<&Path>,
    version: &str,
) -> bool {
    let Some(path) = ready_path.filter(|_| install_on_exit) else {
        return false;
    };
    if !path.is_file() {
        return false;
    }
    let log = path.with_extension("log");
    store.set_pending(version, &path.to_string_lossy());
    store.save_now();
    let cwd = path.parent().unwrap_or_else(|| Path::new("."));
    let started = runner.start_detached(path, &setup_arguments(Some(&log.to_string_lossy())), cwd);
    if !started {
        store.set_pending("", "");
        store.save_now();
    }
    started
}

/// After an update that did not finish (setup put the previous version back).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedUpdate {
    pub version: String,
    pub log: String,
}

/// The failed-update note for the pending marks left in the settings: Some
/// only when a pending version is still newer than the running one. The marks
/// are cleared by the caller either way.
pub fn note_failed_update(pending: &str, setup: &str, running: &str) -> Option<FailedUpdate> {
    if pending.is_empty() || !is_newer(pending, running) {
        return None;
    }
    let log = if setup.is_empty() {
        String::new()
    } else {
        PathBuf::from(setup)
            .with_extension("log")
            .to_string_lossy()
            .into_owned()
    };
    Some(FailedUpdate {
        version: pending.to_string(),
        log,
    })
}

/// After an update (a first run of a newer version): the old installers go,
/// their logs stay (small, and they explain a failed update).
pub fn should_clean_leftovers(previous: &str, current: &str) -> bool {
    !previous.is_empty() && previous != current && is_newer(current, previous)
}

/// Whether a file in the updates folder is deleted by the clean-up.
pub fn is_leftover_installer(file_name: &str) -> bool {
    !file_name.to_ascii_lowercase().ends_with(".log")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod parity_tests;
