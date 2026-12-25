// SPDX-License-Identifier: GPL-3.0-only

//! GG4-G (gripe list numbers 76, 102, 103, 104). Real QML where the result is decided by an
//! expression (the shared reason tooltip, the scroll bar's visibility), source reads for the
//! rest.
//!
//! - 76: `qml/DisabledReason.qml` is the one way a greyed control shows why. The real
//!   handler is run off-screen (its `wants` decision), and every named place is pinned to use
//!   it, with the reason taken from what disables the control.
//! - 104: the real `visible` rule is cut from `theme/GremlinStyle/ScrollBar.qml` and put on a
//!   real `ScrollBar` (old source: an "always on" bar showed for a view that fits).
//! - 102 and 103: the colors and sizes are pinned in the sources.
//!
//! The child copy of the test program is the one-application-per-process guard (the platform
//! is set inside Qt and asserted before any Qt work).

#![allow(clippy::expect_used)] // tests: the real sources must hold what they cut

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

use crate::qml_text_tests::src;

/// The real handler, parented to an item that holds a button; `wants` is asked for each case:
/// a disabled button with a point on it, off it, the same with an empty reason, and an enabled
/// button.
fn reason_qml() -> String {
    let text = src(include_str!("../../../../qml/DisabledReason.qml"));
    let from = text.find("HoverHandler {").expect("the handler");
    let handler =
        text[from..].replace("required property Item target", "property Item target: _go");
    let tpl = r#"
import QtQuick
import QtQuick.Controls

Item {
    id: host
    width: 400
    height: 100
    property string result: ""
    Component.onCompleted: result = run()
    Button { id: _go; x: 100; y: 20; width: 80; height: 30; enabled: false }
    HANDLER
    function run() {
        _handler.reason = "why"
        var on = _handler.wants(true, Qt.point(120, 30))
        var off = _handler.wants(true, Qt.point(10, 90))
        var away = _handler.wants(false, Qt.point(120, 30))
        _handler.reason = ""
        var empty = _handler.wants(true, Qt.point(120, 30))
        _handler.reason = "why"
        _go.enabled = true
        var live = _handler.wants(true, Qt.point(120, 30))
        return [on, off, away, empty, live].join(",")
    }
}
"#;
    tpl.replace("HANDLER", &handler)
}

/// A real `ScrollBar` with the theme's own `visible` line and an "always on" policy, at a
/// content size that fits (`size` 1) and one that scrolls (0.5).
fn scroll_bar_qml() -> String {
    let text = src(include_str!("../../../../theme/GremlinStyle/ScrollBar.qml"));
    let at = text.find("    visible: ").expect("the visible rule");
    let end = at + text[at..].find('\n').expect("a line end");
    let rule = text[at..end].replace("control.", "_bar.");
    let tpl = r#"
import QtQuick
import QtQuick.Templates as T

Item {
    id: host
    width: 100
    height: 100
    property string result: ""
    Component.onCompleted: result = run()
    T.ScrollBar {
        id: _bar
        policy: T.ScrollBar.AlwaysOn
        size: 1.0
RULE
    }
    function run() {
        var fits = _bar.visible
        _bar.size = 0.5
        var scrolls = _bar.visible
        _bar.policy = T.ScrollBar.AlwaysOff
        var off = _bar.visible
        return [fits, scrolls, off].join(",")
    }
}
"#;
    tpl.replace("RULE", &rule)
}

const NAME: &str = "gg4g_qml_tests::real_qml_of_gg4_g";
const CHILD: &str = "GREMLIN_GG4G_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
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
fn real_qml_of_gg4_g() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_gg4g_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    // 76: the tip is wanted only for a greyed, visible control, a pointer on it and a reason.
    assert_eq!(
        qml_check(&reason_qml(), &[]),
        "true,false,false,false,false"
    );

    // 104: a bar that has nothing to scroll is not shown, whatever its policy says.
    assert_eq!(qml_check(&scroll_bar_qml(), &[]), "false,true,false");
}

/// Every place named under 76 shows its reason through the shared handler, beside the
/// control (a control's own children are as greyed as it is), with the reason that really
/// disables it.
#[test]
fn greyed_controls_name_their_reason_through_the_shared_handler() {
    let style = src(include_str!("../../../../qml/Style.qml"));
    assert!(
        style.contains("readonly property string stopToEdit: \"Stop the profile to change this.\"")
    );

    // Options during a Run (Startup Mode, macro delay, its checkbox, the vJoy switch and
    // initial values), and the macro delay that follows the Options default.
    let general = src(include_str!("../../../../qml/ProfileSettingsGeneral.qml"));
    assert!(general.contains("DisabledReason { target: _startupBox; reason: Style.stopToEdit }"));
    assert!(
        general.contains("DisabledReason { target: _fromOptionsBox; reason: Style.stopToEdit }")
    );
    assert!(general.contains("reason: _root._locked ? Style.stopToEdit"));
    assert!(general.contains("uses the Options default."));
    let vjoy = src(include_str!("../../../../qml/ProfileSettingsVJoy.qml"));
    assert!(vjoy.contains("DisabledReason { target: _inputSwitch; reason: Style.stopToEdit }"));
    assert!(vjoy.contains("DisabledReason { target: _initialBox; reason: Style.stopToEdit }"));

    // Manage Modes: running, and the last mode's trash can.
    let modes = src(include_str!("../../../../qml/DialogManageModes.qml"));
    for target in ["_addMode", "_renameButton", "_parentMode"] {
        assert!(
            modes.contains(&format!(
                "DisabledReason {{ target: {target}; reason: Style.stopToEdit }}"
            )),
            "{target}"
        );
    }
    assert!(modes.contains("\"A profile keeps at least one mode.\""));
    let icon = src(include_str!("../../../../qml/IconButton.qml"));
    assert!(icon.contains("color: !parent.enabled ? Style.fgDisabled"));

    // Reset Devices (both buttons), Test now, Library Export.
    let hide = src(include_str!("../../../../qml/DialogHardwareHide.qml"));
    assert_eq!(
        hide.matches(
            "reason: \"No USB game controller is plugged in, so there's nothing to reset.\""
        )
        .count(),
        2
    );
    let ssm = src(include_str!("../../../../qml/WindowScreenSaverMode.qml"));
    assert!(ssm.contains(
        "DisabledReason { target: _testNow; reason: \"Turn Screen Saver Mode on first\" }"
    ));
    assert!(
        !ssm.contains("ToolTip.visible: hovered && !enabled"),
        "a greyed button has no hover"
    );
    let lib = src(include_str!("../../../../qml/WindowDeviceLibrary.qml"));
    assert!(lib.contains("enabled: canExport, tip: exportReason"));
    let row = src(include_str!("../../../../qml/LibraryButtons.qml"));
    assert!(row.contains("DisabledReason { target: _button; reason: _slot.entry.tip || \"\" }"));

    // Undo and Redo: the bar carries the reason; the control pages give it while the profile
    // runs, else while a box's settings dialog is open (05 S36, the page's `settingsOpen`).
    let bar = src(include_str!("../../../../qml/UndoBar.qml"));
    assert!(bar.contains("DisabledReason { target: _undo; reason: _root.undoOffTip }"));
    assert!(bar.contains("DisabledReason { target: _redo; reason: _root.redoOffTip }"));
    // One sentence per reason (P1 SF7): Style holds it, the pages and the Flow Editor read it.
    let style = src(include_str!("../../../../qml/Style.qml"));
    assert!(style.contains(
        "readonly property string closeSettingsToUndo: \"Close the box's settings to undo.\""
    ));
    assert!(style.contains(
        "readonly property string closeSettingsToRedo: \"Close the box's settings to redo.\""
    ));
    let find = src(include_str!("../../../../qml/ControlFindBar.qml"));
    assert!(find.contains("_bar.layout.settingsOpen ? Style.closeSettingsToUndo : \"\""));
    assert!(find.contains("_bar.layout.settingsOpen ? Style.closeSettingsToRedo : \"\""));
    let editor = src(include_str!("../../../../qml/WindowBindingFlowEditor.qml"));
    // A value open in place holds Undo as a settings window does (16 S84; edit on the chart).
    assert!(editor.contains(
        "_editor.settingsOpen || _editor.valueEditing ? Style.closeSettingsToUndo : \"There is nothing to undo.\""
    ));
    assert!(editor.contains(
        "_editor.settingsOpen || _editor.valueEditing ? Style.closeSettingsToRedo : \"There is nothing to redo.\""
    ));
    assert!(find.contains("undoOffTip: _bar.locked ? Style.stopToEdit"));
    assert!(find.contains("redoOffTip: _bar.locked ? Style.stopToEdit"));
}

/// 102: tabs that are not picked are light grey (not faded to 20%), the picked one white.
#[test]
fn tabs_that_are_not_picked_are_light_grey() {
    let tab = src(include_str!("../../../../theme/GremlinStyle/TabButton.qml"));
    assert!(tab.contains("control.checked || control.down ? Style.fgStrong"));
    assert!(tab.contains(": Style.fgMuted"));
    assert!(!tab.contains("0.2)"), "no 20% fade");
}

/// 103: Undo / Redo at the normal text size and readable when greyed; the Not connected tag,
/// the Output View values and the ruler numbers one step larger.
#[test]
fn very_small_text_is_one_step_larger() {
    let bar = src(include_str!("../../../../qml/UndoBar.qml"));
    assert_eq!(bar.matches("font.pixelSize: Style.fontSize").count(), 2);
    assert_eq!(
        bar.matches("color: _undo.enabled ? Style.fg : Style.fgDisabled")
            .count(),
        1
    );
    assert_eq!(
        bar.matches("color: _redo.enabled ? Style.fg : Style.fgDisabled")
            .count(),
        1
    );
    assert!(!bar.contains("implicitHeight: Style.dp(24)"));
    let card = src(include_str!("../../../../qml/StatusCard.qml"));
    assert!(card.contains("text: _card.connected ? \"Off\" : \"Not connected\"\n            color: Style.fg\n            font.pixelSize: Style.dp(12)"));
    let out = src(include_str!("../../../../qml/OutputModuleView.qml"));
    assert!(out.contains("toFixed(2)\n                                color: Style.fgMuted\n                                font.pixelSize: Style.dp(11)"));
    let face = src(include_str!("../../../../qml/VkbRigFace.qml"));
    assert!(face.contains("Math.round(Style.dp(10)) + \"px sans-serif\""));
    // Chips on the map keep following the zoom: their own sizing is not touched here.
}

/// Trial 8b item 63 (04 S46): a Change Mode box whose target mode the profile doesn't have
/// says so in its settings, in the model's own warning words (the ones Health shows), under
/// the combo boxes. Old source: a blank "Switch to mode" box with no words.
#[test]
fn a_change_mode_box_names_its_missing_mode_in_its_settings() {
    let qml = src(include_str!(
        "../../../../action_plugins/change_mode/ChangeModeAction.qml"
    ));
    assert!(qml.contains("objectName: \"changeModeMissingMode\""));
    assert!(qml.contains("const items = action.userFeedback"));
    assert!(qml.contains("if (items[i][\"type\"] >= 2)"));
    assert!(qml.contains("text: _root.missingModeText"));
    assert!(qml.contains("visible: text.length > 0"));
    assert!(qml.contains("_missingMode.visible ? _missingMode.height"));
}
