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
        "Gremlin-Platforms Input Tester v1.0"
    );
    threads::shutdown(std::time::Duration::from_secs(2));
}

fn qml_source(name: &str) -> String {
    let path = repo_root().join("qml/tester").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// 110: the Follow input switch is the program's blue (`Style.accent`), not the green of "ok".
#[test]
fn the_follow_input_switch_is_blue_like_the_other_switches() {
    let source = qml_source("TesterSwitch.qml");
    assert!(source.contains("_switch.checked ? Style.accent : Style.bgRaised"));
    assert!(source.contains("border.color: _switch.checked ? Style.accent"));
    assert!(
        !source.contains("Style.ok"),
        "a switched-on switch must not be green"
    );
}

/// 110: a row's second line starts under the name even when the tag and the activity dot are
/// hidden (All devices, a hidden stick, the Xbox pads). A GridLayout skips hidden items, so
/// every item of the row needs its own `Layout.row` / `Layout.column`; without them the
/// lines flow into the first row and start left of the name.
#[test]
fn a_device_rows_second_line_has_its_own_cell_under_the_name() {
    let source = qml_source("DeviceRow.qml");
    let grid = source
        .split("GridLayout {")
        .nth(1)
        .expect("the row's GridLayout");
    let cell = |marker: &str, row: u32, column: u32| {
        let at = grid
            .find(marker)
            .unwrap_or_else(|| panic!("{marker} not in DeviceRow.qml"));
        let item = &grid[at..];
        let item = &item[..item.find("\n        }").map_or(item.len(), |n| n.min(400))];
        assert!(
            item.contains(&format!("Layout.row: {row}"))
                && item.contains(&format!("Layout.column: {column}")),
            "{marker} must sit in cell {row},{column}"
        );
    };
    cell("objectName: \"rowName\"", 0, 1);
    cell("TesterTag {", 0, 2);
    cell("objectName: \"activityDot\"", 0, 3);
    cell("objectName: \"rowSub\"", 1, 1);
    cell("objectName: \"rowHint\"", 2, 1);
}
