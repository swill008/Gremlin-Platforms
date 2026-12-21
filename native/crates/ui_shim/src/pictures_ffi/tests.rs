// SPDX-License-Identifier: GPL-3.0-only

//! The picture work against `testdata/pictures.json`, saved answers, kept by hand from the old program functions (same Qt
//! version). Pictures compare as a SHA-256 of their format, size, pixel ratio and pixels; files
//! by their bytes; a PDF without its dates, document id and cross-reference table.
//!
//! The clipboard, the print job (a PDF file, no printer) and the window grab need a Qt
//! application; they run in one test on the off-screen platform, so nothing opens on a screen
//! and the real clipboard is never touched.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{test_seams, PageSetup, QImage};

/// How far one colour channel may differ in the pictures Qt scales or converts (see `soft`).
const TOLERANCE: i32 = 2;

fn golden() -> Value {
    serde_json::from_str(include_str!("../../testdata/pictures.json")).expect("golden file")
}

fn testdata(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(name)
}

/// A fresh empty folder for one test.
fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_pictures_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("work dir");
    dir
}

fn spec(v: &Value) -> (i32, i32, i32, f64) {
    let a = v.as_array().expect("spec");
    (
        a[0].as_i64().expect("w") as i32,
        a[1].as_i64().expect("h") as i32,
        a[2].as_i64().expect("fmt") as i32,
        a[3].as_f64().expect("dpr"),
    )
}

fn source(v: &Value) -> QImage {
    let (w, h, f, d) = spec(v);
    if w == 0 {
        return QImage::default();
    }
    test_seams::image(w, h, f, d)
}

fn hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn digest(image: &QImage) -> Value {
    if image.is_null() {
        Value::Null
    } else {
        Value::String(hex(&super::image_raw(image)))
    }
}

fn sha_of(data: &[u8]) -> Value {
    serde_json::json!({"sha": hex(data), "len": data.len()})
}

/// `pdf_stable` of the generator.
fn pdf_stable(mut data: Vec<u8>) -> Vec<u8> {
    fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
        hay.get(from..)?
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|p| p + from)
    }
    let spans: [(&[u8], u8); 6] = [
        (b"CreationDate (", b')'),
        (b"ModDate (", b')'),
        (b"xmp:CreateDate=\"", b'"'),
        (b"xmp:ModifyDate=\"", b'"'),
        (b"xmp:MetadataDate=\"", b'"'),
        (b"DocumentID=\"", b'"'),
    ];
    for (start, end) in spans {
        let mut at = find(&data, start, 0);
        while let Some(pos) = at {
            let begin = pos + start.len();
            let stop = begin + data[begin..].iter().position(|b| *b == end).expect("end");
            data.drain(begin..stop);
            at = find(&data, start, begin + 1);
        }
    }
    if let Some(cut) = data.windows(6).rposition(|w| w == b"\nxref\n") {
        data.truncate(cut);
    }
    data
}

fn file_sha(path: &Path, pdf: bool) -> Value {
    match std::fs::read(path) {
        Ok(data) => sha_of(&if pdf { pdf_stable(data) } else { data }),
        Err(_) => Value::Null,
    }
}

fn setup_of(v: &Value) -> PageSetup {
    PageSetup {
        paper: v["paper"].as_str().expect("paper").to_owned(),
        landscape: v["landscape"].as_bool().expect("landscape"),
        margin: v["margin"].as_f64().expect("margin"),
    }
}

fn size_of(v: &Value) -> (i32, i32) {
    let a = v.as_array().expect("size");
    (
        a[0].as_i64().expect("w") as i32,
        a[1].as_i64().expect("h") as i32,
    )
}

/// Whether `exact_page` of this source at this size scales it or converts it from premultiplied
/// colour (format 3). Qt takes processor-specific paths for both (CI run 50896833250, an
/// Intel Family 6 Model 207 runner: a pixel was 1-2 off), so these results are pinned as pixels
/// compared within `TOLERANCE` and not as a hash. Everything else stays exact.
fn soft(src: &Value, size: (i32, i32)) -> bool {
    let (w, h, f, _) = spec(src);
    w != 0 && (f == 3 || (w, h) != size)
}

/// `PIC_GEN_OUT` set: record the pixels of the soft cases there (after checking the old hash
/// still holds) instead of comparing; how the golden "pixels" were made.
fn recording() -> Option<String> {
    std::env::var("PIC_GEN_OUT").ok()
}

static RECORDED: std::sync::Mutex<Vec<(String, Value)>> = std::sync::Mutex::new(Vec::new());

/// The picture's bytes as `image_raw` hands them over: 3 x i32 (width, height, format), the
/// pixel ratio as f64, then the pixel rows (Qt memory order, so B G R A for the 32-bit formats).
fn pixels_json(image: &QImage) -> Value {
    let raw = super::image_raw(image);
    let int = |at: usize| i32::from_le_bytes(raw[at..at + 4].try_into().expect("int"));
    let ratio = f64::from_le_bytes(raw[12..20].try_into().expect("ratio"));
    let body: String = raw[20..].iter().map(|b| format!("{b:02x}")).collect();
    serde_json::json!({"w": int(0), "h": int(4), "fmt": int(8), "ratio": ratio, "bytes": body})
}

/// The first difference between the picture and the pinned pixels: size, format and ratio
/// exactly, every channel within `TOLERANCE`.
fn pixel_difference(want: &Value, image: &QImage) -> Option<String> {
    let got = pixels_json(image);
    for field in ["w", "h", "fmt", "ratio"] {
        if got[field] != want[field] {
            return Some(format!(
                "{field}: expected {} got {}",
                want[field], got[field]
            ));
        }
    }
    let hexed = |v: &Value| -> Vec<u8> {
        let t = v["bytes"].as_str().expect("bytes");
        (0..t.len() / 2)
            .map(|i| u8::from_str_radix(&t[2 * i..2 * i + 2], 16).expect("hex"))
            .collect()
    };
    let (want_bytes, got_bytes) = (hexed(want), hexed(&got));
    if want_bytes.len() != got_bytes.len() {
        return Some(format!(
            "pixel data: expected {} bytes got {}",
            want_bytes.len(),
            got_bytes.len()
        ));
    }
    let width = want["w"].as_i64().expect("w") as usize;
    let per_pixel = want_bytes.len() / (width * want["h"].as_i64().expect("h") as usize).max(1);
    for (at, (e, g)) in want_bytes.iter().zip(&got_bytes).enumerate() {
        if (i32::from(*e) - i32::from(*g)).abs() > TOLERANCE {
            let pixel = at / per_pixel;
            let channel = if per_pixel == 4 {
                ["B", "G", "R", "A"][at % 4].to_owned()
            } else {
                format!("byte {}", at % per_pixel)
            };
            return Some(format!(
                "first differing pixel ({}, {}) channel {channel}: expected {e} got {g} (allowed +-{TOLERANCE})",
                pixel % width,
                pixel / width
            ));
        }
    }
    None
}

/// One soft result: the pixels pinned under `key`, or (recording) noted after the old hash
/// (`old_got` against `old_want`) is shown to still hold on this PC.
fn soft_pixels(key: &str, image: &QImage, old_got: Value, old_want: &Value) {
    if recording().is_some() {
        assert_eq!(&old_got, old_want, "the old golden no longer holds: {key}");
        RECORDED
            .lock()
            .expect("lock")
            .push((key.to_owned(), pixels_json(image)));
    } else {
        let want = &golden()["pixels"][key];
        assert!(!want.is_null(), "no pinned pixels for {key}");
        if let Some(diff) = pixel_difference(want, image) {
            panic!("{key}: {diff}");
        }
    }
}

fn case_key(what: &str, case: &Value) -> String {
    format!("{what} {}", serde_json::json!([case["src"], case["size"]]))
}

fn exact_page_matches_python() {
    for case in golden()["exact_page"].as_array().expect("cases") {
        let (w, h) = size_of(&case["size"]);
        let page = super::exact_page(&source(&case["src"]), w, h);
        if let (true, Some(page)) = (soft(&case["src"], (w, h)), page.as_ref()) {
            soft_pixels(
                &case_key("exact_page", case),
                page,
                digest(page),
                &case["out"],
            );
        } else {
            let got = page.as_ref().map_or(Value::Null, digest);
            assert_eq!(got, case["out"], "exact_page: {case}");
        }
        if let Some(page) = page {
            assert_eq!(
                super::device_pixel_ratio(&page),
                case["ratio"].as_f64().expect("r"),
                "exact_page ratio: {case}"
            );
        }
    }
}

fn png_bytes_match_python() {
    for case in golden()["png_bytes"].as_array().expect("cases") {
        let got = super::png_bytes(&source(&case["src"])).map(|b| sha_of(&b));
        if case.get("null").is_some() {
            assert!(got.is_none(), "png_bytes: {case}");
        } else {
            assert_eq!(
                got,
                Some(serde_json::json!({"sha": case["sha"], "len": case["len"]})),
                "png_bytes: {case}"
            );
        }
    }
}

fn save_image_matches_python() {
    let dir = work_dir("save_image");
    for case in golden()["save_image"].as_array().expect("cases") {
        let (w, h) = size_of(&case["size"]);
        let page = super::exact_page(&source(&case["src"]), w, h).expect("page");
        let path = dir.join("out.bin");
        let _ = std::fs::remove_file(&path);
        let ok = super::save_image(&page, &path, case["kind"].as_str().expect("kind"));
        assert_eq!(ok, case["ok"].as_bool().expect("ok"), "save_image: {case}");
        if soft(&case["src"], (w, h)) {
            // The saved picture, read back: the page's pixels are what vary, not the encoder.
            let key = format!("{} {}", case_key("save_image", case), case["kind"]);
            soft_pixels(
                &key,
                &super::load_picture(&path),
                file_sha(&path, false),
                &case["file"],
            );
        } else {
            assert_eq!(file_sha(&path, false), case["file"], "save_image: {case}");
        }
    }
}

fn save_area_matches_python() {
    let dir = work_dir("save_area");
    for case in golden()["save_area"].as_array().expect("cases") {
        let (w, h) = size_of(&case["size"]);
        let fmt = case["fmt"].as_str().expect("fmt");
        let image = source(&case["src"]);
        let bad_folder = case["file"].is_null() && case["ok"] == false && !image.is_null();
        let path = if bad_folder {
            dir.join("no_such_folder").join(format!("x.{fmt}"))
        } else {
            dir.join("area.out")
        };
        let _ = std::fs::remove_file(&path);
        let ok = super::save_area(&image, w, h, &path, fmt, &setup_of(&case["setup"]));
        assert_eq!(ok, case["ok"].as_bool().expect("ok"), "save_area: {case}");
        let pdf = fmt.to_lowercase() == "pdf";
        if !image.is_null() && !bad_folder && soft(&case["src"], (w, h)) {
            if pdf {
                // A PDF holds the page as deflated bytes that cannot be read back here, so its
                // hash cannot be given a tolerance: the page's pixels are pinned by the
                // exact_page cases and the file only has to be a PDF.
                let bytes = std::fs::read(&path).expect("pdf");
                assert!(bytes.starts_with(b"%PDF-"), "save_area: {case}");
            } else {
                let key = format!("{} {fmt:?} {}", case_key("save_area", case), case["setup"]);
                soft_pixels(
                    &key,
                    &super::load_picture(&path),
                    file_sha(&path, false),
                    &case["file"],
                );
            }
        } else {
            assert_eq!(file_sha(&path, pdf), case["file"], "save_area: {case}");
        }
    }
}

fn adjust_photo_matches_python() {
    for case in golden()["adjust_photo"].as_array().expect("cases") {
        let look: Vec<f64> = case["look"]
            .as_array()
            .expect("look")
            .iter()
            .map(|v| v.as_f64().expect("n"))
            .collect();
        let got = super::adjust_photo(&source(&case["src"]), look[0], look[1], look[2]);
        assert_eq!(digest(&got), case["out"], "adjust_photo: {case}");
    }
}

fn matte_and_with_key_match_python() {
    let g = golden();
    let black = super::load_picture(&testdata("matte_black.png"));
    let white = super::load_picture(&testdata("matte_white.png"));
    assert_eq!(
        digest(&super::matte(&black, &white)),
        g["matte"]["out"],
        "matte out"
    );
    assert_eq!(
        digest(&super::matte(&white, &black)),
        g["matte"]["swapped"],
        "matte swapped"
    );
    assert_eq!(
        digest(&super::matte(&black, &black)),
        g["matte"]["same"],
        "matte same"
    );
    let b = testdata("matte_black.png");
    let w = testdata("matte_white.png");
    let key = |name: &str, other: &Path, k: &str| {
        let got = super::with_key(&b, other, k).map_or(Value::Null, |d| sha_of(&d));
        assert_eq!(got, g["with_key"][name], "with_key {name}");
    };
    key("ok", &w, "key-1");
    key("empty_key", &w, "");
    key("unicode_key", &w, "Kl\u{e9} \u{2603}");
    key("other_size", &testdata("matte_small.png"), "k");
    key("missing", &testdata("nope.png"), "k");
}

fn colour_of_a_pixel_matches_python() {
    for case in golden()["color_at_image"].as_array().expect("cases") {
        let p = case["point"].as_array().expect("point");
        let got = super::color_at_image(
            &source(&case["src"]),
            p[0].as_f64().expect("x"),
            p[1].as_f64().expect("y"),
        );
        assert_eq!(Value::String(got), case["out"], "color_at_image: {case}");
    }
}

fn local_paths_read_as_pathlib_writes_them() {
    for case in golden()["windows_path_text"].as_array().expect("cases") {
        let text = case["in"].as_str().expect("in");
        assert_eq!(
            super::windows_path_text(text),
            case["out"].as_str().expect("out"),
            "windows_path_text: {text:?}"
        );
    }
}

/// The off-screen application the Qt-bound cases need: refuses to go on (before any clipboard
/// call) when it is not the off-screen platform, whose clipboard lives in the process.
fn offscreen_app() {
    let platform = test_seams::app_start();
    assert_eq!(
        platform, "offscreen",
        "the tests need Qt's off-screen platform"
    );
}

fn image_files(dir: &Path, names: &[&str]) {
    for name in names {
        std::fs::write(dir.join(name), b"x").expect("file");
    }
}

fn clipboard_cases(g: &Value) {
    let dir = work_dir("clipboard");
    let names: Vec<String> = g["clipboard"]["names"]
        .as_array()
        .expect("names")
        .iter()
        .map(|n| n.as_str().expect("name").to_owned())
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    image_files(&dir, &refs);
    std::fs::create_dir_all(dir.join("folder.png")).expect("folder");
    let prefix = super::windows_path_text(&dir.to_string_lossy());
    for case in g["clipboard"]["cases"].as_array().expect("cases") {
        let set = &case["set"];
        if set.is_null() {
            test_seams::clipboard_clear();
        } else if let Some(img) = set.get("image").filter(|_| set.get("names").is_none()) {
            test_seams::clipboard_set_image(&source(img));
        } else if let Some(list) = set.get("names").filter(|_| set.get("remote").is_none()) {
            let files: Vec<String> = list
                .as_array()
                .expect("names")
                .iter()
                .map(|n| {
                    dir.join(n.as_str().expect("n"))
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            test_seams::clipboard_set_files(&files);
        } else if set.get("text").is_some() {
            // Text only: no picture and no file (the files seam with none).
            test_seams::clipboard_set_files(&[]);
        } else {
            // Local and remote addresses: the seam takes local files only.
            let files: Vec<String> = set["names"]
                .as_array()
                .expect("names")
                .iter()
                .map(|n| {
                    dir.join(n.as_str().expect("n"))
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            test_seams::clipboard_set_files(&files);
        }
        let what = case["what"].as_str().expect("what");
        let has_image = super::clipboard_has_image();
        let read = super::clipboard_pictures();
        let files: Vec<String> = read
            .files
            .iter()
            .map(|f| {
                f.strip_prefix(&format!("{prefix}\\"))
                    .unwrap_or(f)
                    .to_owned()
            })
            .collect();
        let want_files: Vec<String> = case["files"]
            .as_array()
            .expect("files")
            .iter()
            .map(|f| f.as_str().expect("f").to_owned())
            .collect();
        assert_eq!(
            has_image,
            case["has_image"].as_bool().expect("has"),
            "clipboard {what}"
        );
        assert_eq!(
            read.there,
            case["there"].as_bool().expect("there"),
            "clipboard {what}"
        );
        assert_eq!(files, want_files, "clipboard {what}");
        assert_eq!(digest(&read.image), case["image"], "clipboard {what}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn window_cases(g: &Value) {
    let w = &g["color_at_window"];
    let (width, height) = size_of(&w["size"]);
    let colour = w["colour"].as_u64().expect("colour") as u32;
    let window = test_seams::window_new(width, height, colour, true);
    for case in w["cases"].as_array().expect("cases") {
        let p = case["point"].as_array().expect("point");
        let got =
            super::color_at_window(window, p[0].as_f64().expect("x"), p[1].as_f64().expect("y"));
        assert_eq!(Value::String(got), case["out"], "color_at_window: {case}");
    }
    // The debug frame is shown again after the grab (hidden_frames).
    assert_eq!(
        test_seams::window_frame_opacity(window),
        w["frame_opacity_after"].as_f64().expect("o"),
        "the debug frame's opacity after the grab"
    );
    test_seams::window_free(window);
    assert_eq!(
        super::color_at_window(0, 1.0, 1.0),
        "",
        "color_at_window with no window"
    );
}

fn print_cases(g: &Value) {
    let dir = work_dir("print");
    let path = dir.join("print.pdf");
    for case in g["print_area"].as_array().expect("cases") {
        if case.get("declined").is_some() {
            continue; // The dialog is Qt's; the seam has none to decline.
        }
        let (w, h) = size_of(&case["size"]);
        let _ = std::fs::remove_file(&path);
        let ok = super::print_area(
            &source(&case["src"]),
            w,
            h,
            case["title"].as_str().expect("title"),
            &setup_of(&case["setup"]),
            Some(&path),
        );
        assert_eq!(ok, case["ok"].as_bool().expect("ok"), "print_area: {case}");
        if case.get("is_pdf").is_some() {
            assert!(
                std::fs::read(&path).expect("pdf").starts_with(b"%PDF-"),
                "print_area: {case}"
            );
        } else if let Some(file) = case.get("file") {
            assert_eq!(file_sha(&path, true), *file, "print_area: {case}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The seams refuse every platform but `offscreen`: with any other name the clipboard
/// seams do nothing and no test window is made, so a failed platform check leaves the real
/// clipboard and the screen alone. (No Qt application is needed to prove the rule.)
#[test]
fn the_seams_refuse_any_platform_but_offscreen() {
    assert!(test_seams::seam_allowed("offscreen"));
    for other in [
        "windows",
        "minimal",
        "direct2d",
        "Offscreen",
        "",
        "offscreen ",
    ] {
        assert!(!test_seams::seam_allowed(other), "{other:?}");
    }
}

/// One test, on one thread, with the application made first: Qt's pictures carry the screen's
/// dots per inch (a PNG's `pHYs` chunk), so the golden bytes only match once the off-screen
/// application exists, and the clipboard and the window need that same thread.
#[test]
fn pictures_match_python() {
    let ran = std::panic::catch_unwind(|| crate::app_ffi::test_app::with_app(run_pictures));
    if ran.is_err() {
        // The reason is printed above; this adds the processor, which can differ between
        // this PC and a CI runner.
        panic!(
            "pictures_match_python failed on: {}",
            std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default()
        );
    }
}

fn run_pictures() {
    offscreen_app();
    local_paths_read_as_pathlib_writes_them();
    exact_page_matches_python();
    png_bytes_match_python();
    save_image_matches_python();
    save_area_matches_python();
    adjust_photo_matches_python();
    matte_and_with_key_match_python();
    colour_of_a_pixel_matches_python();
    let g = golden();
    clipboard_cases(&g);
    window_cases(&g);
    print_cases(&g);
    if let Some(out) = recording() {
        let map: serde_json::Map<String, Value> =
            RECORDED.lock().expect("lock").drain(..).collect();
        std::fs::write(out, serde_json::to_string_pretty(&map).expect("json")).expect("write");
    }
}
