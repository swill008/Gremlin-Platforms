// SPDX-License-Identifier: GPL-3.0-only

//! GRIPES 74, 71, 38, 32, 111, search-count name (2026-12-15 list, check fixes): QML wiring read
//! from the real sources; each test fails on the QML as it was before the fix.

const LIBRARY: &str = include_str!("../../../../qml/WindowDeviceLibrary.qml");
const SAVE_PAGE: &str = include_str!("../../../../qml/LibraryPageSave.qml");
// The editor's picture code, split out of the window (to-do 224).
const PICTURES: &str = include_str!("../../../../qml/DeviceMapPictures.qml");
// The editor's status line, split out of the window (to-do 224).
const STATUS_BAR: &str = include_str!("../../../../qml/DeviceMapStatusBar.qml");
const HOME: &str = include_str!("../../../../qml/StatusPage.qml");
const CARD: &str = include_str!("../../../../qml/StatusCard.qml");
const SEARCH: &str = include_str!("../../../../qml/DialogSearch.qml");

fn norm(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// From the first `start` up to the first `end` after it.
fn span(src: &str, start: &str, end: &str) -> String {
    let src = norm(src);
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let tail = &src[from..];
    tail[..tail
        .find(end)
        .unwrap_or_else(|| panic!("{end} follows {start}"))]
        .to_owned()
}

#[test]
fn gripe_74_the_menu_open_keeps_a_selection() {
    let open = span(LIBRARY, "function _openOn(", "if (action === \"copy\")");
    assert!(
        open.contains("if (!hasSel && lib.selectedKeys.length === 0)")
            && open.contains("lib.select(_lastDevice())"),
        "{open}"
    );
}

#[test]
fn gripe_71_a_cut_status_message_shows_its_whole_text_as_a_tooltip() {
    let label = span(
        STATUS_BAR,
        "objectName: \"dmeStatusMessage\"",
        "objectName: \"dmeStatusUndo\"",
    );
    assert!(
        label.contains("_statusMessage.truncated")
            && label.contains("ToolTip.text: _editorWin.statusText"),
        "{label}"
    );
}

#[test]
fn gripe_38_the_save_page_names_a_profile_that_cannot_be_read() {
    let read = span(
        SAVE_PAGE,
        "if (res.op === \"profiles\" && res.ticket === _page.profileTicket)",
        "_page.skipped = skip",
    );
    assert!(
        read.contains("can't be read, so it stays as it is."),
        "{read}"
    );
    assert!(SAVE_PAGE.contains("objectName: \"librarySaveSkipped\""));
}

#[test]
fn gripe_32_a_dropped_non_image_says_the_stores_refusal_and_so_does_home() {
    let drop = span(PICTURES, "function dropPictures(", "addPictures(rels, { fx");
    assert!(
        drop.contains("_hw.pictureRefusal(urls[i])") && drop.contains("say(why, true)"),
        "{drop}"
    );
    let picked = span(HOME, "id: _cardImagePicker", "function refreshCards");
    assert!(
        picked.contains("pictureRefusal(selectedFile)") && picked.contains("_doneDialog.open()"),
        "{picked}"
    );
    assert!(
        picked.find("pictureRefusal(").unwrap() < picked.find("setCardImage(").unwrap(),
        "{picked}"
    );
}

#[test]
fn gripe_111_the_xbox_card_has_no_count_line() {
    let rule = span(
        CARD,
        "readonly property bool _noCounts",
        "readonly property QtObject _oscStatus",
    );
    assert!(
        rule.contains("\"xbox\"") && rule.contains("\"XInput\""),
        "{rule}"
    );
}

#[test]
fn the_search_windows_own_count_label_has_its_own_name() {
    let src = norm(SEARCH);
    assert!(
        src.contains("objectName: \"searchUseCount\"")
            && !src.contains("objectName: \"searchCount\"")
    );
}
