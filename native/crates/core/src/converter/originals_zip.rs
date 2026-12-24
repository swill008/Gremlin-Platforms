// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the zip of the originals (16 S286-S288): every original under its place in
//! the data folder, written as a part file, flushed to the disk and renamed, then read back and
//! checked, each entry with the right size, before anything is moved or converted.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::ConvertFs;
use crate::stores::local_zip_stamp;

const DAMAGED: &str = "The zip is damaged or short, so nothing was moved or converted.";

/// The part file a file is written as before it takes its name.
pub(super) fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

fn zip_error(e: impl std::fmt::Display) -> String {
    format!("The zip can't be saved: {e}")
}

/// Writes the zip of `entries` (name in the zip, bytes) at `zip`; answers its size. On a failure
/// nothing is left behind and the reason is in plain words (16 S288).
pub(super) fn save(
    fs: &dyn ConvertFs,
    zip: &Path,
    entries: &[(&str, &[u8])],
    now: SystemTime,
) -> Result<u64, String> {
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(local_zip_stamp(now));
    let mut out = Cursor::new(Vec::new());
    let mut writer = zip::ZipWriter::new(&mut out);
    for (name, data) in entries {
        writer.start_file(*name, options).map_err(zip_error)?;
        writer.write_all(data).map_err(zip_error)?;
    }
    writer.finish().map_err(zip_error)?;
    let bytes = out.into_inner();
    let part = part_path(zip);
    // Flushed to the disk before its rename, so a power cut never leaves a torn zip (E-2).
    if let Err(e) = fs.write(&part, &bytes).and_then(|()| fs.sync(&part)) {
        let _ = fs.remove(&part);
        return Err(zip_error(e));
    }
    if let Err(e) = fs.rename(&part, zip) {
        let _ = fs.remove(&part);
        return Err(zip_error(e));
    }
    Ok(bytes.len() as u64)
}

/// Reads the zip back: every entry is there, readable and of the right size (16 S287).
pub(super) fn check(
    fs: &dyn ConvertFs,
    zip: &Path,
    entries: &[(&str, &[u8])],
) -> Result<(), String> {
    let bytes = fs.read(zip).map_err(|_| DAMAGED.to_owned())?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| DAMAGED.to_owned())?;
    let mut found: HashMap<String, u64> = HashMap::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|_| DAMAGED.to_owned())?;
        let name = file.name().map_err(|_| DAMAGED.to_owned())?.into_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data)
            .map_err(|_| DAMAGED.to_owned())?;
        found.insert(name, data.len() as u64);
    }
    for (name, data) in entries {
        if found.get(*name) != Some(&(data.len() as u64)) {
            return Err(DAMAGED.to_owned());
        }
    }
    Ok(())
}
