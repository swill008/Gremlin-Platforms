// SPDX-License-Identifier: GPL-3.0-only

//! GG4-X2 (gap check of gripe batch 4): failed saves of styles and templates say which file and
//! why (93); plain source reads, no Qt, as `gripes_batch4e_tests.rs` does.

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// 93: a style or template that was not saved says which file and why. Old source: "The style
/// was not saved." / "The template was not saved."
#[test]
fn style_and_template_failures_use_the_last_write_failure_sentence() {
    let qml = src(include_str!(
        "../../../../qml/DialogDeviceMappingEditor.qml"
    ));
    assert!(!qml.contains("\"The style was not saved.\""));
    assert!(!qml.contains("\"The template was not saved.\""));
    assert!(qml.contains("Saved style \" + clean + \".\" : (backend ? backend.lastWriteFailure()"));
    assert!(qml
        .contains("Saved as template \" + clean + \".\" : (backend ? backend.lastWriteFailure()"));
}

/// 93: a template rename that fails names the file and reason, or says the name is taken. Old
/// source: "... or its file could not be written."
#[test]
fn a_failed_template_rename_names_the_file_and_the_reason() {
    let qml = src(include_str!("../../../../qml/OptionDeviceMapLibrary.qml"));
    assert!(!qml.contains("its file could not be written"));
    assert!(qml.contains("backend.lastWriteFailure()"));
}
