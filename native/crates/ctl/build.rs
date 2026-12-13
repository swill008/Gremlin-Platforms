// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-ctl's icon and version resource. It stays a console program.

include!("../../build_support/resource.rs");

fn main() {
    embed(&ExeResource {
        description: "Gremlin-Platforms command line (gremlin-ctl)",
        original_name: "gremlin-ctl.exe",
        windowed: false,
    });
}
