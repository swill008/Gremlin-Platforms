// SPDX-License-Identifier: GPL-3.0-only

//! The user's answers of 2026-12-16 to the questions of gripe batches 2 to 4 (D-GG5-ANSWERS),
//! read from the real QML sources; each fails on the source before them.

use crate::qml_text_tests::src;

/// 26, 16 S130 (Stage 1 question 5 a): both forms keep only **First axis** and **Second axis**,
/// each set by pressing the axis on a stick (an input listener that hands its inputs to
/// `setAxisFromInputs`); no **Use This Axis** button is left. Fails on the old forms, which had
/// the two Use This Axis record buttons.
#[test]
fn merge_axis_and_dual_axis_deadzone_pick_their_axes_by_a_press() {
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
        assert!(!text.contains("Use This Axis"), "{name}: no Use This Axis");
        assert_eq!(text.matches("Compact.RecordButton {").count(), 0, "{name}");
        assert_eq!(text.matches("text: \"First axis").count(), 1, "{name}");
        assert_eq!(text.matches("text: \"Second axis").count(), 1, "{name}");
        assert_eq!(text.matches("InputListener {").count(), 2, "{name}");
        for which in [1, 2] {
            let call = format!("action.setAxisFromInputs({which}, inputs)");
            assert!(
                text.contains(&call),
                "{name}: axis {which} is set by a press"
            );
        }
    }
}

/// 33: nothing folds or unfolds Chips for Background mode, so the map keeps its width.
#[test]
fn background_mode_leaves_the_chips_panel_alone() {
    let text = crate::qml_text_tests::editor_qml();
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
    // The Treat as question's words have one owner, treat_as.js (InputBehavior.qml asks it).
    let behavior = src(include_str!("../../../../qml/treat_as.js"));
    assert!(behavior.contains("\"connection it has now.\""));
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
