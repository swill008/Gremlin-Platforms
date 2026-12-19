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
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn release_doc(version: &str, asset: Value) -> Value {
        let mut entry = json!({
            "name": format!("Gremlin-Platforms-R2-{version}-Setup.exe"),
            "browser_download_url": "https://github.com/x/y/releases/download/t/s.exe",
            "size": 1000,
            "digest": format!("sha256:{DIGEST}"),
        });
        if let (Some(e), Some(a)) = (entry.as_object_mut(), asset.as_object()) {
            for (k, v) in a {
                e.insert(k.clone(), v.clone());
            }
        }
        json!({
            "tag_name": format!("Gremlin-Platforms-R2-{version}"),
            "html_url": "https://github.com/x/y/releases/tag/t",
            "body": "notes here",
            "assets": [{"name": format!("Gremlin-Platforms-R2-{version}.zip"), "size": 5}, entry],
        })
    }

    // Expected values below come from gremlin.updater / gremlin.util run with
    // `poetry run python` (2026-12-11).

    #[test]
    fn version_from_tag_table() {
        // test_update_check.py::test_version_from_tag, plus Python-run extras.
        let cases: &[(&str, Option<&str>)] = &[
            ("Gremlin-Platforms-R2-1.0.0", Some("1.0.0")),
            ("Gremlin-Platforms-R2-2.10.3", Some("2.10.3")),
            ("1.2.3", Some("1.2.3")),
            ("r15-osc-2026_09_07_1200", None),
            ("", None),
            ("1.2.3.4", Some("2.3.4")),
            (" v1.2.3 ", Some("1.2.3")),
            ("1.2", None),
            ("a12.3.4", Some("12.3.4")),
            ("1.2.3-beta", None),
            ("Gremlin-Platforms-R1-1.0.39", Some("1.0.39")),
            ("01.02.03", Some("01.02.03")),
        ];
        for (tag, want) in cases {
            assert_eq!(version_from_tag(tag).as_deref(), *want, "{tag:?}");
        }
    }

    #[test]
    fn is_newer_table() {
        let cases: &[(&str, &str, bool)] = &[
            ("1.0.3", "1.0.2", true),
            ("1.0.2", "1.0.2", false),
            ("1.10.0", "1.9.0", true),
            ("1.9.0", "1.10.0", false),
            ("1.0", "1.0.0", false),
            ("1.0.0", "1.0", true),
            ("1.0.1", "1.0", true),
            ("2", "1.9.9", true),
            ("bad", "1.0.0", false),
            ("1.0.0", "bad", false),
            ("", "1.0.0", false),
            ("1.0.0", "", false),
            ("1..0", "1.0.0", false),
            ("1.0.0.1", "1.0.0", true),
            ("+1.0.0", "0.9.9", true),
            (" 1.0.1", "1.0.0", true),
            ("1.0.-1", "1.0.0", false),
            ("01.0.0", "1.0.0", false),
            ("1.0.0", "1.0.0.0", false),
        ];
        for (a, b, want) in cases {
            assert_eq!(is_newer(a, b), *want, "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn should_offer_table() {
        // test_update_check.py::test_should_offer
        let cases: &[(&str, &str, &str, bool, bool)] = &[
            ("1.0.2", "1.0.2", "", true, false),
            ("1.0.3", "1.0.2", "", false, true),
            ("1.0.3", "1.0.2", "1.0.3", false, false),
            ("1.0.3", "1.0.2", "1.0.3", true, true),
            ("1.0.4", "1.0.2", "1.0.3", false, true),
            ("0.9.0", "1.0.0", "", true, false),
            ("1.10.0", "1.9.0", "", false, true),
            ("bad", "1.0.0", "", true, false),
        ];
        for (l, r, s, m, want) in cases {
            assert_eq!(should_offer(l, r, s, *m), *want, "{l} {r} {s} {m}");
        }
    }

    #[test]
    fn allowed_url_and_feed_url() {
        let cases: &[(&str, bool)] = &[
            ("https://github.com/x", true),
            ("HTTPS://Example.com/a", true),
            ("https:///x", false),
            ("http://localhost:8000/a", true),
            ("http://LOCALHOST/a", true),
            ("http://127.0.0.1:1/x", true),
            ("http://user@127.0.0.1/x", true),
            ("http://[::1]/x", false),
            ("http://example.com", false),
            ("ftp://x", false),
            ("file:///c:/x", false),
            ("", false),
            ("https://", false),
            ("https://u:p@host:80/", true),
            ("https:host", false),
        ];
        for (url, want) in cases {
            assert_eq!(allowed_url(url), *want, "{url:?}");
        }
        // test_update_check.py::test_feed_url
        let feeds: &[(&str, &str)] = &[
            ("", LATEST_RELEASE_URL),
            (
                "http://localhost:8000/latest.json",
                "http://localhost:8000/latest.json",
            ),
            ("https://example.com/latest", "https://example.com/latest"),
            ("http://example.com/latest", LATEST_RELEASE_URL),
            ("file:///c:/latest.json", LATEST_RELEASE_URL),
        ];
        for (configured, want) in feeds {
            assert_eq!(feed_url(configured), *want, "{configured:?}");
        }
        assert!(LATEST_RELEASE_URL.contains("swill008/Gremlin-Platforms"));
    }

    #[test]
    fn notes_url_table() {
        let cases: &[(&str, &str)] = &[
            (
                "https://api.github.com/repos/o/r/releases/latest",
                "https://api.github.com/repos/o/r/releases?per_page=30",
            ),
            (
                "http://localhost:8000/releases/latest",
                "http://localhost:8000/releases?per_page=30",
            ),
            ("http://example.com/releases/latest", ""),
            ("https://x/latest.json", ""),
            (LATEST_RELEASE_URL, RELEASES_LIST_URL),
            ("", ""),
        ];
        for (feed, want) in cases {
            assert_eq!(notes_url(feed), *want, "{feed:?}");
        }
    }

    #[test]
    fn release_picks_the_setup_asset() {
        // test_release_picks_the_setup_asset
        let r = parse_release(&release_doc("1.0.3", json!({}))).expect("release");
        assert_eq!(r.version, "1.0.3");
        assert_eq!(r.page_url, "https://github.com/x/y/releases/tag/t");
        let s = r.setup.expect("setup");
        assert_eq!(s.name, "Gremlin-Platforms-R2-1.0.3-Setup.exe");
        assert_eq!(s.size, 1000);
        assert_eq!(s.sha256, DIGEST);
        assert_eq!(r.notes, "notes here");
    }

    #[test]
    fn release_without_a_verifiable_setup() {
        // test_release_without_a_verifiable_setup
        let changes = [
            json!({"digest": null}),
            json!({"digest": "md5:abc"}),
            json!({"digest": "sha256:short"}),
            json!({"browser_download_url": "http://example.com/s.exe"}),
            json!({"size": 0}),
            json!({"name": "Gremlin-Platforms-R2-1.0.2-Setup.exe"}),
        ];
        for change in changes {
            let r = parse_release(&release_doc("1.0.3", change.clone())).expect("release");
            assert!(r.setup.is_none(), "{change}");
        }
    }

    #[test]
    fn asset_size_and_digest_forms() {
        // size as text / float works as Python's int(); digest case folds.
        let upper = format!("SHA256:{}", "AB".repeat(32));
        let r = parse_release(&release_doc(
            "1.0.3",
            json!({"size": "2048", "digest": upper}),
        ))
        .expect("release");
        let s = r.setup.expect("setup");
        assert_eq!(s.size, 2048);
        assert_eq!(s.sha256, "ab".repeat(32));
        let r = parse_release(&release_doc("1.0.3", json!({"size": 12.9}))).expect("release");
        assert_eq!(r.setup.expect("setup").size, 12);
        let r = parse_release(&release_doc("1.0.3", json!({"size": null}))).expect("release");
        assert!(r.setup.is_none());
    }

    #[test]
    fn release_without_a_version() {
        // test_release_without_a_version
        for doc in [
            json!(null),
            json!([]),
            json!({}),
            json!({"tag_name": "r15-osc"}),
        ] {
            assert!(parse_release(&doc).is_none(), "{doc}");
        }
        assert!(parse_release_bytes(b"not json").is_none());
    }

    #[test]
    fn local_test_server_is_allowed_for_assets() {
        // test_local_test_server_is_allowed_for_assets
        let doc = release_doc(
            "1.0.3",
            json!({"browser_download_url": "http://127.0.0.1:8000/s.exe"}),
        );
        assert!(parse_release(&doc).expect("release").setup.is_some());
    }

    #[test]
    fn page_url_must_be_https() {
        let mut doc = release_doc("1.0.3", json!({}));
        doc["html_url"] = json!("http://github.com/x");
        assert_eq!(parse_release(&doc).expect("r").page_url, RELEASES_PAGE_URL);
        doc.as_object_mut().expect("obj").remove("html_url");
        assert_eq!(parse_release(&doc).expect("r").page_url, RELEASES_PAGE_URL);
    }

    #[test]
    fn newer_releases_picks_between_running_and_latest() {
        let docs = json!([
            {"tag_name": "Gremlin-Platforms-R2-1.0.5", "body": "five"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.4", "body": "four"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.4", "body": "four again"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three", "draft": true},
            {"tag_name": "Gremlin-Platforms-R2-1.0.6", "body": "six"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.2", "prerelease": true},
            {"tag_name": "Gremlin-Platforms-R2-1.0.1", "body": "old"},
            {"tag_name": "r15-osc", "body": "x"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.7", "body": null},
            "junk",
        ]);
        assert_eq!(
            notes_of(&newer_releases(&docs, "1.0.1", "1.0.5")),
            vec![
                ("1.0.5".to_string(), "five".to_string()),
                ("1.0.4".to_string(), "four".to_string())
            ]
        );
        assert!(newer_releases(&json!({}), "1.0.1", "1.0.5").is_empty());
        let docs = json!([{"tag_name": "Gremlin-Platforms-R2-1.0.7", "body": null}]);
        assert_eq!(
            newer_releases(&docs, "1.0.1", "1.0.7"),
            vec![FoundRelease {
                version: "1.0.7".to_string(),
                date: None,
                notes: String::new()
            }]
        );
    }

    /// (version, notes) of each found release.
    fn notes_of(found: &[FoundRelease]) -> Vec<(String, String)> {
        found
            .iter()
            .map(|r| (r.version.clone(), r.notes.clone()))
            .collect()
    }

    #[test]
    fn found_releases_carry_the_day_github_published_them() {
        // 01 S203c: each release found by the check has its date, read from `published_at` of
        // the data the check already fetched. Fails on the old code: no date was kept.
        let docs = json!([
            {"tag_name": "Gremlin-Platforms-R2-1.0.5", "body": "five",
             "published_at": "2026-12-06T10:11:12Z"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.4", "body": "four",
             "published_at": "2026-11-30"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two",
             "published_at": "yesterday-ish"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.1", "body": "x",
             "published_at": "2026-13-45T00:00:00Z"},
        ]);
        let found = newer_releases(&docs, "1.0.0", "1.0.5");
        let dates: Vec<(&str, Option<&str>)> = found
            .iter()
            .map(|r| (r.version.as_str(), r.date.as_deref()))
            .collect();
        assert_eq!(
            dates,
            vec![
                ("1.0.5", Some("2026-12-06")),
                ("1.0.4", Some("2026-11-30")),
                ("1.0.3", None),
                ("1.0.2", None),
                ("1.0.1", None),
            ]
        );
        // The latest release's own document carries the date too.
        let mut doc = release_doc("1.0.5", json!({}));
        doc["published_at"] = json!("2026-12-06T10:11:12Z");
        assert_eq!(
            parse_release(&doc).expect("release").date.as_deref(),
            Some("2026-12-06")
        );
        assert_eq!(
            parse_release(&release_doc("1.0.5", json!({})))
                .expect("release")
                .date,
            None
        );
    }

    struct Names(Vec<String>);
    impl DirLister for Names {
        fn file_names(&self, _dir: &Path) -> Vec<String> {
            self.0.clone()
        }
    }

    #[test]
    fn install_kind_by_uninstaller() {
        // test_install_kind (portable and installed; source is not ported)
        let dir = Path::new("C:/g");
        assert_eq!(install_kind(&Names(vec![]), dir), InstallKind::Portable);
        assert_eq!(
            install_kind(&Names(vec!["gremlin.exe".into()]), dir),
            InstallKind::Portable
        );
        assert_eq!(
            install_kind(&Names(vec!["unins000.exe".into()]), dir),
            InstallKind::Installed
        );
        assert_eq!(
            install_kind(&Names(vec!["UNINS001.EXE".into()]), dir),
            InstallKind::Installed
        );
        assert_eq!(
            install_kind(&Names(vec!["unins000.dat".into()]), dir),
            InstallKind::Portable
        );
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gremlin_updater_{tag}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn std_lister_sees_real_files() {
        let dir = temp_dir("lister");
        std::fs::write(dir.join("unins000.exe"), b"").expect("write");
        assert_eq!(install_kind(&StdDirLister, &dir), InstallKind::Installed);
        assert_eq!(
            install_kind(&StdDirLister, &dir.join("missing")),
            InstallKind::Portable
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_matches_size_and_digest() {
        // test_file_matches
        let dir = temp_dir("matches");
        let data = b"gremlin setup";
        let path = dir.join("setup.exe");
        std::fs::write(&path, data).expect("write");
        let digest = hex::encode(Sha256::digest(data));
        let n = data.len() as u64;
        assert!(file_matches(&path, n, &digest));
        assert!(file_matches(&path, n, &digest.to_ascii_uppercase()));
        assert!(!file_matches(&path, n + 1, &digest));
        assert!(!file_matches(&path, n, &"0".repeat(64)));
        assert!(!file_matches(&dir.join("missing.exe"), n, &digest));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn silent_update_restarts_the_program() {
        // test_silent_update_restarts_the_program
        let args = setup_arguments(None);
        assert!(args.contains(&"/SILENT".to_string()));
        assert!(args.contains(&"/LAUNCH=1".to_string()));
        assert_eq!(args.len(), 4);
        assert_eq!(
            setup_arguments(Some("C:/u/setup.log"))
                .last()
                .map(String::as_str),
            Some("/LOG=C:/u/setup.log")
        );
        assert_eq!(setup_name("1.2.3"), "Gremlin-Platforms-R2-1.2.3-Setup.exe");
    }

    type Reply = (String, Result<Vec<u8>, String>);

    struct FakeNet {
        replies: RefCell<Vec<Reply>>,
        calls: RefCell<Vec<(String, Duration)>>,
    }

    impl FakeNet {
        fn new(replies: Vec<(&str, Result<Vec<u8>, String>)>) -> Self {
            Self {
                replies: RefCell::new(
                    replies
                        .into_iter()
                        .map(|(u, r)| (u.to_string(), r))
                        .collect(),
                ),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl ReleaseFetcher for FakeNet {
        fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
            self.calls.borrow_mut().push((url.to_string(), timeout));
            self.replies
                .borrow()
                .iter()
                .find(|(u, _)| u == url)
                .map(|(_, r)| r.clone())
                .unwrap_or_else(|| Err("no route".to_string()))
        }
    }

    fn input<'a>(running: &'a str, skipped: &'a str, manual: bool) -> CheckInput<'a> {
        CheckInput {
            running,
            skipped,
            manual,
            offline: false,
            configured_feed: "",
            kept_notes_for: "",
            retry: false,
            failed_version: "",
            kind: InstallKind::Installed,
        }
    }

    fn latest_bytes(version: &str) -> Vec<u8> {
        serde_json::to_vec(&release_doc(version, json!({}))).expect("json")
    }

    #[test]
    fn offline_never_touches_the_network() {
        // update_model.py:201 (GREMLIN_OFFLINE)
        let net = FakeNet::new(vec![]);
        let mut i = input("1.0.0", "", true);
        i.offline = true;
        assert_eq!(
            check(&net, &i),
            CheckOutcome::Failed(OFFLINE_TEXT.to_string())
        );
        assert!(net.calls.borrow().is_empty());
    }

    #[test]
    fn check_offers_with_the_lists_notes() {
        let list = serde_json::to_vec(&json!([
            {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three"},
            {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two"},
        ]))
        .expect("json");
        let net = FakeNet::new(vec![
            (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
            (RELEASES_LIST_URL, Ok(list)),
        ]);
        match check(&net, &input("1.0.1", "", false)) {
            CheckOutcome::Offer { release, found, .. } => {
                assert_eq!(release.version, "1.0.3");
                assert_eq!(
                    notes_of(&found),
                    vec![
                        ("1.0.3".into(), "three".into()),
                        ("1.0.2".into(), "two".into())
                    ]
                );
            }
            other => panic!("{other:?}"),
        }
        let calls = net.calls.borrow();
        assert_eq!(calls[0], (LATEST_RELEASE_URL.to_string(), CHECK_TIMEOUT));
        assert_eq!(calls[1], (RELEASES_LIST_URL.to_string(), NOTES_WAIT));
    }

    #[test]
    fn a_check_offers_every_newer_release_with_its_date_from_the_data_it_fetched() {
        // 01 S203c: the offer carries the skipped versions too, each with its date; the
        // latest comes from its own document when the list lacks it. Two requests only.
        // Fails on the old code: an offer carried (version, notes) and no dates.
        let mut latest = release_doc("1.0.3", json!({}));
        latest["published_at"] = json!("2026-12-06T08:00:00Z");
        let list = serde_json::to_vec(&json!([
            {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two",
             "published_at": "2026-12-01T08:00:00Z"},
        ]))
        .expect("json");
        let net = FakeNet::new(vec![
            (
                LATEST_RELEASE_URL,
                Ok(serde_json::to_vec(&latest).expect("json")),
            ),
            (RELEASES_LIST_URL, Ok(list)),
        ]);
        match check(&net, &input("1.0.1", "", false)) {
            CheckOutcome::Offer {
                found, from_list, ..
            } => {
                assert!(from_list);
                assert_eq!(
                    found,
                    vec![
                        FoundRelease {
                            version: "1.0.3".into(),
                            date: Some("2026-12-06".into()),
                            notes: "notes here".into()
                        },
                        FoundRelease {
                            version: "1.0.2".into(),
                            date: Some("2026-12-01".into()),
                            notes: "two".into()
                        },
                    ]
                );
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(net.calls.borrow().len(), 2);
    }

    #[test]
    fn check_falls_back_to_the_releases_own_notes() {
        // No list reachable: the release's own notes.
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        match check(&net, &input("1.0.1", "", false)) {
            CheckOutcome::Offer { found, .. } => {
                assert_eq!(
                    notes_of(&found),
                    vec![("1.0.3".to_string(), "notes here".to_string())]
                );
            }
            other => panic!("{other:?}"),
        }
        // A list that lacks the latest: its own is put first.
        let list = serde_json::to_vec(&json!([
            {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two"},
        ]))
        .expect("json");
        let net = FakeNet::new(vec![
            (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
            (RELEASES_LIST_URL, Ok(list)),
        ]);
        match check(&net, &input("1.0.1", "", false)) {
            CheckOutcome::Offer { found, .. } => assert_eq!(
                notes_of(&found),
                vec![
                    ("1.0.3".into(), "notes here".into()),
                    ("1.0.2".into(), "two".into())
                ]
            ),
            other => panic!("{other:?}"),
        }
        // A list that is not JSON.
        let net = FakeNet::new(vec![
            (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
            (RELEASES_LIST_URL, Ok(b"<html>".to_vec())),
        ]);
        assert!(matches!(
            check(&net, &input("1.0.1", "", false)),
            CheckOutcome::Offer { found, .. } if found.len() == 1
        ));
    }

    #[test]
    fn notes_source_and_kept_notes_decide_the_list_request() {
        // From the list: from_list. Without a list: the own notes, not from the list.
        let list = serde_json::to_vec(&json!([
            {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three"},
        ]))
        .expect("json");
        let net = FakeNet::new(vec![
            (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
            (RELEASES_LIST_URL, Ok(list)),
        ]);
        let got = check(&net, &input("1.0.1", "", false));
        assert!(matches!(
            got,
            CheckOutcome::Offer {
                from_list: true,
                ..
            }
        ));
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        let got = check(&net, &input("1.0.1", "", false));
        assert!(matches!(
            got,
            CheckOutcome::Offer {
                from_list: false,
                ..
            }
        ));

        // Notes kept for that version: no list is asked for (update_model.py:249).
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        let kept = CheckInput {
            kept_notes_for: "1.0.3",
            ..input("1.0.1", "", false)
        };
        match check(&net, &kept) {
            CheckOutcome::Offer {
                found, from_list, ..
            } => assert!(found.is_empty() && !from_list),
            other => panic!("{other:?}"),
        }
        assert_eq!(net.calls.borrow().len(), 1);
        // Another version's kept notes do not count.
        let other = CheckInput {
            kept_notes_for: "1.0.2",
            ..input("1.0.1", "", false)
        };
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        check(&net, &other);
        assert_eq!(net.calls.borrow().len(), 2);
    }

    #[test]
    fn a_try_again_download_asks_for_no_notes() {
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        let retry = CheckInput {
            retry: true,
            failed_version: "1.0.3",
            ..input("1.0.1", "", true)
        };
        // A portable copy cannot install: the notes are asked for.
        let portable = CheckInput {
            kind: InstallKind::Portable,
            ..retry.clone()
        };
        check(&net, &portable);
        assert_eq!(net.calls.borrow().len(), 2);
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        let got = check(&net, &retry);
        assert!(matches!(&got, CheckOutcome::Offer { release, found, .. }
            if release.setup.is_some() && found.is_empty()));
        assert_eq!(net.calls.borrow().len(), 1);
    }

    #[test]
    fn a_custom_feed_has_no_list() {
        let net = FakeNet::new(vec![(
            "http://127.0.0.1:9/latest.json",
            Ok(latest_bytes("1.0.3")),
        )]);
        let mut i = input("1.0.1", "", true);
        i.configured_feed = "http://127.0.0.1:9/latest.json";
        assert!(matches!(check(&net, &i), CheckOutcome::Offer { .. }));
        assert_eq!(net.calls.borrow().len(), 1);
    }

    #[test]
    fn startup_stays_quiet_about_a_skipped_version_manual_does_not() {
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
        assert!(matches!(
            check(&net, &input("1.0.1", "1.0.3", false)),
            CheckOutcome::UpToDate(r) if r.version == "1.0.3"
        ));
        assert!(matches!(
            check(&net, &input("1.0.1", "1.0.3", true)),
            CheckOutcome::Offer { .. }
        ));
        assert!(matches!(
            check(&net, &input("1.0.3", "", true)),
            CheckOutcome::UpToDate(_)
        ));
    }

    #[test]
    fn failures_say_why() {
        let net = FakeNet::new(vec![]);
        assert_eq!(
            check(&net, &input("1.0.1", "", true)),
            CheckOutcome::Failed("Could not reach GitHub: no route".into())
        );
        let net = FakeNet::new(vec![(
            LATEST_RELEASE_URL,
            Ok(b"{\"tag_name\":\"r15\"}".to_vec()),
        )]);
        assert_eq!(
            check(&net, &input("1.0.1", "", true)),
            CheckOutcome::Failed("GitHub didn't report a release version.".into())
        );
        let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(b"nope".to_vec()))]);
        assert!(matches!(
            check(&net, &input("1.0.1", "", true)),
            CheckOutcome::Failed(_)
        ));
    }

    #[test]
    fn only_an_installed_copy_with_a_verified_setup_can_install() {
        // S117: portable only links; S118: no verified setup, no install.
        let with = parse_release(&release_doc("1.0.3", json!({}))).expect("r");
        let without = parse_release(&release_doc("1.0.3", json!({"size": 0}))).expect("r");
        assert!(can_install(InstallKind::Installed, Some(&with)));
        assert!(!can_install(InstallKind::Portable, Some(&with)));
        assert!(!can_install(InstallKind::Installed, Some(&without)));
        assert!(!can_install(InstallKind::Installed, None));
        assert!(is_retry_target(
            true,
            &with,
            "1.0.3",
            InstallKind::Installed
        ));
        assert!(!is_retry_target(
            false,
            &with,
            "1.0.3",
            InstallKind::Installed
        ));
        assert!(!is_retry_target(
            true,
            &with,
            "1.0.2",
            InstallKind::Installed
        ));
        assert!(!is_retry_target(
            true,
            &with,
            "1.0.3",
            InstallKind::Portable
        ));
        assert!(check_at_startup(true) && !check_at_startup(false));
    }

    /// updater.py:223 `updates_dir`: `updates` in the data folder.
    #[test]
    fn updates_dir_is_updates_in_the_data_folder() {
        let home = std::env::temp_dir().join(format!("gremlin-updates-dir-{}", std::process::id()));
        let folders = DataFolders::new(&home, None);
        let want = Path::new(&folders.data_folder()).join("updates");
        assert_eq!(updates_dir(&folders), want);
        assert_eq!(want.file_name().and_then(|n| n.to_str()), Some("updates"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn download_decisions() {
        let folder = Path::new("C:/u");
        assert_eq!(
            download_decision(&TransferEnd::Finished, true, folder),
            DownloadDecision::Ready
        );
        assert!(matches!(
            download_decision(&TransferEnd::Finished, false, folder),
            DownloadDecision::Fail(t) if t.contains("does not match the checksum")
        ));
        assert_eq!(
            download_decision(&TransferEnd::Cancelled, false, folder),
            DownloadDecision::Cancelled
        );
        assert_eq!(
            download_decision(&TransferEnd::NetworkError("reset".into()), true, folder),
            DownloadDecision::Fail("Download failed: reset".into())
        );
        // A write error wins over everything, even a matching file.
        assert!(matches!(
            download_decision(&TransferEnd::WriteError("disk full".into()), true, folder),
            DownloadDecision::Fail(t) if t.contains("disk full") && t.ends_with("Nothing was installed.")
        ));
    }

    struct FakeRunner {
        ok: bool,
        started: RefCell<Vec<(PathBuf, Vec<String>, PathBuf)>>,
    }
    impl SetupRunner for FakeRunner {
        fn start_detached(&self, program: &Path, args: &[String], cwd: &Path) -> bool {
            self.started.borrow_mut().push((
                program.to_path_buf(),
                args.to_vec(),
                cwd.to_path_buf(),
            ));
            self.ok
        }
    }

    #[derive(Default)]
    struct FakeStore {
        pending: (String, String),
        saves: u32,
    }
    impl PendingStore for FakeStore {
        fn set_pending(&mut self, version: &str, setup: &str) {
            self.pending = (version.to_string(), setup.to_string());
        }
        fn save_now(&mut self) {
            self.saves += 1;
        }
    }

    #[test]
    fn pending_install_runs_the_verified_setup() {
        let dir = temp_dir("install");
        let setup = dir.join("Gremlin-Platforms-R2-1.0.3-Setup.exe");
        std::fs::write(&setup, b"x").expect("write");
        let runner = FakeRunner {
            ok: true,
            started: RefCell::new(vec![]),
        };
        let mut store = FakeStore::default();
        assert!(start_pending_install(
            &runner,
            &mut store,
            true,
            Some(&setup),
            "1.0.3"
        ));
        assert_eq!(store.pending.0, "1.0.3");
        assert_eq!(store.saves, 1);
        let started = runner.started.borrow();
        assert_eq!(started[0].0, setup);
        assert!(started[0].1.contains(&"/LAUNCH=1".to_string()));
        assert!(started[0]
            .1
            .last()
            .is_some_and(|a| a.starts_with("/LOG=") && a.ends_with(".log")));
        assert_eq!(started[0].2, dir);
        drop(started);

        // Not asked for, no path, or the file is gone: nothing starts.
        let runner = FakeRunner {
            ok: true,
            started: RefCell::new(vec![]),
        };
        let mut store = FakeStore::default();
        assert!(!start_pending_install(
            &runner,
            &mut store,
            false,
            Some(&setup),
            "1.0.3"
        ));
        assert!(!start_pending_install(
            &runner, &mut store, true, None, "1.0.3"
        ));
        let _ = std::fs::remove_file(&setup);
        assert!(!start_pending_install(
            &runner,
            &mut store,
            true,
            Some(&setup),
            "1.0.3"
        ));
        assert!(runner.started.borrow().is_empty());

        // The installer fails to start: the marks go again.
        std::fs::write(&setup, b"x").expect("write");
        let runner = FakeRunner {
            ok: false,
            started: RefCell::new(vec![]),
        };
        let mut store = FakeStore::default();
        assert!(!start_pending_install(
            &runner,
            &mut store,
            true,
            Some(&setup),
            "1.0.3"
        ));
        assert_eq!(store.pending, (String::new(), String::new()));
        assert_eq!(store.saves, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_update_note_and_leftover_cleanup() {
        assert_eq!(note_failed_update("", "", "1.0.0"), None);
        assert_eq!(note_failed_update("1.0.0", "x", "1.0.0"), None);
        assert_eq!(note_failed_update("bad", "x", "1.0.0"), None);
        let f = note_failed_update("1.0.3", "C:/u/updates/setup.exe", "1.0.0").expect("note");
        assert_eq!(f.version, "1.0.3");
        assert!(f.log.ends_with("setup.log"));
        assert_eq!(
            note_failed_update("1.0.3", "", "1.0.0").expect("note").log,
            ""
        );

        assert!(should_clean_leftovers("1.0.0", "1.0.1"));
        assert!(!should_clean_leftovers("", "1.0.1"));
        assert!(!should_clean_leftovers("1.0.1", "1.0.1"));
        assert!(!should_clean_leftovers("1.0.2", "1.0.1"));
        assert!(is_leftover_installer(
            "Gremlin-Platforms-R2-1.0.3-Setup.exe"
        ));
        assert!(!is_leftover_installer("setup.LOG"));
    }
}

#[cfg(test)]
mod parity_tests;
