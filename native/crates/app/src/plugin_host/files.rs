// SPDX-License-Identifier: GPL-3.0-only

//! The host's writer for files outside Gremlin's folders (15 S27): a plugin hands a plan
//! (`{files: [{path, bytes_b64, expectHash}], label}`) and the host does every write, so a
//! plugin never writes such a file itself and every write gets the same care:
//!
//! 1. the file is directly in a folder the plugin's manifest lists under `writes` (`%VARS%`
//!    expanded), or in the one folder the user typed into the plugin's settings and then
//!    allowed (`writesTyped`; Elite's "Allow writing to this folder"); in test mode only under the test folder (`GREMLIN_TEST_PLUGINS_DIR`, else the
//!    system temp folder), never in a `writes` folder; with real mode off, nothing;
//! 2. the file still holds what the plugin read (`expectHash`, the lower-case hex SHA-256 of
//!    its bytes; empty: the file must not be there yet), else nothing is written;
//! 3. a copy of only the files being changed goes to
//!    `<plugin data>\backups\<yyyy-MM-dd_HH-mm-ss>\` with `backup.json`, read back before the
//!    first byte of a real file changes; the newest [`KEEP_BACKUPS`] are kept;
//! 4. each file is written safely (temporary file, then a swap) in the plan's order and read
//!    back; a mismatch or a failure puts every file of the plan back from the backup at once;
//! 5. one History entry of kind `plugin-file` whose Restore goes back through here.
//!
//! The window's Undo ([`undo_files`]) takes back the last write of that plugin, but only
//! while the files still hold what was written; otherwise Tools › History restores it (with
//! a backup of what is there first). Writing while the game runs is allowed (user,
//! 2026-12-19: no notice).
//!
//! The window's Apply and Undo never run this on the window thread (M8):
//! [`apply_files_later`] and [`undo_files_later`] do the work on a thread of their own, one
//! file job at a time, and answer the window when it is done.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::UNIX_EPOCH;

use base64::Engine as _;
use gremlin_core::history::{Entry, History, KeptFiles, PLUGIN_FILE_KIND};
use gremlin_core::module_file_io::write_bytes_unnoted;
use gremlin_core::plugins::Manifest;
use gremlin_core::sync::lock;
use gremlin_core::threads;
use gremlin_ui::plugins_port::{self, Answer as PortAnswer, PortEvent};
use serde_json::{json, Value};

use super::{data_folder, PluginHost};

/// Backup folders kept per plugin (user, 2026-12-19).
pub(crate) const KEEP_BACKUPS: usize = 30;
/// The largest file a plan may write.
pub(crate) const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
/// The most files one plan may write.
pub(crate) const MAX_FILES: usize = 16;
/// The largest existing file read for the stale check and the backup.
const MAX_READ_BYTES: u64 = 16 * 1024 * 1024;
/// The largest `settings.json` read for the typed-folder permission.
const MAX_SETTINGS_BYTES: u64 = 64 * 1024;
/// Window Undo steps kept per plugin.
const UNDO_STEPS: usize = 20;
/// The backups' folder inside the plugin's data folder.
const BACKUPS: &str = "backups";
const BACKUP_JSON: &str = "backup.json";

/// One file of a write: `new` None removes it; `expect` None skips the stale check.
struct Change {
    path: PathBuf,
    new: Option<Vec<u8>>,
    expect: Option<String>,
}

/// What a window Undo puts back.
struct StepFile {
    path: PathBuf,
    /// The bytes before the write (None: the file was not there).
    before: Option<Vec<u8>>,
    /// The hash written ("" when the write removed the file).
    after_hash: String,
}

struct Step {
    label: String,
    files: Vec<StepFile>,
}

enum Fail {
    /// A file no longer holds what was expected; nothing was written.
    Stale(String),
    Other(String),
}

impl Fail {
    fn text(self) -> String {
        match self {
            Fail::Stale(t) | Fail::Other(t) => t,
        }
    }
}

/// A host's History and its plugins' Undo steps.
struct Wired {
    host: Weak<PluginHost>,
    history: Option<Arc<History>>,
    undo: HashMap<String, Vec<Step>>,
}

/// Per plugin host (the program has one; tests make several at once).
static WIRED: Mutex<Vec<Wired>> = Mutex::new(Vec::new());

fn with_wired<R>(host: &Arc<PluginHost>, f: impl FnOnce(&mut Wired) -> R) -> R {
    let mut all = lock(&WIRED);
    all.retain(|w| w.host.strong_count() > 0);
    let at = match all
        .iter()
        .position(|w| w.host.upgrade().is_some_and(|h| Arc::ptr_eq(&h, host)))
    {
        Some(at) => at,
        None => {
            all.push(Wired {
                host: Arc::downgrade(host),
                history: None,
                undo: HashMap::new(),
            });
            all.len() - 1
        }
    };
    f(&mut all[at])
}

/// Gives the writer the program's History (its entries and its Restore). Called once by
/// the program after the host is made; without it nothing is recorded.
pub(crate) fn install(host: &Arc<PluginHost>, history: Option<Arc<History>>) {
    with_wired(host, |w| w.history = history);
}

fn history_of(host: &Arc<PluginHost>) -> Option<Arc<History>> {
    with_wired(host, |w| w.history.clone())
}

/// Lower-case hex SHA-256 of bytes.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    gremlin_core::updater::reader_digest(bytes)
        .map(|(_, hex)| hex)
        .unwrap_or_default()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn names(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|p| file_name(p))
        .collect::<Vec<_>>()
        .join(", ")
}

// ---- where a plugin may write ------------------------------------------------------------

/// `%NAME%` replaced from `env`; None when a name is not set or a `%` is left open.
pub(crate) fn expand(text: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        let value = env(&after[..end]).filter(|v| !v.is_empty())?;
        out.push_str(&value);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// The manifest's `writes` folders that are there, as the system names them.
pub(crate) fn write_folders(manifest: &Manifest) -> Vec<PathBuf> {
    let env = |name: &str| std::env::var(name).ok();
    manifest
        .writes
        .iter()
        .filter_map(|w| expand(w, &env))
        .filter_map(|w| std::fs::canonicalize(w).ok())
        .collect()
}

/// The folder the user typed into the plugin's settings and allowed it to write (the
/// manifest's `writesTyped`): the settings' folder key, only while the allow key is `true`,
/// as the system names it. A missing, damaged or too big settings file allows nothing.
pub(crate) fn typed_write_folder(manifest: &Manifest, data: &Path) -> Option<PathBuf> {
    let (folder_key, allow_key) = manifest.writes_typed.as_ref()?;
    let file = data.join("settings.json");
    if std::fs::metadata(&file).ok()?.len() > MAX_SETTINGS_BYTES {
        return None;
    }
    let root: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    if root.get(allow_key)?.as_bool() != Some(true) {
        return None;
    }
    let folder = root.get(folder_key)?.as_str().filter(|f| !f.is_empty())?;
    std::fs::canonicalize(folder).ok()
}

/// Every folder the host may write for this plugin outside test mode: the manifest's `writes`
/// folders and the typed folder the user allowed (33b).
pub(crate) fn allowed_write_folders(manifest: &Manifest, data: &Path) -> Vec<PathBuf> {
    let mut folders = write_folders(manifest);
    folders.extend(typed_write_folder(manifest, data));
    folders
}

enum Rule {
    /// Directly in one of these folders.
    In(Vec<PathBuf>),
    /// Test mode: below `root`, and not in a real `writes` folder.
    Test { root: PathBuf, real: Vec<PathBuf> },
}

/// Test mode's folder (`GREMLIN_TEST_PLUGINS_DIR`, else the system temp folder), as the
/// system names it: the only place test mode writes or watches.
pub(crate) fn test_root() -> Result<PathBuf, String> {
    let root = std::env::var_os(gremlin_drivers::plugin_dll::TEST_DIR_ENV)
        .map_or_else(std::env::temp_dir, PathBuf::from);
    std::fs::canonicalize(&root)
        .map_err(|e| format!("The test folder {} can't be used: {e}", root.display()))
}

fn rule_for(host: &PluginHost, manifest: &Manifest) -> Result<Rule, String> {
    if host.setup.test_mode {
        return Ok(Rule::Test {
            root: test_root()?,
            real: write_folders(manifest),
        });
    }
    if gremlin_core::real_mode::refused() {
        return Err(format!(
            "Files outside Gremlin's folders can't be written: {}.",
            gremlin_core::real_mode::REFUSED_TEXT
        ));
    }
    if manifest.writes.is_empty() && manifest.writes_typed.is_none() {
        return Err(format!(
            "{} may not change files outside Gremlin's folders (its plugin.json lists none under \"writes\").",
            manifest.name
        ));
    }
    let data = data_folder(&host.setup.user, &manifest.id);
    Ok(Rule::In(allowed_write_folders(manifest, &data)))
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
}

/// The file's path with its folder as the system names it, when the rule allows it.
fn checked_path(path: &Path, rule: &Rule, manifest: &Manifest) -> Result<PathBuf, String> {
    let shown = path.display();
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(format!("{shown}: a file to write must have a whole path."));
    }
    let name = file_name(path);
    if name.is_empty()
        || name.contains(':')
        || name.starts_with('.')
        || name.eq_ignore_ascii_case(BACKUP_JSON)
    {
        return Err(format!("{shown}: not a file name Gremlin writes."));
    }
    let parent = path.parent().unwrap_or(path);
    let folder = std::fs::canonicalize(parent)
        .map_err(|_| format!("The folder {} is not there.", parent.display()))?;
    let allowed = match rule {
        Rule::In(folders) => folders.iter().any(|f| same(f, &folder)),
        Rule::Test { root, real } => {
            folder.starts_with(root) && !real.iter().any(|r| folder.starts_with(r))
        }
    };
    if !allowed {
        let hint = if manifest.writes_typed.is_some() {
            " If you typed this folder in the plugin's window, select Allow writing to this folder."
        } else {
            ""
        };
        return Err(format!(
            "{} may not change files in {}.{hint}",
            manifest.name,
            folder.display()
        ));
    }
    let full = folder.join(&name);
    if let Ok(meta) = std::fs::symlink_metadata(&full) {
        if !meta.is_file() || meta.file_type().is_symlink() {
            return Err(format!("{}: not a plain file.", full.display()));
        }
    }
    Ok(full)
}

/// The file's bytes; None when it is not there.
fn read_current(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} can't be read: {e}", path.display())),
        Ok(meta) if meta.len() > MAX_READ_BYTES => {
            Err(format!("{} is too big to change.", path.display()))
        }
        Ok(_) => std::fs::read(path)
            .map(Some)
            .map_err(|e| format!("{} can't be read: {e}", path.display())),
    }
}

// ---- backups ------------------------------------------------------------------------------

/// Days since 1970-01-01 as (year, month, day) (the proleptic Gregorian calendar).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `yyyy-MM-dd_HH-mm-ss` in local time.
fn stamp(host: &PluginHost) -> String {
    let secs = host
        .setup
        .clock
        .now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let local = secs + i64::from(gremlin_os_win::process_paths::local_offset(secs).unwrap_or(0));
    let (y, mo, d) = civil(local.div_euclid(86_400));
    let s = local.rem_euclid(86_400);
    format!(
        "{y:04}-{mo:02}-{d:02}_{:02}-{:02}-{:02}",
        s / 3600,
        s % 3600 / 60,
        s % 60
    )
}

/// A backup folder's name: a stamp, maybe `_<n>` after it.
fn is_backup_name(name: &str) -> bool {
    if !name.is_ascii() || name.len() < 19 {
        return false;
    }
    let (base, extra) = name.split_at(19);
    let pattern = b"dddd-dd-dd_dd-dd-dd";
    base.len() == 19
        && base.bytes().zip(pattern.iter()).all(|(c, p)| {
            if *p == b'd' {
                c.is_ascii_digit()
            } else {
                c == *p
            }
        })
        && (extra.is_empty()
            || extra
                .strip_prefix('_')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// Sort key: the stamp, then the `_<n>` number.
fn backup_order(name: &str) -> (String, u64) {
    let (base, extra) = name.split_at(19);
    (
        base.to_owned(),
        extra.trim_start_matches('_').parse().unwrap_or(0),
    )
}

/// A file about to change: its path, its bytes now (None when it doesn't exist yet) and
/// their SHA-256 hex.
type Before = (PathBuf, Option<Vec<u8>>, Option<String>);

/// Makes the backup: a copy of each file that is there, read back, and `backup.json`.
fn make_backup(
    host: &PluginHost,
    id: &str,
    label: &str,
    files: &[Before],
) -> Result<PathBuf, String> {
    let clock = &*host.setup.clock;
    let backups = data_folder(&host.setup.user, id).join(BACKUPS);
    std::fs::create_dir_all(&backups).map_err(|e| format!("{}: {e}", backups.display()))?;
    let when = stamp(host);
    let mut dir = backups.join(&when);
    let mut n = 2;
    while dir.exists() {
        dir = backups.join(format!("{when}_{n}"));
        n += 1;
    }
    std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut listed = Vec::new();
    for (path, before, after_hash) in files {
        let name = file_name(path);
        if let Some(bytes) = before {
            let copy = dir.join(&name);
            write_bytes_unnoted(&copy, bytes, clock).map_err(|e| e.to_string())?;
            let back = std::fs::read(&copy).map_err(|e| format!("{}: {e}", copy.display()))?;
            if back != *bytes {
                return Err(format!("{} did not read back as written.", copy.display()));
            }
        }
        listed.push(json!({
            "path": path.display().to_string(),
            "name": name,
            "existed": before.is_some(),
            "sha256Before": before.as_deref().map(sha256_hex).unwrap_or_default(),
            "sha256After": after_hash.clone().unwrap_or_default(),
        }));
    }
    let info = json!({"when": when, "label": label, "plugin": id, "files": listed});
    let text = serde_json::to_string_pretty(&info).unwrap_or_default();
    write_bytes_unnoted(&dir.join(BACKUP_JSON), text.as_bytes(), clock)
        .map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Keeps the newest [`KEEP_BACKUPS`] backup folders; only backup folders inside the
/// plugin's `backups` folder are removed.
fn prune_backups(host: &PluginHost, id: &str) {
    let backups = data_folder(&host.setup.user, id).join(BACKUPS);
    let Ok(read) = std::fs::read_dir(&backups) else {
        return;
    };
    let mut found: Vec<(String, PathBuf)> = read
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, _)| is_backup_name(name))
        .collect();
    found.sort_by_key(|(name, _)| backup_order(name));
    let extra = found.len().saturating_sub(KEEP_BACKUPS);
    for (_, path) in found.into_iter().take(extra) {
        if let Err(error) = std::fs::remove_dir_all(&path) {
            ::log::warn!(target: "system", "Plugin {id}: an old backup {}: {error}", path.display());
        }
    }
}

// ---- the write ------------------------------------------------------------------------

/// Puts the files written so far back as `before` has them (newest first).
fn roll_back(host: &PluginHost, done: &[(PathBuf, Option<Vec<u8>>)]) -> Vec<String> {
    let mut failed = Vec::new();
    for (path, before) in done.iter().rev() {
        let result = match before {
            Some(bytes) => {
                write_bytes_unnoted(path, bytes, &*host.setup.clock).map_err(|e| e.to_string())
            }
            None if path.exists() => std::fs::remove_file(path).map_err(|e| e.to_string()),
            None => Ok(()),
        };
        if let Err(error) = result {
            ::log::error!(target: "system", "Putting back {}: {error}", path.display());
            failed.push(file_name(path));
        }
    }
    failed
}

/// One file written (or removed) and read back.
fn write_one(host: &PluginHost, path: &Path, new: Option<&[u8]>) -> Result<(), String> {
    match new {
        Some(bytes) => {
            write_bytes_unnoted(path, bytes, &*host.setup.clock).map_err(|e| e.to_string())?;
            let back = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            if sha256_hex(&back) != sha256_hex(bytes) {
                return Err(format!("{} did not read back as written.", file_name(path)));
            }
        }
        None => {
            if path.exists() {
                host.setup.world.to_recycle_bin(path)?;
            }
            if path.exists() {
                return Err(format!("{} could not be removed.", file_name(path)));
            }
        }
    }
    Ok(())
}

/// What a finished write leaves.
struct Done {
    backup: PathBuf,
    step: Step,
    paths: Vec<PathBuf>,
}

/// The shared write (apply, Undo and History Restore): checks, backup, writes with
/// read-back and roll back, backups pruned, one History entry.
fn write_set(
    host: &Arc<PluginHost>,
    manifest: &Manifest,
    label: &str,
    changes: Vec<Change>,
) -> Result<Done, Fail> {
    if changes.is_empty() {
        return Err(Fail::Other("There are no files to write.".into()));
    }
    if changes.len() > MAX_FILES {
        return Err(Fail::Other(format!(
            "At most {MAX_FILES} files can be written at once."
        )));
    }
    let rule = rule_for(host, manifest).map_err(Fail::Other)?;
    // Checked and read, all before anything is written.
    let mut plan: Vec<Planned> = Vec::new();
    for change in changes {
        let path = checked_path(&change.path, &rule, manifest).map_err(Fail::Other)?;
        if plan
            .iter()
            .any(|(p, _, _)| file_name(p).eq_ignore_ascii_case(&file_name(&path)))
        {
            return Err(Fail::Other(format!(
                "{} is in the list twice.",
                file_name(&path)
            )));
        }
        if change
            .new
            .as_ref()
            .is_some_and(|b| b.len() > MAX_FILE_BYTES)
        {
            return Err(Fail::Other(format!(
                "{} is too big to write.",
                file_name(&path)
            )));
        }
        let current = read_current(&path).map_err(Fail::Other)?;
        if let Some(expect) = &change.expect {
            let now = current.as_deref().map(sha256_hex).unwrap_or_default();
            if !now.eq_ignore_ascii_case(expect.trim()) {
                return Err(Fail::Stale(format!(
                    "{} changed since it was read. Nothing was written; try again.",
                    file_name(&path)
                )));
            }
        }
        plan.push((path, current, change.new));
    }
    let listed: Vec<Before> = plan
        .iter()
        .map(|(p, before, new)| (p.clone(), before.clone(), new.as_deref().map(sha256_hex)))
        .collect();
    let backup = make_backup(host, &manifest.id, label, &listed).map_err(|e| {
        Fail::Other(format!(
            "The backup could not be made, so nothing was written: {e}"
        ))
    })?;
    let mut done: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    for (path, before, new) in &plan {
        done.push((path.clone(), before.clone()));
        if let Err(error) = write_one(host, path, new.as_deref()) {
            let failed = roll_back(host, &done);
            // Our own writes and put-backs are not news to the plugin (item 15).
            let touched: Vec<PathBuf> = done.iter().map(|(p, _)| p.clone()).collect();
            host.watch_rebaseline(&manifest.id, &touched);
            let back = if failed.is_empty() {
                "Every file was put back from the backup.".to_owned()
            } else {
                format!(
                    "{} could not be put back; the copies are in {}.",
                    failed.join(", "),
                    backup.display()
                )
            };
            ::log::error!(target: "system", "Plugin {}: writing {}: {error}", manifest.id, path.display());
            return Err(Fail::Other(format!("{error} {back}")));
        }
    }
    // The folder watch takes these as they are now: the plugin is not told of its own write
    // (gripe list 2 item 15).
    let written: Vec<PathBuf> = plan.iter().map(|(p, _, _)| p.clone()).collect();
    host.watch_rebaseline(&manifest.id, &written);
    prune_backups(host, &manifest.id);
    record(host, manifest, label, &backup, &plan);
    let step = Step {
        label: label.to_owned(),
        files: plan
            .iter()
            .map(|(path, before, new)| StepFile {
                path: path.clone(),
                before: before.clone(),
                after_hash: new.as_deref().map(sha256_hex).unwrap_or_default(),
            })
            .collect(),
    };
    let paths = plan.into_iter().map(|(p, _, _)| p).collect();
    ::log::info!(target: "system", "Plugin {}: {label} (backup {})", manifest.id, backup.display());
    Ok(Done {
        backup,
        step,
        paths,
    })
}

/// The History entry (one per write): each side lists the files with a kept copy.
fn record(
    host: &Arc<PluginHost>,
    manifest: &Manifest,
    label: &str,
    backup: &Path,
    plan: &[Planned],
) {
    let Some(history) = history_of(host) else {
        return;
    };
    let before = side_files(&history, plan, |t| t.1.as_ref());
    let after = side_files(&history, plan, |t| t.2.as_ref());
    let _id = history.record(
        "settings",
        label,
        json!({
            "plugin": manifest.id,
            "name": manifest.name,
            "backup": backup.display().to_string(),
        }),
        before,
        after,
        PLUGIN_FILE_KIND,
    );
}

type Planned = (PathBuf, Option<Vec<u8>>, Option<Vec<u8>>);

/// One side of the entry: `{"files": [{"path", "exists", "sha256", "keptFile"?}]}`.
fn side_files(
    history: &History,
    plan: &[Planned],
    pick: impl Fn(&Planned) -> Option<&Vec<u8>>,
) -> Value {
    let files: Vec<Value> = plan
        .iter()
        .map(|item| {
            let bytes = pick(item);
            let mut file = json!({
                "path": item.0.display().to_string(),
                "exists": bytes.is_some(),
                "sha256": bytes.map(|b| sha256_hex(b)).unwrap_or_default(),
            });
            if let Some(b) = bytes {
                let kept = history.keep_file(b, &file_name(&item.0));
                if !kept.is_empty() {
                    file["keptFile"] = kept.into();
                }
            }
            file
        })
        .collect();
    json!({ "files": files })
}

fn answer(ok: bool, text: &str) -> String {
    json!({"ok": ok, "text": text}).to_string()
}

fn refused(text: &str) -> String {
    json!({"ok": false, "error": text, "text": text}).to_string()
}

// ---- what the port calls --------------------------------------------------------------------

/// Writes a plugin's plan (`{files: [{path, bytes_b64, expectHash}], label}`): answers
/// `{ok, backup, text}` or `{ok: false, error, text}`.
pub(crate) fn apply_files(host: &Arc<PluginHost>, id: &str, plan_json: &str) -> String {
    let Some(found) = host.found(id) else {
        return refused("That plugin is no longer in the plugins folder.");
    };
    let manifest = found.manifest;
    let plan: Value = match serde_json::from_str(plan_json) {
        Ok(v) => v,
        Err(e) => return refused(&format!("The plugin's plan is not valid JSON: {e}.")),
    };
    let Some(items) = plan.get("files").and_then(Value::as_array) else {
        return refused("The plugin's plan has no \"files\" list.");
    };
    let mut changes = Vec::new();
    for item in items {
        let Some(path) = item.get("path").and_then(Value::as_str) else {
            return refused("A file in the plugin's plan has no \"path\".");
        };
        let Some(b64) = item.get("bytes_b64").and_then(Value::as_str) else {
            return refused(&format!("{path}: the plan has no \"bytes_b64\"."));
        };
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else {
            return refused(&format!("{path}: \"bytes_b64\" is not base64."));
        };
        let expect = item
            .get("expectHash")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        changes.push(Change {
            path: PathBuf::from(path),
            new: Some(bytes),
            expect: Some(expect),
        });
    }
    let label = plan
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.chars().count() <= 200 && !l.chars().any(char::is_control))
        .map_or_else(|| format!("{} changed files", manifest.name), str::to_owned);
    match write_set(host, &manifest, &label, changes) {
        Ok(done) => {
            let text = format!(
                "Written: {}. A copy of what it replaced is in {}.",
                names(&done.paths),
                done.backup.display()
            );
            with_wired(host, |w| {
                let steps = w.undo.entry(id.to_owned()).or_default();
                steps.push(done.step);
                if steps.len() > UNDO_STEPS {
                    steps.remove(0);
                }
            });
            json!({"ok": true, "backup": done.backup.display().to_string(), "text": text})
                .to_string()
        }
        Err(fail) => refused(&fail.text()),
    }
}

/// Takes back the plugin's last file write (`{ok, text}`), only while the files still hold
/// what was written.
pub(crate) fn undo_files(host: &Arc<PluginHost>, id: &str) -> String {
    let Some(found) = host.found(id) else {
        return answer(false, "That plugin is no longer in the plugins folder.");
    };
    let Some(step) = with_wired(host, |w| w.undo.get_mut(id).and_then(Vec::pop)) else {
        return answer(false, "There's nothing to undo.");
    };
    // Newest first: a switch written last is put back first.
    let changes: Vec<Change> = step
        .files
        .iter()
        .rev()
        .map(|f| Change {
            path: f.path.clone(),
            new: f.before.clone(),
            expect: Some(f.after_hash.clone()),
        })
        .collect();
    let label = format!("Undo {}", step.label);
    match write_set(host, &found.manifest, &label, changes) {
        Ok(done) => answer(true, &format!("Put back: {}.", names(&done.paths))),
        Err(Fail::Stale(_)) => {
            let names = names(
                &step
                    .files
                    .iter()
                    .map(|f| f.path.clone())
                    .collect::<Vec<_>>(),
            );
            with_wired(host, |w| {
                w.undo.entry(id.to_owned()).or_default().push(step)
            });
            answer(
                false,
                &format!(
                    "{names} changed after Gremlin wrote it, so Undo left it as it is. Tools › History can still restore it."
                ),
            )
        }
        Err(Fail::Other(text)) => {
            with_wired(host, |w| {
                w.undo.entry(id.to_owned()).or_default().push(step)
            });
            answer(false, &text)
        }
    }
}

/// One file job at a time (Apply and Undo of every plugin), off the window thread.
static FILE_JOBS: Mutex<()> = Mutex::new(());

/// M8: [`apply_files`] on a thread of its own; `answer` gets its reply when it is done.
pub(crate) fn apply_files_later(
    host: &Arc<PluginHost>,
    id: &str,
    plan_json: &str,
    answer: PortAnswer,
) {
    let (host, plugin, plan) = (Arc::clone(host), id.to_owned(), plan_json.to_owned());
    run_later(id, answer, move || apply_files(&host, &plugin, &plan));
}

/// M8: [`undo_files`] on a thread of its own; `answer` gets its reply when it is done.
pub(crate) fn undo_files_later(host: &Arc<PluginHost>, id: &str, answer: PortAnswer) {
    let (host, plugin) = (Arc::clone(host), id.to_owned());
    run_later(id, answer, move || undo_files(&host, &plugin));
}

/// Runs one file job on its own named thread (jobs one at a time); the windows hear that
/// Undo may have changed, then `answer` gets the reply. A thread that can't start is answered
/// at once.
fn run_later(id: &str, answer: PortAnswer, work: impl FnOnce() -> String + Send + 'static) {
    let answer = Arc::new(Mutex::new(Some(answer)));
    let slot = Arc::clone(&answer);
    let started = threads::start(
        &format!("plugin files {id}"),
        move || {
            let reply = {
                let _one_at_a_time = lock(&FILE_JOBS);
                work()
            };
            plugins_port::tell(PortEvent::UndoChanged);
            let taken = lock(&slot).take();
            if let Some(answer) = taken {
                answer(reply);
            }
        },
        None,
    );
    if let Err(error) = started {
        let taken = lock(&answer).take();
        if let Some(answer) = taken {
            answer(refused(&format!(
                "Gremlin could not start the file work: {error}"
            )));
        }
    }
}

/// The plugin has a file write its window can undo.
pub(crate) fn can_undo(host: &Arc<PluginHost>, id: &str) -> bool {
    with_wired(host, |w| w.undo.get(id).is_some_and(|s| !s.is_empty()))
}

/// History's Restore of a `plugin-file` entry (through `AppHistoryHost`): the host that
/// [`install`] was given.
pub(crate) fn restore_from_history(
    entry: &Entry,
    which: &str,
    kept: &dyn KeptFiles,
) -> (bool, String) {
    let host = {
        let all = lock(&WIRED);
        all.iter()
            .rev()
            .filter(|w| w.history.is_some())
            .find_map(|w| w.host.upgrade())
    };
    match host {
        Some(host) => restore_entry(&host, entry, which, kept),
        None => (false, "The program is still starting.".into()),
    }
}

/// Puts the entry's files back as `which` has them, through [`write_set`] (the same folder
/// check, a backup of what is there now, read-back). No stale check: the backup keeps what
/// is replaced.
pub(crate) fn restore_entry(
    host: &Arc<PluginHost>,
    entry: &Entry,
    which: &str,
    kept: &dyn KeptFiles,
) -> (bool, String) {
    let subject = entry.get("subject").cloned().unwrap_or(Value::Null);
    let id = subject.get("plugin").and_then(Value::as_str).unwrap_or("");
    let Some(found) = host.found(id) else {
        return (
            false,
            format!("The plugin that wrote these files ({id}) is no longer installed, so they can't be put back."),
        );
    };
    let files = entry
        .get(which)
        .and_then(|s| s.get("files"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut changes = Vec::new();
    for file in &files {
        let path = PathBuf::from(file.get("path").and_then(Value::as_str).unwrap_or(""));
        let exists = file.get("exists").and_then(Value::as_bool).unwrap_or(false);
        let new = if exists {
            let name = file.get("keptFile").and_then(Value::as_str).unwrap_or("");
            match kept.kept_file(name) {
                Some(bytes) => Some(bytes),
                None => {
                    return (
                        false,
                        format!("History no longer has its copy of {}.", file_name(&path)),
                    )
                }
            }
        } else {
            None
        };
        changes.push(Change {
            path,
            new,
            expect: None,
        });
    }
    if which == "before" {
        changes.reverse();
    }
    let word = History::restore_word(which);
    let title = entry.get("title").and_then(Value::as_str).unwrap_or("");
    match write_set(host, &found.manifest, &format!("{word}: {title}"), changes) {
        Ok(done) => (true, format!("{word} {}.", names(&done.paths))),
        Err(fail) => (false, fail.text()),
    }
}

#[cfg(test)]
mod tests;
