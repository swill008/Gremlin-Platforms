// SPDX-License-Identifier: GPL-3.0-only

//! The file tree's **Suggested** set and the zip's size (01 S251).

use super::file_rows::{FileRow, PartFiles};

/// What is selected when the dialog opens and when **Suggested** is pressed: every file of every
/// part except the report (always in), leaving out the older copies. When the last run didn't
/// end cleanly (`last_run_clean` false, 01 S233) the previous run's older copies are selected
/// too; the `-before-` copies made by hand never are. Pairs of (part id, file name).
pub fn suggested(parts: &[PartFiles], last_run_clean: bool) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for part in parts.iter().filter(|p| !p.fixed) {
        for file in &part.files {
            let by_hand = file.name.to_ascii_lowercase().contains("-before-");
            let wanted = !file.older || (!last_run_clean && !by_hand);
            if wanted {
                out.push((part.id, file.name.clone()));
            }
        }
    }
    out
}

/// Zip bytes per original byte, by kind. Logs were measured (all logs 12.6 MB became 0.73 MB,
/// about 17 times smaller); `.gmap` files are zips already and pictures are compressed, so
/// they don't shrink. The text kinds are estimates between the two.
fn packed(kind: &str, bytes: u64) -> u64 {
    match kind {
        "Log" | "Older log" => bytes.div_ceil(17),
        "JSON lines" | "JSON" | "Text" | "Profile" => bytes.div_ceil(5),
        // "Device export", "Picture", "Marker" and anything unknown: stored as they are.
        _ => bytes,
    }
}

/// A zip's end record: once per zip, not per file.
pub const ZIP_END_BYTES: u64 = 22;

/// What one file takes in the zip: its kind's packed size plus its own entry headers (a local
/// header of 30 bytes and a central one of 46, and the name in both).
pub fn entry_estimate(row: &FileRow) -> u64 {
    packed(row.kind, row.bytes) + 76 + 2 * row.name.len() as u64
}

/// The zip's size for these files: each file's entry and the zip's one end record.
pub fn zip_estimate(rows: &[FileRow]) -> u64 {
    rows.iter().map(entry_estimate).sum::<u64>() + ZIP_END_BYTES
}
