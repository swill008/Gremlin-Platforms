// SPDX-License-Identifier: GPL-3.0-only

//! The test home (13 S136, S137): `--test-home <folder>` makes a folder the whole program lives
//! in, marks it, and starts test mode in it; test mode refuses a home that has no marker.
//! [`prepare`] runs first thing in `main` (before any thread reads the environment). With
//! `--test-screen <name>` the copy is on that screen and places its windows on it
//! ([`test_screen_place`]).

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use gremlin_ui::window_placement::{Host, Rect, Screen};
use gremlin_ui::window_plumbing::tools::place;

use super::snapshots::TEST_HOME_MARKER;

/// What a test copy runs under: its profile folder, test mode on, no network, and off-screen
/// unless a screen is named. Pure, so a test reads it without changing the environment.
fn environment(folder: &Path, screen: Option<&str>) -> Vec<(&'static str, OsString)> {
    let mut vars = vec![
        ("USERPROFILE", folder.as_os_str().to_owned()),
        (super::ENV, OsString::from("1")),
        ("GREMLIN_OFFLINE", OsString::from("1")),
    ];
    if screen.is_none() {
        vars.push(("QT_QPA_PLATFORM", OsString::from("offscreen")));
    }
    vars
}

/// Makes `folder` and writes the marker in it. A folder that already holds the marker is kept as
/// it is.
fn mark(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|e| format!("The test home {} could not be made: {e}", folder.display()))?;
    let marker = folder.join(TEST_HOME_MARKER);
    if !marker.is_file() {
        fs::write(&marker, b"").map_err(|e| {
            format!(
                "The test home marker {} could not be written: {e}",
                marker.display()
            )
        })?;
    }
    Ok(())
}

/// `--test-home <folder>` (13 S136): the folder is made and marked, then USERPROFILE points at
/// it, test mode is on, the network is off, and the windows are off-screen unless `screen` names
/// one. Called once, before the program starts any thread.
pub(crate) fn prepare(folder: &Path, screen: Option<&str>) -> Result<(), String> {
    // The C runtime's copy too: Qt reads QT_QPA_PLATFORM from it, a Rust `set_var` alone never
    // reached it (the copy showed its windows on the real screen).
    prepare_with(folder, screen, gremlin_os_win::process_env::set)
}

/// [`prepare`] with the setter given (a test records what is set instead of changing this
/// process).
fn prepare_with(
    folder: &Path,
    screen: Option<&str>,
    mut set: impl FnMut(&str, &std::ffi::OsStr) -> Result<(), String>,
) -> Result<(), String> {
    mark(folder)?;
    for (name, value) in environment(folder, screen) {
        set(name, &value).map_err(|e| format!("{name} could not be set: {e}"))?;
    }
    Ok(())
}

/// Test mode needs a marked home (13 S137): the profile folder the program was handed must hold
/// the test-home marker, so a test copy can never run on the user's own data.
pub(crate) fn check_marked(user_profile: &Path) -> Result<(), String> {
    if user_profile.join(TEST_HOME_MARKER).is_file() {
        return Ok(());
    }
    Err(format!(
        "{} has no {TEST_HOME_MARKER}. Start the copy with --test-home <folder> (it makes the \
         folder and the marker), or put the marker in a temporary USERPROFILE you made for the \
         test.",
        user_profile.display()
    ))
}

/// Whether a screen's name (Qt's `\\.\DISPLAY5` on Windows) is the one `--test-screen` gave
/// (`DISPLAY5`, in any case).
fn is_named(screen: &str, wanted: &str) -> bool {
    let bare = |name: &str| name.trim().trim_start_matches(r"\\.\").to_ascii_lowercase();
    !bare(wanted).is_empty() && bare(screen) == bare(wanted)
}

/// The screens a test copy on a named screen places its windows by (13 S136): that one alone, so
/// the main window and each tool window open on it (at their saved place when that is on it,
/// else in its middle), whatever place the copied settings hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OnTestScreen(pub(crate) Screen);

impl Host for OnTestScreen {
    fn screens(&self) -> Vec<Screen> {
        vec![self.0]
    }
    fn cursor_screen(&self) -> Option<Screen> {
        Some(self.0)
    }
    fn main_window_screen(&self) -> Option<Screen> {
        Some(self.0)
    }
}

/// Where a copy started with `--test-screen <name>` places its windows (13 S136): only in test
/// mode, and only on a screen the program has (`screens`, as `screens.list` gives them). None
/// leaves the placement to the saved places and Qt's screens, as in normal use.
pub(crate) fn test_screen_place(
    test_mode: bool,
    wanted: Option<&str>,
    screens: &[place::Screen],
) -> Option<OnTestScreen> {
    if !test_mode {
        return None;
    }
    let wanted = wanted?;
    let screen = screens.iter().find(|s| is_named(&s.name, wanted))?;
    Some(OnTestScreen(Screen {
        avail: Rect::new(screen.x, screen.y, screen.width, screen.height),
        dpr: screen.scale,
    }))
}

#[cfg(test)]
mod tests;
