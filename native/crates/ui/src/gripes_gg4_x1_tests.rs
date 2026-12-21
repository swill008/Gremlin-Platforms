// SPDX-License-Identifier: GPL-3.0-only

//! GG4-X1: gaps an independent check found in gripe batches 2 and 4, pinned in the sources
//! the program ships (plain reads, no Qt). Each test names what the old source had that it
//! fails on.

fn qml(src: &str) -> String {
    src.replace("\r\n", "\n")
}

fn cut<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the source"));
    let len = src[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{start} ends"));
    &src[from..from + len]
}

/// 17: one save at the program's quit, so Exit, the tray, restart, update and the mapping
/// editor's quit all keep a move of the last 500 ms. Old source: only the timer and `onClosing`.
#[test]
fn every_exit_saves_the_window_place_once_at_the_quit() {
    let main = qml(include_str!("../../../../qml/Main.qml"));
    let hook = cut(&main, "target: Qt.application", "\n    }\n");
    assert!(hook.contains("function onAboutToQuit()"), "{hook}");
    assert!(hook.contains("_windowPlacement.save(_root)"), "{hook}");
}

/// 87/108: the main text of the error box scrolls and the box is capped by the window. Old
/// source: a bare `Label` for `root.text`, so a long text pushed OK out.
#[test]
fn the_error_box_text_scrolls() {
    let dlg = qml(include_str!("../../../../qml/ErrorDialog.qml"));
    let view = cut(&dlg, "id: _textView", "id: _text\n");
    assert!(dlg.contains("ScrollView {\n            id: _textView"));
    assert!(view.contains("Layout.fillHeight: true"), "{view}");
    let label = cut(&dlg, "id: _text\n", "}\n");
    assert!(label.contains("text: root.text"), "{label}");
}

/// 113: no dead OSC home in the Options layout. Old source: `("osc", "OSC")` in `HOME_OF`.
#[test]
fn options_layout_has_no_osc_home() {
    let layout = include_str!("backends/options_window/layout.rs");
    let home = cut(layout, "const HOME_OF", "];");
    assert!(!home.contains("\"osc\""), "{home}");
}

/// 84: OSC's action pane is given the page's mode (OSC bindings are per mode: the page
/// follows the toolbar's mode with `setMode`). Old source: no `mode:` on its ActionPane.
#[test]
fn the_osc_pane_names_its_mode() {
    let page = qml(include_str!("../../../../qml/OscPage.qml"));
    let block = cut(&page, "ActionPane {", "}");
    assert!(block.contains("mode: _root.mode"), "{block}");
}

/// 85: the list behind the device's name holds the Logical Device too, is offered on its
/// page, and < and > keep stepping through the devices only. Old source: no Logical entry,
/// offered on source pages only.
#[test]
fn the_device_list_holds_the_logical_device_and_is_offered_there() {
    let main = qml(include_str!("../../../../qml/Main.qml"));
    // The list is built by openDeviceListData (openDeviceList and the action both use it).
    let open = cut(&main, "function openDeviceListData() {", "\n    }\n");
    assert!(open.contains("label: \"Logical Device\""), "{open}");
    // The steps are the main window's device code (MainDevices.qml, to-do 224).
    let devices = qml(include_str!("../../../../qml/MainDevices.qml"));
    let cycle = cut(
        &devices,
        "function cycleModules(direction, step) {",
        "\n    }\n",
    );
    assert!(!cycle.contains("Logical Device"));
    let offered = cut(&main, "readonly property bool deviceListOffered:", "\n\n");
    assert!(offered.contains("\"logical\""), "{offered}");
    let choose = cut(&main, "function chooseDevice(card) {", "\n    }\n");
    assert!(choose.contains("openLogicalDevice()"), "{choose}");
}

/// 80: Undo and Redo stay with the left buttons; Tick All and Clear All sit at the right.
/// Old source: the Undo bar filled the width, so Cancel and Save Module sat beside Tick All.
#[test]
fn module_setup_bottom_row_matches_the_picture() {
    let src = qml(include_str!("../../../../qml/DialogConfigureModule.qml"));
    let bar = cut(&src, "id: _undoBar", "}\n");
    assert!(!bar.contains("Layout.fillWidth"), "{bar}");
    let save = src
        .find("text: direction === \"dest\" && backend")
        .expect("Save");
    let spacer = src[save..]
        .find("Item { Layout.fillWidth: true }")
        .expect("spacer")
        + save;
    let tick = src.find("objectName: \"moduleTickAll\"").expect("Tick All");
    assert!(save < spacer && spacer < tick);
}

/// 35: a good save clears Module Setup's damaged line; the mapping editor says it once, not
/// at every live reload. Old source: no `showDamage()` in `commitModule`, `say` at each load.
#[test]
fn the_damaged_line_goes_after_a_good_save_and_is_not_repeated() {
    let setup = qml(include_str!("../../../../qml/DialogConfigureModule.qml"));
    let commit = cut(&setup, "function commitModule() {", "\n    }\n");
    assert!(commit.contains("showDamage()"), "{commit}");
    let editor = qml(include_str!(
        "../../../../qml/DialogDeviceMappingEditor.qml"
    ));
    assert!(editor.contains("damageLine !== _damageSaid"));
}
