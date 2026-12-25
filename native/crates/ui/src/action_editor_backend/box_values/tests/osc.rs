// SPDX-License-Identifier: GPL-3.0-only

//! Send OSC's values (contract 3.7, 5.3; C-2, C-3, C-4).

use serde_json::{json, Map, Value};

use gremlin_core::flow_insert::shared_edit::SharedEdit;
use gremlin_core::usages::shared_items::SharedRef;

use super::super::{check_shared, ValueFacts};
use super::{action, profile_text, text_lines, world};

const BOX: &str = "b0000000-0000-4000-8000-000000000001";

fn target(id: &str, name: &str, host: &str, port: i64) -> Map<String, Value> {
    json!({"id": id, "name": name, "host": host, "port": port})
        .as_object()
        .cloned()
        .unwrap()
}

/// `today-2`'s Send OSC: Mixer, "/mixer/fader1", an input value from 0 to 1.
fn text() -> String {
    let values = r#"[{"source": "input", "value": "", "type": "float"}]"#;
    profile_text(
        &action(
            BOX,
            "send-osc",
            &[
                ("string", "target", "t1"),
                ("string", "target-name", "Mixer"),
                ("string", "address", "/mixer/fader1"),
                ("string", "values", values),
                ("float", "input-min", "0.0"),
                ("float", "input-max", "1.0"),
            ],
        ),
        "",
        &["Default"],
    )
}

fn facts(host: &str, port: i64) -> ValueFacts {
    ValueFacts {
        osc_targets: vec![target("t1", "Mixer", host, port)],
        ..ValueFacts::default()
    }
}

/// C-4's three lines. Fails on the old code: no `lines_of`.
#[test]
fn send_osc_lines_are_the_pictures() {
    let w = world(&text());
    let profile = w.profile();
    assert_eq!(
        text_lines(&w.saved(BOX), &facts("192.168.1.20", 9000), &profile),
        [
            "Mixer · 192.168.1.20:9000",
            "/mixer/fader1",
            "Input value · 0.00 \u{2013} 1.00"
        ]
    );
}

/// With D-OWNERS' pending list (an address changed and not saved yet), the box shows the pending address. Fails on
/// the old code: no `lines_of`.
#[test]
fn the_target_address_reads_the_pending_target() {
    let w = world(&text());
    let profile = w.profile();
    let lines = text_lines(&w.saved(BOX), &facts("10.0.0.5", 9001), &profile);
    assert_eq!(lines[0], "Mixer · 10.0.0.5:9001");
}

/// The address's "host:port" is checked by Module Setup's own `check_target`: the same words. Fails on the old
/// code: no `check_shared`.
#[test]
fn check_shared_uses_module_setups_check() {
    let facts = facts("192.168.1.20", 9000);
    let item = SharedRef::OscTarget("t1".into());
    let check = |text: &str| check_shared(&item, "target_address", text, &facts);
    assert_eq!(
        check("192.168.1.20:99999").unwrap_err(),
        "Use a whole number from 1 to 65535 for the port."
    );
    assert_eq!(check(":9000").unwrap_err(), "Type the computer to send to.");
    assert_eq!(
        check("10.0.0.5").unwrap_err(),
        "Use a whole number from 1 to 65535 for the port.",
        "a missing port"
    );
    assert!(matches!(
        check("10.0.0.5:9001"),
        Ok(SharedEdit::OscTargetAddress { ref id, ref host, port: 9001 }) if id == "t1" && host == "10.0.0.5"
    ));
}

/// The address and the range write through the form's write; a bad OSC address is refused with the form's own
/// words. Fails on the old code: no `set_value`.
#[test]
fn the_address_and_range_write_through_the_forms_write() {
    let w = world(&text());
    let facts = facts("192.168.1.20", 9000);
    let h = w.editor(BOX);
    w.on(h, |cx| cx.backend.set_value(cx, "max", &json!(0.5), &facts))
        .unwrap();
    w.on(h, |cx| {
        cx.backend
            .set_value(cx, "address", &json!("/mixer/fader2"), &facts)
    })
    .unwrap();
    assert_eq!(
        w.lines(h, &facts)[1..],
        ["/mixer/fader2", "Input value · 0.00 \u{2013} 0.50"]
    );
    let bad = w
        .on(h, |cx| Ok(cx.backend.check_value(cx, "address", "mixer")))
        .unwrap();
    assert!(
        bad.is_err(),
        "the form's addressError refuses an address with no '/'"
    );
}
