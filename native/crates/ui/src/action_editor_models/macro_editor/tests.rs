// SPDX-License-Identifier: GPL-3.0-only

//! The Macro editor's data conversions (the Qt flows run in test/unit/test_macro_rust.py).

use super::*;

fn round_trip(step: &Step) -> Step {
    step_of(step.kind.tag(), &step_json(step)).expect("a step back")
}

#[test]
fn every_kind_reads_back_as_written() {
    let steps = [
        Step::joystick(
            "11111111-1111-1111-1111-111111111111",
            It::Hat,
            2,
            Pv::Hat(Hat::NorthEast),
        ),
        Step::key(
            Some(Key {
                name: "A".into(),
                scan: 0x1E,
                ext: false,
            }),
            false,
        ),
        Step::key(None, true),
        Step::logical(It::Axis, None, Some("ld-axis-1".into()), Pv::F(-0.25)),
        Step::osc(Some("osc-1"), It::Button, Pv::Bool(true)),
        Step::mouse_button(Mb::WheelDown, true),
        Step::mouse_motion(-7, 3),
        Step::pause(0.125),
        Step::vjoy(2, It::Axis, 3, Pv::F(0.5), Mode::Relative),
        Step::raw("why"),
    ];
    for step in &steps {
        let back = round_trip(step);
        assert_eq!(step_json(&back), step_json(step), "{:?}", step.kind);
    }
}

#[test]
fn a_float_keeps_every_bit() {
    let step = Step::pause(0.1 + 0.2);
    assert_eq!(
        round_trip(&step).duration.to_bits(),
        (0.1f64 + 0.2).to_bits()
    );
}

#[test]
fn only_the_changed_fields_are_written() {
    let mut step = Step::vjoy(1, It::Button, 1, Pv::Bool(true), Mode::Absolute);
    let before = step_json(&step);
    step.vjoy_id = 2;
    let changed = changed_fields(&before, &step_json(&step));
    assert_eq!(Value::Object(changed), json!({ "vjoy_id": 2 }));
}

#[test]
fn recorder_events_and_plain_events_read_alike() {
    let recorded = event_of(&json!({
        "kind": "key", "guid": "g", "synthetic": false,
        "scan": 30, "ext": true, "pressed": true,
    }))
    .unwrap();
    assert_eq!(
        recorded.kind,
        EventKind::Key {
            scan: 30,
            ext: true,
            pressed: true
        }
    );
    let plain = event_of(&json!({
        "eventType": "mouse", "deviceGuid": "g", "identifier": [11],
    }))
    .unwrap();
    assert_eq!(
        plain.kind,
        EventKind::Mouse {
            button: Mb::WheelDown,
            pressed: false
        }
    );
    let axis = event_of(&json!({
        "kind": "axis", "guid": "g", "synthetic": true, "id": 4, "value": -0.5,
    }))
    .unwrap();
    assert!(axis.synthetic);
    assert_eq!(axis.kind, EventKind::Axis { id: 4, value: -0.5 });
    let hat =
        event_of(&json!({ "eventType": "hat", "deviceGuid": "g", "identifier": [1] })).unwrap();
    assert_eq!(
        hat.kind,
        EventKind::Hat {
            id: 1,
            value: Hat::Center
        }
    );
}

#[test]
fn the_edit_count_is_the_rules_edit_noted_lines() {
    let effects = vec![
        Effect::EditNoted,
        Effect::NoteEdit,
        Effect::EditNoted,
        Effect::Signal("changed"),
    ];
    assert_eq!(edits_noted(&effects), 2);
}

#[test]
fn the_macro_settings_read_back() {
    let mut settings = MacroSettings {
        repeat_mode: "Count",
        count: 3,
        delay: 0.25,
        exclusive: true,
        preemptive: false,
        steps: 4,
    };
    let data = macro_data(&settings).unwrap();
    assert_eq!(data.repeat, (Repeat::Count, 3, 0.25));
    assert_eq!(data.flags, (true, false));
    assert_eq!(data.steps, 4);
    // A delay that is not a number reads as no settings, as it did through JSON.
    settings.delay = f64::NAN;
    assert!(macro_data(&settings).is_none());
}
