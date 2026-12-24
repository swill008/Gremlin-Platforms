// SPDX-License-Identifier: GPL-3.0-only

//! The one owner of "move this to the Recycle Bin" (01 S250, 16 S299): Log Files' Clear, the
//! plugin folders and the converter's **Delete Old Files…** all call [`recycle`]. The real
//! Recycle Bin is a real port: it refuses unless the real program runs (SAFETY-REAL-MODE).

use std::path::Path;

use gremlin_core::real_mode;
use gremlin_ui_shim::app_ffi::app_shim;

/// Moves a file or folder to the Recycle Bin (nothing is deleted outright). `Err` says why.
pub(crate) fn recycle(path: &Path) -> Result<(), String> {
    if real_mode::refused() {
        return Err(real_mode::REFUSED_TEXT.to_owned());
    }
    let error = app_shim::file_move_to_trash(&path.display().to_string());
    if error.is_empty() {
        Ok(())
    } else {
        Err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test is never the real program, so the real Recycle Bin is refused and the file stays
    /// where it is (the plugin copy had no such guard). Fails on the old code: there is no
    /// `recycle_bin` module, and the plugin host's copy went straight to the shim.
    #[test]
    fn refuses_when_real_mode_is_refused() {
        let dir = std::env::temp_dir().join(format!("recycle-bin-refuses-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("keep.txt");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(recycle(&file), Err(real_mode::REFUSED_TEXT.to_owned()));
        assert!(file.exists(), "a refused call moved the file");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
