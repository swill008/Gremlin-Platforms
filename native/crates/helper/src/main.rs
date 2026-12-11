// SPDX-License-Identifier: GPL-3.0-only

//! The Gremlin Device Helper program (it asks Windows for administrator rights through
//! its manifest, see `build.rs`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = gremlin_helper::cli::run(&args, &gremlin_helper::cli::RealParts::default());
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
