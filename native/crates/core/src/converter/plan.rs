// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the list of old files (16 S277): every folder the program's settings name,
//! wherever it points (Profiles, the Device Library, recovery copies, the modules folder with
//! OSC's file). A file under the data folder is moved into the Old layout folder once converted
//! (16 S289); a file in a folder set elsewhere is converted in its own place, its original in the
//! zip under its folder's name (16 S286, S303). Files and the Recycle Bin are ports, so tests use
//! temporary folders and fakes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::convert::{convert_osc, convert_profile_text, merge_copies};
use super::detect::{is_old_layout_pack, is_old_layout_profile, is_old_layout_recovery};
use super::originals_zip::part_path;
use super::OLD_FOLDER;
use crate::data_folder::DataFolders;
use crate::naming;
use crate::stores::{LibraryFile, RecoveryCopy};

/// ONE-TIME (OT-8): the files a conversion reads, writes, moves and removes.
pub trait ConvertFs {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    /// Flushes the file's bytes to the disk before it returns (16 S291; box review E-2): the
    /// conversion calls it on every part file before renaming it, so a power cut never leaves a
    /// torn file under the old name. The real port calls [`flush_to_disk`].
    fn sync(&self, path: &Path) -> std::io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove(&self, path: &Path) -> std::io::Result<()>;
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()>;
    /// Files under `folder`, every depth.
    fn list(&self, folder: &Path) -> std::io::Result<Vec<PathBuf>>;
    fn size(&self, path: &Path) -> std::io::Result<u64>;
}

/// ONE-TIME (OT-8): flushes a written file to the disk (`File::sync_all`, FlushFileBuffers on
/// Windows, which needs the file open for writing).
pub fn flush_to_disk(path: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)?
        .sync_all()
}

/// ONE-TIME (OT-8): what a conversion reaches the program for.
pub trait ConvertPorts {
    fn fs(&self) -> &dyn ConvertFs;
    /// Sends the folder to the Recycle Bin (01 S250).
    fn trash(&self, folder: &Path) -> Result<(), String>;
    fn now(&self) -> SystemTime;
}

/// ONE-TIME (OT-8): one old file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItem {
    pub path: PathBuf,
    /// "device · configuration", "autosaved"...: what the window lists.
    pub shown: String,
    pub bytes: u64,
    /// Its name in the zip: its place under the data folder, or `Profiles/…`,
    /// `Device Library/…` for a folder set elsewhere (16 S286).
    pub zip_name: String,
    /// Converted in its own place, its original in the zip only (16 S289, S303).
    pub in_place: bool,
}

/// ONE-TIME (OT-8): every old file, under the window's headings (16 S277).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConvertPlan {
    pub profiles: Vec<PlanItem>,
    pub configurations: Vec<PlanItem>,
    pub recovery: Vec<PlanItem>,
    pub osc: Option<PlanItem>,
    /// The data folder, which receives the Old layout folder (16 S289).
    pub data_folder: PathBuf,
}

impl ConvertPlan {
    /// Every file, in the order they are converted: profiles first (their copies change OSC's
    /// rows), OSC last.
    pub fn items(&self) -> Vec<&PlanItem> {
        self.profiles
            .iter()
            .chain(&self.configurations)
            .chain(&self.recovery)
            .chain(&self.osc)
            .collect()
    }

    pub fn count(&self) -> usize {
        self.items().len()
    }

    /// True when there is nothing to convert: the window doesn't open (16 S277).
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Adds another plan's files (a last profile outside the scanned folders, from [`single`]).
    pub fn extend(&mut self, other: ConvertPlan) {
        for item in other.items() {
            let known = self.items().iter().any(|i| same_path(&i.path, &item.path));
            if known {
                continue;
            }
            let item = item.clone();
            if other.profiles.contains(&item) {
                self.profiles.push(item);
            } else if other.configurations.contains(&item) {
                self.configurations.push(item);
            } else if other.recovery.contains(&item) {
                self.recovery.push(item);
            } else if self.osc.is_none() {
                self.osc = Some(item);
            }
        }
    }
}

fn lower(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

fn same_path(a: &Path, b: &Path) -> bool {
    lower(a) == lower(b)
}

/// `path` below `base` as `a/b/c` (letter case ignored, as on Windows); None when it isn't.
pub(super) fn relative(base: &Path, path: &Path) -> Option<String> {
    let base = lower(base);
    let full: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let starts = full.len() > base.len()
        && full
            .iter()
            .zip(&base)
            .all(|(part, b)| part.to_lowercase() == *b);
    starts.then(|| full[base.len()..].join("/"))
}

/// The zip name and the in-place flag of a file of the folder `dir` (shown in the zip as
/// `folder` when it is outside the data folder).
fn placing(data: &Path, dir: &Path, folder: &str, path: &Path) -> (String, bool) {
    match relative(data, path) {
        Some(inside) => (inside, false),
        None => {
            let rest = relative(dir, path).unwrap_or_else(|| file_name(path));
            (format!("{folder}/{rest}"), true)
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(extension))
}

fn text_of(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned()
}

/// The folders the scan reads, each with the name its files get in the zip when it is outside
/// the data folder.
struct Folders {
    data: PathBuf,
    old: PathBuf,
    profiles: PathBuf,
    library: PathBuf,
    recovery: PathBuf,
    modules: PathBuf,
    osc: PathBuf,
}

impl Folders {
    fn of(data: &DataFolders) -> Self {
        let root = PathBuf::from(data.data_folder());
        let modules = data.modules_dir();
        Self {
            old: root.join(OLD_FOLDER),
            recovery: root.join("recovery"),
            osc: modules.join("OSC").join("module.json"),
            modules,
            profiles: data.profiles_dir(),
            library: data.library_dir(),
            data: root,
        }
    }

    /// Files under `dir`, the Old layout folder and part files left out.
    fn files(&self, fs: &dyn ConvertFs, dir: &Path, extension: &str) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs
            .list(dir)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| has_extension(p, extension) && relative(&self.old, p).is_none())
            .collect();
        found.sort();
        found
    }
}

fn item(path: &Path, shown: String, bytes: usize, placed: (String, bool)) -> PlanItem {
    PlanItem {
        path: path.to_path_buf(),
        shown,
        bytes: bytes as u64,
        zip_name: placed.0,
        in_place: placed.1,
    }
}

/// ONE-TIME (OT-8): every old file in the folders `data` names (16 S277, S279, S280). A file moved
/// into the Old layout folder whose place is still empty (a run that stopped, 16 S291) is listed
/// again; the converted files' originals there are not.
pub fn scan(data: &DataFolders, ports: &dyn ConvertPorts) -> ConvertPlan {
    let folders = Folders::of(data);
    let fs = ports.fs();
    let mut plan = ConvertPlan {
        data_folder: folders.data.clone(),
        ..ConvertPlan::default()
    };
    let mut old_profiles: Vec<String> = Vec::new();
    for path in folders.files(fs, &folders.profiles, "xml") {
        let Ok(bytes) = fs.read(&path) else { continue };
        let text = text_of(&bytes);
        if is_old_layout_profile(&text) {
            let shown = relative(&folders.profiles, &path).unwrap_or_else(|| file_name(&path));
            let placed = placing(&folders.data, &folders.profiles, "Profiles", &path);
            plan.profiles.push(item(&path, shown, bytes.len(), placed));
            old_profiles.push(text);
        }
    }
    plan.configurations = configurations(&folders, fs);
    for path in folders.files(fs, &folders.recovery, "json") {
        let Ok(bytes) = fs.read(&path) else { continue };
        let text = text_of(&bytes);
        if is_old_layout_recovery(&text) {
            let copy = RecoveryCopy::read(&text).ok();
            let shown = copy
                .as_ref()
                .map(|c| file_name(Path::new(&c.path)))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "unsaved profile".to_owned());
            old_profiles.extend(copy.map(|c| c.xml));
            let placed = placing(&folders.data, &folders.recovery, "Recovery", &path);
            plan.recovery.push(item(&path, shown, bytes.len(), placed));
        }
    }
    left_in_old_folder(&folders, fs, &mut plan, &mut old_profiles);
    if plan.osc.is_none() {
        plan.osc = osc_item(&folders, fs, &old_profiles);
    }
    plan
}

/// Library configurations in the old layout, named "device · configuration" (an autosave marked).
fn configurations(folders: &Folders, fs: &dyn ConvertFs) -> Vec<PlanItem> {
    let Ok(bytes) = fs.read(&folders.library.join("library.json")) else {
        return Vec::new();
    };
    let Ok(file) = LibraryFile::read(&text_of(&bytes)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for device in file.devices() {
        let text = |value: &serde_json::Value, key: &str| {
            naming::clean(
                value
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(""),
            )
        };
        let device_name = text(device, "name");
        let setups = device.get("setups").and_then(serde_json::Value::as_array);
        for setup in setups.into_iter().flatten() {
            let Some(file) = setup.get("file").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let path = folders.library.join(file);
            let Ok(bytes) = fs.read(&path) else { continue };
            if !is_old_layout_pack(&bytes) {
                continue;
            }
            let mut shown = format!("{device_name} · {}", text(setup, "name"));
            if setup.get("origin").and_then(serde_json::Value::as_str) == Some("autosave") {
                shown.push_str(" (autosaved)");
            }
            let placed = placing(&folders.data, &folders.library, "Device Library", &path);
            out.push(item(&path, shown, bytes.len(), placed));
        }
    }
    out
}

/// Originals in the Old layout folder whose place has no file and still has its part file: a run
/// stopped after the move and before the last rename (16 S280, S291). Listed under their place;
/// the run reads them from the Old layout folder. A converted file the person renamed or deleted
/// leaves no part file, so its original stays where it is (box review E-8).
fn left_in_old_folder(
    folders: &Folders,
    fs: &dyn ConvertFs,
    plan: &mut ConvertPlan,
    old_profiles: &mut Vec<String>,
) {
    for kept in fs.list(&folders.old).unwrap_or_default() {
        let Some(rest) = relative(&folders.old, &kept) else {
            continue;
        };
        let place = folders.data.join(&rest);
        if fs.size(&place).is_ok() || fs.size(&part_path(&place)).is_err() {
            continue;
        }
        let Ok(bytes) = fs.read(&kept) else { continue };
        let entry = item(&place, file_name(&place), bytes.len(), (rest, false));
        let text = text_of(&bytes);
        if relative(&folders.profiles, &place).is_some() && is_old_layout_profile(&text) {
            plan.profiles.push(entry);
            old_profiles.push(text);
        } else if relative(&folders.library, &place).is_some() && is_old_layout_pack(&bytes) {
            plan.configurations.push(entry);
        } else if relative(&folders.recovery, &place).is_some() && is_old_layout_recovery(&text) {
            plan.recovery.push(entry);
        } else if same_path(&place, &folders.osc) {
            plan.osc = Some(entry);
        }
    }
}

/// OSC's module file when a Feedback row names an action the profiles' conversion splits
/// (16 S313).
fn osc_item(folders: &Folders, fs: &dyn ConvertFs, old_profiles: &[String]) -> Option<PlanItem> {
    let bytes = fs.read(&folders.osc).ok()?;
    let mut counter = 0u64;
    let mut new_id = || {
        counter += 1;
        format!("scan-{counter}")
    };
    // The copies an earlier run made, when it stopped before OSC's file (box review E-13).
    let mut copies = stored_copies(fs, &folders.old);
    for text in old_profiles {
        if let Ok(converted) = convert_profile_text(text, &mut new_id) {
            merge_copies(&mut copies, converted.copies);
        }
    }
    if copies.is_empty() || !matches!(convert_osc(&text_of(&bytes), &copies), Ok(Some(_))) {
        return None;
    }
    let placed = placing(&folders.data, &folders.modules, "Modules", &folders.osc);
    Some(item(&folders.osc, "OSC".to_owned(), bytes.len(), placed))
}

/// ONE-TIME (OT-8): a file in the old layout opened from outside the data folder (16 S303): the
/// plan with that one file, converted in its own place. None when it is not in the old layout.
pub fn single(path: &Path, ports: &dyn ConvertPorts) -> Option<ConvertPlan> {
    let bytes = ports.fs().read(path).ok()?;
    let name = file_name(path);
    let entry = item(path, name.clone(), bytes.len(), (name, true));
    let mut plan = ConvertPlan {
        data_folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        ..ConvertPlan::default()
    };
    if is_old_layout_pack(&bytes) {
        plan.configurations.push(entry);
        return Some(plan);
    }
    let text = text_of(&bytes);
    if is_old_layout_profile(&text) {
        plan.profiles.push(entry);
    } else if is_old_layout_recovery(&text) {
        plan.recovery.push(entry);
    } else {
        return None;
    }
    Some(plan)
}

/// ONE-TIME (OT-8): in test mode a zip outside the test home is refused (13 S137, 16 S283); the
/// one place that reads the fence for the zip. None outside test mode and for a zip inside it.
pub fn zip_outside_test_home(zip: &Path, data: &DataFolders) -> Option<String> {
    (!data.allows(zip)).then(|| "In a test copy the zip must be inside the test home.".to_owned())
}

/// ONE-TIME (OT-8): why **Save Zip and Convert** is greyed out for this zip, in one short line
/// (16 S284, S285); None when the zip can be saved there.
pub fn zip_problem(plan: &ConvertPlan, zip: &Path, data: &DataFolders) -> Option<String> {
    if zip.as_os_str().is_empty() {
        return Some("Type or choose where to save the zip.".to_owned());
    }
    if let Some(why) = zip_outside_test_home(zip, data) {
        return Some(why);
    }
    let old = Path::new(&data.data_folder()).join(OLD_FOLDER);
    if same_path(zip, &old) || relative(&old, zip).is_some() {
        return Some(format!(
            "The zip can't go in the {OLD_FOLDER} folder: Delete Old Files… would remove it."
        ));
    }
    if plan.items().iter().any(|i| same_path(&i.path, zip)) {
        return Some("The zip can't replace one of the files it saves.".to_owned());
    }
    if zip.is_dir() {
        return Some("That is a folder: give the zip a file name.".to_owned());
    }
    let folder = zip.parent().filter(|p| !p.as_os_str().is_empty());
    if !folder.is_some_and(Path::is_dir) {
        return Some("That folder doesn't exist, so the zip can't be saved there.".to_owned());
    }
    None
}

/// ONE-TIME (OT-8): the file in the Old layout folder that keeps the copies made so far, for
/// OSC's rows after a run that stopped before OSC's file (box review E-13).
pub(super) const SPLIT_IDS: &str = "split actions.json";

/// ONE-TIME (OT-8): the copies kept by earlier runs (none when there is no such file).
pub(super) fn stored_copies(fs: &dyn ConvertFs, old_folder: &Path) -> HashMap<String, Vec<String>> {
    fs.read(&old_folder.join(SPLIT_IDS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// ONE-TIME (OT-8): keeps `copies` for the next start: a part file, flushed, then renamed.
pub(super) fn store_copies(
    fs: &dyn ConvertFs,
    old_folder: &Path,
    copies: &HashMap<String, Vec<String>>,
) -> std::io::Result<()> {
    let sorted: std::collections::BTreeMap<&String, &Vec<String>> = copies.iter().collect();
    let text = serde_json::to_string_pretty(&sorted).map_err(std::io::Error::other)?;
    let path = old_folder.join(SPLIT_IDS);
    let part = part_path(&path);
    fs.create_dir_all(old_folder)?;
    fs.write(&part, text.as_bytes())?;
    fs.sync(&part)?;
    fs.rename(&part, &path)
}
