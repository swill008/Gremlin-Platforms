// SPDX-License-Identifier: GPL-3.0-only

//! The user's answers of 2026-12-16 to the questions of gripe batches 2 to 4 (D-GG5-ANSWERS),
//! read from the real QML sources; each fails on the source before them.

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// 26: both actions' buttons say what they do, on both axes.
#[test]
fn merge_axis_and_dual_axis_deadzone_say_use_this_axis() {
    for (name, text) in [
        (
            "Merge Axis",
            include_str!("../../../../action_plugins/merge_axis/MergeAxisAction.qml"),
        ),
        (
            "Dual Axis Deadzone",
            include_str!(
                "../../../../action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml"
            ),
        ),
    ] {
        let text = src(text);
        let said = text.matches("description: \"Use This Axis\"").count();
        assert_eq!(said, 2, "{name}");
        assert_eq!(text.matches("Compact.RecordButton {").count(), 2, "{name}");
    }
}

/// 33: nothing folds or unfolds Chips for Background mode, so the map keeps its width.
#[test]
fn background_mode_leaves_the_chips_panel_alone() {
    let text = src(include_str!(
        "../../../../qml/DialogDeviceMappingEditor.qml"
    ));
    assert!(!text.contains("bgFoldChips"));
    assert!(!text.contains("chipsBgFolded"));
    assert!(!text.contains("onBgModeChanged"));
    let fit = &text[text.find("function fitSides()").unwrap_or(0)..];
    let fit = &fit[..fit.find("\n    }\n").unwrap_or(fit.len())];
    assert!(fit.contains("_chipsSide.open = true"), "{fit}");
    assert!(!fit.contains("bgMode"), "{fit}");
}

/// 76: Add Script is off during a Run; it and the Library's three buttons say why.
#[test]
fn four_more_greyed_buttons_say_why() {
    let scripts = src(include_str!("../../../../qml/ScriptManager.qml"));
    assert!(
        scripts.contains("DisabledReason { target: _addScript; reason: Style.stopToEdit }"),
        "Add Script"
    );
    assert!(scripts.contains("enabled: !(backend && backend.gremlinActive)"));
    let library = src(include_str!("../../../../qml/WindowDeviceLibrary.qml"));
    for line in [
        "enabled: canSwap, tip: swapReason",
        "enabled: canOutput, tip: outputReason",
        "enabled: canDelete, tip: deleteReason",
    ] {
        assert!(library.contains(line), "{line}");
    }
}

/// 86: the keys follow the two buttons' own rules, and run the window's Undo and Redo actions
/// (13 S119), which call the mode list's undo and redo.
#[test]
fn manage_modes_has_the_undo_and_redo_keys() {
    let text = src(include_str!("../../../../qml/DialogManageModes.qml"));
    for (on, key, id, call) in [
        (
            "_undoBar.canUndo",
            "StandardKey.Undo",
            "modes.undo",
            "modeHierarchy.undo()",
        ),
        (
            "_undoBar.canRedo",
            "StandardKey.Redo",
            "modes.redo",
            "modeHierarchy.redo()",
        ),
    ] {
        let want = format!(
            "    Shortcut {{\n        enabled: {on}\n        sequences: [{key}]\n        onActivated: _root._act(\"{id}\")\n    }}"
        );
        assert!(text.contains(&want), "{want}");
        let action = &text[text
            .find(&format!("{{ id: \"{id}\""))
            .unwrap_or_else(|| panic!("the action {id}"))..];
        let action = &action[..action[1..].find("{ id:").map_or(action.len(), |n| n + 1)];
        assert!(
            action.contains(&format!("run: function() {{ {call} }}")),
            "{action}"
        );
    }
}

/// 101: the approved words (D-GG6-WORDS), and Send OSC's Min and Max only with an Input value.
#[test]
fn the_other_wording_slips_have_the_approved_words() {
    let listener = src(include_str!("../../../../qml/InputListener.qml"));
    assert!(listener.contains("description: \"Record Input\""));
    let button = src(include_str!(
        "../../../../theme/Gremlin/Compact/RecordButton.qml"
    ));
    assert!(!button.contains("\"Rec\""));
    let library = src(include_str!("../../../../qml/WindowDeviceLibrary.qml"));
    assert!(!library.contains("\"Not Connected\""));
    let chips = src(include_str!("../../../../qml/LibraryListPane.qml"));
    assert!(!chips.contains("\"Not Connected\""));
    let behavior = src(include_str!("../../../../qml/InputBehavior.qml"));
    assert!(behavior.contains("\"action it has now.\""));
    let speech = src(include_str!(
        "../../../../action_plugins/text_to_speech/TextToSpeechAction.qml"
    ));
    assert!(speech.contains("\"Rate (-1 to 1)\"") && speech.contains("\"Pitch (-1 to 1)\""));
    let osc = src(include_str!(
        "../../../../action_plugins/send_osc/SendOscAction.qml"
    ));
    assert_eq!(osc.matches("visible: _root.sendsInput").count(), 2);
    let home = src(include_str!("../../../../qml/StatusPage.qml"));
    assert!(home.contains("'s module file is damaged and can't be read. Start Fresh"));
}
