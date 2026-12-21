// SPDX-License-Identifier: GPL-3.0-only

//! GG4-B (gripe list 62, 83, 84, 85): the Macro editor's Record Inputs row wraps instead of
//! cutting Start Recording off, recording an input has a Cancel button, the action pane names
//! the mode it was opened in, and the title of Device Bindings opens the list of the devices
//! that < and > step through. The QML sources are read as the program ships them (an old
//! source fails each of these); nothing here opens a window.

fn qml(src: &str) -> String {
    src.replace("\r\n", "\n")
}

/// The text of `src` from the first `start` to the next `end` after it.
fn cut<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let len = src[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{start} ends"));
    &src[from..from + len]
}

#[test]
fn macro_record_row_wraps_when_it_does_not_fit() {
    let src = qml(include_str!(
        "../../../../action_plugins/macro/MacroAction.qml"
    ));
    let row = cut(
        &src,
        "// Action recording configuration settings.",
        "ActionDrop {",
    );
    // A grid that is one line when the whole row fits and five columns wide when it does not,
    // so Hat, Timings and the button land on a second line (RowLayout cut the button off).
    assert!(row.contains("GridLayout {"), "{row}");
    assert!(!row.contains("RowLayout {"), "{row}");
    assert!(row.contains("columns: oneLine ? 9 : 5"), "{row}");
    assert!(
        row.contains("readonly property bool oneLine: width >= _oneLine"),
        "{row}"
    );
    // Both record buttons sit in the grid and keep the right edge on two lines.
    assert_eq!(
        row.matches("Layout.alignment: Qt.AlignRight").count(),
        2,
        "{row}"
    );
    // Hat and Timings come after the first four boxes (they are the ones that wrap).
    let at = |s: &str| row.find(s).unwrap_or_else(|| panic!("{s}"));
    assert!(at("text: \"Button\"") < at("text: \"Hat\""));
    assert!(at("text: \"Timings\"") < at("description: \"Start Recording\""));
}

#[test]
fn recording_an_input_has_a_cancel_button_and_the_new_words() {
    let src = qml(include_str!("../../../../qml/InputListener.qml"));
    assert!(src.contains("Press a key or button. Hold Esc to stop."));
    assert!(!src.contains("Waiting for user input"));
    let button = &src[src.find("objectName: \"inputListenerCancel\"").unwrap_or(0)..];
    let cancel = cut(button, "text: \"Cancel\"", "onClicked: _popup.close()");
    assert!(button.contains("onClicked: _popup.close()"));
    assert!(!cancel.is_empty());
}

#[test]
fn action_pane_names_the_mode_it_was_opened_in() {
    let pane = qml(include_str!("../../../../qml/ActionPane.qml"));
    assert!(pane.contains("text: \"in \" + _pane.paneMode + \" mode\""));
    // Kept when either open path runs, not read live (OK writes to the opening mode).
    assert_eq!(pane.matches("paneMode = mode").count(), 2);
    for (name, page) in [
        (
            "DeviceBindingsPage",
            include_str!("../../../../qml/DeviceBindingsPage.qml"),
        ),
        (
            "KeyboardPage",
            include_str!("../../../../qml/KeyboardPage.qml"),
        ),
        (
            "LogicalPage",
            include_str!("../../../../qml/LogicalPage.qml"),
        ),
    ] {
        let page = qml(page);
        let block = cut(&page, "ActionPane {", "}");
        assert!(block.contains("mode: _root.mode"), "{name}: {block}");
    }
}

#[test]
fn device_name_opens_the_list_the_arrows_step_through() {
    let main = qml(include_str!("../../../../qml/Main.qml"));
    // One owner of the order and the names: the arrows and the list both read it.
    // The order and the steps are the main window's device code (MainDevices.qml, to-do 224).
    let devices = qml(include_str!("../../../../qml/MainDevices.qml"));
    let step = cut(
        &devices,
        "function deviceStepList(direction) {",
        "\n    }\n",
    );
    assert!(step.contains("pileLeaders(direction)"));
    assert!(step.contains("shownName("));
    let cycle = cut(
        &devices,
        "function cycleModules(direction, step) {",
        "\n    }\n",
    );
    assert!(cycle.contains("deviceStepList(direction)"));
    assert!(!cycle.contains("pileLeaders"));
    let data = cut(&main, "function openDeviceListData() {", "\n    }\n");
    assert!(data.contains("deviceStepList(\"source\")"));
    let open = cut(&main, "function openDeviceList() {", "\n    }\n");
    assert!(open.contains("openDeviceListData()"));
    assert!(open.contains("_pageHost.title.deviceMenu.popup("));
    // The title row is the main window's page title piece (to-do 224).
    let title = qml(include_str!("../../../../qml/MainPageTitle.qml"));
    // A click on the name and on the small arrow beside it opens it.
    assert!(title.contains("onTapped: mainWindow.runOwnAction(\"main.device.list\")"));
    let commands = include_str!("../../../../qml/main_commands.js");
    assert!(
        commands.contains("run: function() { openDeviceList() } }"),
        "the action opens the list"
    );
    assert!(title.contains("objectName: \"deviceListArrow\""));
    assert!(title.contains("onTriggered: () => { mainWindow.chooseDevice(modelData.card) }"));
}
