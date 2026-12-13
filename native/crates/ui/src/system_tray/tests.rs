// SPDX-License-Identifier: GPL-3.0-only

//! The tray over a fake backend on an off-screen window. The tray is made WITHOUT `native`: no
//! tray window or icon ever reaches Windows, every tray call is recorded and read back. The
//! platform is set inside Qt and asserted before anything else. One test in its own child
//! process (Qt allows one application per process).

use std::sync::Mutex;

use gremlin_ui_shim::app_ffi::app_shim;
use gremlin_ui_shim::window_tools_ffi as tools;

use super::*;
use crate::window_plumbing::tray as r;

const NAME: &str = "system_tray::tests::the_tray_runs_over_a_backend_without_a_real_icon";
const CHILD: &str = "GREMLIN_TRAY_CHILD";

/// Absent, with the answers the flow reads and a record of what it was told.
struct Fake {
    told: Mutex<Vec<String>>,
}

impl Fake {
    fn told(&self) -> Vec<String> {
        self.told.lock().unwrap().clone()
    }
    fn tell(&self, text: &str) {
        self.told.lock().unwrap().push(text.to_owned());
    }
}

impl TrayBackend for Fake {
    fn window_type(&self) -> String {
        "QQuickWindow".to_owned()
    }
    fn icon_paths(&self) -> crate::window_plumbing::tray_backend::Reply<(String, String)> {
        Ok(("idle.ico".to_owned(), "active.ico".to_owned()))
    }
    fn strerror(&self, _code: u32) -> String {
        String::new()
    }
    fn win_error(&self, function: &str, code: u32) -> BackendError {
        BackendError::new(format!("{function} {code}"))
    }
    fn log(&self, level: &str, text: &str, _error: Option<&BackendError>) {
        self.tell(&format!("log {level} {text}"));
    }
    fn log_raising(
        &self,
        _level: &str,
        _text: &str,
    ) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn note(&self, text: &str) {
        self.tell(&format!("note {text}"));
    }
    fn warn(&self, text: &str) {
        self.tell(&format!("warn {text}"));
    }
    fn report(&self, error: &BackendError, _context: ErrorContext) {
        self.tell(&format!("report {error}"));
    }
    fn minimize_to_tray(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(true)
    }
    fn notice_due(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(false)
    }
    fn notice_shown(&self) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn gremlin_active(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(false)
    }
    fn toggle_active_state(&self) -> crate::window_plumbing::tray_backend::Reply {
        self.tell("toggle");
        Ok(())
    }
    fn quit_requested(&self) -> crate::window_plumbing::tray_backend::Reply {
        self.tell("quit");
        Ok(())
    }
    fn enter_tray(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        self.tell("enter tray");
        Ok(true)
    }
    fn leave_tray(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        self.tell("leave tray");
        Ok(true)
    }
    fn save_window(&self) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn release_graphics(&self) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn connect_activity(&self, _tray: u64) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn set_tray_reader(&self, _tray: u64) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn startup_module(&self) -> crate::window_plumbing::tray_backend::Reply {
        Ok(())
    }
    fn startup_state(&self) -> crate::window_plumbing::tray_backend::Reply<String> {
        Ok("off".to_owned())
    }
    fn startup_set(&self, _on: bool) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(true)
    }
    fn startup_open(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(true)
    }
    fn ssm_available(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(true)
    }
    fn ssm_enabled(&self) -> crate::window_plumbing::tray_backend::Reply<bool> {
        Ok(false)
    }
    fn ssm_set(&self, on: bool) -> crate::window_plumbing::tray_backend::Reply {
        self.tell(&format!("ssm {on}"));
        Ok(())
    }
    fn ssm_off_now(&self) -> crate::window_plumbing::tray_backend::Reply {
        self.tell("off now");
        Ok(())
    }
    fn ssm_trace(&self, _text: &str) {}
}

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

const QML: &str = r#"
import QtQuick
import QtQuick.Window
Window { width: 50; height: 50; visible: true; title: "tray test" }
"#;

fn calls(tray: u64) -> Vec<serde_json::Value> {
    serde_json::from_str(&system_tray_calls(tray)).expect("the recorded calls")
}

fn names(tray: u64) -> Vec<String> {
    calls(tray)
        .iter()
        .filter_map(|c| c["call"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn the_tray_runs_over_a_backend_without_a_real_icon() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    let args = vec!["gremlin_ui_tray_test.exe".to_owned()];
    assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    let file = std::env::temp_dir().join(format!("gremlin-tray-{}.qml", std::process::id()));
    std::fs::write(&file, QML).unwrap();
    let mut errors = String::new();
    assert_eq!(
        app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors),
        1,
        "{errors}"
    );
    let window = app_shim::engine_root_window(engine) as u64;
    assert_ne!(window, 0);
    tools::resize(window as usize, 60, 60);

    let fake = Arc::new(Fake {
        told: Mutex::default(),
    });
    // `native` false: nothing reaches Windows.
    let tray = new_system_tray(window, false, Arc::clone(&fake) as Arc<dyn TrayBackend>)
        .map_err(|e| e.to_string())
        .expect("the tray starts");
    assert!(system_tray_alive(tray));
    let made = names(tray);
    assert!(made.contains(&"create".to_owned()), "{made:?}");
    assert_eq!(system_tray_get(tray, "icon_present"), 1);

    // The icon's right click opens the menu at the click's place.
    let answer = system_tray_dispatch(tray, r::WM_TRAY, 0, i64::from(r::WM_RBUTTONUP));
    assert!(answer.is_some());
    let menu = calls(tray)
        .into_iter()
        .find(|c| c["call"] == "menu")
        .expect("the menu was shown (recorded)");
    assert!(menu["items"].as_array().is_some_and(|i| !i.is_empty()));

    // Menu picks reach the program.
    system_tray_dispatch(tray, r::WM_COMMAND, u64::from(r::ID_DISPLAYS_OFF), 0);
    system_tray_dispatch(tray, r::WM_COMMAND, u64::from(r::ID_SSM), 0);
    system_tray_dispatch(tray, r::WM_COMMAND, u64::from(r::ID_TOGGLE), 0);
    let told = fake.told();
    assert!(told.contains(&"off now".to_owned()), "{told:?}");
    assert!(told.contains(&"ssm true".to_owned()), "{told:?}");
    assert!(told.contains(&"toggle".to_owned()), "{told:?}");
    // Quit restores the window, then asks the Backend to quit.
    system_tray_dispatch(tray, r::WM_COMMAND, u64::from(r::ID_QUIT), 0);
    assert!(fake.told().contains(&"quit".to_owned()));

    system_tray_release(tray);
    // Released: the (recorded) tray window and class are taken away.
    let gone = names(tray);
    assert!(gone.contains(&"destroy_window".to_owned()), "{gone:?}");
    let _ = std::fs::remove_file(&file);
}
