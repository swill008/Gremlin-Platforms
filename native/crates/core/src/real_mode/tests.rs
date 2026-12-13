// SPDX-License-Identifier: GPL-3.0-only

use super::*;

/// Removes `CARGO_MANIFEST_DIR` from this process's environment, putting it back on drop.
struct NoManifestDir(Option<std::ffi::OsString>);

impl NoManifestDir {
    fn new() -> Self {
        let old = std::env::var_os("CARGO_MANIFEST_DIR");
        std::env::remove_var("CARGO_MANIFEST_DIR");
        Self(old)
    }
}

impl Drop for NoManifestDir {
    fn drop(&mut self) {
        if let Some(old) = self.0.take() {
            std::env::set_var("CARGO_MANIFEST_DIR", old);
        }
    }
}

#[test]
fn real_mode_is_off_by_default_and_every_port_is_refused() {
    assert!(!enabled());
    assert!(refused());
}

/// A test exe started directly: no `CARGO_MANIFEST_DIR`, and (in a dependency crate) no
/// `cfg(test)`. The refusal still holds, because real mode was never enabled.
#[test]
fn refusal_does_not_depend_on_cargo_manifest_dir() {
    let _gone = NoManifestDir::new();
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_none());
    assert!(
        off_or_cargo(),
        "the dependency-crate view must still refuse"
    );
    assert!(refused());
}
