// SPDX-License-Identifier: GPL-3.0-only

//! The Windows boxes the shell shows before the program's own windows exist: the second-copy
//! question (01 S18) and "could not start" (01 S14). The words are Python's
//! (`joystick_gremlin.py` `_confirm_second_instance`, `tell_could_not_start`), checked
//! against it by `test/golden_files/make_shell_expected.py`.
//!
//! Off-screen (tests, screen checks; 01 S21) no box is shown: the text is logged and the
//! answer is Cancel (2).

use ::log::Level;
use gremlin_core::pytext;

use super::{ShellOs, BOX_TITLE};

/// `MB_OK | MB_ICONERROR`.
pub(crate) const FLAGS_ERROR: u32 = 0x10;
/// `MB_YESNOCANCEL | MB_ICONWARNING`.
pub(crate) const FLAGS_QUESTION: u32 = 0x33;
/// The button numbers `MessageBoxW` returns.
const ID_YES: i32 = 6;
const ID_NO: i32 = 7;
/// The answer given when no box is shown.
pub(crate) const ID_CANCEL: i32 = 2;
/// The last lines of the error the box shows (Python `lines[-12:]`).
const DETAIL_LINES: usize = 12;

/// What the user chose at the second-copy question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecondChoice {
    /// Yes: close the other copies and start this one.
    CloseOthers,
    /// No: start this copy anyway.
    Continue,
    /// Cancel (or the box was closed): do not start.
    Quit,
}

impl SecondChoice {
    /// The name the golden file uses.
    #[cfg(test)]
    pub(crate) fn name(self) -> &'static str {
        match self {
            SecondChoice::CloseOthers => "close_others",
            SecondChoice::Continue => "continue",
            SecondChoice::Quit => "quit",
        }
    }
}

/// Python `_message_box`: the box, or off-screen a log line and Cancel.
pub(crate) fn message_box(
    os: &dyn ShellOs,
    off_screen: bool,
    text: &str,
    title: &str,
    flags: u32,
) -> i32 {
    if off_screen {
        os.log(
            Level::Warn,
            &format!("Message box not shown (off-screen): {title}: {text}"),
        );
        return ID_CANCEL;
    }
    os.message_box(text, title, flags)
}

/// The text of the second-copy question. `not_closed`: Yes was chosen but the other copy
/// still holds the lock, so the box starts by saying so.
pub(crate) fn second_instance_text(
    lock_held: bool,
    windows: &[String],
    pids: &[u32],
    not_closed: bool,
) -> String {
    let pid_text = if pids.is_empty() {
        "unknown".to_owned()
    } else {
        pids.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut extra = String::new();
    if !windows.is_empty() {
        let shown: Vec<&str> = windows.iter().take(4).map(String::as_str).collect();
        extra = format!("\nOpen window:\n- {}", shown.join("\n- "));
    } else if lock_held && pids.is_empty() {
        extra = "\nAnother copy of Gremlin-Platforms is using its lock file.".to_owned();
    }
    let mut hung_hint = "";
    if !pids.is_empty() && windows.is_empty() {
        hung_hint =
            "\nA Gremlin-Platforms process is running with no visible window. It may have frozen.";
    }
    let first = if not_closed {
        "The other copy couldn't be closed.\n"
    } else {
        "Another Gremlin-Platforms window is already running.\n"
    };
    format!(
        "{first}Process IDs: {pid_text}{extra}{hung_hint}\n\n\
         Only one copy can own vJoy.\n\n\
         Choose Yes to close the other copy and start this one. Anything unsaved in the \
         other copy is lost.\n\
         Choose No to start this one anyway, but vJoy may not respond to your actions.\n\
         Choose Cancel to leave this copy closed."
    )
}

/// The answer of the box as a choice (Python `_confirm_second_instance`).
pub(crate) fn choice_from_answer(answer: i32) -> SecondChoice {
    match answer {
        ID_YES => SecondChoice::CloseOthers,
        ID_NO => SecondChoice::Continue,
        _ => SecondChoice::Quit,
    }
}

/// Python `_confirm_second_instance`: asks, and says what was chosen.
pub(crate) fn confirm_second_instance(
    os: &dyn ShellOs,
    off_screen: bool,
    lock_held: bool,
    windows: &[String],
    pids: &[u32],
    not_closed: bool,
) -> SecondChoice {
    let text = second_instance_text(lock_held, windows, pids, not_closed);
    choice_from_answer(message_box(
        os,
        off_screen,
        &text,
        BOX_TITLE,
        FLAGS_QUESTION,
    ))
}

/// Python `str.splitlines()`: breaks at `\n`, `\r\n`, `\r` and the other line boundaries.
fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let breaks = matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !breaks {
            continue;
        }
        lines.push(&text[start..i]);
        let mut end = i + c.len_utf8();
        if c == '\r' && matches!(chars.peek(), Some((_, '\n'))) {
            chars.next();
            end += 1;
        }
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// The text of "could not start": the last 12 non-blank lines of the details, then the logs
/// folder and how to copy the message.
pub(crate) fn could_not_start_text(summary: &str, details: &str, logs_folder: &str) -> String {
    let lines: Vec<&str> = splitlines(pytext::strip(details))
        .into_iter()
        .filter(|line| !pytext::strip(line).is_empty())
        .collect();
    let first = lines.len().saturating_sub(DETAIL_LINES);
    let shown = lines[first..].join("\n");
    format!(
        "Gremlin-Platforms could not start.\n\n\
         {summary}\n\n{shown}\n\n\
         The log files are in:\n{logs_folder}\n\n\
         Press Ctrl+C to copy this message."
    )
}

/// Python `tell_could_not_start`: shows why the program could not start.
pub(crate) fn tell_could_not_start(
    os: &dyn ShellOs,
    off_screen: bool,
    summary: &str,
    details: &str,
    logs_folder: &str,
) {
    let text = could_not_start_text(summary, details, logs_folder);
    message_box(os, off_screen, &text, BOX_TITLE, FLAGS_ERROR);
}

/// The system log's message for a start failure (Python `_log_startup_failure`).
pub(crate) fn start_failure_message(summary: &str, details: &str) -> String {
    format!("The program couldn't start: {summary}\n{details}")
}
