// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): **Save Zip and Convert** (16 S286-S297). In this order, so a crash never
//! leaves a file half written and a failed file stays in its place (16 S291, S296): the zip of
//! every original, read back; then for each file: its conversion into a part file beside it, the
//! part file read back, checked (16 S292) and opened with the program's own reader (H9); only
//! when both pass is the original moved into the Old layout folder (keeping its place) and the
//! part file renamed to the old name (16 S289). A file outside the data folder is converted in its own place (16 S303). Files are
//! written only through the ports, never through History (16 S293).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::check::{same_meaning, same_meaning_roots};
use super::convert::{
    convert_osc, convert_profile_text, merge_copies, pack_with_unused, recovery_with_unused,
    wires_root,
};
use super::detect::{is_old_layout_pack, is_old_layout_profile, is_old_layout_recovery};
use super::originals_zip::{self, part_path};
use super::plan::{store_copies, stored_copies};
use super::{ids_from, ConvertPlan, ConvertPorts, KeptByHand, PlanItem, Unused, OLD_FOLDER};
use crate::device_zip::{GMAP_JSON, WIRES_ENTRY};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::{settings, LoadContext, LoadWarning, ProfileModel, Settings};
use crate::profile_xml::{self, Element, Node};
use crate::stores::{ModuleFile, PackMembers, RecoveryCopy, GMAP_VERSION};

/// ONE-TIME (OT-8): the file being done, "n of m" (16 S294).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub file: String,
    pub n: u32,
    pub of: u32,
}

/// ONE-TIME (OT-8): what the run did (16 S295-S297).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub converted: Vec<(PlanItem, Vec<KeptByHand>)>,
    pub failed: Vec<(PlanItem, String)>,
    pub zip: PathBuf,
    pub zip_bytes: u64,
    /// The Old layout folder, when an original is in it.
    pub old_folder: Option<PathBuf>,
    /// Why the zip couldn't be saved or read back: then nothing was moved or converted
    /// (16 S287, S288).
    pub zip_problem: Option<String>,
    /// Each converted file with what no binding of it used (box review E-4, E-5), only the files
    /// that have some.
    pub unused: Vec<(PlanItem, Unused)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Carrier {
    Profile,
    Pack,
    Recovery,
    Osc,
}

struct Original<'p> {
    carrier: Carrier,
    item: &'p PlanItem,
    /// Where the original is now: its place, or the Old layout folder after a run that stopped.
    at: PathBuf,
    bytes: Vec<u8>,
}

fn text_of(bytes: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("It can't be read: {e}"))?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text).to_owned())
}

/// The converted bytes, what was kept by hand, the copies made (for OSC's rows) and what no
/// binding used.
type Done = (
    Option<Vec<u8>>,
    Vec<KeptByHand>,
    HashMap<String, Vec<String>>,
    Unused,
);

fn convert(
    original: &Original<'_>,
    copies: &HashMap<String, Vec<String>>,
    new_id: &mut dyn FnMut() -> String,
) -> Result<Done, String> {
    let bom = original.bytes.starts_with("\u{feff}".as_bytes());
    match original.carrier {
        Carrier::Profile => {
            let done = convert_profile_text(&text_of(&original.bytes)?, new_id)
                .map_err(|e| e.to_string())?;
            let mut text = if bom {
                "\u{feff}".to_owned()
            } else {
                String::new()
            };
            text.push_str(&done.text);
            Ok((Some(text.into_bytes()), done.kept, done.copies, done.unused))
        }
        Carrier::Pack => {
            let (bytes, kept, unused) =
                pack_with_unused(&original.bytes, new_id).map_err(|e| e.to_string())?;
            Ok((Some(bytes), kept, HashMap::new(), unused))
        }
        Carrier::Recovery => {
            let (text, kept, unused) = recovery_with_unused(&text_of(&original.bytes)?, new_id)
                .map_err(|e| e.to_string())?;
            Ok((Some(text.into_bytes()), kept, HashMap::new(), unused))
        }
        Carrier::Osc => {
            let text =
                convert_osc(&text_of(&original.bytes)?, copies).map_err(|e| e.to_string())?;
            Ok((
                text.map(String::into_bytes),
                Vec::new(),
                HashMap::new(),
                Unused::default(),
            ))
        }
    }
}

fn wires_of(bytes: &[u8]) -> Result<(serde_json::Value, Option<serde_json::Value>), String> {
    let pack = PackMembers::read(bytes).map_err(|e| e.to_string())?;
    let member = |name: &str| -> Result<Option<serde_json::Value>, String> {
        pack.members
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| serde_json::from_slice(b).map_err(|e| e.to_string()))
            .transpose()
    };
    let wires = member(WIRES_ENTRY)?.unwrap_or(serde_json::Value::Null);
    Ok((wires, member(GMAP_JSON)?))
}

/// The check of a converted file read back (16 S292).
fn check(carrier: Carrier, old: &[u8], new: &[u8]) -> Result<(), String> {
    match carrier {
        Carrier::Profile => same_meaning(&text_of(old)?, &text_of(new)?),
        Carrier::Pack => {
            let (old_wires, _) = wires_of(old)?;
            let (new_wires, label) = wires_of(new)?;
            let version = label.as_ref().and_then(|l| l.get("version")?.as_i64());
            if version != Some(GMAP_VERSION) {
                return Err("The converted pack doesn't have the new pack number.".to_owned());
            }
            let old_root = wires_root(&old_wires).map_err(|e| e.to_string())?;
            let new_root = wires_root(&new_wires).map_err(|e| e.to_string())?;
            same_meaning_roots(&old_root, &new_root)
        }
        Carrier::Recovery => {
            let read = |b: &[u8]| RecoveryCopy::read(&text_of(b)?).map_err(|e| e.to_string());
            let (before, after) = (read(old)?, read(new)?);
            if before.path != after.path || before.saved_at != after.saved_at {
                return Err("The recovery copy lost its profile or its time.".to_owned());
            }
            same_meaning(&before.xml, &after.xml)
        }
        Carrier::Osc => {
            let read = |b: &[u8]| ModuleFile::read(&text_of(b)?).map_err(|e| e.to_string());
            let (mut before, mut after) = (read(old)?, read(new)?);
            before.doc.remove(crate::osc_files::FEEDBACK_KEY);
            after.doc.remove(crate::osc_files::FEEDBACK_KEY);
            if before != after {
                return Err("OSC's other settings changed.".to_owned());
            }
            Ok(())
        }
    }
}

/// H9 (Q3), 16 S296: the program's own reader opens the converted file read back, as the program
/// opens that kind of file: a profile as Open does ([`ProfileModel::load_python`]), a recovery
/// copy's profile as Restore does, a pack with the device-file reader
/// ([`readable_pack`](crate::library_build::readable_pack)) and then the profile inside it with
/// the profile reader (the lead, 2026-12-24). OSC's file is read by its own reader in [`check`]
/// already. A load warning that says the reader repaired or dropped something fails too, so
/// nothing changes silently; a note passes and is given back for the report (the lead, post-C
/// review N2). `Err` is the reader's reason, or its repairs and drops.
fn opens(carrier: Carrier, new: &[u8]) -> Result<Vec<String>, String> {
    let refused = |e: &dyn std::fmt::Display| format!("The converted file can't be read: {e}");
    let profile = |text: &str| {
        let model = ProfileModel::load_python(text, None, &LoadContext::default())
            .map_err(|e| refused(&e))?;
        let (changed, notes): (Vec<LoadWarning>, Vec<LoadWarning>) = model
            .load_warnings_with_kinds()
            .into_iter()
            .partition(LoadWarning::changes_what_was_read);
        if !changed.is_empty() {
            let said: Vec<&str> = changed.iter().map(LoadWarning::text).collect();
            return Err(refused(&said.join(" ")));
        }
        Ok(notes.iter().map(|n| n.text().to_owned()).collect())
    };
    match carrier {
        Carrier::Profile => profile(&text_of(new)?),
        Carrier::Recovery => {
            let copy = RecoveryCopy::read(&text_of(new)?).map_err(|e| refused(&e))?;
            profile(&copy.xml)
        }
        Carrier::Pack => {
            crate::library_build::readable_pack(new).map_err(|e| refused(&e))?;
            profile(&pack_profile(new)?)
        }
        Carrier::Osc => Ok(Vec::new()),
    }
}

/// The profile inside a pack: its wires' inputs and boxes (the root the check reads) and its
/// modes (a mode with no name is Default, as Import reads it) as a version 17 profile, with the
/// settings a new profile has, as a pack carries none.
fn pack_profile(pack: &[u8]) -> Result<String, String> {
    let (wires, _) = wires_of(pack)?;
    let mut root = wires_root(&wires).map_err(|e| e.to_string())?;
    root.attributes.push((
        "version".to_owned(),
        profile_xml::CURRENT_VERSION.to_string(),
    ));
    let settings = Settings::default().to_element(settings::FALLBACK_MACRO_DELAY);
    root.children.push(Node::Element(settings));
    let mut modes = Element::new("modes");
    for mode in wires["modes"].as_array().into_iter().flatten() {
        let name = mode["name"].as_str().map_or("", str::trim);
        let name = if name.is_empty() { "Default" } else { name };
        modes
            .children
            .push(Node::Element(Element::with_text("mode", name)));
    }
    root.children.push(Node::Element(modes));
    Ok(et_tostring(&root))
}

/// ONE-TIME (OT-8): the check of a converted file against its original (16 S292), the kind of
/// file told by the original, then the program's own reader on the converted file (H9): Delete
/// Old Files runs it again first, so an original goes only when its converted file opens (box
/// review E-2; the lead, 2026-12-24).
pub(super) fn check_again(old: &[u8], new: &[u8]) -> Result<(), String> {
    let carrier = if is_old_layout_pack(old) {
        Carrier::Pack
    } else {
        let text = text_of(old)?;
        if is_old_layout_profile(&text) {
            Carrier::Profile
        } else if is_old_layout_recovery(&text) {
            Carrier::Recovery
        } else {
            Carrier::Osc
        }
    };
    check(carrier, old, new)?;
    opens(carrier, new).map(|_notes| ())
}

/// Writes the converted bytes as a part file, flushes it to the disk (box review E-2), reads it
/// back, checks it and opens it with the program's own reader (H9), then puts it in place: the
/// original into the Old layout folder first, unless it is converted in its own place. `Ok` is
/// whether the original moved, and the reader's notes. When the last rename fails the original
/// goes back in its place, so the place is never left empty (16 S296; box review E-3).
fn put_in_place(
    ports: &dyn ConvertPorts,
    original: &Original<'_>,
    new: &[u8],
    old_folder: &Path,
) -> Result<(bool, Vec<String>), String> {
    let fs = ports.fs();
    let item = original.item;
    let part = part_path(&item.path);
    let saved = |e: std::io::Error| format!("The converted file couldn't be saved: {e}");
    let checked = fs
        .write(&part, new)
        .and_then(|()| fs.sync(&part))
        .map_err(saved)
        .and_then(|()| fs.read(&part).map_err(saved))
        .and_then(|back| {
            check(original.carrier, &original.bytes, &back)?;
            // H9: a file the program wouldn't open is not swapped in; the original stays.
            opens(original.carrier, &back)
        });
    let notes = match checked {
        Ok(notes) => notes,
        Err(why) => {
            let _ = fs.remove(&part);
            return Err(why);
        }
    };
    if item.in_place {
        return fs
            .rename(&part, &item.path)
            .map(|()| (false, notes))
            .map_err(|e| {
                let _ = fs.remove(&part);
                saved(e)
            });
    }
    let kept = old_folder.join(&item.zip_name);
    if original.at != kept {
        let moved = kept
            .parent()
            .map_or(Ok(()), |folder| fs.create_dir_all(folder))
            .and_then(|()| keep_earlier(fs, &kept))
            .and_then(|()| fs.rename(&item.path, &kept));
        if let Err(e) = moved {
            let _ = fs.remove(&part);
            return Err(saved(e));
        }
    }
    // The original is safe in the Old layout folder; a crash here lists it again, as its part
    // file is still beside its place (16 S280, box review E-8).
    let Err(e) = fs.rename(&part, &item.path) else {
        return Ok((true, notes));
    };
    if fs.rename(&kept, &item.path).is_ok() {
        let _ = fs.remove(&part);
        return Err(saved(e));
    }
    // The original stays in the Old layout folder and the part file beside its place, so the next
    // start lists the file again.
    Err(format!(
        "{} The original is in the {OLD_FOLDER} folder; it is listed again at the next start.",
        saved(e)
    ))
}

/// An earlier run's original of the same place, still in the Old layout folder (the person put an
/// old-layout file back where a converted one was), is renamed `<name> (earlier n).<ext>` with the
/// first free number before this original moves in, so the move never replaces it (16 S291). The
/// place's own name stays the original of the file now in the place: Delete Old Files checks that
/// one, and a run that stopped reads it back.
fn keep_earlier(fs: &dyn super::ConvertFs, kept: &Path) -> std::io::Result<()> {
    if fs.size(kept).is_err() {
        return Ok(());
    }
    let text = |part: Option<&std::ffi::OsStr>| part.map(|p| p.to_string_lossy().into_owned());
    let stem = text(kept.file_stem()).unwrap_or_default();
    let extension = text(kept.extension()).map_or_else(String::new, |e| format!(".{e}"));
    for n in 1..=999 {
        let aside = kept.with_file_name(format!("{stem} (earlier {n}){extension}"));
        if fs.size(&aside).is_err() {
            return fs.rename(kept, &aside);
        }
    }
    Err(std::io::Error::other(format!(
        "{} has no free name left for its earlier original in the {OLD_FOLDER} folder.",
        kept.display()
    )))
}

/// ONE-TIME (OT-8): converts every file of the plan, keeping the originals in `zip` (16 S286-S297).
pub fn run(
    plan: &ConvertPlan,
    zip: &Path,
    ports: &dyn ConvertPorts,
    progress: &dyn Fn(Progress),
) -> Report {
    let fs = ports.fs();
    let old_folder = plan.data_folder.join(OLD_FOLDER);
    let mut report = Report {
        converted: Vec::new(),
        failed: Vec::new(),
        zip: zip.to_path_buf(),
        zip_bytes: 0,
        old_folder: None,
        zip_problem: None,
        unused: Vec::new(),
    };
    let carriers = [
        (Carrier::Profile, plan.profiles.iter().collect::<Vec<_>>()),
        (Carrier::Pack, plan.configurations.iter().collect()),
        (Carrier::Recovery, plan.recovery.iter().collect()),
        (Carrier::Osc, plan.osc.iter().collect()),
    ];
    let mut originals = Vec::new();
    for (carrier, items) in carriers {
        for item in items {
            let left = old_folder.join(&item.zip_name);
            let at = if !item.in_place && fs.size(&item.path).is_err() {
                left
            } else {
                item.path.clone()
            };
            match fs.read(&at) {
                Ok(bytes) => originals.push(Original {
                    carrier,
                    item,
                    at,
                    bytes,
                }),
                Err(e) => report
                    .failed
                    .push((item.clone(), format!("It can't be read: {e}"))),
            }
        }
    }
    let entries: Vec<(&str, &[u8])> = originals
        .iter()
        .map(|o| (o.item.zip_name.as_str(), o.bytes.as_slice()))
        .collect();
    let zipped = originals_zip::save(fs, zip, &entries, ports.now())
        .and_then(|size| originals_zip::check(fs, zip, &entries).map(|()| size));
    match zipped {
        Ok(size) => report.zip_bytes = size,
        Err(why) => {
            report.zip_problem = Some(why);
            return report;
        }
    }
    let of = u32::try_from(originals.len()).unwrap_or(u32::MAX);
    // The copies an earlier run made, for OSC's rows after a run that stopped (box review E-13).
    let mut copies = stored_copies(fs, &old_folder);
    for (n, original) in originals.iter().enumerate() {
        // Ids made from the original, so the same file converts the same way each time (E-16).
        let mut new_id = ids_from(&String::from_utf8_lossy(&original.bytes));
        progress(Progress {
            file: original.item.shown.clone(),
            n: u32::try_from(n + 1).unwrap_or(u32::MAX),
            of,
        });
        let done = convert(original, &copies, &mut new_id).and_then(|(new, kept, made, unused)| {
            // The copies are kept before the file is put in place, and taken back if it fails, so
            // a stop between the two still names every copy (box review E-13).
            let mut with = copies.clone();
            merge_copies(&mut with, made);
            let keep = with != copies;
            if keep {
                store_copies(fs, &old_folder, &with).map_err(|e| {
                    format!("The list of split actions for OSC couldn't be saved: {e}")
                })?;
            }
            let moved = match &new {
                Some(bytes) => put_in_place(ports, original, bytes, &old_folder),
                // Nothing to change (an OSC file whose rows name no split action).
                None => Ok((false, Vec::new())),
            };
            if moved.is_err() && keep {
                let _ = store_copies(fs, &old_folder, &copies);
            }
            let (moved, notes) = moved?;
            let mut unused = unused;
            unused.notes = notes;
            Ok((kept, with, moved, unused))
        });
        match done {
            Ok((kept, with, moved, unused)) => {
                copies = with;
                if moved || original.at != original.item.path {
                    report.old_folder = Some(old_folder.clone());
                }
                if !unused.is_empty() {
                    report.unused.push((original.item.clone(), unused));
                }
                report.converted.push((original.item.clone(), kept));
            }
            Err(why) => {
                let left_in_old = !original.item.in_place && fs.size(&original.item.path).is_err();
                if original.at != original.item.path || left_in_old {
                    report.old_folder = Some(old_folder.clone());
                }
                report.failed.push((original.item.clone(), why));
            }
        }
    }
    report
}
