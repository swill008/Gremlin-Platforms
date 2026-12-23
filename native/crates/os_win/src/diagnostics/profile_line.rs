// SPDX-License-Identifier: GPL-3.0-only

//! The trace's Program snapshot line that names the open profile (`Profile: <file name>,
//! running`), as the zip writes it without **The open profile** selected (01 S254): the zip
//! says only that a profile is open and whether it is running. The line is made by
//! `gremlin_ui::trace_window::program_snapshot`; this is the zip's one reader of it, for
//! state.txt and for every trace log in the Logs part.

const MARK: &str = "Profile: ";
const NONE_OPEN: &str = "none open";

/// `text` with every Program snapshot profile line (alone on its line as in state.txt, or at
/// the end of a trace log line) replaced by "A profile is open; it is running." / "...; it is
/// not running."; lines that say "none open" and every other line are kept as they are.
pub(super) fn hide_profile_name(text: &str) -> String {
    if !text.contains(MARK) {
        return text.to_owned();
    }
    // `split('\n')` keeps a line's `\r` and the text's line ends as they were.
    text.split('\n')
        .map(hide_in_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn hide_in_line(line: &str) -> String {
    let (body, cr) = match line.strip_suffix('\r') {
        Some(body) => (body, "\r"),
        None => (line, ""),
    };
    let (state, tail) = if let Some(head) = body.strip_suffix(", not running") {
        ("not running", head)
    } else if let Some(head) = body.strip_suffix(", running") {
        ("running", head)
    } else {
        return line.to_owned();
    };
    // The last mark: a trace log line carries its time and columns before it.
    let Some(at) = tail.rfind(MARK) else {
        return line.to_owned();
    };
    let before = &tail[..at];
    let named = &tail[at + MARK.len()..];
    // "Load Profile: ..." is another line; a mark glued to a word is not ours.
    let alone = before.is_empty() || before.ends_with(char::is_whitespace);
    if !alone || before.trim_end().ends_with("Load") || named == NONE_OPEN {
        return line.to_owned();
    }
    format!("{before}A profile is open; it is {state}.{cr}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails on the old code: the module did not exist (the name went into the zip).
    #[test]
    fn the_name_goes_and_the_run_state_stays() {
        assert_eq!(
            hide_profile_name("Program: version 1\nProfile: Hornet.xml, running\nKeep: x\n"),
            "Program: version 1\nA profile is open; it is running.\nKeep: x\n"
        );
        assert_eq!(
            hide_profile_name("Profile: Untitled.xml, not running"),
            "A profile is open; it is not running."
        );
        // A trace log line: its time and columns stay.
        assert_eq!(
            hide_profile_name("2026-12-23 13:01:02.345  State  Profile: Hornet.xml, running\r\n"),
            "2026-12-23 13:01:02.345  State  A profile is open; it is running.\r\n"
        );
    }

    #[test]
    fn no_profile_and_other_lines_are_kept() {
        let text = "Profile: none open, not running\nLoad Profile: a.xml, running\nMy Profile: x\n";
        assert_eq!(hide_profile_name(text), text);
    }
}
