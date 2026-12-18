// SPDX-License-Identifier: GPL-3.0-only

//! GG4-E (gripe list of 2.0.2, batch 4): the words of gripes 94, 99 and 101 pinned in the QML
//! sources, as `gripes_batch2a_tests.rs` does (plain source reads, no Qt). Each test names the
//! old source text it fails on.

fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// 99: deleting a Logical Device control says what really goes. Old source: "Its hardware
/// links and its actions go with it."
#[test]
fn deleting_a_logical_control_names_the_bindings_that_use_it() {
    let qml = src(include_str!("../../../../qml/LogicalPage.qml"));
    assert!(qml.contains("\"This also removes its actions and the bindings that use it.\""));
    assert!(qml.contains("\"This also removes their actions and the bindings that use them.\""));
    assert!(!qml.contains("hardware links and"));
}

/// 94: the vJoy Viewer's "Axes over time" legend names an axis from the one table. Old source:
/// `"Axis " + axisIdentifier(i)` ("Axis 1").
#[test]
fn the_axes_over_time_legend_uses_the_axis_names() {
    let qml = src(include_str!("../../../../qml/AxesStateSeries.qml"));
    assert!(qml.contains("_axis_series.axisName(i)"));
    assert!(!qml.contains("\"Axis \" +"));
}

/// 101: OSC Feedback's Off and On boxes say what they hold. Old source: placeholders "Min"
/// and "Max" (the same as the Min and Max pair above them).
#[test]
fn osc_feedback_off_and_on_boxes_say_off_value_and_on_value() {
    let qml = src(include_str!("../../../../qml/OscFeedbackEditor.qml"));
    assert!(qml.contains("placeholderText: \"Off value\""));
    assert!(qml.contains("placeholderText: \"On value\""));
    assert!(!qml.contains("placeholderText: \"Min\""));
    assert!(!qml.contains("placeholderText: \"Max\""));
}

/// 101: a required script variable says "(required)"; Play Sound's Volume has its unit like
/// Text to Speech's; the 4 way question is written like its button.
#[test]
fn small_wording_slips_are_made_alike() {
    let script = src(include_str!("../../../../qml/ScriptConfiguration.qml"));
    assert!(script.contains("\" (required)\""));
    assert!(!script.contains("\" (req)\""));
    let sound = src(include_str!(
        "../../../../action_plugins/play_sound/PlaySoundAction.qml"
    ));
    assert!(sound.contains("text: \"Volume (%)\""));
    let hat = src(include_str!(
        "../../../../action_plugins/hat_buttons/HatButtonsAction.qml"
    ));
    assert!(hat.contains("confirmThen(\"Switch to 4 way\""));
    assert!(!hat.contains("Switch to 4 Way"));
}
