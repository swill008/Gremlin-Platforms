// SPDX-License-Identifier: GPL-3.0-only

//! The one owner of "move this to the Recycle Bin" (01 S250, 16 S299): Log Files' Clear, the
//! plugin folders and the converter's **Delete Old Files…** all call [`recycle`]. The real
//! Recycle Bin is a real port: it refuses unless the real program runs (SAFETY-REAL-MODE). In test
//! mode every path goes to test mode's own Recycle Bin instead ([`crate::test_mode::fake_bin`],
//! W-13), and never to the real one.

use std::path::Path;

use gremlin_core::real_mode;
use gremlin_ui_shim::app_ffi::app_shim;

use crate::test_mode::fake_bin::{self, FakeBin};

/// Moves a file or folder to the Recycle Bin (nothing is deleted outright). `Err` says why.
pub(crate) fn recycle(path: &Path) -> Result<(), String> {
    recycle_with(fake_bin::on(), path)
}

/// [`recycle`] with test mode's Recycle Bin given: when there is one, it answers and the real
/// Recycle Bin is never reached (a path it refuses is refused, never sent to the real one).
fn recycle_with(fake: Option<&FakeBin>, path: &Path) -> Result<(), String> {
    if let Some(bin) = fake {
        return bin.recycle(path);
    }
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
mod tests;
