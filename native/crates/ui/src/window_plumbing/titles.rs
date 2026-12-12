// SPDX-License-Identifier: GPL-3.0-only

//! Every window's title bar starts with the program name and version (01 S57; moved from
//! `gremlin/ui/window_titles.py`). A window keeps its own title ("Device Library",
//! "* Flight.xml"); the bar Windows draws shows "Gremlin-Platforms R2 1.0.30 - Device
//! Library". The application-wide Show filter that writes it is `TitleBars` in
//! `src/window_plumbing.cpp`.

use gremlin_core::pytext;

/// The program's name, without the version.
pub const PROGRAM: &str = "Gremlin-Platforms R2";

/// The program name and version: "Gremlin-Platforms R2 1.0.30".
pub fn program_title(version: &str) -> String {
    format!("{PROGRAM} {version}")
}

/// The title bar text for a window titled `title`: `program` first, then the window's own
/// title ("" or the program itself: the program alone). A title written the old way
/// ("x - Gremlin-Platforms R2 ...") keeps only its own part.
pub fn format_title(title: &str, program: &str) -> String {
    let mut own = pytext::strip(title);
    if let Some(cut) = own.rfind(&format!(" - {PROGRAM}")) {
        own = own[..cut].trim_end_matches(pytext::is_space);
    }
    if own.is_empty() || own == program || own == PROGRAM {
        return program.to_owned();
    }
    format!("{program} - {own}")
}
