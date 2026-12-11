// SPDX-License-Identifier: GPL-3.0-only

//! Embeds the administrator manifest in the helper's exe (spec 12 S25): the MSVC linker
//! writes it, so no extra crate is needed. Only the binary gets it (`rustc-link-arg-bins`):
//! the unit tests, which run as the normal user, do not ask for elevation.

fn main() {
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
