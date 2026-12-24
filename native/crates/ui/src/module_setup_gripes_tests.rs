// SPDX-License-Identifier: GPL-3.0-only

//! GRIPES 35, 64, 80, 81 and the leftover of 32 (2026-12-15 list): the QML wiring of Module
//! Setup (and one line of the Device Mapping Editor), read from the real QML sources (an old
//! source fails each test). The rules behind them have their own tests:
//! `driver_input_window::tests` (Select All / Clear All) and `device_map::hardware::tests`
//! (the damaged-file reason).

const SETUP: &str = include_str!("../../../../qml/DialogConfigureModule.qml");
// The editor's loading steps moved out of the window with its opening code (to-do 224).
const EDITOR: &str = include_str!("../../../../qml/DeviceMapOpening.qml");

fn setup() -> String {
    SETUP.replace("\r\n", "\n")
}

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

#[test]
fn module_setup_says_in_its_own_window_that_the_file_is_damaged() {
    let src = setup();
    assert!(src.contains("objectName: \"moduleDamagedNotice\""));
    let show = function_of(&src, "showDamage");
    assert!(
        // The reason is the program's own words: it is in the log only (gripe 92).
        show.contains("_hw.moduleDamage(deviceName)") && show.contains("is damaged.\""),
        "{show}"
    );
    // At opening, and after a reload of the controls (Delete File, an import).
    assert!(function_of(&src, "reloadModuleControls").contains("showDamage()"));
    let done = &src[src.find("Component.onCompleted: {").expect("completed")..];
    assert!(done[..done.find("\n    }\n").expect("ends")].contains("showDamage()"));
}

#[test]
fn the_mapping_editor_says_it_in_its_own_window_too() {
    let load = function_of(EDITOR, "_loadLiveSteps");
    assert!(load.contains("_hw.moduleDamage(targetName)"), "{load}");
    assert!(
        load.contains("is damaged.\"") && load.contains(", true)"),
        "{load}"
    );
}

#[test]
fn osc_setup_has_its_own_title_intro_and_tall_size() {
    let src = setup();
    assert!(src.contains("_driver.isOsc ? \"OSC Module Setup\" : \"Input Module Setup\""));
    assert!(src.contains(
        "Your OSC inputs and the settings for receiving and sending. Inputs are added on the OSC page."
    ));
    assert!(
        src.contains("defaultHeight: Style.fitHeight(Style.dp(_driver.isOsc ? 900 : 640), Screen)")
    );
    assert!(src.contains("name: _driver.isOsc ? \"moduleSetupOsc\" : \"moduleSetup\""));
}

#[test]
fn select_all_and_clear_all_change_only_the_screen_in_one_step() {
    let src = setup();
    // The buttons run the actions; the actions' run does the one model step.
    assert!(src.contains("onClicked: _win._act(\"moduleSetup.selectAll\")"));
    assert!(src.contains("onClicked: _win._act(\"moduleSetup.clearAll\")"));
    assert!(src.contains("run: function() { _driver.setAllClaimed(true) }"));
    assert!(src.contains("run: function() { _driver.setAllClaimed(false) }"));
    // They write nothing: no save, no module file call on the click.
    let tick = &src[src.find("objectName: \"moduleSelectAll\"").expect("tick")..];
    let tick = &tick[..tick.find("objectName: \"moduleClearAll\"").expect("clear")];
    assert!(
        !tick.contains("commitModule") && !tick.contains("saveClaim"),
        "{tick}"
    );
    // The step names list gets one entry for the one model step.
    assert!(src.contains("\"All selected\" : \"All cleared\""));
}

#[test]
fn the_names_are_set_in_the_mapping_editor_sentence_is_gone() {
    let src = setup();
    // The name boxes stay (the anchor: this is the Module Setup source).
    assert!(src.contains("placeholderText: \"Friendly name\""));
    assert!(!src.contains("are set in the Device Mapping Editor"));
}

#[test]
fn a_file_that_is_not_a_picture_is_refused_with_the_stores_words_in_a_plain_notice() {
    let src = setup();
    for name in ["importPhoto", "addImage"] {
        let body = function_of(&src, name);
        let refused = body.find("pictureRefused(src)").expect("asks first");
        assert!(
            refused < body.find("stashPhoto()").expect("keeps"),
            "{body}"
        );
    }
    let refused = function_of(&src, "pictureRefused");
    assert!(
        refused.contains("_hw.pictureRefusal(src)")
            && refused.contains("_pictureNotice.show(why, true)")
    );
    // Not the Save Failed box.
    assert!(!refused.contains("_saveGate"));
}
