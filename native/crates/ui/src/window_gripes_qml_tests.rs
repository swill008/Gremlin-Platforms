// SPDX-License-Identifier: GPL-3.0-only

//! Gripe list batch 2 (agent 2D): the QML sources keep the shapes that fix numbers 15, 19,
//! 58, 59 and 66. Plain source reads, no Qt (the window's own look is checked from the build).

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// 15 (01 S131): Esc closes HidHide and Device Information. The old sources had no
/// `EscapeCloses`, so Esc did nothing there.
#[test]
fn esc_closes_hidhide_and_device_information() {
    let hidhide = src(include_str!("../../../../qml/DialogHardwareHide.qml"));
    assert!(hidhide.contains("EscapeCloses { host: _win }"));
    let info = src(include_str!("../../../../qml/DialogDeviceInformation.qml"));
    assert!(info.contains("EscapeCloses { host: _info }"));
}

/// 19: the yellow sentence says what turns the controls on and no longer that the settings
/// "can't be changed" (Add Program and Remove work with the switch off).
#[test]
fn hidhide_note_does_not_say_the_settings_cant_be_changed() {
    let qml = src(include_str!("../../../../qml/DialogHardwareHide.qml"));
    assert!(qml.contains("to change HidHide from here.\""));
    assert!(!qml.contains("can't be changed"));
    assert!(!qml.contains("Until then"));
}

/// 58: a HidHide window with no saved size grows to fit Programs and its list on first open.
#[test]
fn hidhide_first_open_is_high_enough_for_its_lists() {
    let qml = src(include_str!("../../../../qml/DialogHardwareHide.qml"));
    assert!(qml.contains("function fitFirstOpen()"));
    assert!(qml.contains("if (_mem.hasSaved())"));
    assert!(qml.contains("Qt.callLater(fitFirstOpen)"));
}

/// 59: Device Information opens wide enough for its columns and shows "–" for no Joystick
/// ID (the program passes -1 for every device).
#[test]
fn device_information_opens_wide_and_shows_a_dash_for_no_joystick_id() {
    let qml = src(include_str!("../../../../qml/DialogDeviceInformation.qml"));
    assert!(qml.contains("defaultWidth: Style.fitWidth(Style.dp(1300), Screen)"));
    assert!(qml.contains("text: joy_id >= 0 ? joy_id : \"\\u2013\""));
    assert!(!qml.contains("text: joy_id\n"));
}

/// 66: the vJoy Viewer card's two name columns grow to the longest name on the card (never
/// below the old 28 and 88 wide), so the bars start after the names.
#[test]
fn viewer_card_name_columns_fit_their_names() {
    let qml = src(include_str!("../../../../qml/InputViewerCard.qml"));
    assert!(qml.contains("_columnWidth(Style.dp(28), \"inputNameImplicit\")"));
    assert!(qml.contains("_columnWidth(Style.dp(88), \"outputNameImplicit\")"));
    assert!(qml.contains("Layout.preferredWidth: _root.inputNameWidth"));
    assert!(qml.contains("Layout.preferredWidth: _root.outputNameWidth"));
    assert!(!qml.contains(
        "Layout.preferredWidth: Style.dp(88)\n                        font.pixelSize: Style.dp(12)"
    ));
}

/// 21: with no connected device that sends to vJoy, the viewer says so.
#[test]
fn the_viewer_says_when_no_connected_device_sends_to_vjoy() {
    let qml = include_str!("../../../../qml/DialogInputViewer.qml");
    assert!(qml.contains("None of your connected devices send to vJoy yet."));
}
