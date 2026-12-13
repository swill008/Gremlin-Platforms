// SPDX-License-Identifier: GPL-3.0-only

//! The program's `devicePhotoMaker` on the off-screen application (the platform is set inside
//! Qt and asserted first): the maker is a child of the engine, QML sets its `hostReady`
//! property, and it follows the `signal` object's `moduleFilesChanged()` with
//! `check_all` (each asks the store for the device folders). One test, run in its own process:
//! Qt allows one application per process and every call from the thread that made it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::Value;

use super::{new_following, set_host, PhotoHost};
use crate::device_map::photo::PhotoStore;

/// A store with no devices that counts how often it was asked for them.
#[derive(Default)]
struct Counting {
    asked: AtomicU32,
}

impl PhotoStore for Counting {
    fn device_dir(&self, _name: &str, _guid: &str) -> Result<PathBuf, String> {
        Err("no devices".to_owned())
    }
    fn device_dirs(&self) -> Vec<PathBuf> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }
    fn read_doc(&self, _folder: &Path) -> Value {
        Value::Null
    }
    fn background_key(&self, _doc: &Value, _folder: &Path) -> String {
        String::new()
    }
    fn device_photo_key(&self, _folder: &Path) -> String {
        String::new()
    }
    fn device_photo_exists(&self, _folder: &Path) -> bool {
        false
    }
    fn remove_device_photo(&self, _folder: &Path) -> Result<(), String> {
        Ok(())
    }
    fn notify_module_files(&self) {}
    fn temp_dir(&self) -> PathBuf {
        PathBuf::new()
    }
    fn write_device_photo(&self, _folder: &Path, _png: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn new_token(&self) -> String {
        "token".to_owned()
    }
    fn local_file_url(&self, _path: &Path) -> String {
        String::new()
    }
    fn log_exception(&self, _text: &str) {}
    fn warn(&self, _text: &str) {}
}

struct Host(Arc<Counting>);

impl PhotoStore for Host {
    fn device_dir(&self, name: &str, guid: &str) -> Result<PathBuf, String> {
        self.0.device_dir(name, guid)
    }
    fn device_dirs(&self) -> Vec<PathBuf> {
        self.0.device_dirs()
    }
    fn read_doc(&self, folder: &Path) -> Value {
        self.0.read_doc(folder)
    }
    fn background_key(&self, doc: &Value, folder: &Path) -> String {
        self.0.background_key(doc, folder)
    }
    fn device_photo_key(&self, folder: &Path) -> String {
        self.0.device_photo_key(folder)
    }
    fn device_photo_exists(&self, folder: &Path) -> bool {
        self.0.device_photo_exists(folder)
    }
    fn remove_device_photo(&self, folder: &Path) -> Result<(), String> {
        self.0.remove_device_photo(folder)
    }
    fn notify_module_files(&self) {
        self.0.notify_module_files();
    }
    fn temp_dir(&self) -> PathBuf {
        self.0.temp_dir()
    }
    fn write_device_photo(&self, folder: &Path, png: &[u8]) -> Result<(), String> {
        self.0.write_device_photo(folder, png)
    }
    fn new_token(&self) -> String {
        self.0.new_token()
    }
    fn local_file_url(&self, path: &Path) -> String {
        self.0.local_file_url(path)
    }
    fn log_exception(&self, text: &str) {
        self.0.log_exception(text);
    }
    fn warn(&self, text: &str) {
        self.0.warn(text);
    }
}

impl PhotoHost for Host {
    fn start_delay_ms(&self) -> Option<u64> {
        Some(60_000)
    }
    fn job_timeout_ms(&self) -> Option<u64> {
        Some(60_000)
    }
    fn with_key(&self, _on_black: &Path, _on_white: &Path, _key: &str) -> Option<Vec<u8>> {
        None
    }
}

/// QML that sets `hostReady`, reads it back and sends `moduleFilesChanged` twice.
const QML: &str = r#"
import QtQml

QtObject {
    Component.onCompleted: {
        devicePhotoMaker.hostReady = true
        signal.moduleFilesChanged()
        signal.moduleFilesChanged()
    }
}
"#;

const NAME: &str = "device_photo_model::tests::the_program_maker_follows_the_module_files_notice";
const CHILD: &str = "GREMLIN_DEVICE_PHOTO_CHILD";

/// Runs this test alone in a child copy of the test program (QMLPROFILE-QT-TESTS): the wait
/// is bounded (2 min); a child still running then is stopped.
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
fn the_program_maker_follows_the_module_files_notice() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_device_photo_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let store = Arc::new(Counting::default());
    set_host(Arc::new(Host(store.clone())));
    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    let signal = crate::signal_object::address();
    assert_ne!(signal, 0);
    let maker = new_following(engine as u64, signal as u64);
    assert_ne!(maker, 0);
    app_shim::engine_set_context_object(engine, "signal", signal);
    app_shim::engine_set_context_object(engine, "devicePhotoMaker", maker);
    assert_eq!(
        store.asked.load(Ordering::SeqCst),
        0,
        "nothing asked before the notice"
    );

    let dir = std::env::temp_dir().join(format!("gp-device-photo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Maker.qml");
    std::fs::write(&file, QML).unwrap();
    let mut errors = String::new();
    let roots = app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(roots, 1, "{errors}");

    // Each `moduleFilesChanged` checked every device folder (`hostReady` only starts the
    // start timer, 60 s here).
    assert_eq!(store.asked.load(Ordering::SeqCst), 2);
}
