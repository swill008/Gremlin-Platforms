// SPDX-License-Identifier: GPL-3.0-only

//! 03 S153: the question's words and when it may open, pinned in the QML source (the window's
//! own look is checked from the build). Plain source reads, no Qt. New: there was no such file.

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[test]
fn the_question_has_the_approved_words() {
    let qml = src(include_str!("../../../../qml/DialogImportedSetup.qml"));
    for text in [
        "title: \"Apply the imported setup?\"",
        "text: \"The program keeps an autosave in the Device Library first.\"",
        "text: \"Not Now\"",
        "text: \"Apply\"",
    ] {
        assert!(qml.contains(text), "{text}");
    }
    // Not Now is left of Apply, and Esc is Not Now.
    assert!(
        qml.find("objectName: \"importedSetupNotNow\"")
            < qml.find("objectName: \"importedSetupApply\"")
    );
    assert!(qml.contains("onRejected: _answer(false)"));
}

/// It waits for the window, the end of a Run and every other popup.
#[test]
fn the_question_waits_its_turn() {
    let qml = src(include_str!("../../../../qml/DialogImportedSetup.qml"));
    assert!(qml.contains("windowShown && !running"));
    assert!(qml.contains("!(Overlay.overlay && Overlay.overlay.visible)"));
    assert!(qml.contains("if (!_look || !_free || !setups)"));
    let main = src(include_str!("../../../../qml/Main.qml"));
    assert!(main.contains("windowShown: _root._startAsked && _root.visible && !_root.trayed"));
    assert!(main.contains("running: !!(backend && backend.gremlinActive)"));
}
