// SPDX-License-Identifier: GPL-3.0-only

//! Logical Device rows: loading, labels, numbers and refused rows.

use super::{action, button, factory, profile, root, seen, MODES, SEEN};
use crate::error::Result;
use crate::event::{Event, HatDirection, InputType, InputValue, Value, UUID_LOGICAL_DEVICE};
use crate::profile_xml::Element;
use crate::pyfloat::python_float;
use crate::wiring::{
    Action, ActionContext, BuildContext, ControlId, InputStateTable, LogicalControl, LogicalDevice,
    Wiring,
};

/// Reads Logical Device controls by uid and by number through the context.
pub(super) struct LogicalReader;

pub(super) const LD_AXIS_UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

pub(super) const LD_BUTTON_UID: &str = "aaaaaaaa-0000-4000-8000-000000000002";

impl Action for LogicalReader {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let i = ctx.inputs();
        let ld = UUID_LOGICAL_DEVICE;
        let braced = format!("{{{}}}", LD_AXIS_UID.to_uppercase());
        let line = format!(
            "{} {} {} {} {} {}",
            i.axis_value(ld, &ControlId::Uuid(braced)),
            i.axis_value(ld, &ControlId::Index(1)),
            i.button_pressed(ld, &ControlId::Uuid(LD_BUTTON_UID.into())),
            i.button_switched_on(ld, &ControlId::Index(1)),
            i.hat_direction(ld, &ControlId::Index(1)).name(),
            i.axis_value(ld, &ControlId::Uuid(LD_BUTTON_UID.into())),
        );
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }
}

pub(super) fn build_logical_reader(
    _: &Element,
    _: &BuildContext<'_>,
) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(LogicalReader)))
}

/// `inputs.axis_value(guid, id)` takes a number or a UUID; a Logical Device control
/// reads the Run's Logical Device (it read centred before); a uid of another type reads
/// neutral; a Logical Device button has no "Switched on".
#[test]
fn logical_device_controls_read_by_uid_or_number() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["a"]), action("a", "ld-reader", &[])],
        MODES,
    );
    let mut f = factory();
    f.register("ld-reader", build_logical_reader);
    let ld = LogicalDevice::new(vec![
        LogicalControl {
            input_type: InputType::JoystickAxis,
            id: 1,
            uid: LD_AXIS_UID.into(),
        },
        LogicalControl {
            input_type: InputType::JoystickButton,
            id: 1,
            uid: LD_BUTTON_UID.into(),
        },
        LogicalControl {
            input_type: InputType::JoystickHat,
            id: 1,
            uid: "aaaaaaaa-0000-4000-8000-000000000003".into(),
        },
    ]);
    let mut w = Wiring::build_with_logical_device(&p, &f, ld.clone()).unwrap();
    w.set_input_state(Box::new(InputStateTable::new()));
    w.start("Default");
    ld.update(InputType::JoystickAxis, 1, InputValue::Axis(0.25));
    ld.update(InputType::JoystickButton, 1, InputValue::Button(true));
    ld.update(
        InputType::JoystickHat,
        1,
        InputValue::Hat(HatDirection::North),
    );
    w.process_event(button(1, true));
    assert_eq!(seen(), ["0.25 0.25 true false north 0"]);
}

// --- Logical Device file loading (the old logical device module load_dict, _load_entry,
// create); expected values are what the old program prints for the same rows.

pub(super) fn load_rows(rows: serde_json::Value) -> (LogicalDevice, Vec<String>) {
    LogicalDevice::from_rows(rows.as_array().expect("rows"))
}

pub(super) fn kept(ld: &LogicalDevice) -> Vec<(InputType, u32)> {
    ld.controls().iter().map(|c| (c.input_type, c.id)).collect()
}

/// ERR-G1 (D-14-ERRORS-LOG-WHEN-MADE): a refused Logical Device row's `GremlinError` writes
/// exactly one ERROR line with the made text (the hand-written copy is gone, the made text
/// logs it). A second copy would make this two.
#[test]
fn a_refused_logical_row_logs_its_error_once() {
    let _ = crate::log::tests::test_log();
    let _ = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
    let _ = load_rows(serde_json::json!([
        {"type": "button", "id": 1, "label": "errg1-dup-label"},
        {"type": "button", "id": 2, "label": "errg1-dup-label"}
    ]));
    let lines = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
    assert_eq!(
        lines,
        ["ERROR: An input named errg1-dup-label already exists"]
    );
}

/// V2b (the lead's b): the Run's load names a uid that differs from an earlier row's only in
/// capitals with that first row, in the editor's words (one builder,
/// `logical_rows::same_uid_reason`); a true duplicate keeps today's note.
#[test]
fn a_uid_that_differs_only_in_capitals_is_named_with_the_first_row() {
    use InputType::JoystickButton as B;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "button", "id": 7, "label": "Button 7", "uid": "AAAAAAAA-0000-4000-8000-00000000000B"},
        {"type": "button", "id": 8, "label": "Button 8", "uid": "aaaaaaaa-0000-4000-8000-00000000000b"},
        {"type": "button", "id": 9, "label": "Button 9", "uid": "AAAAAAAA-0000-4000-8000-00000000000B"}
    ]));
    assert_eq!(kept(&ld), vec![(B, 7)]);
    assert_eq!(
        warnings,
        vec![
            "Logical Device control Button 8 skipped: its uid differs from Button 7's only in capitals, so it is the same uid. It is kept in the file as it is.",
            "Logical Device control Button 9 skipped: a control with the same uid is already there. It is kept in the file as it is.",
        ]
    );
}

#[test]
fn load_refuses_duplicate_labels_and_uids_and_renumbers_used_numbers() {
    use InputType::JoystickButton as B;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "button", "id": 3, "label": "Fire", "uid": "a"},
        {"type": "button", "id": 3, "label": "Fire"},
        {"type": "button", "id": 3, "uid": "a"},
        {"type": "button", "id": 3},
        {"type": "button", "id": 3},
        {"type": "button", "id": 1, "label": "Button 3"}
    ]));
    // C2 (V2c, flipped from the old program's cascade): the two copies of 3 take numbers no row
    // of the file has (2, 4), once, and are named; "Button 3" keeps its own number 1, as the
    // editor's load gives it (logical_rows_expected.json load_dict #0).
    assert_eq!(kept(&ld), vec![(B, 3), (B, 2), (B, 4), (B, 1)]);
    assert_eq!(ld.by_label("Fire"), Some((B, 3)));
    assert_eq!(ld.by_label("Button 1"), None);
    assert_eq!(ld.by_label("Button 2"), Some((B, 2)));
    assert_eq!(ld.by_label("Button 4"), Some((B, 4)));
    assert_eq!(ld.by_label("Button 3"), Some((B, 1)));
    assert_eq!(
        warnings,
        vec![
            "Logical Device control Button 3 skipped: An input named Fire already exists. It is kept in the file as it is.",
            "Logical Device control Button 3 skipped: a control with the same uid is already there. It is kept in the file as it is.",
            "2 Logical Device controls had the same number as others; they were given new numbers and kept: Button 3 is now Button 2, Button 3 is now Button 4.",
        ]
    );
}

/// V2c (the lead: "the editor and the Run must never disagree about a control's number"):
/// Q3c's O2 through both loads of the Logical Device file gives the same number for every
/// control, and the same renumbered line. Fails on the old Run load: Button 2 moved to 3.
#[test]
fn the_editor_and_the_run_give_q3c_o2_the_same_numbers() {
    let file = crate::pyjson::parse(include_str!(
        "../../logical_device/testdata/q3c-O2-logical-two-controls-one-number.json"
    ))
    .expect("the file reads");
    let layout = &file["logical-device"];
    let mut editor = crate::logical_rows::LogicalRows::new(
        std::sync::Arc::new(|| "fresh".to_owned()),
        crate::wiring::LogicalValues::default(),
    );
    editor.load_dict(layout, false);
    // Each control by its label: the editor's number, and the Run's.
    let by_editor: Vec<(String, (InputType, u32))> = editor
        .ordered()
        .iter()
        .map(|r| (r.label.clone(), (r.kind, u32::try_from(r.id).unwrap())))
        .collect();
    let (run, run_warnings) = load_rows(layout["controls"].clone());
    let by_run: Vec<(String, (InputType, u32))> = by_editor
        .iter()
        .map(|(label, _)| (label.clone(), run.by_label(label).expect("the Run has it")))
        .collect();
    assert_eq!(by_run, by_editor);
    use InputType::JoystickButton as B;
    let want = [("Button 1", 1), ("Button 1 copy", 3), ("Button 2", 2)];
    assert_eq!(by_run, want.map(|(l, n)| (l.to_owned(), (B, n))));
    assert_eq!(kept(&run).len(), 3);
    assert_eq!(run_warnings, editor.load_warnings);
    assert_eq!(
        run_warnings,
        ["1 Logical Device control had the same number as another; it was given a new number and kept: Button 1 copy (Button 1 is now Button 3)."]
    );
}

#[test]
fn load_skips_unreadable_rows_with_pythons_reasons() {
    use InputType::{JoystickAxis as A, JoystickHat as H};
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "Axis", "id": "2"},
        {"type": "axis", "id": 2.0},
        {"type": "axis", "id": 2.5},
        {"type": "axis", "id": 0},
        {"type": "axis", "id": true},
        {"type": "key", "id": 1},
        {"type": "bogus", "id": 1},
        {"type": "hat"},
        5,
        {"type": "hat", "id": 1, "label": 7},
        {"type": "hat", "id": " 4 ", "label": "it's", "group": "g", "uid": "u1",
         "extra": null, "z": [1, 2.0, "x"]}
    ]));
    assert_eq!(kept(&ld), vec![(A, 2), (A, 1), (H, 4)]);
    assert_eq!(ld.by_label("Axis 2"), Some((A, 2)));
    assert_eq!(ld.by_label("Axis 1"), Some((A, 1)));
    assert_eq!(ld.by_label("it's"), Some((H, 4)));
    let tail = " It is kept in the file as it is.";
    let expected = [
        ("3", "the control number isn't a whole number from 1"),
        ("4", "the control number isn't a whole number from 1"),
        ("5", "no control number"),
        ("6", "unknown control type"),
        ("7", "the type isn't one the program knows"),
        ("8", "no control number"),
        ("9", "not a control"),
        ("Hat 1", "label isn't text"),
    ];
    let mut want: Vec<String> = expected
        .iter()
        .map(|(n, why)| format!("Logical Device control {n} skipped: {why}.{tail}"))
        .collect();
    // C2 (V2c): the second Axis 2 is named, in the editor's line.
    want.push(
        "1 Logical Device control had the same number as another; it was given a new number \
         and kept: Axis 2 is now Axis 1."
            .to_owned(),
    );
    assert_eq!(warnings, want);
}

#[test]
fn load_names_a_control_after_the_lowest_free_copy_and_number() {
    use InputType::JoystickButton as B;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "button", "id": 2, "label": "Button 1"},
        {"type": "button", "id": 1},
        {"type": "button", "id": 1, "label": ""}
    ]));
    // C2 (V2c): the second Button 1 is named, in the editor's line.
    assert_eq!(
        warnings,
        [
            "1 Logical Device control had the same number as another; it was given a new number \
          and kept: Button 1 is now Button 3."
        ]
    );
    assert_eq!(kept(&ld), vec![(B, 2), (B, 1), (B, 3)]);
    assert_eq!(ld.by_label("Button 1"), Some((B, 2)));
    assert_eq!(ld.by_label("Button 1 (2)"), Some((B, 1)));
    assert_eq!(ld.by_label("Button 3"), Some((B, 3)));
}

#[test]
fn load_names_a_skipped_control_by_its_type_and_number_or_else_its_place() {
    let (_, warnings) = load_rows(serde_json::json!([
        {"type": "hat", "id": 0, "label": "x"},
        {"type": "Axis", "id": "3", "label": 7},
        {"type": "bogus", "id": 3},
        {"type": "axis", "id": true}
    ]));
    let tail = " It is kept in the file as it is.";
    assert_eq!(
        warnings,
        vec![
            format!("Logical Device control 1 skipped: the control number isn't a whole number from 1.{tail}"),
            format!("Logical Device control Axis 3 skipped: label isn't text.{tail}"),
            format!("Logical Device control 3 skipped: the type isn't one the program knows.{tail}"),
            format!("Logical Device control 4 skipped: no control number.{tail}"),
        ]
    );
}

#[test]
fn number_text_reads_as_pythons_float_does() {
    // Python 3.13 `float(text)`; None is its ValueError.
    let cases: [(&str, Option<f64>); 46] = [
        ("1_0", Some(10.0)),
        (" 7 ", Some(7.0)),
        ("\t7\n", Some(7.0)),
        ("\u{a0}7\u{a0}", Some(7.0)),
        ("\u{2003}7\u{2003}", Some(7.0)),
        ("+3", Some(3.0)),
        ("-3", Some(-3.0)),
        ("3.", Some(3.0)),
        ("3.0", Some(3.0)),
        (".5", Some(0.5)),
        ("1e2", Some(100.0)),
        ("1E2", Some(100.0)),
        ("1e+2", Some(100.0)),
        ("1e-0", Some(1.0)),
        ("1_0e1_0", Some(1e11)),
        ("1__0", None),
        ("_1", None),
        ("1_", None),
        ("1_.0", None),
        ("1._0", None),
        ("1.0_1", Some(1.01)),
        ("inf", Some(f64::INFINITY)),
        ("-inf", Some(f64::NEG_INFINITY)),
        ("Infinity", Some(f64::INFINITY)),
        ("0x10", None),
        ("1,0", None),
        ("", None),
        ("  ", None),
        ("\u{663}", Some(3.0)),
        ("\u{661}\u{662}", Some(12.0)),
        ("1\u{a0}", Some(1.0)),
        ("1 0", None),
        ("+ 3", None),
        ("++3", None),
        ("1e", None),
        ("e1", None),
        ("1e2.5", None),
        ("2e0_1", Some(20.0)),
        ("1_0.0_0", Some(10.0)),
        ("\u{1c}7", None),
        ("\u{180e}7", None),
        ("\u{200b}7", None),
        ("\u{feff}7", None),
        ("1d2", None),
        ("00012", Some(12.0)),
        ("4294967296", Some(4_294_967_296.0)),
    ];
    for (text, want) in cases {
        assert_eq!(python_float(text), want, "{text:?}");
    }
    assert!(python_float("nan").is_some_and(f64::is_nan));
    assert_eq!(python_float("1e400"), Some(f64::INFINITY));
}

#[test]
fn load_reads_number_text_and_skips_numbers_a_u32_cannot_hold() {
    use InputType::JoystickAxis as A;
    let (ld, warnings) = load_rows(serde_json::json!([
        {"type": "axis", "id": " 1_0 "},
        {"type": "axis", "id": "4294967296"},
        {"type": "axis", "id": "1__0"}
    ]));
    assert_eq!(kept(&ld), vec![(A, 10)]);
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0].ends_with(
        ": the control number is too large for this program. It is kept in the file as it is."
    ));
    assert!(warnings[1].contains(": the control number isn't a number."));
}

/// V2e: the Run's load names a renumbered control by the one control word too, never by a code
/// spelling like "Virtual_button" (the editor's twin is
/// `logical_device::tests::the_renumber_line_names_every_kind_by_the_one_control_word`).
#[test]
fn load_names_every_renumbered_kind_by_the_one_control_word() {
    for (kind, word) in [("button", "Button"), ("axis", "Axis"), ("hat", "Hat")] {
        let (_ld, warnings) = load_rows(serde_json::json!([
            {"type": kind, "id": 1, "label": "A"},
            {"type": kind, "id": 1, "label": "B"}
        ]));
        assert_eq!(
            warnings,
            [format!(
                "1 Logical Device control had the same number as another; it was given a new \
                 number and kept: B ({word} 1 is now {word} 2)."
            )],
            "{kind}"
        );
    }
}
