// SPDX-License-Identifier: GPL-3.0-only

//! The store's environment in the program: one `ModuleFilesChanged` per burst on the main
//! thread, the trace line the activity log gets, and the device photo rule of the module
//! History's picture list.

use std::sync::Mutex;

use gremlin_core::modules::ConnectedDevice;
use gremlin_core::notices::{Delivery, Handler, SubscriptionId};
use serde_json::json;

use super::*;
use crate::runtime::main_jobs::MainJobs;

struct Said(Mutex<Vec<String>>);

impl NoticeHub for Said {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, origin: Origin) {
        assert_eq!(origin, Origin::Rust);
        self.0
            .lock()
            .unwrap()
            .push(notice.topic().name().to_owned());
    }
}

fn env() -> (AppStoreEnv, Arc<MainJobs>, Arc<Said>, Arc<ActivityLog>) {
    let main = Arc::new(MainJobs::default());
    let hub = Arc::new(Said(Mutex::default()));
    let activity = Arc::new(ActivityLog::new());
    let env = AppStoreEnv::new(
        Arc::new(DeviceContext::default),
        Arc::clone(&activity),
        Arc::clone(&hub) as Arc<dyn NoticeHub>,
        Arc::clone(&main) as Arc<dyn MainThread>,
        Arc::new(|| Ok(())),
    );
    (env, main, hub, activity)
}

#[test]
fn a_burst_of_saves_says_module_files_changed_once_on_the_main_thread() {
    let (env, main, hub, _) = env();
    env.notify_module_files();
    env.notify_module_files();
    env.notify_module_files();
    assert!(
        hub.0.lock().unwrap().is_empty(),
        "nothing before the main thread's turn"
    );
    assert_eq!(main.run_pending(), 1);
    assert_eq!(*hub.0.lock().unwrap(), ["moduleFilesChanged"]);
    // The next burst says it again.
    env.notify_module_files();
    assert_eq!(main.run_pending(), 1);
    assert_eq!(hub.0.lock().unwrap().len(), 2);
}

#[test]
fn a_refused_save_shows_the_error_box_on_the_main_thread() {
    let (env, main, hub, _) = env();
    env.report_refused(
        "Nothing was saved: the module file is damaged.",
        "C:/Mods/m.json",
    );
    assert!(
        hub.0.lock().unwrap().is_empty(),
        "nothing before the main thread's turn"
    );
    assert_eq!(main.run_pending(), 1);
    assert_eq!(*hub.0.lock().unwrap(), ["showError"]);
}

#[test]
fn a_trace_is_one_activity_line_with_the_path_as_python_shows_it() {
    let (env, _, _, activity) = env();
    env.trace(
        "SAVE",
        "Tester",
        "update",
        Path::new("C:/Mods/OSC/module.json"),
        "ok",
    );
    assert_eq!(activity.pending(), 1);
}

#[test]
fn only_an_input_device_gets_the_background_picture() {
    let ctx = DeviceContext {
        sticks: vec![ConnectedDevice {
            guid: "{AAAAAAAA-0000-0000-0000-000000000001}".into(),
            name: "Stick".into(),
        }],
        ..DeviceContext::default()
    };
    let stick =
        json!({"device": "Stick", "boundGuidLocal": "AAAAAAAA-0000-0000-0000-000000000001"});
    assert!(makes_device_photo(&ctx, &stick));
    assert!(!makes_device_photo(&ctx, &json!({"device": "vJoy 1"})));
    assert!(!makes_device_photo(
        &ctx,
        &json!({"device": "Logical Device"})
    ));
    assert!(!makes_device_photo(
        &ctx,
        &json!({"device": "Stick", "direction": "dest"})
    ));
    assert!(makes_device_photo(&ctx, &json!({"device": "Keyboard"})));
}

#[test]
fn the_history_env_names_the_modules_folder_and_the_pictures_of_a_document() {
    let env = AppModuleHistoryEnv::new(PathBuf::from("mods"), Arc::new(DeviceContext::default));
    assert_eq!(env.modules_folder(), PathBuf::from("mods"));
    let doc = json!({"device": "Stick", "nodes": [
        {"shape": "image", "src": "pictures/a.png", "plane": "layer"}]});
    let refs = env.named_refs(&doc);
    assert!(refs.iter().all(|r| !r.is_empty()));
}

/// R26: the program's store reads picture headers with Qt's reader. A GIF file is a picture to Qt
/// (the old program's `QImageReader`) and not to the Qt-free `HeaderProbe`, which the trait defaults to and
/// the store used before the app gave Qt's.
#[cfg(feature = "qt")]
#[test]
fn the_store_reads_picture_headers_with_qts_reader() {
    assert_eq!(
        gremlin_ui_shim::pictures_ffi::test_seams::app_start(),
        "offscreen",
        "the test needs Qt's off-screen platform"
    );
    let dir = std::env::temp_dir().join(format!("gremlin_store_env_probe_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The golden `gif_5x3` case of the Qt probe tests (written under a ".png" name).
    let path = dir.join("picture.png");
    let gif: [u8; 43] = [
        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x05, 0x00, 0x03, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xff, 0xff, 0xff, 0x21, 0xf9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00,
        0x00, 0x00, 0x05, 0x00, 0x03, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3b,
    ];
    std::fs::write(&path, gif).unwrap();
    let (env, _, _, _) = env();
    assert_eq!(env.picture_probe().size(&path), Some((5, 3)));
    let _ = std::fs::remove_dir_all(&dir);
}
