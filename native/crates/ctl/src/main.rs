// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-ctl.exe: the entry point.

use std::io::Write;

use gremlin_ctl::cli::{default_opener, main_with_interrupt};
use gremlin_os_win::console::CtrlC;

fn ctrl_c_pressed() -> bool {
    CtrlC.is_pressed()
}

fn main() {
    let argv: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // No handler (no console): Ctrl-C then ends the process as the default does.
    let _ = CtrlC::install();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();
    let code = main_with_interrupt(
        &argv,
        &mut out,
        &mut err,
        &|| default_opener(ctrl_c_pressed),
        ctrl_c_pressed,
    );
    let _ = out.flush();
    let _ = err.flush();
    std::process::exit(code);
}
