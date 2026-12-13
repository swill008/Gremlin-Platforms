// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's Qt picture work (stage J1 group H, gap H23-QT-PICTURES), ported
//! from Python behind a bridge to `src/{pictures,print,clipboard,window_grab}.cpp`. Each
//! function names the Python it matches (`gremlin/ui/hardware_profile.py` unless said).
//!
//! Pictures cross as `cxx_qt_lib::QImage` (pixel format kept). Nothing here is wired to a
//! screen yet: the models in the `ui` crate still call the Python functions.
//!
//! What stays with the caller: reading the Print & Export settings (`_setup`: JSON, Python
//! truthiness, the key `"paper"` resolved to a paper name or `""` for "fit", `"margin"` to
//! inches: `none` 0, `quarter` 0.25, `half` 0.5, anything else 0.25), `to_local_path(url)`,
//! the background thread of `start_area_export` (`threads.start` and `done`), and the
//! look-cache rules of `adjusted_photo_url` (already `device_map::photo_url`).

pub use cxx_qt_lib::QImage;

#[cxx_qt::bridge(namespace = "gremlin_pictures")]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qimage.h");
        #[namespace = ""]
        type QImage = cxx_qt_lib::QImage;
        include!("gremlin_pictures_shim.h");

        /// `exact_page`: the picture as opaque `Format_RGB32` at exactly `width` x `height`
        /// (smooth scaling when it differs); a null picture for none.
        fn exact_page(image: &QImage, width: i32, height: i32) -> QImage;
        /// `png_bytes`: the picture as PNG; empty for a null picture or a failed save.
        fn png_bytes(image: &QImage) -> Vec<u8>;
        /// `_save_image`: `kind` `"jpg"`/`"jpeg"` is JPG quality 92, else PNG.
        fn save_image(page: &QImage, path: &str, kind: &str) -> bool;
        /// `save_area` with a lower-case `fmt` (`"pdf"`, `"jpg"`, `"jpeg"`, else PNG).
        #[allow(clippy::too_many_arguments)]
        fn save_area(
            image: &QImage,
            width: i32,
            height: i32,
            path: &str,
            fmt: &str,
            paper: &str,
            landscape: bool,
            margin: f64,
        ) -> bool;
        /// `adjust_photo`.
        fn adjust_photo(image: &QImage, bright: f64, contrast: f64, grey: f64) -> QImage;
        /// `device_photo.matte`; a null picture when the two differ in size (Python raises).
        fn matte(on_black: &QImage, on_white: &QImage) -> QImage;
        /// `device_photo._with_key`: the PNG, empty when unreadable or different in size.
        fn with_key(on_black: &str, on_white: &str, key: &str) -> Vec<u8>;
        /// `QImage(str(path))`.
        fn load_picture(path: &str) -> QImage;
        /// The Device Mapping Editor's models' picture (16 bytes: width, height, bytes per
        /// line, format as little-endian i32; then the bits) as a picture: null when cut short
        /// (`_ProfileHardwareBackend._image`).
        fn image_from_raw(raw: &[u8]) -> QImage;
        /// `QImageReader(source).size()`: `[width, height]`, `[0, 0]` when unreadable.
        fn image_size(source: &str) -> Vec<i32>;
        /// `QImageReader(source).text(key)`: empty when there is none or it is no picture.
        fn image_text(source: &str, key: &str) -> String;
        /// `QImageReader.supportedImageFormats()`, lower case.
        fn image_formats() -> Vec<String>;
        /// The pixel step of `color_at`: `#RRGGBB` or empty.
        fn color_at_image(image: &QImage, x: f64, y: f64) -> String;

        /// The picture as header (width, height, format as three little-endian i32, then the
        /// device pixel ratio as an f64) and each row's pixels without its padding.
        fn image_raw(image: &QImage) -> Vec<u8>;
        /// Test seam: the test pattern (format 1 RGB32, 2 ARGB32, 3 ARGB32_Premultiplied,
        /// 4 Grayscale8).
        fn test_image(width: i32, height: i32, format: i32, dpr: f64) -> QImage;

        /// `print_area` (with a `pdf_path` the printer writes that PDF and no dialog opens).
        #[allow(clippy::too_many_arguments)]
        fn print_area(
            image: &QImage,
            width: i32,
            height: i32,
            title: &str,
            paper: &str,
            landscape: bool,
            margin: f64,
            pdf_path: &str,
        ) -> bool;

        /// `clipboard_has_image`.
        fn clipboard_has_image() -> bool;
        /// `clipboard_pictures`: whether the clipboard held data; the local picture files
        /// (as Qt writes them, `/` separators) and the picture when there are no files.
        fn clipboard_pictures(files: &mut Vec<String>, image: &mut QImage) -> bool;
        /// Test seam: empties the application's clipboard.
        fn clipboard_clear_for_test();
        /// Test seam: the application's clipboard holds this picture.
        fn clipboard_set_image_for_test(image: &QImage);
        /// Test seam: the application's clipboard holds these files.
        fn clipboard_set_files_for_test(files: &Vec<String>);

        /// `color_at` on a `QQuickWindow*` (as `usize`), with the debug frame hidden.
        fn color_at_window(window: usize, x: f64, y: f64) -> String;
        /// The rule of every test seam: true only for the platform `offscreen`.
        fn test_seam_allowed(platform: &str) -> bool;
        /// Test seam: makes the off-screen `QGuiApplication` (once) and returns its platform
        /// name; the clipboard seams do nothing on any other platform.
        fn test_app_start() -> String;
        /// Test seam: a `QQuickWindow` of one `0xAARRGGBB` colour (software scene graph).
        fn test_window_new(width: i32, height: i32, colour: u32, with_frame: bool) -> usize;
        /// Test seam: the debug frame's opacity (-1 without one).
        fn test_window_frame_opacity(window: usize) -> f64;
        /// Test seam: deletes a window made by `test_window_new`.
        fn test_window_free(window: usize);
    }
}

use std::path::Path;

/// Print & Export's paper, already read from the settings: `paper` is `letter`, `legal`,
/// `tabloid`, `a3`, `a4`, `a5` or `""` for "fit" (the page takes the picture's own shape).
#[derive(Debug, Clone, PartialEq)]
pub struct PageSetup {
    pub paper: String,
    pub landscape: bool,
    /// Margin on every side in inches.
    pub margin: f64,
}

impl Default for PageSetup {
    /// `{}`: fit.
    fn default() -> Self {
        Self {
            paper: String::new(),
            landscape: false,
            margin: 0.25,
        }
    }
}

/// `exact_page`; None for none.
pub fn exact_page(image: &QImage, width: i32, height: i32) -> Option<QImage> {
    let page = ffi::exact_page(image, width, height);
    (!page.is_null()).then_some(page)
}

/// `png_bytes`; None for none or a failed save.
pub fn png_bytes(image: &QImage) -> Option<Vec<u8>> {
    let bytes = ffi::png_bytes(image);
    (!bytes.is_empty()).then_some(bytes)
}

/// `_save_image`.
pub fn save_image(page: &QImage, path: &Path, kind: &str) -> bool {
    ffi::save_image(page, &path.to_string_lossy(), kind)
}

/// `save_area`: PNG, JPG or a one-page PDF, `width` x `height` pixels. `fmt` is as the
/// caller has it (Python `str(fmt or "png").lower()` is done here).
pub fn save_area(
    image: &QImage,
    width: i32,
    height: i32,
    path: &Path,
    fmt: &str,
    setup: &PageSetup,
) -> bool {
    let kind = if fmt.is_empty() {
        "png".to_owned()
    } else {
        fmt.to_lowercase()
    };
    ffi::save_area(
        image,
        width,
        height,
        &path.to_string_lossy(),
        &kind,
        &setup.paper,
        setup.landscape,
        setup.margin,
    )
}

/// `adjust_photo`.
pub fn adjust_photo(image: &QImage, bright: f64, contrast: f64, grey: f64) -> QImage {
    ffi::adjust_photo(image, bright, contrast, grey)
}

/// `matte`.
pub fn matte(on_black: &QImage, on_white: &QImage) -> QImage {
    ffi::matte(on_black, on_white)
}

/// `_with_key`.
pub fn with_key(on_black: &Path, on_white: &Path, key: &str) -> Option<Vec<u8>> {
    let bytes = ffi::with_key(
        &on_black.to_string_lossy(),
        &on_white.to_string_lossy(),
        key,
    );
    (!bytes.is_empty()).then_some(bytes)
}

/// `QImage(str(path))`; null when it can't be read.
pub fn load_picture(path: &Path) -> QImage {
    ffi::load_picture(&path.to_string_lossy())
}

/// `_ProfileHardwareBackend._image`: the models' picture (see [`ffi::image_from_raw`]); null
/// for a header cut short.
pub fn image_from_raw(raw: &[u8]) -> QImage {
    ffi::image_from_raw(raw)
}

/// `QImageReader(source).size()` (a `qrc:` address or a path): `(0, 0)` when unreadable.
pub fn image_size(source: &str) -> (i64, i64) {
    match ffi::image_size(source).as_slice() {
        [w, h] => (i64::from(*w), i64::from(*h)),
        _ => (0, 0),
    }
}

/// `QImageReader(source).text(key)` (`store.device_photo_key`): "" when there is none or the
/// file is not a picture.
pub fn image_text(source: &str, key: &str) -> String {
    ffi::image_text(source, key)
}

/// `QImageReader.supportedImageFormats()` as lower-case names (the plugins Qt found).
pub fn image_formats() -> Vec<String> {
    ffi::image_formats()
}

/// The pixel step of `color_at`.
pub fn color_at_image(image: &QImage, x: f64, y: f64) -> String {
    ffi::color_at_image(image, x, y)
}

/// `color_at`: `window` is the address of a `QQuickWindow` made on the calling thread and
/// alive for the call (0 or another class: empty).
pub fn color_at_window(window: usize, x: f64, y: f64) -> String {
    ffi::color_at_window(window, x, y)
}

/// `print_area`: the printer dialog, then the area on the paper. With `pdf_path` the printer
/// writes that PDF and no dialog opens (the seam for tests).
pub fn print_area(
    image: &QImage,
    width: i32,
    height: i32,
    title: &str,
    setup: &PageSetup,
    pdf_path: Option<&Path>,
) -> bool {
    let pdf = pdf_path.map(|p| p.to_string_lossy().into_owned());
    ffi::print_area(
        image,
        width,
        height,
        title,
        &setup.paper,
        setup.landscape,
        setup.margin,
        pdf.as_deref().unwrap_or(""),
    )
}

/// `clipboard_has_image`.
pub fn clipboard_has_image() -> bool {
    ffi::clipboard_has_image()
}

/// What `clipboard_pictures` read.
#[derive(Debug)]
pub struct ClipboardPictures {
    /// The clipboard held data at all.
    pub there: bool,
    /// The picture files, as `str(Path)` writes them on Windows.
    pub files: Vec<String>,
    /// The picture when there are no files (null for none).
    pub image: QImage,
}

/// `clipboard_pictures`.
pub fn clipboard_pictures() -> ClipboardPictures {
    let mut files = Vec::new();
    let mut image = QImage::default();
    let there = ffi::clipboard_pictures(&mut files, &mut image);
    ClipboardPictures {
        there,
        files: files.iter().map(|f| windows_path_text(f)).collect(),
        image,
    }
}

/// `str(Path(text))` for a local file path on Windows (`pathlib.PureWindowsPath`): `/` becomes
/// `\`, empty parts and `.` parts go. Handles a drive (`C:`), a root and a UNC share
/// (`\\server\share`); anything stranger keeps its text with `\` separators.
pub fn windows_path_text(text: &str) -> String {
    let all = text.replace('/', "\\");
    let (prefix, rest) = if let Some(unc) = all.strip_prefix("\\\\") {
        let mut it = unc.splitn(3, '\\');
        let server = it.next().unwrap_or("");
        let share = it.next().unwrap_or("");
        let tail = it.next();
        // A share is always a drive with its root: `\\server\share\`.
        (
            format!("\\\\{server}\\{share}\\"),
            tail.unwrap_or("").to_owned(),
        )
    } else {
        let b = all.as_bytes();
        let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
        let after = if drive { &all[2..] } else { &all[..] };
        let head = if drive { &all[..2] } else { "" };
        match after.strip_prefix('\\') {
            Some(t) => (format!("{head}\\"), t.to_owned()),
            None => (head.to_owned(), after.to_owned()),
        }
    };
    let parts: Vec<&str> = rest
        .split('\\')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let joined = parts.join("\\");
    if prefix.is_empty() && joined.is_empty() {
        ".".to_owned()
    } else {
        format!("{prefix}{joined}")
    }
}

/// The picture's pixel ratio (tests).
pub fn device_pixel_ratio(image: &QImage) -> f64 {
    f64::from_le_bytes(ffi::image_raw(image)[12..20].try_into().unwrap_or([0; 8]))
}

/// The picture's header and pixels (see `ffi::image_raw`); the form the Rust models carry a
/// picture in.
pub fn image_raw(image: &QImage) -> Vec<u8> {
    ffi::image_raw(image)
}

/// Test seams (the test picture, the clipboard and a Quick window), used only by tests.
pub mod test_seams {
    use super::{ffi, QImage};

    pub fn image(width: i32, height: i32, format: i32, dpr: f64) -> QImage {
        ffi::test_image(width, height, format, dpr)
    }

    pub fn clipboard_clear() {
        ffi::clipboard_clear_for_test();
    }

    pub fn clipboard_set_image(image: &QImage) {
        ffi::clipboard_set_image_for_test(image);
    }

    pub fn clipboard_set_files(files: &[String]) {
        ffi::clipboard_set_files_for_test(&files.to_vec());
    }

    /// Whether the seams may act on this platform (only `offscreen`).
    pub fn seam_allowed(platform: &str) -> bool {
        ffi::test_seam_allowed(platform)
    }

    /// The platform name of the off-screen application (made on the first call).
    pub fn app_start() -> String {
        ffi::test_app_start()
    }

    pub fn window_new(width: i32, height: i32, argb: u32, with_frame: bool) -> usize {
        ffi::test_window_new(width, height, argb, with_frame)
    }

    pub fn window_frame_opacity(window: usize) -> f64 {
        ffi::test_window_frame_opacity(window)
    }

    pub fn window_free(window: usize) {
        ffi::test_window_free(window);
    }
}

#[cfg(test)]
mod tests;
