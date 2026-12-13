// SPDX-License-Identifier: GPL-3.0-only

//! Embeds the administrator manifest in the helper's exe (spec 12 S25): the MSVC linker
//! writes it, so no extra crate is needed. Only the binary gets it (`rustc-link-arg-bins`):
//! the unit tests, which run as the normal user, do not ask for elevation. It also gets the
//! icon and version resource (packaging plan P2); it stays a console program.

include!("../../build_support/resource.rs");

fn main() {
    embed(&ExeResource {
        description: "Gremlin-Platforms Device Helper",
        original_name: "Gremlin Device Helper.exe",
        windowed: false,
    });
    println!("cargo:rerun-if-changed=build.rs");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
        );
    }
}
