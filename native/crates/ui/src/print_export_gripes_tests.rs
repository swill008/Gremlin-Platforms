// SPDX-License-Identifier: GPL-3.0-only

//! GRIPES 32, 34, 72 (2026-12-15 list): the QML wiring of three Device Mapping Editor fixes,
//! read from the real QML sources (an old source fails each test):
//! 32 a chosen file is judged by content before it is kept, with the store's own words;
//! 34 Show Print Area goes back to how it was when Print & Export closes;
//! 72 an export failure is shown in the Print & Export window while it is open.

// The window and the files split out of it by subject (the pickers, the opening code, ...).
fn editor_src() -> String {
    crate::qml_text_tests::editor_qml()
}
// The editor's picture and export code, split out of the window (to-do 224).
const PICTURES: &str = include_str!("../../../../qml/DeviceMapPictures.qml");
const EXPORT: &str = include_str!("../../../../qml/DeviceMapExport.qml");
const PRINT: &str = include_str!("../../../../qml/PrintExportWindow.qml");

/// The text of `function <name>(` up to its closing brace at the same indent.
fn function_of(src: &str, name: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let start = format!("function {name}(");
    let from = src
        .find(&start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let tail = &src[from..];
    let end = tail
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{name} ends"));
    tail[..end].to_owned()
}

fn before(text: &str, first: &str, second: &str) -> bool {
    match (text.find(first), text.find(second)) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    }
}

#[test]
fn a_file_that_is_not_a_picture_is_refused_before_it_is_kept_and_the_window_says_so() {
    let add = function_of(PICTURES, "addBackgroundPicture");
    assert!(
        before(&add, "_hw.pictureRefusal(fileUrl)", "_hw.copyOverlay("),
        "{add}"
    );
    assert!(add.contains("say(why, true)"), "{add}");
    // Import Picture (the overlay dialog) asks the same question.
    let src = editor_src();
    let dialog = &src[src.find("id: _overlayDialog").expect("overlay dialog")..];
    let dialog = &dialog[..dialog.find("FilePicker {").unwrap_or(dialog.len().min(900))];
    assert!(
        before(
            dialog,
            "_hw.pictureRefusal(selectedFile)",
            "_hw.copyOverlay("
        ),
        "{dialog}"
    );
}

#[test]
fn show_print_area_goes_back_to_how_it_was_when_print_and_export_closes() {
    let open = function_of(EXPORT, "openPrintExport");
    // Remembered before the window turns it on, and only on the first open.
    assert!(
        before(
            &open,
            "_printAreaBefore = printAreaOn",
            "setPrintAreaShown(true)"
        ),
        "{open}"
    );
    assert!(open.contains("!_printWin.visible"), "{open}");
    let src = editor_src();
    let win = &src[src.find("id: _printWin").expect("print window")..];
    let win = &win[..win.find("\n    }\n").expect("print window ends")];
    assert!(
        win.contains("if (!visible)")
            && win.contains("setPrintAreaShown(_editorWin._printAreaBefore)"),
        "{win}"
    );
}

#[test]
fn an_export_failure_shows_in_the_print_and_export_window() {
    let failed = function_of(EXPORT, "exportFailed");
    assert!(failed.contains("_printWin.visible"), "{failed}");
    assert!(failed.contains("_printWin.failure = text"), "{failed}");
    let src = editor_src();
    let export = EXPORT.replace("\r\n", "\n");
    // Both failures (the map could not be drawn, the file could not be written) go through it.
    assert!(
        export.contains("exportFailed(\"The export failed because the map couldn't be drawn.\")")
    );
    assert!(src.contains("_dmExport.exportFailed(error || _hw.exportError()"));
    // `tellFailure` is still the editor's box for other failures, only not for the export's.
    assert!(src.contains("tellFailure("));
    assert!(!src.contains("tellFailure(\"Export Failed\", error"));
    assert!(!export.contains("tellFailure(\"Export Failed\", error"));
    // The window draws it, in the danger colour, and clears it when an export starts.
    let print = PRINT.replace("\r\n", "\n");
    let label = &print[print
        .find("objectName: \"printExportFailure\"")
        .expect("failure label")..];
    let label = &label[..label.find("Label {").expect("next label")];
    assert!(
        label.contains("text: _win.failure") && label.contains("Style.danger"),
        "{label}"
    );
    assert!(
        print.contains("onExportBusyChanged"),
        "an export that starts clears the old failure"
    );
}

#[test]
fn the_failure_is_scrolled_into_view_in_a_window_too_low_for_the_pane() {
    let print = PRINT.replace("\r\n", "\n");
    let side = &print[print.find("id: _side\n").expect("the side pane")..];
    let side = &side[..side.find("id: _sideCol").expect("its column")];
    assert!(side.contains("onContentHeightChanged"), "{side}");
    assert!(
        side.contains("contentY = Math.max(0, contentHeight - height)"),
        "{side}"
    );
}
