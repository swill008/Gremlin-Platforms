// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Mutex;

use gremlin_core::sync::lock;

use super::*;

#[derive(Default)]
struct Calls(Mutex<Vec<String>>);

impl Calls {
    fn note(&self, text: &str) {
        lock(&self.0).push(text.to_owned());
    }
}

struct Window(Arc<Calls>);

impl TrayProgram for Window {
    fn gremlin_active(&self) -> bool {
        true
    }
    fn toggle_active_state(&self) {
        self.0.note("toggle");
    }
    fn quit_requested(&self) {
        self.0.note("quit");
    }
    fn save_window(&self) {
        self.0.note("save");
    }
    fn enter_tray(&self) -> bool {
        true
    }
    fn leave_tray(&self) -> bool {
        true
    }
    fn release_graphics(&self) {}
}

struct Ssm(Arc<Calls>, Mutex<bool>);

impl TraySsm for Ssm {
    fn enabled(&self) -> bool {
        *lock(&self.1)
    }
    fn set_enabled(&self, on: bool) {
        *lock(&self.1) = on;
        self.0.note(&format!("ssm {on}"));
    }
    fn turn_off_now(&self) {
        self.0.note("off now");
    }
}

struct Startup(Mutex<(Option<bool>, bool)>, Arc<Calls>);

impl StartupEntry for Startup {
    fn read(&self) -> Option<bool> {
        lock(&self.0).0
    }
    fn note(&self) -> Option<String> {
        lock(&self.0).1.then(|| "off in Windows".to_owned())
    }
    fn write(&self, on: bool) -> bool {
        self.1.note(&format!("startup {on}"));
        true
    }
}

fn make(
    minimize: Option<bool>,
    notice: Option<bool>,
    startup: (Option<bool>, bool),
) -> (Arc<TrayHost>, Arc<Calls>) {
    let dir = std::env::temp_dir().join(format!("gremlin-tray-host-{}", std::process::id()));
    let clock: Arc<dyn gremlin_core::clock::Clock> = Arc::new(gremlin_core::clock::SystemClock);
    // The file is never written: the options are registered in memory and no save is waited for.
    let config = Arc::new(Config::open(dir.join("config.json"), clock));
    let register = |group: &str, name: &str, on: bool| {
        config
            .register(
                "global",
                group,
                name,
                gremlin_core::config::PropertyType::Bool,
                Value::Bool(on),
                "test",
                serde_json::Map::new(),
                false,
            )
            .unwrap();
    };
    if let Some(on) = minimize {
        register("general", "minimize-to-tray", on);
    }
    if let Some(on) = notice {
        register("internal", "tray-notice-shown", on);
    }
    let calls = Arc::new(Calls::default());
    let host = TrayHost::new(
        config,
        Arc::new(Window(Arc::clone(&calls))),
        Some(Arc::new(Ssm(Arc::clone(&calls), Mutex::new(false)))),
        Arc::new(Startup(Mutex::new(startup), Arc::clone(&calls))),
        std::path::PathBuf::from("C:/app"),
    );
    (host, calls)
}

#[test]
fn the_options_read_as_the_python_backend_read_them() {
    let (host, _) = make(None, None, (None, false));
    // Unregistered options: no minimize to tray, no notice due.
    assert!(!host.minimize_to_tray().unwrap());
    assert!(!host.notice_due().unwrap());
    let (host, _) = make(Some(true), Some(false), (None, false));
    assert!(host.minimize_to_tray().unwrap());
    assert!(host.notice_due().unwrap());
    host.notice_shown().unwrap();
    assert!(!host.notice_due().unwrap());
}

#[test]
fn start_with_windows_reads_on_off_and_off_in_windows() {
    let (host, calls) = make(None, None, (Some(true), false));
    assert_eq!(host.startup_state().unwrap(), "on");
    let (host2, _) = make(None, None, (Some(false), false));
    assert_eq!(host2.startup_state().unwrap(), "off");
    let (host3, calls3) = make(None, None, (Some(false), true));
    assert_eq!(host3.startup_state().unwrap(), "off_in_windows");
    // The settings page is opened by switching it on.
    assert!(host3.startup_open().unwrap());
    assert_eq!(*lock(&calls3.0), vec!["startup true".to_owned()]);
    assert!(host.startup_set(false).unwrap());
    assert_eq!(*lock(&calls.0), vec!["startup false".to_owned()]);
}

#[test]
fn the_program_calls_reach_the_program() {
    let (host, calls) = make(None, None, (None, false));
    assert!(host.gremlin_active().unwrap());
    host.toggle_active_state().unwrap();
    host.save_window().unwrap();
    host.quit_requested().unwrap();
    assert!(host.ssm_available().unwrap());
    assert!(!host.ssm_enabled().unwrap());
    host.ssm_set(true).unwrap();
    assert!(host.ssm_enabled().unwrap());
    host.ssm_off_now().unwrap();
    assert_eq!(
        *lock(&calls.0),
        ["toggle", "save", "quit", "ssm true", "off now"]
    );
}

#[test]
fn icons_are_below_the_program_folder_and_connecting_remembers_the_tray() {
    let (host, _) = make(None, None, (None, false));
    let (idle, active) = host.icon_paths().unwrap();
    assert!(
        idle.ends_with("gfx/icon.ico") || idle.ends_with("gfx\\icon.ico"),
        "{idle}"
    );
    assert!(active.contains("icon_active.ico"));
    assert_eq!(host.tray(), 0);
    host.connect_activity(77).unwrap();
    assert_eq!(host.tray(), 77);
}

#[test]
fn windows_errors_read_like_pywin32s() {
    let (host, _) = make(None, None, (None, false));
    let error = host.win_error("Shell_NotifyIcon", 5);
    assert!(
        error.text.starts_with("(5, 'Shell_NotifyIcon', '"),
        "{error}"
    );
    // An error with no text.
    assert!(!host.strerror(0).is_empty());
}
