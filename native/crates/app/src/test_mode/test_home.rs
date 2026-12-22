// SPDX-License-Identifier: GPL-3.0-only

//! The test home (13 S136, S137): `--test-home <folder>` makes a folder the whole program lives
//! in, marks it, and starts test mode in it; test mode refuses a home that has no marker.
//! [`prepare`] runs first thing in `main` (before any thread reads the environment).

use std::ffi::OsString;
use std::fs;
use std::path::Path;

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

#[cfg(test)]
mod tests;
