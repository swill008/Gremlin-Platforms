// SPDX-License-Identifier: GPL-3.0-only

//! GG4-F (gripe list of 2.0.2, number 95, the word table): the shown texts of the QML files named
//! in the table say "image", never "photo" or "picture", and menu paths use "›", never "→" or
//! " > ". Plain source reads (no Qt), as `gripes_batch4e_tests.rs` does. Old source: "Choose Picture…"
//! in `qml/rig_menu.js` and "Fit to Photo Frame" in `qml/DialogDeviceMappingEditor.qml` fail here.

const FILES: &[(&str, &str)] = &[
    (
        "StatusCard.qml",
        include_str!("../../../../qml/StatusCard.qml"),
    ),
    (
        "StatusPage.qml",
        include_str!("../../../../qml/StatusPage.qml"),
    ),
    (
        "StatusPane.qml",
        include_str!("../../../../qml/StatusPane.qml"),
    ),
    (
        "StatusPageBar.qml",
        include_str!("../../../../qml/StatusPageBar.qml"),
    ),
    (
        "StatusExplainDialog.qml",
        include_str!("../../../../qml/StatusExplainDialog.qml"),
    ),
    (
        "StatusDoneDialog.qml",
        include_str!("../../../../qml/StatusDoneDialog.qml"),
    ),
    (
        "DialogConfigureModule.qml",
        include_str!("../../../../qml/DialogConfigureModule.qml"),
    ),
    (
        "DialogDeviceMappingEditor.qml",
        include_str!("../../../../qml/DialogDeviceMappingEditor.qml"),
    ),
    // The editor's parts, split out of the window (to-do 224).
    (
        "DeviceMapOpening.qml",
        include_str!("../../../../qml/DeviceMapOpening.qml"),
    ),
    (
        "DeviceMapWindowCalls.qml",
        include_str!("../../../../qml/DeviceMapWindowCalls.qml"),
    ),
    (
        "DeviceMapFileDialogs.qml",
        include_str!("../../../../qml/DeviceMapFileDialogs.qml"),
    ),
    (
        "DeviceMapShortcuts.qml",
        include_str!("../../../../qml/DeviceMapShortcuts.qml"),
    ),
    (
        "DeviceMapMenuBar.qml",
        include_str!("../../../../qml/DeviceMapMenuBar.qml"),
    ),
    (
        "DeviceMapViewOnlyBanner.qml",
        include_str!("../../../../qml/DeviceMapViewOnlyBanner.qml"),
    ),
    (
        "DeviceMapChipsSide.qml",
        include_str!("../../../../qml/DeviceMapChipsSide.qml"),
    ),
    (
        "DeviceMapCanvas.qml",
        include_str!("../../../../qml/DeviceMapCanvas.qml"),
    ),
    (
        "DeviceMapLayersSide.qml",
        include_str!("../../../../qml/DeviceMapLayersSide.qml"),
    ),
    (
        "DeviceMapStatusBar.qml",
        include_str!("../../../../qml/DeviceMapStatusBar.qml"),
    ),
    (
        "DeviceMapActionList.qml",
        include_str!("../../../../qml/DeviceMapActionList.qml"),
    ),
    (
        "DeviceMapRecovery.qml",
        include_str!("../../../../qml/DeviceMapRecovery.qml"),
    ),
    (
        "DeviceMapEditSession.qml",
        include_str!("../../../../qml/DeviceMapEditSession.qml"),
    ),
    (
        "DeviceMapSceneRead.qml",
        include_str!("../../../../qml/DeviceMapSceneRead.qml"),
    ),
    (
        "DeviceMapPool.qml",
        include_str!("../../../../qml/DeviceMapPool.qml"),
    ),
    (
        "DeviceMapLayouts.qml",
        include_str!("../../../../qml/DeviceMapLayouts.qml"),
    ),
    (
        "DeviceMapViewState.qml",
        include_str!("../../../../qml/DeviceMapViewState.qml"),
    ),
    (
        "DeviceMapPlanes.qml",
        include_str!("../../../../qml/DeviceMapPlanes.qml"),
    ),
    (
        "DeviceMapCommandMenus.qml",
        include_str!("../../../../qml/DeviceMapCommandMenus.qml"),
    ),
    (
        "DeviceMapPictures.qml",
        include_str!("../../../../qml/DeviceMapPictures.qml"),
    ),
    (
        "DeviceMapCardSync.qml",
        include_str!("../../../../qml/DeviceMapCardSync.qml"),
    ),
    (
        "DeviceMapExport.qml",
        include_str!("../../../../qml/DeviceMapExport.qml"),
    ),
    (
        "DeviceMapColorPopup.qml",
        include_str!("../../../../qml/DeviceMapColorPopup.qml"),
    ),
    (
        "DeviceMapCopyDialog.qml",
        include_str!("../../../../qml/DeviceMapCopyDialog.qml"),
    ),
    (
        "DeviceMapStyleNameDialog.qml",
        include_str!("../../../../qml/DeviceMapStyleNameDialog.qml"),
    ),
    (
        "DeviceMapTemplateNameDialog.qml",
        include_str!("../../../../qml/DeviceMapTemplateNameDialog.qml"),
    ),
    (
        "DeviceMapTemplatesDialog.qml",
        include_str!("../../../../qml/DeviceMapTemplatesDialog.qml"),
    ),
    (
        "OptionDeviceMapLibrary.qml",
        include_str!("../../../../qml/OptionDeviceMapLibrary.qml"),
    ),
    (
        "WindowDeviceLibrary.qml",
        include_str!("../../../../qml/WindowDeviceLibrary.qml"),
    ),
    (
        "LibraryMenuBar.qml",
        include_str!("../../../../qml/LibraryMenuBar.qml"),
    ),
    (
        "LibraryListPane.qml",
        include_str!("../../../../qml/LibraryListPane.qml"),
    ),
    (
        "LibraryDetailsPane.qml",
        include_str!("../../../../qml/LibraryDetailsPane.qml"),
    ),
    (
        "LibraryStatusBar.qml",
        include_str!("../../../../qml/LibraryStatusBar.qml"),
    ),
    (
        "PrintExportWindow.qml",
        include_str!("../../../../qml/PrintExportWindow.qml"),
    ),
    (
        "DialogDevicePack.qml",
        include_str!("../../../../qml/DialogDevicePack.qml"),
    ),
    (
        "DevicePackExportPage.qml",
        include_str!("../../../../qml/DevicePackExportPage.qml"),
    ),
    (
        "DevicePackImportPage.qml",
        include_str!("../../../../qml/DevicePackImportPage.qml"),
    ),
    (
        "DevicePackWarnDialog.qml",
        include_str!("../../../../qml/DevicePackWarnDialog.qml"),
    ),
    (
        "DevicePackMark.qml",
        include_str!("../../../../qml/DevicePackMark.qml"),
    ),
    (
        "RigDrawItem.qml",
        include_str!("../../../../qml/RigDrawItem.qml"),
    ),
    (
        "RigLayersPanel.qml",
        include_str!("../../../../qml/RigLayersPanel.qml"),
    ),
    (
        "rig_layers.js",
        include_str!("../../../../qml/rig_layers.js"),
    ),
    (
        "rig_commands.js",
        include_str!("../../../../qml/rig_commands.js"),
    ),
    ("rig_menu.js", include_str!("../../../../qml/rig_menu.js")),
    ("rig_props.js", include_str!("../../../../qml/rig_props.js")),
];

/// Flow arrows that stay (the table's "not touched" list): they join two things, they are not
/// menu paths. None of the files above shows one today; the check lists them so a new one is a
/// decision, not a slip.
const FLOW_ARROW_EXCEPTIONS: &[&str] = &["Button 1 → Button 2", "→ vJoy 1", "old → new"];

use crate::qml_text_tests::src;

/// Lower camel case with no spaces is a command id or a key, not a shown text.
fn is_identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// The double-quoted literals of a line that shows text: a `text:`, `title:` or `label:`
/// property, or a menu or section helper call.
fn shown_literals(line: &str) -> Vec<&str> {
    const HOOKS: &[&str] = &[
        "text:",
        "title:",
        "label:",
        "_act(",
        "_cmdAct(",
        "_sect(",
        "_c(",
        "MenuModel.action(",
        "MenuModel.section(",
    ];
    if !HOOKS.iter().any(|h| line.contains(h)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else { break };
        let lit = &after[..end];
        if !is_identifier(lit) {
            out.push(lit);
        }
        rest = &after[end + 1..];
    }
    out
}

/// Every shown text of every file, with its file and line.
fn shown_texts() -> Vec<(&'static str, usize, String)> {
    let mut all = Vec::new();
    for (name, text) in FILES {
        for (n, line) in src(text).lines().enumerate() {
            for lit in shown_literals(line) {
                all.push((*name, n + 1, lit.to_owned()));
            }
        }
    }
    all
}

#[test]
fn shown_texts_say_image_never_photo_or_picture() {
    let bad: Vec<String> = shown_texts()
        .into_iter()
        .filter(|(_, _, lit)| {
            ["Photo", "photo", "Picture", "picture"]
                .iter()
                .any(|w| lit.contains(*w))
        })
        .map(|(name, line, lit)| format!("{name}:{line}: {lit}"))
        .collect();
    assert!(
        bad.is_empty(),
        "shown texts still say photo or picture:\n{}",
        bad.join("\n")
    );
}

#[test]
fn menu_paths_use_the_single_arrow_not_a_flow_arrow_or_gt() {
    let bad: Vec<String> = shown_texts()
        .into_iter()
        .filter(|(_, _, lit)| {
            (lit.contains('→') || lit.contains(" > "))
                && !FLOW_ARROW_EXCEPTIONS.iter().any(|e| lit.contains(*e))
        })
        .map(|(name, line, lit)| format!("{name}:{line}: {lit}"))
        .collect();
    assert!(
        bad.is_empty(),
        "menu paths still use → or > :\n{}",
        bad.join("\n")
    );
}
