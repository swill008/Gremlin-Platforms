// SPDX-License-Identifier: GPL-3.0-only

//! Stage 1 check, CP-10 and CP-19: the binding pages' greyed Undo / Redo give the reason of
//! 05 S36 (not "Nothing to undo."), and a path chip's red mark is drawn once (16 S122).
//! Source reads, as the neighbouring QML tests.

#![allow(clippy::expect_used)] // tests: the real sources must hold what they cut

use crate::qml_text_tests::src;

/// CP-10: the page's `<key>.undo` / `<key>.redo` actions (what the control API's `action.list`
/// and the menu read) say why they are off, in 05 S36's order: the Run, then an open box
/// settings dialog, else nothing to put back. Fails on the old code: both reasons were the
/// fixed "Nothing to undo." / "Nothing to redo.".
#[test]
fn a_greyed_page_undo_gives_the_settings_or_run_reason() {
    let menu = src(include_str!("../../../../qml/control_menu.js"));
    assert!(menu.contains("reason: function() { return _undoWhy(page, L, \"undo\") }"));
    assert!(menu.contains("reason: function() { return _undoWhy(page, L, \"redo\") }"));
    assert!(!menu.contains("reason: function() { return \"Nothing to undo.\" }"));
    assert!(!menu.contains("reason: function() { return \"Nothing to redo.\" }"));
    assert!(menu.contains("return \"Stop the profile to change this.\""));
    assert!(menu.contains("return \"Close the box's settings to \" + word + \".\""));
    assert!(menu.contains("return \"Nothing to \" + word + \".\""));
}

/// CP-10: a greyed Undo / Redo button shows its reason only, not the step it would put back
/// ("Undo Move Tempo"). Fails on the old code: the step tooltip showed whether or not the
/// button was enabled.
#[test]
fn a_greyed_undo_button_has_no_step_tooltip() {
    let bar = src(include_str!("../../../../qml/UndoBar.qml"));
    assert!(bar.contains("_undoHover.hovered && _undo.enabled && _root.undoTip.length > 0"));
    assert!(bar.contains("_redoHover.hovered && _redo.enabled && _root.redoTip.length > 0"));
}

/// CP-19: a chip whose label already carries the mark (a vJoy output, marked by core's one
/// label owner) gets no second one. Fails on the old code: the chip always put "⚠ " before
/// the label, so the row read "⚠ ⚠ vJoy 1 · Button 99".
#[test]
fn a_cant_send_chip_is_marked_once() {
    let line = src(include_str!("../../../../qml/BindingPathLine.qml"));
    assert!(
        line.contains("cant && label.indexOf(\"\\u26a0\") !== 0 ? \"\\u26a0 \" + label : label")
    );
    assert!(line.contains("text: _chip.shown"));
    assert!(!line.contains("text: (_chip.cant ? \"⚠ \" : \"\") + _chip.label"));
}
