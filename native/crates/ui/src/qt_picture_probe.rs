// SPDX-License-Identifier: GPL-3.0-only

//! Qt's reader of a picture file's header for the module store (difference R26, MOD-PICS):
//! `QtGui.QImageReader(str(path)).size()` in `store.picture_size` and
//! `QtGui.QImageReader(str(path)).text(DEVICE_PHOTO_KEY)` in `store.device_photo_key`, as core's
//! [`PictureProbe`]. It reads every format the Qt plugins in the program's folder read (PNG,
//! JPEG, BMP, GIF, ICO, SVG, and WebP, TIFF, TGA and the rest when `qtimageformats`' plugins are
//! deployed), exactly as Python did, where core's own `HeaderProbe` knows four.
//!
//! The app gives it to the store (`app/src/store_env.rs`): in its `StoreEnv` impl
//! `fn picture_probe(&self) -> &dyn PictureProbe { gremlin_ui::qt_picture_probe::qt_picture_probe() }`.
//! The reader needs the Qt library paths, which the program's `QGuiApplication` sets; it needs
//! no screen and may be called from any thread.

use std::path::Path;

use gremlin_core::module_pictures::PictureProbe;
use gremlin_ui_shim::pictures_ffi;

/// `QImageReader` over a file.
pub struct QtPictureProbe;

static PROBE: QtPictureProbe = QtPictureProbe;

/// The one Qt probe the app hands to `StoreEnv::picture_probe`.
pub fn qt_picture_probe() -> &'static dyn PictureProbe {
    &PROBE
}

impl PictureProbe for QtPictureProbe {
    /// `QImageReader(str(path)).size()`; `None` when it is invalid or has no pixels
    /// (`not size.isValid() or size.width() <= 0 or size.height() <= 0`).
    fn size(&self, path: &Path) -> Option<(u32, u32)> {
        let (w, h) = pictures_ffi::image_size(&path.to_string_lossy());
        if w > 0 && h > 0 {
            Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?))
        } else {
            None
        }
    }

    /// `QImageReader(str(path)).text(key)`.
    fn text(&self, path: &Path, key: &str) -> String {
        pictures_ffi::image_text(&path.to_string_lossy(), key)
    }
}

#[cfg(test)]
mod tests;
