// SPDX-License-Identifier: GPL-3.0-only

//! 01 S216: the window walk on the off-screen application (the platform is set inside Qt and
//! asserted first): a window with a 400x400 picture shown at 100x100, a `gremlinDevice` tag and a
//! root `gremlinMemoryCopies()`; and the walk's JSON read into core's structs. The Qt test runs
//! alone in a child copy of the test program: Qt allows one application per process.

use gremlin_core::trace_memory::WindowSource;
use gremlin_ui_shim::app_ffi::app_shim;

use super::{parse_walk, QtWindowWalk};

const QML: &str = r#"
import QtQuick
import QtQuick.Window

Window {
    title: "Walk test"
    visible: true
    width: 300
    height: 200
    function gremlinMemoryCopies() {
        return [{ name: "test nodes", chars: 1234 }, { name: "", chars: 5 }]
    }
    Item {
        property string gremlinDevice: "Test Stick"
        width: 200
        height: 150
        Image { source: "picture.bmp"; width: 100; height: 100 }
        Rectangle { width: 10; height: 10 }
    }
    Text { text: "hello" }
    Timer { interval: 300; running: true; onTriggered: Qt.quit() }
}
"#;

const NAME: &str = "memory_walk::tests::the_walk_reads_a_window_its_picture_device_and_copies";
const CHILD: &str = "GREMLIN_MEMORY_WALK_CHILD";

/// A 24-bit BMP of `w` x `h` pixels (Qt reads BMP without a plugin).
fn bmp(w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let pixels = row * h;
    let mut out = Vec::with_capacity(54 + pixels as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + pixels).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&pixels.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.resize(54 + pixels as usize, 0x80);
    out
}

/// Runs the Qt test alone in a child copy of the test program; the wait is bounded (2 min).
fn in_own_process() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

#[test]
fn the_walk_reads_a_window_its_picture_device_and_copies() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_qt_tools_memory_walk_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let dir = std::env::temp_dir().join(format!("gp-mem-walk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("picture.bmp"), bmp(400, 400)).unwrap();
    let file = dir.join("Walk.qml");
    std::fs::write(&file, QML).unwrap();
    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    let mut errors = String::new();
    let roots = app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors);
    assert_eq!(roots, 1, "{errors}");
    assert_eq!(app_shim::app_exec(), 0);

    // Off the window thread the walk refuses (it never touches Qt there).
    let elsewhere = std::thread::spawn(|| QtWindowWalk.windows(10))
        .join()
        .expect("the other thread");
    assert_eq!(
        elsewhere.unwrap_err(),
        "the window walk runs on the window thread only"
    );

    let windows = QtWindowWalk.windows(10).expect("the walk");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(windows.len(), 1, "one visible window");
    let w = &windows[0];
    assert_eq!(w.title, "Walk test");
    assert!(
        ["own", "shared", "software", "not drawn", "unknown"].contains(&w.device.as_str()),
        "{}",
        w.device
    );
    assert!(!w.api.is_empty());
    // Drawn: the window's size in physical pixels.
    let dpr = f64::from(w.drawn[0]) / 300.0;
    assert!(dpr > 0.0, "{:?}", w.drawn);
    assert_eq!(w.drawn[1], (200.0 * dpr).round() as u32);
    // Every item under the content item, exactly: Item, Image, Rectangle, Text.
    assert_eq!(w.items, 4);
    assert_eq!(w.texts, 1);
    let mut types: Vec<(&str, u32)> = w
        .types
        .iter()
        .map(|t| (t.type_name.as_str(), t.count))
        .collect();
    types.sort_unstable();
    assert_eq!(
        types,
        vec![
            ("QQuickImage", 1),
            ("QQuickItem", 1),
            ("QQuickRectangle", 1),
            ("QQuickText", 1)
        ]
    );
    // The picture: decoded at its file's 400x400, shown at 100x100, so more than twice the
    // shown area is decoded (core's "decoded bigger than shown" flag fires on it).
    assert_eq!(w.pictures.len(), 1, "{:?}", w.pictures.len());
    let picture = &w.pictures[0];
    assert!(picture.file.ends_with("/picture.bmp"), "{}", picture.file);
    assert!(picture.file.split('/').count() <= 3, "{}", picture.file);
    assert_eq!(picture.decoded, [400, 400]);
    let shown = (100.0 * dpr).round() as u32;
    assert_eq!(picture.shown, [shown, shown]);
    assert_eq!(picture.uses, 1);
    assert!(
        u64::from(picture.decoded[0]) * u64::from(picture.decoded[1])
            > 2 * u64::from(picture.shown[0]) * u64::from(picture.shown[1])
    );
    // The tagged Item, its picture and its square are grouped under the device.
    assert_eq!(w.devices.len(), 1);
    let device = &w.devices[0];
    assert_eq!(device.device, "Test Stick");
    assert_eq!(device.items, 3);
    assert_eq!(device.pictures, 1);
    assert_eq!(device.decoded_bytes, 400 * 400 * 4);
    // The root's copies; a nameless one is left out.
    assert_eq!(w.data_copies.len(), 1);
    assert_eq!(w.data_copies[0].name, "test nodes");
    assert_eq!(w.data_copies[0].chars, 1234);
}

#[test]
fn the_walk_json_reads_into_cores_structs() {
    let text = r#"{"took_ms": 3.5, "windows": [{
        "title": "Device Mapping Editor", "device": "shared", "api": "Direct3D 11",
        "screen": "\\\\.\\DISPLAY2", "drawn": [2953, 1789], "items": 3412, "texts": 402,
        "types": [{"type_name": "QQuickText", "count": 402}],
        "pictures": [{"file": "modules/vkb/axis.png", "decoded": [1408, 1408], "shown": [600, 600], "uses": 2}],
        "devices": [{"device": "VKB Gladiator EVO R", "items": 120, "pictures": 4, "decoded_bytes": 12582912}],
        "data_copies": [{"name": "undo history", "chars": 1234567}]
    }]}"#;
    let read = parse_walk(text).expect("the walk's JSON");
    assert!((read.took_ms - 3.5).abs() < 1e-9);
    assert_eq!(read.windows.len(), 1);
    let w = &read.windows[0];
    assert_eq!(w.title, "Device Mapping Editor");
    assert_eq!(w.device, "shared");
    assert_eq!(w.api, "Direct3D 11");
    assert_eq!(w.screen, r"\\.\DISPLAY2");
    assert_eq!(w.drawn, [2953, 1789]);
    assert_eq!((w.items, w.texts), (3412, 402));
    assert_eq!(w.types[0].type_name, "QQuickText");
    assert_eq!(w.types[0].count, 402);
    assert_eq!(w.pictures[0].file, "modules/vkb/axis.png");
    assert_eq!(w.pictures[0].decoded, [1408, 1408]);
    assert_eq!(w.pictures[0].shown, [600, 600]);
    assert_eq!(w.pictures[0].uses, 2);
    assert_eq!(w.devices[0].device, "VKB Gladiator EVO R");
    assert_eq!((w.devices[0].items, w.devices[0].pictures), (120, 4));
    assert_eq!(w.devices[0].decoded_bytes, 12_582_912);
    assert_eq!(w.data_copies[0].name, "undo history");
    assert_eq!(w.data_copies[0].chars, 1_234_567);

    // The C++ side's refusal, and text that is not the walk's, are errors.
    assert_eq!(
        parse_walk(r#"{"error": "no application"}"#).unwrap_err(),
        "no application"
    );
    assert!(parse_walk("not json").is_err());
    assert!(parse_walk(r#"{"took_ms": 1}"#).is_err());
}

#[test]
fn the_device_pieces_and_the_editor_say_what_the_walk_reads() {
    // The QML contract (contract 4.2): per-device pieces carry `gremlinDevice`; the Device
    // Mapping Editor's root answers `gremlinMemoryCopies()` with each copy of its map data.
    let qml = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../qml");
    let read = |name: &str| std::fs::read_to_string(qml.join(name)).expect(name);
    for name in ["StatusCard.qml", "LibraryListPane.qml", "DeviceMapCard.qml"] {
        assert!(
            read(name).contains("readonly property string gremlinDevice:"),
            "{name} has no device tag"
        );
    }
    assert!(read("DialogDeviceMappingEditor.qml")
        .contains("function gremlinMemoryCopies() { return _dmCalls.memoryCopies() }"));
    let calls = read("DeviceMapWindowCalls.qml");
    for copy in [
        "live nodes",
        "edit nodes",
        "editor nodes",
        "undo history",
        "edit start",
        "file parts",
        "kept copy",
        "editor copy",
        "recovery copy",
        "recovery waiting",
    ] {
        assert!(calls.contains(&format!("[\"{copy}\", ")), "{copy}");
    }
}
