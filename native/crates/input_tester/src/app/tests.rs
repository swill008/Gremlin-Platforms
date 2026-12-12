// SPDX-License-Identifier: GPL-3.0-only

//! The window's QML loads off-screen over a fake core: no device, no driver, no file of the
//! user's. Needs Qt: run with `--features qt`, the Qt `bin` folder on `PATH` and `QMAKE`
//! naming the same Qt (see `claude/program-map/14-native.md`).

use super::*;
use crate::devices::{DeviceReader, HidDevice, HidSkip, LiveValues, OpenResult, SeenDevice};

struct NoDevices;

impl DeviceReader for NoDevices {
    fn snapshot(&mut self) -> Result<Vec<SeenDevice>, String> {
        Ok(Vec::new())
    }
    fn poll(&mut self, _device: &SeenDevice) -> Result<LiveValues, String> {
        Ok(LiveValues::default())
    }
    fn hid_scan(&mut self) -> (Vec<HidDevice>, Vec<HidSkip>) {
        (Vec::new(), Vec::new())
    }
    fn open_results(&self) -> Vec<OpenResult> {
        Vec::new()
    }
    fn steam_running(&mut self) -> bool {
        false
    }
}

fn repo_root() -> PathBuf {
    // native/crates/input_tester -> the repository folder.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

fn fake_core(root: &Path) -> TesterCore {
    let clock = Arc::new(SystemClock);
    let monotonic = Arc::clone(&clock);
    TesterCore::new(
        None,
        Deps {
            reader: Box::new(NoDevices),
            clock: Box::new(move || monotonic.monotonic().as_secs_f64()),
            now: timefmt::now_fn(clock),
            offset_at_utc: Arc::new(|_| 0),
            starter: Box::new(|_| Ok(())),
            quit_app: Box::new(|| {}),
            open_folder: Box::new(|_| false),
            clipboard: Box::new(|_| {}),
            argv: vec!["gremlin_input_tester.exe".to_owned()],
            exe: "gremlin_input_tester.exe".to_owned(),
            exe_dir: root.to_path_buf(),
            cwd: root.to_path_buf(),
            from_source: false,
        },
    )
}

/// One test: Qt allows one application object per process.
#[test]
fn the_window_qml_loads_offscreen_over_a_fake_core() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    let root = repo_root();
    assert!(root.join(WINDOW_QML).is_file(), "{}", root.display());
    let Some(window) = Window::open(fake_core(&root), &root) else {
        panic!("InputTester.qml did not load (the Qt messages are above)");
    };
    assert_eq!(
        qt_model::root_text_property(window.engine_address(), "title"),
        "Gremlin Input Tester v1.0"
    );
    threads::shutdown(std::time::Duration::from_secs(2));
}
