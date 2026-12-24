// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): **Save Zip and Convert** (16 S286-S297). In this order, so a crash never
//! leaves a file half written and a failed file stays in its place (16 S291, S296): the zip of
//! every original, read back; then for each file: its conversion into a part file beside it, the
//! part file read back and checked (16 S292); only when the check passes is the original moved
//! into the Old layout folder (keeping its place) and the part file renamed to the old name
//! (16 S289). A file outside the data folder is converted in its own place (16 S303). Files are
//! written only through the ports, never through History (16 S293).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::check::{same_meaning, same_meaning_roots};
use super::convert::{
    convert_osc, convert_pack, convert_profile_text, convert_recovery, wires_root,
};
use super::originals_zip::{self, part_path};
use super::{ConvertPlan, ConvertPorts, KeptByHand, PlanItem, OLD_FOLDER};
use crate::device_zip::{GMAP_JSON, WIRES_ENTRY};
use crate::profile_model::random_uuid;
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

/// The converted bytes, what was kept by hand, and the copies made (for OSC's rows).
type Done = (
    Option<Vec<u8>>,
    Vec<KeptByHand>,
    HashMap<String, Vec<String>>,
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
            Ok((Some(text.into_bytes()), done.kept, done.copies))
        }
        Carrier::Pack => {
            let (bytes, kept) = convert_pack(&original.bytes, new_id).map_err(|e| e.to_string())?;
            Ok((Some(bytes), kept, HashMap::new()))
        }
        Carrier::Recovery => {
            let (text, kept) =
                convert_recovery(&text_of(&original.bytes)?, new_id).map_err(|e| e.to_string())?;
            Ok((Some(text.into_bytes()), kept, HashMap::new()))
        }
        Carrier::Osc => {
            let text =
                convert_osc(&text_of(&original.bytes)?, copies).map_err(|e| e.to_string())?;
            Ok((text.map(String::into_bytes), Vec::new(), HashMap::new()))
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

/// Writes the converted bytes as a part file, reads them back and checks them, then puts them in
/// place: the original into the Old layout folder first, unless it is converted in its own place.
fn put_in_place(
    ports: &dyn ConvertPorts,
    original: &Original<'_>,
    new: &[u8],
    old_folder: &Path,
) -> Result<bool, String> {
    let fs = ports.fs();
    let item = original.item;
    let part = part_path(&item.path);
    let saved = |e: std::io::Error| format!("The converted file couldn't be saved: {e}");
    let checked = fs
        .write(&part, new)
        .map_err(saved)
        .and_then(|()| fs.read(&part).map_err(saved))
        .and_then(|back| check(original.carrier, &original.bytes, &back));
    if let Err(why) = checked {
        let _ = fs.remove(&part);
        return Err(why);
    }
    if item.in_place {
        return fs.rename(&part, &item.path).map(|()| false).map_err(|e| {
            let _ = fs.remove(&part);
            saved(e)
        });
    }
    let kept = old_folder.join(&item.zip_name);
    if original.at != kept {
        let moved = kept
            .parent()
            .map_or(Ok(()), |folder| fs.create_dir_all(folder))
            .and_then(|()| fs.rename(&item.path, &kept));
        if let Err(e) = moved {
            let _ = fs.remove(&part);
            return Err(saved(e));
        }
    }
    // The original is safe in the Old layout folder; a crash here lists it again (16 S280).
    fs.rename(&part, &item.path).map(|()| true).map_err(saved)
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
    let mut copies: HashMap<String, Vec<String>> = HashMap::new();
    let mut new_id = random_uuid;
    for (n, original) in originals.iter().enumerate() {
        progress(Progress {
            file: original.item.shown.clone(),
            n: u32::try_from(n + 1).unwrap_or(u32::MAX),
            of,
        });
        let done = convert(original, &copies, &mut new_id).and_then(|(new, kept, made)| {
            let moved = match &new {
                Some(bytes) => put_in_place(ports, original, bytes, &old_folder)?,
                // Nothing to change (an OSC file whose rows name no split action).
                None => false,
            };
            Ok((kept, made, moved))
        });
        match done {
            Ok((kept, made, moved)) => {
                copies.extend(made);
                if moved || original.at != original.item.path {
                    report.old_folder = Some(old_folder.clone());
                }
                report.converted.push((original.item.clone(), kept));
            }
            Err(why) => {
                if original.at != original.item.path {
                    report.old_folder = Some(old_folder.clone());
                }
                report.failed.push((original.item.clone(), why));
            }
        }
    }
    report
}
