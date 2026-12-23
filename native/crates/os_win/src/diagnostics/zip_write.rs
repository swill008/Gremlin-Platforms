// SPDX-License-Identifier: GPL-3.0-only

//! Writing a diagnostics zip (01 S132, S240): its text entries (README.txt first), then the
//! pictures and .gmap files, into a part file that is swapped in, so a failure leaves no half zip.
//! [`write_plan_zip`] reads the plan's files as it writes them (`support.bundle`); a save of the
//! dialog writes the very texts its check read ([`save_checked`], DIAG-FIX3-LEFT 5).

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use gremlin_core::os_errors::{os_error_text_paths, OsStyle};

use super::{
    binary_entries, entries, failure_text, shown, CheckContext, Failure, Plan, PrivacyCache,
    WriteError, MAX_LOG_BYTES,
};
use crate::privacy_check::PrivacyReport;
use crate::process_paths::LocalTime;

/// Writes a plan's zip at `dest` (a part file, then swapped in, so a failure leaves no half
/// zip). `stamp` is the time the entries are marked with.
pub fn write_plan_zip(plan: &Plan, dest: &Path, stamp: &LocalTime) -> Result<(), WriteError> {
    write_zip_limited(plan, dest, stamp, MAX_LOG_BYTES)
}

/// [`write_plan_zip`] with the size limit of a log given (tests use a small one).
pub fn write_zip_limited(
    plan: &Plan,
    dest: &Path,
    stamp: &LocalTime,
    max_log_bytes: u64,
) -> Result<(), WriteError> {
    let texts = entries(plan, max_log_bytes)?;
    write_entries(plan, &texts, dest, stamp)
}

/// Writes the zip of `plan` at `dest` with `texts` (name, text) as its text entries, README.txt
/// first, then the plan's pictures and .gmap files.
pub(super) fn write_entries(
    plan: &Plan,
    texts: &[(String, String)],
    dest: &Path,
    stamp: &LocalTime,
) -> Result<(), WriteError> {
    let mut part_name = dest.as_os_str().to_owned();
    part_name.push(".part");
    let part = PathBuf::from(part_name);
    let result = write_part(plan, texts, &part, stamp).and_then(|()| {
        std::fs::rename(&part, dest)
            .map_err(|e| WriteError::from_io(e, &[&shown(&part), &shown(dest)], OsStyle::WinError))
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

fn write_part(
    plan: &Plan,
    texts: &[(String, String)],
    part: &Path,
    stamp: &LocalTime,
) -> Result<(), WriteError> {
    let part_text = shown(part);
    let file = std::fs::File::create(part)
        .map_err(|e| WriteError::from_io(e, &[&part_text], OsStyle::Errno))?;
    let to_error = |e: zip::result::ZipError| {
        let io_error = match e {
            zip::result::ZipError::Io(io_error) => io_error,
            other => io::Error::other(other.to_string()),
        };
        WriteError {
            text: os_error_text_paths(&io_error, &[], OsStyle::Errno),
            error: io_error,
            style: OsStyle::Errno,
        }
    };
    let mut zip = zip::ZipWriter::new(file);
    // `ZipFile.writestr(name, data)`: `external_attr` is `0o600 << 16` (no file-type bits).
    let mut options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .external_attributes(0o600 << 16);
    if let Ok(year) = u16::try_from(stamp.year) {
        if let Ok(time) = zip::DateTime::from_date_and_time(
            year,
            stamp.month as u8,
            stamp.day as u8,
            stamp.hour as u8,
            stamp.minute as u8,
            stamp.second as u8,
        ) {
            options = options.last_modified_time(time);
        }
    }
    for (name, text) in texts {
        zip.start_file(name.as_str(), options).map_err(to_error)?;
        zip.write_all(text.as_bytes())
            .map_err(|e| WriteError::from_io(e, &[], OsStyle::Errno))?;
    }
    for (name, bytes) in binary_entries(plan) {
        zip.start_file(name.as_str(), options).map_err(to_error)?;
        zip.write_all(&bytes)
            .map_err(|e| WriteError::from_io(e, &[], OsStyle::Errno))?;
    }
    zip.finish().map_err(to_error)?;
    Ok(())
}

/// (ok, message) of a write: where the zip went, or the failure, which is logged to `log` as the
/// "system" log's warning.
fn told(dest: &Path, written: Result<(), WriteError>, log: &mut dyn FnMut(&str)) -> (bool, String) {
    match written {
        Ok(()) => (true, format!("Diagnostics saved to {}.", shown(dest))),
        Err(error) => {
            log(&format!(
                "Diagnostics: {} not written: {error}",
                shown(dest)
            ));
            (false, failure_text(dest, Some(&error.failure())))
        }
    }
}

/// [`write_plan_zip`], then (ok, message): where the zip went, or the failure. A failure is
/// logged to `log` as the "system" log's warning.
pub fn save(
    plan: &Plan,
    dest: &Path,
    stamp: &LocalTime,
    log: &mut dyn FnMut(&str),
) -> (bool, String) {
    told(dest, write_plan_zip(plan, dest, stamp), log)
}

/// What [`save_checked_files`] did: (ok, message) as [`save`], the check's report (why it
/// couldn't run when the logs folder can't be listed), and the names of the entries the zip was
/// written with (text entries README.txt first, then the pictures and .gmap files); empty when
/// nothing was written.
pub struct CheckedSave {
    pub ok: bool,
    pub message: String,
    pub report: Result<PrivacyReport, Failure>,
    pub files: Vec<String>,
}

/// A save that checks the zip it writes (01 S240; DIAG-FIX3-LEFT 5): each text entry is read
/// once and checked through `cache` ([`PrivacyCache::check_and_read`], telling `progress`), then
/// the zip writes those very texts, so nothing a log gains between the check and the write goes
/// in unchecked. When the logs folder can't be listed neither can run, nothing is written, and
/// the report is why.
pub fn save_checked_files(
    plan: &Plan,
    cache: &PrivacyCache,
    context: &CheckContext<'_>,
    progress: &dyn Fn(u64, u64, &str),
    dest: &Path,
    stamp: &LocalTime,
    log: &mut dyn FnMut(&str),
) -> CheckedSave {
    match cache.check_and_read(plan, context, progress) {
        Ok((report, texts)) => {
            let mut files: Vec<String> = texts
                .entries()
                .iter()
                .map(|(name, _)| name.clone())
                .collect();
            files.extend(binary_entries(plan).into_iter().map(|(name, _)| name));
            let (ok, message) = told(dest, write_entries(plan, texts.entries(), dest, stamp), log);
            if !ok {
                files.clear();
            }
            CheckedSave {
                ok,
                message,
                report: Ok(report),
                files,
            }
        }
        Err(error) => {
            let failure = error.failure();
            let (ok, message) = told(dest, Err(error), log);
            CheckedSave {
                ok,
                message,
                report: Err(failure),
                files: Vec::new(),
            }
        }
    }
}

/// [`save_checked_files`] as (ok, message, report).
pub fn save_checked(
    plan: &Plan,
    cache: &PrivacyCache,
    context: &CheckContext<'_>,
    progress: &dyn Fn(u64, u64, &str),
    dest: &Path,
    stamp: &LocalTime,
    log: &mut dyn FnMut(&str),
) -> (bool, String, Result<PrivacyReport, Failure>) {
    let saved = save_checked_files(plan, cache, context, progress, dest, stamp, log);
    (saved.ok, saved.message, saved.report)
}
