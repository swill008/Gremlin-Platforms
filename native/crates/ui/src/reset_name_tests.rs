// SPDX-License-Identifier: GPL-3.0-only

//! 10 S68 (D-NEW-RESET-NAME): Reset Name in the Device Library's right-click menus, pinned in
//! the QML source as the other source-pin tests are. Plain source reads, no Qt.

fn qml() -> String {
    include_str!("../../../../qml/WindowDeviceLibrary.qml").replace("\r\n", "\n")
}

/// The menu text from `start` up to the next `MenuModel.menu(` (or the end).
fn menu<'a>(text: &'a str, start: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the source"));
    let rest = &text[from + start.len()..];
    let to = rest.find("MenuModel.menu(").unwrap_or(rest.len());
    &rest[..to]
}

/// The device menu holds Reset Name directly under Rename…, only for a renamed device.
/// Old source: no "Reset Name" entry anywhere.
#[test]
fn reset_name_sits_under_rename_and_shows_only_for_a_renamed_device() {
    let text = qml();
    let device = menu(&text, "MenuModel.menu(\"library-device\"");
    let rename = device
        .find("\"Rename…\"")
        .expect("Rename… is in the device menu");
    let reset = device
        .find("\"Reset Name\"")
        .expect("Reset Name is in the device menu");
    let between = &device[rename..reset];
    assert_eq!(between.matches("_menuRow(").count(), 1, "{between}");
    let line = device[..reset].rsplit('\n').next().unwrap();
    assert!(line.contains("d.renamed === true ?"), "{line}");
    assert!(device.contains("_menuRow(\"library.resetName\""));
    // The row runs the library.resetName action, whose run is the page's resetName.
    assert!(text.contains("_rowAction(\"library.resetName\", \"Reset Name\""));
    assert!(text.contains("\"Select a device that has your own name.\", resetName)"));
}

/// A configuration's menu has no Reset Name (only a device has a name of the user's to reset).
/// Old source: no entry at all, so this one only pins that it stays out.
#[test]
fn a_configuration_menu_has_no_reset_name() {
    let text = qml();
    let setup = menu(&text, "MenuModel.menu(\"library-setup\"");
    assert!(!setup.contains("Reset Name"));
}

/// The action asks nothing first and goes to the model's `resetName`; its done line is set.
/// Old source: no `resetName` function or done text.
#[test]
fn reset_name_asks_no_question_and_calls_the_model() {
    let text = qml();
    let at = text
        .find("function resetName()")
        .expect("resetName is defined");
    let body = &text[at..(at + 400).min(text.len())];
    assert!(body.contains("_lib.lib.resetName(details.key)"), "{body}");
    assert!(!body.contains("askConfirm"), "{body}");
    assert!(body.contains("details.renamed !== true"), "{body}");
    assert!(text.contains("\"resetName\": "));
}
