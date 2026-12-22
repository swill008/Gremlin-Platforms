// SPDX-License-Identifier: GPL-3.0-only

//! The text of a diagnostics zip's README.txt (01 S236, S240, S234):
//! the doctor's list first (setting 31 a), then what the zip is, how names are replaced, and
//! the "Contents:" list with each file's size. There is no second file list. Crash dumps the
//! logs part leaves out (setting 27 a) are named at the end, with their sizes.
//!
//! The text is made from plain values, so it is tested without a zip.

/// A size as shown in the README and the dialog: `812 bytes`, `3.4 KB`, `1.2 MB`.
pub fn size_text(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    if bytes < KB {
        format!("{bytes} bytes")
    } else if bytes < MB {
        let tenths = bytes * 10 / KB;
        format!("{}.{} KB", tenths / 10, tenths % 10)
    } else {
        let tenths = bytes * 10 / MB;
        format!("{}.{} MB", tenths / 10, tenths % 10)
    }
}

/// README.txt. `doctor` is the doctor's list as the doctor writes it (starting "Doctor:"), or
/// `None` when the program gave none. `contents` are the zip's other files with their sizes in
/// bytes; `dumps` the crash dumps left out.
pub fn build(
    made: &str,
    doctor: Option<&str>,
    profile_included: bool,
    contents: &[(String, u64)],
    dumps: &[(String, u64)],
) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(doctor) = doctor.map(str::trim_end).filter(|d| !d.is_empty()) {
        lines.extend(doctor.lines().map(str::to_owned));
        lines.push(String::new());
    }
    lines.extend([
        "Gremlin-Platforms diagnostics".to_owned(),
        format!("Made: {made}"),
        String::new(),
        "Your user name in folder paths is replaced by <user name>, and in file names by (user). Your user folder, data folder and Device Library folder are replaced by <user folder>, <data folder> and <Device Library folder>. The computer name is replaced by <computer name>, and in file names by (computer)."
            .to_owned(),
        String::new(),
        "Contents:".to_owned(),
    ]);
    lines.extend(
        contents
            .iter()
            .map(|(name, bytes)| format!("  {name} ({})", size_text(*bytes))),
    );
    if !profile_included {
        lines.push(String::new());
        lines.push("The open profile isn't included.".to_owned());
    }
    if !dumps.is_empty() {
        lines.push(String::new());
        lines.push(
            "Crash dumps in the logs folder are not in this zip (send one only by choice):"
                .to_owned(),
        );
        lines.extend(
            dumps
                .iter()
                .map(|(name, bytes)| format!("  {name} ({})", size_text(*bytes))),
        );
    }
    format!("{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests;
