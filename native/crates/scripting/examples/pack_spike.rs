// SPDX-License-Identifier: GPL-3.0-only

//! Packaging spike (stage I, claude/plans/rust-port-packaging.md "Order of work" 1).
//!
//! Run from a flat folder that holds this exe, `python313.dll`, `python313._pth` and
//! the standard library: prints how Python started (flags, `sys.path` before and after
//! the host's `isolate_sys_path`), loads each script given on the command line through
//! `ScriptHost`, then lists the modules that were imported (the stdlib allow-list's floor).
//! Not part of the program; `cargo build --release --example pack_spike -p gremlin_scripting`.

#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "spike tool: prints its findings, stops on a broken probe"
)]

use std::path::PathBuf;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_scripting::ScriptHost;
use pyo3::prelude::*;

const PROBE: &str = r#"
import sys
print("version", sys.version.split()[0])
print("executable", sys.executable)
print("prefix", sys.prefix)
print("base_prefix", sys.base_prefix)
f = sys.flags
print("flags isolated=%d no_site=%d ignore_environment=%d safe_path=%d no_user_site=%d"
      % (f.isolated, f.no_site, f.ignore_environment, f.safe_path, f.no_user_site))
print("site_imported", "site" in sys.modules)
for p in sys.path:
    print("path", p)
sys.stdout.flush()
"#;

const AFTER: &str = r#"
import sys
for p in sys.path:
    print("path_after", p)
for name in sorted(sys.modules):
    print("module", name)
for name in ("unicodedata", "_decimal", "select", "_socket", "_ctypes", "_hashlib"):
    try:
        __import__(name)
        print("pyd_import", name, "ok")
    except Exception as e:
        print("pyd_import", name, "FAILED", type(e).__name__, e)
sys.stdout.flush()
"#;

fn main() {
    let clock = SystemClock;
    let t0 = clock.monotonic();
    Python::initialize();
    Python::attach(|py| py.run(&std::ffi::CString::new(PROBE).unwrap(), None, None))
        .expect("probe");
    let t_init = clock.monotonic() - t0;

    let mut first_load = None;
    for arg in std::env::args().skip(1) {
        let path = PathBuf::from(&arg);
        let t = clock.monotonic();
        match ScriptHost::load(&path, &[]) {
            Ok(host) => println!(
                "load {arg}: ok, {} input, {} key, {} periodic callback(s), {:.1} ms",
                host.callbacks().len(),
                host.key_callbacks().len(),
                host.periodic_callbacks().len(),
                (clock.monotonic() - t).as_secs_f64() * 1000.0
            ),
            Err(e) => println!("load {arg}: ERROR {e}"),
        }
        if first_load.is_none() {
            first_load = Some(clock.monotonic() - t0);
        }
    }
    Python::attach(|py| py.run(&std::ffi::CString::new(AFTER).unwrap(), None, None))
        .expect("after");
    println!(
        "time init_ms={:.1} first_load_done_ms={:.1}",
        t_init.as_secs_f64() * 1000.0,
        first_load.unwrap_or_default().as_secs_f64() * 1000.0
    );
}
