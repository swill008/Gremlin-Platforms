// SPDX-License-Identifier: GPL-3.0-only

//! WIN-LOOPS (window audit 2026-12-13, K1, K2 and the pool filter): the QML sources keep the
//! shapes that end two binding loops and one overflow. The loops themselves are caught by the
//! window audit guard (`native/crates/app/tests/window_audit.rs`, which fails on a logged
//! "Binding loop" once K1 and K2 are off its KNOWN list); these tests pin the cause in the
//! source so a revert fails without starting the program. Plain source reads, no Qt.

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The text from `start` to the end of the line that holds `end` after it.
fn block<'a>(text: &'a str, start: &str, len: usize) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the source"));
    &text[from..(from + len).min(text.len())]
}

#[test]
fn screen_saver_tabs_do_not_feed_their_width_to_the_layout() {
    // K1: each tab is `_tabs.width / 3`, so TabBar.implicitWidth (the sum of the tabs) depends
    // on the width the layout gives from that same implicitWidth.
    let qml = src(include_str!("../../../../qml/WindowScreenSaverMode.qml"));
    let tabs = block(&qml, "objectName: \"ssmTabs\"", 600);
    assert!(
        tabs.contains("width: _tabs.parent.width / 3"),
        "the tabs are a third of the column each"
    );
    assert!(
        tabs.contains("implicitWidth: parent.width"),
        "the bar's own implicitWidth is the column's width, not the tabs' sum: {tabs}"
    );
}

#[test]
fn command_palette_search_box_opts_out_of_leave_text_on_escape() {
    // PAL-ESC (D-END-Q-2-0-0 2a, 01 S134): one Esc closes the Command Palette. The leave-text
    // filter walks the focused box and its parents for `leaveTextOnEscape: false`; the popup is
    // not an item, so the box itself carries it. Without it the first Esc only left the box.
    let qml = src(include_str!(
        "../../../../theme/Gremlin/Menus/CommandPalette.qml"
    ));
    let field = block(&qml, "id: _field", 800);
    assert!(
        field.contains("property bool leaveTextOnEscape: false"),
        "the palette's search box opts out of the leave-text Esc: {field}"
    );
}

#[test]
fn editor_keys_here_is_kept_not_bound() {
    // K2: `keysHere` was a binding on the other windows' focus that looped with the Shortcut
    // items it enables; now a plain property refreshed when those inputs change.
    let qml = src(include_str!(
        "../../../../qml/DialogDeviceMappingEditor.qml"
    ));
    assert!(
        !qml.contains("readonly property bool keysHere:"),
        "keysHere must not be a binding"
    );
    assert!(qml.contains("property bool keysHere: true"));
    // The refresh itself is in the editor's command-menus part (to-do 224).
    let commands = src(include_str!("../../../../qml/DeviceMapCommandMenus.qml"));
    assert!(commands.contains("function refreshKeysHere()"));
    for target in ["target: _shortcutsWin\n", "target: _optionsWin\n"] {
        assert!(
            qml.contains(target),
            "{target} refreshes keysHere on visible"
        );
    }
    assert!(qml.contains("target: _shortcutsWin.contentItem"));
    assert!(qml.contains("target: _optionsWin.contentItem"));
}

#[test]
fn pool_filter_row_stays_inside_the_panel() {
    // The filter box was 278 wide in a 260 panel; its row is capped at the panel's inside
    // (panel width less its 8 and 10 margins).
    // The chip pool is in the editor's Chips side, split out of the window (to-do 224).
    let qml = src(include_str!("../../../../qml/DeviceMapChipsSide.qml"));
    let at = qml
        .find("objectName: \"poolFilter\"")
        .expect("the pool filter is in the source");
    let before = &qml[at.saturating_sub(400)..at];
    assert!(
        before.contains("Layout.maximumWidth: Math.max(0, _poolFloat.width - Style.dp(18))"),
        "the filter row needs a maximum width: {before}"
    );
}

#[test]
fn text_to_speech_editor_says_only_windows_voices_use_pitch() {
    // TTS-PITCH-NOTE (05 S182, D-VOICE-SETTINGS 5a): a note line sits under the Pitch row. The old
    // QML had only the Pitch tooltip, so there was no "Only Windows voices use Pitch." text.
    let qml = src(include_str!(
        "../../../../action_plugins/text_to_speech/TextToSpeechAction.qml"
    ));
    let pitch = qml
        .find("text: \"Pitch (-1 to 1)\"")
        .expect("the Pitch row is in the source");
    let note = qml
        .find("text: \"Only Windows voices use Pitch.\"")
        .expect("the editor shows that only Windows voices use Pitch");
    assert!(note > pitch, "the note is under the Pitch row");
    assert!(
        !qml[pitch..note].contains("RowLayout {"),
        "the note follows the Pitch row directly"
    );
    assert!(
        qml[note..(note + 120).min(qml.len())].contains("Style.fgMuted"),
        "the note uses the muted caption colour"
    );
}
