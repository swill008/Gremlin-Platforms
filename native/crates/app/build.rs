// SPDX-License-Identifier: GPL-3.0-only

//! The program's icon, version resource and Windows GUI subsystem (packaging plan P2, P3).
//! Only the `qt` build is windowed: the headless test mode (CI, the parity corpus) keeps
//! its console.

include!("../../build_support/resource.rs");

fn main() {
    embed(&ExeResource {
        description: "Gremlin-Platforms",
        original_name: "gremlin_platforms.exe",
        windowed: std::env::var_os("CARGO_FEATURE_QT").is_some(),
    });
}
