// SPDX-License-Identifier: GPL-3.0-only

//! [`BuildPort`] over the Device Library and the `.gmap` build chain: the glue
//! the old Device Library had in `autosave`, `save_setup`, the keep and `current_pack`, and
//! Save Configuration to Library (S75). The first half of the keep (build and read back each
//! pack) is [`device_zip::keep_drafts`]; the second half (write, read back, list, limit) is
//! [`Library::keep_setups`]. Nothing here touches the disk itself.
//!
//! Spec: `claude/program-map/10-device-library.md` (S12, S14, S16-S20, S22, S73, S75, S81).
//!
//! The old program read the list before it read the profiles, so a damaged list is
//! reported before a profile that can't be read; `keep` checks it first the same way.

use std::io;
use std::path::{Path, PathBuf};

use crate::device_zip::{self, dumps_indent2, GmapEnv, KeepRequest, GMAP_JSON};
use crate::file_refs::Places;
use crate::library::{LabelTexts, LibResult, Library, SetupDraft, SetupRow, GMAP_EXT};
use crate::library_contents::stick_digests;
use crate::library_copy::{BuildPort, CurrentPack, ProfilePort};
use crate::library_profiles::background;
use crate::os_errors::plain_reason;
use crate::profile_model::ProfileModel;
use crate::share_file;
use crate::stores::PackMembers;

/// The Device Library with what builds a stick's `.gmap`.
pub struct LibraryBuild<'a> {
    pub lib: &'a Library,
    pub env: &'a dyn GmapEnv,
    pub profiles: &'a dyn ProfilePort,
}

impl LibraryBuild<'_> {
    /// The keep (the part autosaves and the user's saves share): drafts, then the list.
    fn keep(
        &self,
        name: &str,
        guid: &str,
        paths: &[String],
        req: &KeepRequest<'_>,
        mark_deleted: bool,
    ) -> LibResult {
        let own_name = self.lib.own_name(name, guid);
        if own_name.is_empty() {
            return bad("Choose a device.");
        }
        let title = if req.origin == "autosave" {
            // The reason already starts "Autosave:" (the plan makes it so): the prefix once.
            if req.reason.starts_with("Autosave:") {
                req.reason.to_owned()
            } else {
                format!("Autosave: {}", req.reason)
            }
        } else {
            let shown = self.lib.shown(&own_name, guid);
            let shown = if shown.is_empty() {
                own_name.as_str()
            } else {
                &shown
            };
            format!("Saved {shown} to the Device Library")
        };
        // The list is read first: a damaged one is reported before any profile.
        let damaged = self.lib.list_error();
        if !damaged.is_empty() {
            return bad(damaged);
        }
        match device_zip::keep_drafts(self.env, self.profiles, &own_name, guid, paths, req) {
            Ok(drafts) => self
                .lib
                .keep_setups(&own_name, guid, &drafts, mark_deleted, &title),
            Err(e) => bad(e),
        }
    }
}

/// A configuration the user saves, with every part.
fn users_own<'a>(title: &'a str, description: &'a str) -> KeepRequest<'a> {
    KeepRequest {
        origin: "user",
        own: true,
        reason: "",
        parts: None,
        name: title,
        description,
        keep_damaged: false,
    }
}

fn bad(error: impl Into<String>) -> LibResult {
    LibResult {
        ok: false,
        error: error.into(),
        ..LibResult::default()
    }
}

impl BuildPort for LibraryBuild<'_> {
    /// `autosave` (S16-S20).
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> LibResult {
        let plan = match Library::autosave_plan(trigger, reason) {
            Ok(p) => p,
            Err(e) => return bad(e),
        };
        let paths: &[String] = if plan.with_profiles { profiles } else { &[] };
        let mut out = self.keep(
            name,
            guid,
            paths,
            &KeepRequest {
                origin: "autosave",
                own: false,
                reason: &plan.reason,
                parts: plan.parts.as_deref(),
                name: "",
                description: "",
                keep_damaged: true,
            },
            plan.mark_deleted,
        );
        if !out.ok {
            out.error = format!("The autosave couldn't be kept: {}", out.error);
        }
        out
    }

    /// `current_pack` (S22): the device's checks, then its settings built in memory.
    fn current_pack(
        &self,
        key: &str,
        profile: Option<&ProfileModel>,
    ) -> Result<CurrentPack, String> {
        let Some(row) = self.lib.device(key) else {
            return Err("That device is no longer in the Device Library.".into());
        };
        if row.module.is_empty() && row.state != "connected" {
            return Err(format!(
                "{} has no settings here now: copy one of its configurations instead.",
                row.name
            ));
        }
        let own = if row.own_name.is_empty() {
            row.name.as_str()
        } else {
            row.own_name.as_str()
        };
        device_zip::current_pack(self.env, own, &row.guid, profile)
    }

    /// The device's settings now and its bindings in `profile` (None: none), not kept yet.
    fn draft(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> Result<SetupDraft, String> {
        let own_name = self.lib.own_name(name, guid);
        let paths: Vec<String> = profile.map(str::to_owned).into_iter().collect();
        let req = users_own(title, description);
        device_zip::keep_drafts(self.env, self.profiles, &own_name, guid, &paths, &req)?
            .pop()
            .ok_or_else(|| "Choose a device.".to_owned())
    }

    /// Save Configuration to Library (S75): one configuration of the device, in `setups`.
    fn save_configuration(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> LibResult {
        let paths: Vec<String> = profile.map(str::to_owned).into_iter().collect();
        let req = users_own(title, description);
        self.keep(name, guid, &paths, &req, false)
    }

    /// The digests of the stick now (S82): its settings, and its bindings in `profile`.
    fn digests(&self, name: &str, guid: &str, profile: Option<&ProfileModel>) -> (String, String) {
        stick_digests(self.env, &self.lib.own_name(name, guid), guid, profile)
    }
}

// ---- Export (S14, S44; 08 S57) ------------------------------------------------------

/// What Export of a configuration and of a device's current settings touch outside the Library: the
/// modules folder's boundary and the file the user picked.
pub trait ExportPort {
    /// `store.is_inside(dest)`: `dest` is in the modules folder (or below it).
    fn is_inside_modules(&self, dest: &Path) -> bool;
    /// Writes `data` to `dest` through a temporary file that has its own name, reads the
    /// temporary file back and gives it to `check`, and only then renames it over `dest`:
    /// a file `check` refuses never replaces the old one (08 S110, D-XI-FIXES 3).
    fn write_checked(
        &self,
        dest: &Path,
        data: &[u8],
        check: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<(), SaveFailure>;
    /// `write_failure._write_problem(dest, fallback)`: why a file can't be written
    /// there, in a few words (probes the folder; `fallback` when nothing is wrong).
    fn write_problem(&self, dest: &Path, fallback: &str) -> String;
    /// The folders whose names give the user away: a device file leaves with none of them in
    /// it (`share_file::clean`).
    fn places(&self) -> Places;
}

/// Why [`ExportPort::write_checked`] kept nothing.
#[derive(Debug)]
pub enum SaveFailure {
    /// The file could not be written, read back or renamed.
    NotWritten(io::Error),
    /// The file was written, but `check` refused what was read back (its reason).
    Unreadable(String),
}

/// What `check` of [`ExportPort::write_checked`] is for a device file: the program's own reader
/// must take it.
pub fn readable_pack(bytes: &[u8]) -> Result<(), String> {
    crate::device_pack::read_zip(bytes).map(|_| ())
}

/// `write_failure._write_problem(dest, fallback)`: why a file can't be written at `dest`, in a
/// few words (probes the folder; `fallback` when nothing is wrong). The one owner (J1-G(f)):
/// the Library's export, the Device Mapping Editor and Save Diagnostics all ask it. A bare
/// file name is in the current folder (the parent of a bare name is "."); every OS error reads
/// in `os_errors::plain_reason`'s words (D-WRITE-PROBLEM-ONE).
pub fn write_problem(dest: &Path, fallback: &str) -> String {
    if dest.as_os_str().is_empty() {
        return "the folder doesn't exist".to_owned();
    }
    let folder = match dest.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    if !folder.is_dir() {
        return "the folder doesn't exist".to_owned();
    }
    if dest.is_dir() {
        return "a folder has that name".to_owned();
    }
    if dest.exists() {
        let open = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(dest);
        if let Err(e) = open {
            return plain_reason(&e).into_owned();
        }
    } else {
        let probe = folder.join(format!(".gremlin-probe-{}.tmp", std::process::id()));
        // `create_new`: never truncates a file that already has the probe's name, and only
        // what this call made is removed. A name that is taken shows the folder is writable.
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe);
        match made {
            Ok(file) => {
                drop(file);
                let _ = std::fs::remove_file(&probe);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return plain_reason(&e).into_owned();
            }
        }
    }
    fallback.to_owned()
}

/// The words for a failed save: which file, which folder and why (07 Q19).
pub fn save_failure_text(port: &dyn ExportPort, dest: &Path, failure: &SaveFailure) -> String {
    match failure {
        SaveFailure::NotWritten(_) => {
            export_failure(port, dest, "", "the file couldn't be written there")
        }
        SaveFailure::Unreadable(_) => export_failure(
            port,
            dest,
            "the new file couldn't be read back, so nothing was saved",
            "",
        ),
    }
}

/// `export_*`'s answer: `_result(ok, error)` plus what `save_pack` adds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exported {
    pub ok: bool,
    pub error: String,
    /// The file written (with ".gmap" added when it was missing).
    pub path: String,
    /// `dest.parent.as_uri()`.
    pub folder_url: String,
    /// The device the file is of.
    pub device: String,
    /// "12 KB".
    pub size_text: String,
}

/// The export name (S60) for a name as typed: ".gmap" is added to it, never in place of what
/// follows a dot ("Throttle v2.1" is "Throttle v2.1.gmap"); a name that ends in ".gmap" in any
/// case stays. The one rule Export in the window and in the Library both use.
pub fn gmap_name(typed: &str) -> String {
    let at = typed.len().saturating_sub(GMAP_EXT.len());
    let has = typed.len() > GMAP_EXT.len()
        && typed.is_char_boundary(at)
        && typed[at..].eq_ignore_ascii_case(GMAP_EXT);
    if has {
        typed.to_owned()
    } else {
        format!("{typed}{GMAP_EXT}")
    }
}

/// The export name (S60): `dest` ending in ".gmap"; added when it is missing.
pub fn export_name(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let named = gmap_name(&name);
    if named == name {
        dest.to_path_buf()
    } else {
        dest.with_file_name(named)
    }
}

/// `device_pack.size_text`: "1 byte", "12 bytes", "3.4 KB", "56 KB", "1.2 MB".
pub fn size_text(count: usize) -> String {
    let shown = |value: f64| {
        if value < 10.0 {
            format!("{value:.1}")
        } else {
            format!("{}", value.round_ties_even() as i64)
        }
    };
    if count < 1024 {
        if count == 1 {
            "1 byte".to_owned()
        } else {
            format!("{count} bytes")
        }
    } else if count < 1024 * 1024 {
        format!("{} KB", shown(count as f64 / 1024.0))
    } else {
        format!("{} MB", shown(count as f64 / (1024.0 * 1024.0)))
    }
}

/// `write_failure.export_failure`: which file, which folder and why (07 Q19).
pub fn export_failure(port: &dyn ExportPort, dest: &Path, reason: &str, fallback: &str) -> String {
    let why = if reason.is_empty() {
        port.write_problem(dest, fallback)
    } else {
        reason.to_owned()
    };
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = dest.parent().map(|p| p.display().to_string());
    format!(
        "Export failed. {name} couldn't be written to {}: {why}.",
        folder.unwrap_or_default()
    )
}

/// `Path.as_uri()` of an absolute path ("" for a relative one, where there is no URI).
pub fn as_uri(path: &Path) -> String {
    let text = path.display().to_string().replace('\\', "/");
    let bytes = text.as_bytes();
    let quote = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
                out.push(char::from(b));
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    };
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        format!("file:///{}:{}", &text[..1], quote(&text[2..]))
    } else if text.starts_with("//") {
        format!("file:{}", quote(&text))
    } else if text.starts_with('/') {
        format!("file://{}", quote(&text))
    } else {
        String::new()
    }
}

/// `_bg("export device file", device_pack.save_pack, data, info, dest)`: writes a built
/// `.gmap` to `dest` through the port, read back before it replaces the old file. Inside
/// the Device Library's changes the write and the read back run on a program thread while
/// the window keeps going (10 section 6); callers hold no lock here (LIB-BG-PACKS).
fn save_pack<P: ExportPort + Clone + Send + 'static>(
    port: &P,
    data: &[u8],
    device: &str,
    size: &str,
    dest: &Path,
) -> Exported {
    let (step, bytes, to) = (port.clone(), data.to_vec(), dest.to_path_buf());
    let saved = background("export device file", move || {
        step.write_checked(&to, &bytes, &readable_pack)
    });
    match saved {
        Err(why) => Exported {
            error: export_failure(port, dest, "", &why),
            ..Exported::default()
        },
        Ok(Err(failure)) => Exported {
            error: save_failure_text(port, dest, &failure),
            ..Exported::default()
        },
        Ok(Ok(())) => Exported {
            ok: true,
            path: dest.display().to_string(),
            folder_url: dest.parent().map(as_uri).unwrap_or_default(),
            device: device.to_owned(),
            size_text: size.to_owned(),
            ..Exported::default()
        },
    }
}

/// What an Export says when the device file's `gmap.json` has bytes that aren't UTF-8 (the
/// lead's call under the answer 13 a; its words wait for the user's): the export is refused, the
/// file is never changed.
const EXPORT_UNREADABLE_LABEL: &str =
    "Export failed: some characters in the device file's gmap.json couldn't be read, so nothing was exported.";

/// Why [`labelled`] gave no file: the label's bytes can't be read (its own sentence), or any
/// other plain reason.
#[derive(Debug, PartialEq, Eq)]
enum LabelError {
    Unreadable,
    Other(String),
}

impl From<String> for LabelError {
    fn from(why: String) -> Self {
        Self::Other(why)
    }
}

/// The device file `data` with the texts of its configuration in the label (S73): name,
/// description, Made by and the date it was saved. A file that says the same stays as it is.
fn labelled(data: &[u8], setup: &SetupRow) -> Result<Vec<u8>, LabelError> {
    let mut pack = PackMembers::read(data).map_err(|e| e.to_string())?;
    let Some((_, bytes)) = pack.members.iter_mut().find(|(n, _)| n == GMAP_JSON) else {
        return Err(format!("The file has no {GMAP_JSON}.").into());
    };
    // Read as it is, never with replaced characters: they would go into the exported file.
    let text = std::str::from_utf8(bytes).map_err(|_| LabelError::Unreadable)?;
    let mut head = crate::pyjson::parse(text)?;
    let texts = LabelTexts {
        name: setup.name.clone(),
        made_by: setup.made_by.clone(),
        description: setup.description.clone(),
        made: setup.made.clone(),
    };
    if LabelTexts::of(&head) == texts {
        return Ok(data.to_vec());
    }
    let Some(label) = head.as_object_mut() else {
        return Err(format!("{GMAP_JSON} isn't a label.").into());
    };
    label.insert("name".into(), texts.name.into());
    label.insert("note".into(), texts.description.into());
    label.insert("madeBy".into(), texts.made_by.into());
    label.insert("savedAt".into(), texts.made.into());
    *bytes = (dumps_indent2(&head) + "\n").into_bytes();
    Ok(pack.write().map_err(|e| e.to_string())?)
}

impl LibraryBuild<'_> {
    /// `export_setup` (S14): the configuration's device file with its name, description, Made
    /// by and date, written where the user picked (08 S57: not inside the modules folder;
    /// ".gmap" added when missing), then read back. A line in its own log says where it went.
    pub fn export_setup<P: ExportPort + Clone + Send + 'static>(
        &self,
        key: &str,
        dest: &Path,
        port: &P,
    ) -> Exported {
        let fail = |error: &str| Exported {
            error: error.to_owned(),
            ..Exported::default()
        };
        let data = match self.lib.pack_read(key) {
            None => return fail("That configuration is no longer in the Device Library."),
            Some(Err(why)) => {
                return fail(&format!(
                    "The configuration's device file couldn't be read ({why})."
                ))
            }
            Some(Ok(data)) => data,
        };
        let dest = export_name(dest);
        if port.is_inside_modules(&dest) {
            return fail("A device file can't be saved inside the modules folder. Choose a different folder.");
        }
        // The device's name (`found[0].get("name")`: the list's record, not the setup's).
        let found = self
            .lib
            .devices()
            .into_iter()
            .find(|d| d.setups.iter().any(|s| s.key == key));
        let name = found.as_ref().map(|d| d.name.clone()).unwrap_or_default();
        let Some(setup) = found.and_then(|d| d.setups.into_iter().find(|s| s.key == key)) else {
            return fail("That configuration is no longer in the Device Library.");
        };
        // One that came in from a file goes out as it came (08 S138), but for its texts; any
        // other is cleaned.
        let data = labelled(&data, &setup).and_then(|data| {
            if setup.origin == "pack" {
                Ok(data)
            } else {
                share_file::clean(&data, &port.places()).map_err(LabelError::Other)
            }
        });
        let data = match data {
            Ok(data) => data,
            // Its own sentence already says "Export failed".
            Err(LabelError::Unreadable) => return fail(EXPORT_UNREADABLE_LABEL),
            Err(LabelError::Other(why)) => return fail(&format!("Export failed. {why}")),
        };
        let out = save_pack(port, &data, &name, &size_text(data.len()), &dest);
        if out.ok {
            let file = dest
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.lib.add_history(key, &format!("Exported to {file}"));
        }
        out
    }

    /// `export_current` (S44): a device file of the device's current settings (`built`:
    /// [`BuildPort::current_pack`] of the device with the open profile, made by the caller
    /// while it holds the profile, so the file is written after it lets go), written where
    /// the user picked, as that of a configuration is. No configuration is kept.
    pub fn export_current<P: ExportPort + Clone + Send + 'static>(
        &self,
        device_key: &str,
        dest: &Path,
        built: Result<CurrentPack, String>,
        port: &P,
    ) -> Exported {
        let built = match built {
            Ok(b) => b,
            Err(error) => {
                return Exported {
                    error,
                    ..Exported::default()
                }
            }
        };
        let dest = export_name(dest);
        if port.is_inside_modules(&dest) {
            return Exported {
                error: "A device file can't be saved inside the modules folder. Choose a different folder."
                    .to_owned(),
                ..Exported::default()
            };
        }
        let name = self
            .lib
            .device(device_key)
            .map(|r| r.name)
            .unwrap_or_default();
        let data = match share_file::clean(&built.data, &port.places()) {
            Ok(clean) => clean,
            Err(why) => {
                return Exported {
                    error: format!("Export failed. {why}"),
                    ..Exported::default()
                }
            }
        };
        save_pack(port, &data, &name, &size_text(data.len()), &dest)
    }
}

/// [`ExportPort`] over the disk: `modules` is the modules folder (what Export must not
/// write into).
#[derive(Debug, Clone, Default)]
pub struct DiskExport {
    pub modules: PathBuf,
    /// The user's folder and the profiles folder, hidden in what leaves.
    pub places: Places,
}

/// `Path.resolve()`, as far as the path exists: the folder resolved, the name kept.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(full) = path.canonicalize() {
        return full;
    }
    match (
        path.parent().and_then(|p| p.canonicalize().ok()),
        path.file_name(),
    ) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => path.to_path_buf(),
    }
}

impl ExportPort for DiskExport {
    fn is_inside_modules(&self, dest: &Path) -> bool {
        resolved(dest).starts_with(resolved(&self.modules))
    }

    fn places(&self) -> Places {
        self.places.clone()
    }

    fn write_checked(
        &self,
        dest: &Path,
        data: &[u8],
        check: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<(), SaveFailure> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let folder = dest.parent().unwrap_or(Path::new(""));
        std::fs::create_dir_all(folder).map_err(SaveFailure::NotWritten)?;
        // A short name of its own beside the file: a long file name can't make it too long,
        // and two exports at once never share it.
        let tmp = folder.join(format!(
            ".gremlin-export-{}-{}.tmp",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let done = (|| {
            std::fs::write(&tmp, data).map_err(SaveFailure::NotWritten)?;
            let back = std::fs::read(&tmp).map_err(SaveFailure::NotWritten)?;
            check(&back).map_err(SaveFailure::Unreadable)?;
            std::fs::rename(&tmp, dest).map_err(SaveFailure::NotWritten)
        })();
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    }

    fn write_problem(&self, dest: &Path, fallback: &str) -> String {
        write_problem(dest, fallback)
    }
}

#[cfg(test)]
mod tests;
