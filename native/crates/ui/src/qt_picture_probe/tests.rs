// SPDX-License-Identifier: GPL-3.0-only

//! The Qt probe against `testdata/expected.json`, made by
//! `test/golden_files/make_qt_probe_expected.py` from the real Python store (`picture_size`
//! and `device_photo_key` over Qt 6.11.2's `QImageReader`). The cases are pictures of every
//! format Qt reads, PNG text chunks of all three kinds, and broken files.
//!
//! The Qt application is the off-screen one, and the platform is asserted before any file is
//! read. A case whose format needs a plugin this machine's Qt lacks (the golden was made with
//! PySide6's, which carries `qtimageformats`) must answer "not a picture", as Qt does.

use std::path::{Path, PathBuf};

use gremlin_core::module_pictures::PictureProbe;
use gremlin_ui_shim::pictures_ffi;
use serde_json::Value;

use super::{qt_picture_probe, QtPictureProbe};

const GOLDEN: &str = include_str!("testdata/expected.json");
const KEY: &str = "GremlinBackgroundKey";

fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_qtprobe_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("work dir");
    dir
}

fn offscreen_app() {
    let platform = pictures_ffi::test_seams::app_start();
    assert_eq!(
        platform, "offscreen",
        "the tests need Qt's off-screen platform"
    );
}

fn probe_matches(case: &Value, path: &Path, probe: &dyn PictureProbe, plugin_there: bool) {
    let name = case["name"].as_str().expect("name");
    let want: Vec<u32> = case["size"]
        .as_array()
        .expect("size")
        .iter()
        .map(|n| n.as_u64().expect("number") as u32)
        .collect();
    let (size, key) = (probe.size(path), probe.text(path, KEY));
    if plugin_there {
        let got = size.map_or(vec![0, 0], |(w, h)| vec![w, h]);
        assert_eq!(got, want, "size of {name}");
        assert_eq!(key, case["key"].as_str().expect("key"), "key of {name}");
    } else {
        assert_eq!(size, None, "{name}: no plugin, not a picture");
        assert_eq!(key, "", "{name}: no plugin, no key");
    }
}

/// Every case of the Python store, replayed on the Rust probe from a real file.
#[test]
fn the_probe_gives_the_size_and_key_python_gave() {
    offscreen_app();
    let cases: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let here = pictures_ffi::image_formats();
    // The formats Qt itself carries everywhere (plugins in the program's folder): always there.
    for core in [
        "png", "jpg", "bmp", "gif", "ico", "svg", "ppm", "xbm", "xpm",
    ] {
        assert!(here.iter().any(|f| f == core), "Qt reads {core}");
    }
    let dir = work_dir("cases");
    let probe = qt_picture_probe();
    let mut checked = 0;
    let mut without_plugin = Vec::new();
    for (index, case) in cases.iter().skip(1).enumerate() {
        let path = dir.join(format!("c{index}.png"));
        if case["written"] == Value::Bool(true) {
            std::fs::write(
                &path,
                hex::decode(case["hex"].as_str().expect("hex")).unwrap(),
            )
            .unwrap();
        }
        let format = case["format"].as_str().unwrap_or("");
        let plugin_there = format.is_empty() || here.iter().any(|f| f == format);
        if !plugin_there {
            without_plugin.push(format.to_string());
        }
        probe_matches(case, &path, probe, plugin_there);
        checked += 1;
    }
    assert_eq!(checked, 30);
    // The plugin-less formats are only those `qtimageformats` brings.
    for format in without_plugin {
        assert!(
            ["webp", "tiff", "wbmp", "icns", "tga"].contains(&format.as_str()),
            "{format}"
        );
    }
}

/// A file that is not there (`store.device_photo_key` / `picture_size` ask only for a found
/// file, so this is the probe's own answer).
#[test]
fn a_missing_file_is_not_a_picture() {
    offscreen_app();
    let path = work_dir("missing").join("gone.png");
    assert_eq!(QtPictureProbe.size(&path), None);
    assert_eq!(QtPictureProbe.text(&path, KEY), "");
}

/// A path with spaces and non-ASCII letters reaches Qt whole.
#[test]
fn a_path_with_spaces_and_accents_is_read() {
    offscreen_app();
    let cases: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let case = cases.iter().find(|c| c["name"] == "png_itxt").unwrap();
    let file = work_dir("caf\u{e9} dir").join("p\u{fc}cture name.png");
    std::fs::write(&file, hex::decode(case["hex"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(QtPictureProbe.size(&file), Some((2, 6)));
    assert_eq!(QtPictureProbe.text(&file, KEY), "caf\u{e9}");
}
