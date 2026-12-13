// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin_input_tester`: the Gremlin Input Tester program.

#[cfg(feature = "qt")]
fn main() {
    // The Input Tester is always the real program: its real ports may act.
    gremlin_core::real_mode::enable();
    std::process::exit(gremlin_input_tester::app::run(std::env::args().collect()));
}

#[cfg(not(feature = "qt"))]
#[allow(clippy::print_stderr)]
fn main() {
    eprintln!("gremlin_input_tester was built without feature `qt`: it has no window.");
    std::process::exit(1);
}
