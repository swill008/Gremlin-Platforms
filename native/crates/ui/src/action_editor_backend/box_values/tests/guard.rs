// SPDX-License-Identifier: GPL-3.0-only

//! The guard (contract 5.3): every value every kind declares is read and written by its kind's reader and writer,
//! so a kind that declares a new value fails here until the box can show and edit it.

use serde_json::{json, Value};

use gremlin_core::action_registry::{self, SharedItem, ValueEditor};
use gremlin_core::event::InputType;
use gremlin_core::logical_rows::LogicalRow;
use gremlin_core::profile_model::CreateEnv;
use gremlin_core::profile_xml::Element;

use super::super::{declared, lines_of, shared_of, ChoiceState, Own, ValueFacts};
use super::{facts_of, profile_text, vjoy, world, World};
use crate::action_editor_host::Handle;
use crate::profile_qml::with_open;

/// Values a new box of its kind doesn't show, each with why (16 S67: only what applies now). A key not here must be
/// on the new box's lines.
const NOT_ON_A_NEW_BOX: &[(&str, &str, &str)] = &[
    (
        "wait",
        "repeat_count",
        "a new Wait holds, it doesn't repeat by count",
    ),
    (
        "map-to-mouse",
        "speeds",
        "a new Map to Mouse sends a button",
    ),
    (
        "map-to-mouse",
        "direction",
        "a new Map to Mouse sends a button; the direction is Motion's (the form's rule)",
    ),
    (
        "condition",
        "operator",
        "a new Condition has fewer than 2 tests",
    ),
    (
        "send-osc",
        "target_address",
        "a new Send OSC replies to the sender, which has no address",
    ),
    (
        "send-osc",
        "address",
        "a new Send OSC has no address: an empty text isn't drawn",
    ),
    (
        "map-to-logical-device",
        "name",
        "a new input has no name of its own",
    ),
    ("description", "description", "a new Description is empty"),
    ("run-command", "executable", "a new Run Command is empty"),
    ("run-command", "arguments", "a new Run Command is empty"),
    ("text-to-speech", "text", "a new Text to Speech is empty"),
    (
        "condition",
        "tests",
        "a new Condition has no tests: no label stands in for them (3.2)",
    ),
    (
        "dual-axis-deadzone",
        "axes",
        "a Card with no words of its own isn't on the line (3.2 names no label)",
    ),
    (
        "merge-axis",
        "axes",
        "a Card with no words of its own isn't on the line (3.2 names no label)",
    ),
    (
        "response-curve",
        "points",
        "a Card with no words of its own isn't on the line (3.2 names no label)",
    ),
    (
        "text-to-speech",
        "voice",
        "a Card with no words of its own isn't on the line (3.2 names no label)",
    ),
    (
        "map-to-keyboard",
        "keys",
        "a new Map to Keyboard has no keys: an empty Card isn't drawn",
    ),
    (
        "load-profile",
        "profile",
        "a new Load Profile has no file: an empty Card isn't drawn",
    ),
    (
        "play-sound",
        "file",
        "a new Play Sound has no file: an empty Card isn't drawn",
    ),
];

/// Values that are shown and listed but written by the settings window only, each with why.
const WINDOW_WRITES: &[(&str, &str, &str)] = &[(
    "response-curve",
    "curve_type",
    "the points change with the type (map fragment s2-edit-values, 10)",
)];

fn listed(list: &[(&str, &str, &str)], tag: &str, key: &str) -> bool {
    list.iter().any(|(t, k, _)| *t == tag && *k == key)
}

fn facts() -> ValueFacts {
    let mut facts = facts_of(vjoy(1..=8, 1..=8));
    facts.osc_targets = vec![
        json!({"id": "t1", "name": "Mixer", "host": "192.168.1.20", "port": 9000})
            .as_object()
            .cloned()
            .unwrap(),
    ];
    facts.logical = [
        (InputType::JoystickButton, 1),
        (InputType::JoystickButton, 2),
    ]
    .into_iter()
    .chain([(InputType::JoystickAxis, 1), (InputType::JoystickHat, 1)])
    .map(|(kind, id)| LogicalRow {
        kind,
        id,
        label: String::new(),
        uid: format!("u-{}-{id}", kind.name()),
        user_label: String::new(),
        group: String::new(),
        hide_system: false,
    })
    .collect();
    facts
}

/// The keys on an element's lines.
fn keys_on(action: &Element, facts: &ValueFacts, w: &World) -> Vec<(&'static str, String)> {
    let profile = w.profile();
    lines_of(
        action,
        facts,
        Own {
            profile: &profile,
            device: None,
        },
    )
    .into_iter()
    .flatten()
    .filter_map(|p| p.key.map(|k| (k, p.text)))
    .collect()
}

/// A value to write: a list's first other choice (the ticked one when it has no other), the low end plus one step,
/// a text.
fn new_value(
    w: &World,
    handle: Handle,
    tag: &str,
    key: &str,
    editor: ValueEditor,
    facts: &ValueFacts,
) -> Value {
    match editor {
        ValueEditor::List => {
            let list = w
                .on(handle, |cx| cx.backend.value_choices(cx, key, facts))
                .unwrap_or_else(|e| panic!("{tag} {key}: {e}"));
            assert!(!list.is_empty(), "{tag} {key}: a list has choices");
            let pick = list
                .iter()
                .find(|c| !c.ticked && matches!(c.state, ChoiceState::Normal | ChoiceState::Used))
                .or_else(|| list.iter().find(|c| c.ticked))
                .unwrap_or_else(|| panic!("{tag} {key}: nothing to pick"));
            pick.value.clone()
        }
        // In the shown units, as the box's field holds them (S2).
        ValueEditor::Number {
            step,
            min,
            max,
            scale,
            ..
        } => json!((min + step).min(max) * scale),
        _ => json!(edited(key)),
    }
}

/// A text to write: Send OSC's address must be an OSC address (the form's own check).
fn edited(key: &str) -> &'static str {
    if key == "address" {
        "/edited"
    } else {
        "edited"
    }
}

/// For every kind and key: the new box's lines show it (or it is listed above, with why), a List has choices, and
/// `set_value` of a choice, a number or a text writes the draft, whose lines then show the new text. Fails on the
/// old code: no `box_values` module (no `lines_of`, `value_choices` or `set_value`).
#[test]
fn every_declared_value_is_read_and_written_by_its_kind() {
    let w = world(&profile_text("", "", &["Default"]));
    let facts = facts();
    let env = CreateEnv {
        vjoy_first: Some((1, Some(1))),
        osc_target: None,
        logical_first: Some((1, "u-button-1".to_owned())),
        ..CreateEnv::default()
    };
    for d in action_registry::all() {
        // A button box where the kind takes one (Map to vJoy's list is then the driver's buttons).
        let input = if action_registry::accepts(d.tag, InputType::JoystickButton) {
            InputType::JoystickButton
        } else {
            d.inputs
                .first()
                .copied()
                .unwrap_or(InputType::JoystickButton)
        };
        let id = with_open(&*w.port, |m| m.create_action(d.tag, input, &env))
            .flatten()
            .unwrap_or_else(|| panic!("{}: a new box", d.tag));
        let saved = w.saved(&id);
        let on_new = keys_on(&saved, &facts, &w);
        assert!(
            !declared(d.tag).is_empty(),
            "{}: every kind declares a value",
            d.tag
        );
        for value in declared(d.tag) {
            let shown = on_new.iter().any(|(k, _)| *k == value.key);
            assert!(
                shown || listed(NOT_ON_A_NEW_BOX, d.tag, value.key),
                "{} {}: not on a new box's lines {on_new:?}",
                d.tag,
                value.key
            );
            let shared_text = value.shared.is_some() && value.editor != ValueEditor::List;
            if value.editor == ValueEditor::Card
                || shared_text
                || listed(WINDOW_WRITES, d.tag, value.key)
                || !shown && !matches!(value.editor, ValueEditor::Text)
            {
                continue;
            }
            let handle = w.editor(&id);
            let to = new_value(&w, handle, d.tag, value.key, value.editor, &facts);
            w.on(handle, |cx| {
                cx.backend.set_value(cx, value.key, &to, &facts)
            })
            .unwrap_or_else(|e| panic!("{} {} = {to}: {e}", d.tag, value.key));
            let after = keys_on(&w.draft(handle), &facts, &w);
            let text = after
                .iter()
                .find(|(k, _)| *k == value.key)
                .map(|(_, t)| t.clone())
                .unwrap_or_else(|| {
                    panic!("{} {}: shown after its write {after:?}", d.tag, value.key)
                });
            match value.editor {
                ValueEditor::Number { scale, .. } => {
                    let n = to.as_f64().unwrap() / scale;
                    assert_eq!(
                        text,
                        super::super::number_text(
                            &super::super::table::on_the_line(d.tag, value.key, value.editor),
                            n
                        ),
                        "{} {}",
                        d.tag,
                        value.key
                    );
                }
                ValueEditor::Text => assert_eq!(text, edited(value.key), "{} {}", d.tag, value.key),
                _ => {
                    let list = w
                        .on(handle, |cx| cx.backend.value_choices(cx, value.key, &facts))
                        .unwrap();
                    let ticked = list.iter().find(|c| c.ticked).map(|c| c.value.clone());
                    assert_eq!(
                        ticked,
                        Some(to.clone()),
                        "{} {}: the pick is ticked",
                        d.tag,
                        value.key
                    );
                }
            }
            let draft = w.backend.record(handle).and_then(|r| r.draft()).unwrap();
            w.backend.close_editor(handle);
            with_open(&*w.port, |m| m.discard_box_draft(draft));
        }
    }
}

/// `shared_of` reads each value's shared item from its declaration: the three shared values answer their item, a
/// box's own value and an unknown kind or key answer None. Fails on the old code: no `shared_of`.
#[test]
fn shared_of_reads_the_declared_shared_item() {
    // The declarations are the registry's: filled as the program fills it, whatever ran first.
    crate::binding_pages::testkit::ensure_registry();
    assert_eq!(
        shared_of("send-osc", "target_address"),
        Some(SharedItem::OscTarget)
    );
    assert_eq!(
        shared_of("map-to-logical-device", "name"),
        Some(SharedItem::LogicalInput)
    );
    assert_eq!(shared_of("change-mode", "target"), Some(SharedItem::Mode));
    assert_eq!(shared_of("send-osc", "address"), None);
    assert_eq!(shared_of("send-osc", "nothing"), None);
    assert_eq!(shared_of("no-such-kind", "target"), None);
    for d in action_registry::all() {
        for v in declared(d.tag) {
            assert_eq!(shared_of(d.tag, v.key), v.shared, "{} {}", d.tag, v.key);
        }
    }
}
