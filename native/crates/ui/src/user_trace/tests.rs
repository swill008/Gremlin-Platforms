// SPDX-License-Identifier: GPL-3.0-only

//! Where the QML side reports a use (01 S227): the one action list's click and command paths
//! and the style's value controls. Read as source text, like the other QML guards.

use crate::qml_text_tests::{cut, src};

fn commands_js() -> String {
    src(include_str!(
        "../../../../../theme/Gremlin/Menus/commands.js"
    ))
}

fn style(text: &str) -> String {
    src(text)
}

/// A click on a window's own control reports through `runOwn`, after the enabled check and
/// before the run, so a disabled action writes nothing and a new action needs no new code.
#[test]
fn a_click_reports_from_the_one_action_list() {
    let js = commands_js();
    let run_own = cut(&js, "function runOwn(", "\n}\n");
    let enabled = run_own.find("_ask(a.enabled").expect("enabled check");
    let used = run_own.find("_used(").expect("runOwn reports the use");
    let run = run_own.find("a.run(given)").expect("runOwn runs");
    assert!(enabled < used && used < run, "{run_own}");
    assert!(
        run_own.contains("\"select\""),
        "a checkable action is a select"
    );
}

/// A menu command, a toolbar button and a keyboard shortcut report through `trigger`, with
/// the command id; the shortcut path names its kind.
#[test]
fn a_command_and_a_shortcut_report_with_their_command_id() {
    let js = commands_js();
    let trigger = cut(&js, "function trigger(", "\n}\n");
    assert!(
        trigger.contains("_used(") && trigger.contains(", id, "),
        "{trigger}"
    );
    assert!(trigger.contains("\"select\"") && trigger.contains("kind || \"button\""));
    let item = src(include_str!(
        "../../../../../theme/Gremlin/Menus/ThemedMenuItem.qml"
    ));
    assert!(
        item.contains("Commands.trigger(command, \"menu-item\")"),
        "{item}"
    );
    assert!(item.contains("\"menu-item\")"), "{item}");
}

/// Typing, picking, a number box and a slider report "changed" through the one helper, which
/// never reads the value; a tab button reports its own click.
#[test]
fn the_style_value_controls_report_changed_and_never_the_value() {
    let files = [
        (
            "TextField",
            include_str!("../../../../../theme/GremlinStyle/TextField.qml"),
            "onTextEdited",
        ),
        (
            "SpinBox",
            include_str!("../../../../../theme/GremlinStyle/SpinBox.qml"),
            "onValueModified",
        ),
        (
            "ComboBox",
            include_str!("../../../../../theme/GremlinStyle/ComboBox.qml"),
            "onActivated",
        ),
        (
            "Slider",
            include_str!("../../../../../theme/GremlinStyle/Slider.qml"),
            "onMoved",
        ),
        (
            "RangeSlider",
            include_str!("../../../../../theme/GremlinStyle/RangeSlider.qml"),
            "onMoved",
        ),
    ];
    for (name, text, handler) in files {
        let text = style(text);
        let at = text
            .find(handler)
            .unwrap_or_else(|| panic!("{name} has no {handler}"));
        assert!(
            text[at..].starts_with(handler)
                && text[at..].contains("Menus.Commands.valueUsed(control"),
            "{name}"
        );
    }
    let tab = style(include_str!(
        "../../../../../theme/GremlinStyle/TabButton.qml"
    ));
    assert!(tab.contains("Menus.Commands.tabUsed(control"), "{tab}");
    let js = commands_js();
    let value_used = cut(&js, "function valueUsed(", "\n}\n");
    assert!(
        value_used.contains("\"value\", id, \"\""),
        "no text is passed: {value_used}"
    );
}

/// The control API's runs are shielded where the Backend calls into QML.
#[test]
fn the_backend_shields_the_api_runs() {
    let cmd = src(include_str!("../main_window/backend/commands.rs"));
    let at = cmd
        .find("trace_user::api_scope()")
        .expect("run_command_id shields");
    assert!(at < cmd.find("host.js_call_run(").unwrap());
}
