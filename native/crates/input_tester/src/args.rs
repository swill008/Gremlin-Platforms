// SPDX-License-Identifier: GPL-3.0-only

//! The command line: `gremlin_input_tester [--gremlin-dir "<user>\Gremlin Platforms"]
//! [--tester-root "<data folder>"]` and the start flags the tester shares with the program
//! (02 S155, `gremlin_core::tool_flags`): `--qml-debug*`, `--qml-census`, `--test-home <folder>`
//! and its own `--memory-lines`. Anything else is ignored.
//!
//! `--gremlin-dir` is the user folder: the tester reads `configuration.json` (its log settings)
//! and `logs\` there. `--tester-root` is the data folder: its `tester\` holds expected.json,
//! result.json and tester.log (02 S106, S107, S116). Without `--tester-root` it is the user
//! folder, where the data folder is until it is moved.
//!
//! `--test-home` gives the tester the test copy's user folder only: without `--gremlin-dir` its
//! user folder is `<folder>\Gremlin Platforms`. The tester has no test mode and no fake drivers.

use gremlin_core::data_folder::USER_DATA_FOLDER;
use gremlin_core::tool_flags::ToolFlags;

/// What the tester's command line asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TesterArgs {
    /// `--gremlin-dir`'s value: `--gremlin-dir X` or `--gremlin-dir=X`; the last one wins.
    pub gremlin_dir: Option<String>,
    /// `--tester-root`'s value, read the same way.
    pub tester_root: Option<String>,
    /// The shared start flags.
    pub tools: ToolFlags,
}

impl TesterArgs {
    /// Reads `args` (the command line without the program name).
    pub fn read(args: &[String]) -> Self {
        Self {
            gremlin_dir: given(args, "--gremlin-dir"),
            tester_root: given(args, "--tester-root"),
            tools: ToolFlags::read(args),
        }
    }

    /// The user folder the tester uses: `--gremlin-dir`, else the test home's
    /// `Gremlin Platforms` folder, else none.
    pub fn user_folder(&self) -> Option<String> {
        self.gremlin_dir.clone().or_else(|| {
            self.tools
                .test_home
                .as_ref()
                .map(|home| home.join(USER_DATA_FOLDER).to_string_lossy().into_owned())
        })
    }

    /// The folder whose `tester\` the tester uses: `--tester-root`, else the user folder, else
    /// none (a plain tester).
    pub fn tester_root(&self) -> Option<String> {
        self.tester_root.clone().or_else(|| self.user_folder())
    }
}

/// The user folder the tester uses ([`TesterArgs::user_folder`]).
pub fn gremlin_dir(args: &[String]) -> Option<String> {
    TesterArgs::read(args).user_folder()
}

/// The value of `name`: `name X` or `name=X`; the last one wins.
fn given(args: &[String], name: &str) -> Option<String> {
    let inline = format!("{name}=");
    let mut found = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix(&inline) {
            found = Some(value.to_owned());
        } else if arg == name {
            if let Some(value) = iter.next() {
                found = Some(value.clone());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
