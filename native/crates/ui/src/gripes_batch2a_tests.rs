// SPDX-License-Identifier: GPL-3.0-only

//! GG2-A (gripe list of 2.0.2, batch 2): the main window's gripes 15, 17, 70, 88, 108 and 109,
//! pinned in the QML sources as the other source-pin tests are (`window_loops_tests.rs`), so a
//! revert fails without starting the program. Plain source reads, no Qt. Each test names what
//! the old source had that it fails on.

use crate::qml_text_tests::{block, block_after, src};

fn main_qml() -> String {
    crate::qml_text_tests::main_window_qml()
}

/// 15: Esc closes the Device Library, and with a page open goes back from it instead (10 S77).
/// Old source: no `EscapeCloses` in the window.
#[test]
fn escape_closes_the_device_library() {
    let qml = src(include_str!("../../../../qml/WindowDeviceLibrary.qml"));
    assert!(qml.contains("EscapeCloses { host: _lib; enabled: !_lib.pageOpen && !_details.large }"));
    assert!(qml.contains("enabled: _lib.pageOpen || _details.large"));
}

/// 17: size and place are saved half a second after the window stops moving or changing size.
/// Old source: saved only in `onClosing`.
#[test]
fn the_main_window_saves_its_place_half_a_second_after_it_changes() {
    let qml = main_qml();
    let timer = block_after(&qml, "id: _placementTimer", 400);
    assert!(timer.contains("interval: 500"), "{timer}");
    assert!(timer.contains("_windowPlacement.save(_root)"), "{timer}");
    for change in [
        "onXChanged",
        "onYChanged",
        "onWidthChanged",
        "onHeightChanged",
    ] {
        assert!(
            qml.contains(&format!("{change}: _placementChanged()")),
            "{change} restarts the timer"
        );
    }
    // Tracking starts once the saved place is restored, not before.
    let restore = block_after(&qml, "_windowPlacement.restore(_root)", 200);
    assert!(restore.contains("_placementTracked = true"), "{restore}");
}

/// 70: a save that works opens no "Saved" box; one that fails still does. Old source: three
/// `announce(true, ...)` calls on the success paths.
#[test]
fn a_working_save_opens_no_saved_box() {
    let main = main_qml();
    let result = block_after(&main, "function showSaveResult(ok, path) {", 900);
    assert!(!result.contains("announce(true"), "{result}");
    assert!(
        result.contains("announce(false"),
        "a failed save still opens its box"
    );
    assert!(
        result.contains("backend.noteSave("),
        "the status bar says it"
    );

    let setup = src(include_str!("../../../../qml/DialogConfigureModule.qml"));
    assert!(!setup.contains("\"Saved to the module file and the profile.\""));
    assert!(!setup.contains("announce(true, direction"));
    // What the box's OK did (closing the window) is done by the save itself.
    let commit = block(
        &setup,
        "// The picture kept in the edit: this save copies it",
        "function commitModule() {",
    );
    assert!(commit.contains("allowClose = true"), "{commit}");

    let view = src(include_str!("../../../../qml/OutputModuleView.qml"));
    assert!(!view.contains("announce(true"));
    assert!(view.contains("announce(false, (backend ? backend.lastWriteFailure()"));
}

/// 88: the Command Palette has a row for each page of Options' "This profile", and the words
/// of those pages no longer sit on the plain Options row. Old source: one Options row with the
/// words "macro startup mode vjoy scripts", opening General.
#[test]
fn the_palette_opens_the_options_page_its_words_belong_to() {
    let commands = src(include_str!("../../../../qml/main_commands.js"));
    for (id, page) in [
        ("tools.options.startupMacros", "startup-macros"),
        ("tools.options.vjoy", "vjoy"),
        ("tools.options.scripts", "scripts"),
    ] {
        let row = block_after(&commands, &format!("id: \"{id}\""), 300);
        assert!(
            row.contains(&format!("openOptionsPage(\"{page}\")")),
            "{id}: {row}"
        );
    }
    let plain = block_after(&commands, "id: \"tools.options\"", 200);
    let keywords = plain
        .split("keywords:")
        .nth(1)
        .unwrap()
        .split('\n')
        .next()
        .unwrap();
    for word in ["macro", "startup", "scripts", "vjoy"] {
        assert!(
            !keywords.contains(word),
            "{word} stays on its own page's row: {keywords}"
        );
    }
    let main = main_qml();
    let open = block_after(&main, "function openOptionsPage(id) {", 400);
    assert!(open.contains("options.showPage(String(id))"), "{open}");
}

/// 108: the error box is as tall as its text (no fixed 500), shows no details box without
/// details, and the notices use it. Old source: `height: Style.dp(500)` and a `MessageDialog`
/// for the notices.
#[test]
fn the_error_box_fits_its_text_and_the_notices_use_it() {
    let dialog = src(include_str!("../../../../qml/ErrorDialog.qml"));
    assert!(!dialog.contains("height: Style.dp(500)"));
    assert!(dialog.contains("_column.implicitHeight"));
    assert!(dialog.contains("visible: root.detailedText.length > 0"));
    let main = main_qml();
    let notices = block_after(&main, "id: _notificationDialog", 60);
    assert!(notices.contains("id: _notificationDialog"));
    assert!(!main.contains("MessageDialog"));
    let before = &main[..main.find("id: _notificationDialog").unwrap()];
    assert!(before.trim_end().ends_with("ErrorDialog {"), "{before:?}");
}

/// 109: Paused is a yellow tag beside Running, only while paused. Old source: the text
/// " (Paused)" in the status label.
#[test]
fn paused_is_a_tag_beside_running() {
    let main = main_qml();
    // The anchor first: a source that lost the notification dialog is not the one to check.
    block_after(&main, "id: _notificationDialog", 1);
    assert!(!main.contains("\" (Paused)\""));
    // The status bar is the main window's footer piece (to-do 224).
    let footer = src(include_str!("../../../../qml/MainFooter.qml"));
    assert!(!footer.contains("\" (Paused)\""));
    let tag = block_after(&footer, "id: _pausedTag", 700);
    assert!(tag.contains("backend.gremlinPaused"), "{tag}");
    assert!(tag.contains("text: \"Paused\""), "{tag}");
}
