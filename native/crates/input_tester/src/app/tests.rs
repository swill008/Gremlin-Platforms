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
        },
    )
}

/// One test: Qt allows one application object per process.
///
/// 02 S155 (wave 2), on the real path: with `--memory-lines` and a data folder, the window's open
/// writes to tester.log the process line (Windows' numbers of this test process) and the shared
/// window walk's line for the loaded window. Fails on the old code: the tester had no `Tools`
/// and `open_qml` took no start step (it does not compile there); before wave 1 the tester read
/// no flag but `--gremlin-dir` and wrote no memory line.
#[test]
fn the_window_qml_loads_offscreen_over_a_fake_core() {
    gremlin_os_win::process_env::set_or_warn("QT_QPA_PLATFORM", "offscreen");
    let root = repo_root();
    assert!(root.join(WINDOW_QML).is_file(), "{}", root.display());
    let data = std::env::temp_dir().join(format!("tester-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).expect("the test data folder");
    let flags = ToolFlags {
        memory_lines: true,
        ..ToolFlags::default()
    };
    let now = timefmt::now_fn(Arc::new(SystemClock));
    let mut tools = Tools::at_start(flags, data.to_str(), data.to_str(), now);
    let opened = Window::open_qml(fake_core(&root), &root, &root.join(WINDOW_QML), || {
        tools.before_engine();
    });
    let Some(window) = opened else {
        panic!("InputTester.qml did not load (the Qt messages are above)");
    };
    let title = qt_model::root_text_property(window.engine_address(), "title");
    assert_eq!(title, "Gremlin-Platforms Input Tester v1.0");
    let writing = tools
        .window_opened(&title)
        .expect("the memory lines are written");
    assert!(
        writing.wait(std::time::Duration::from_secs(10)),
        "the lines were written"
    );
    let log = std::fs::read_to_string(log_path(&data)).expect("tester.log");
    assert!(
        log.contains("MEMORY  window opened: Gremlin-Platforms Input Tester v1.0 · private"),
        "{log}"
    );
    assert!(
        log.contains("MEMORY  Gremlin-Platforms Input Tester v1.0 · "),
        "the window walk's line: {log}"
    );
    threads::shutdown(std::time::Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(&data);
}

// 02 S155: without a flag nothing changes: no tester.log writer is made even with a data folder.
// Fails on the old code: there was no `Tools` (it does not compile there). No Qt.
#[test]
fn without_a_tool_flag_the_tools_write_nothing() {
    let data = std::env::temp_dir().join(format!("tester-no-tools-{}", std::process::id()));
    std::fs::create_dir_all(&data).expect("the test data folder");
    let now = timefmt::now_fn(Arc::new(SystemClock));
    let tools = Tools::at_start(ToolFlags::default(), data.to_str(), data.to_str(), now);
    assert!(tools.log.is_none() && tools.memory.lines().is_none());
    assert!(tools
        .window_opened("Gremlin-Platforms Input Tester v1.0")
        .is_none());
    assert!(!log_path(&data).exists());
    let _ = std::fs::remove_dir_all(&data);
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

/// 02 S155 (setting 36 a): the status bar has the gold "QML debug server on" sign at its right
/// end, shown only while the server is on, and the model says it from the tester's debug state.
/// Fails on the old code: the QML had no `qmlDebugSign` and the model no such property.
/// Compiles on the old code (it reads source files). No Qt object.
#[test]
fn the_status_bar_has_a_gold_qml_debug_sign_at_its_right_end() {
    let qml = qml_source("InputTester.qml");
    let at = qml
        .find("objectName: \"qmlDebugSign\"")
        .expect("the sign in the window's QML");
    let sign = &qml[at..];
    let sign = &sign[..sign.find("\n            }").expect("the sign's end")];
    assert!(sign.contains("visible: text !== \"\""), "{sign}");
    assert!(sign.contains("anchors.right: parent.right"), "{sign}");
    assert!(sign.contains("text: tester.qmlDebugSign"), "{sign}");
    assert!(sign.contains("color: Style.gold"), "{sign}");
    let model =
        std::fs::read_to_string(repo_root().join("native/crates/input_tester/src/qt_model.rs"))
            .expect("qt_model.rs");
    assert!(model.contains("qml_debug_sign, READ = get_qml_debug_sign"));
    assert!(model.contains("qml_debug_server_on().map_or(\"\""));
    assert!(model.contains("\"QML debug server on\""));
}
