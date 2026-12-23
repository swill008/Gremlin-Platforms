// SPDX-License-Identifier: GPL-3.0-only

//! The command line: `gremlin_input_tester [--gremlin-dir "<user>\Gremlin Platforms"]` and the
//! start flags the tester shares with the program (02 S155, `gremlin_core::tool_flags`):
//! `--qml-debug*`, `--qml-census`, `--test-home <folder>` and its own `--memory-lines`.
//! Anything else is ignored.
//!
//! `--test-home` gives the tester the test copy's user folder only: without `--gremlin-dir` its
//! data folder is `<folder>\Gremlin Platforms`. The tester has no test mode and no fake drivers.

use gremlin_core::data_folder::USER_DATA_FOLDER;
use gremlin_core::tool_flags::ToolFlags;

/// What the tester's command line asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TesterArgs {
    /// `--gremlin-dir`'s value: `--gremlin-dir X` or `--gremlin-dir=X`; the last one wins.
    pub gremlin_dir: Option<String>,
    /// The shared start flags.
    pub tools: ToolFlags,
}

impl TesterArgs {
    /// Reads `args` (the command line without the program name).
    pub fn read(args: &[String]) -> Self {
        Self {
            gremlin_dir: given_gremlin_dir(args),
            tools: ToolFlags::read(args),
        }
    }

    /// The data folder the tester uses: `--gremlin-dir`, else the test home's
    /// `Gremlin Platforms` folder, else none (a plain tester).
    pub fn data_folder(&self) -> Option<String> {
        self.gremlin_dir.clone().or_else(|| {
            self.tools
                .test_home
                .as_ref()
                .map(|home| home.join(USER_DATA_FOLDER).to_string_lossy().into_owned())
        })
    }
}

/// The data folder the tester uses ([`TesterArgs::data_folder`]).
pub fn gremlin_dir(args: &[String]) -> Option<String> {
    TesterArgs::read(args).data_folder()
}

fn given_gremlin_dir(args: &[String]) -> Option<String> {
    let mut found = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix("--gremlin-dir=") {
            found = Some(value.to_owned());
        } else if arg == "--gremlin-dir" {
            if let Some(value) = iter.next() {
                found = Some(value.clone());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
