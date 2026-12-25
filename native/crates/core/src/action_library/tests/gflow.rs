// SPDX-License-Identifier: GPL-3.0-only

//! The `.gflow` file (contract A 5.2): the golden round trip (16 S180, S184), what an export
//! holds (S184), what a folder file says of itself (A-Q4 a, S154), why a file can't be read
//! (S176, S186), a built-in's texts (S165), OSC target rows (D-Q9 a) and the dropped lane and
//! ignored hint (G 3.2).

use crate::action_library::{
    read_gflow, write_gflow, FileUse, FlowFileError, FlowNote, FlowOscTarget, FlowTexts,
    FolderFacts, ItemOrigin, NoteTarget, SavedAt, FLOW_FORMAT,
};

use super::support::{element, places, press};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/flows/short_long_press.gflow");

/// A flow file's text around `boxes` (format 1, one open end into `b1`).
fn file_with(format: &str, open_ends: &str, boxes: &str) -> String {
    format!(
        r#"<?xml version="1.0" ?><gremlin-flow format="{format}" program="2.0.7"><name>X</name><description/><level>advanced</level>{open_ends}<boxes>{boxes}</boxes></gremlin-flow>"#
    )
}

const ONE_TEMPO: &str = r#"<action id="b1" type="tempo"/>"#;

fn built_in_texts() -> FlowTexts {
    FlowTexts {
        where_to_use: "A button you want to do two things.".to_owned(),
        how_it_flows: vec![
            FlowNote {
                target: NoteTarget::OpenEnd(1),
                text: "your control connects here".to_owned(),
            },
            FlowNote {
                target: NoteTarget::Box("b2".to_owned()),
                text: "a short press (change the button)".to_owned(),
            },
            FlowNote {
                target: NoteTarget::Box("b3".to_owned()),
                text: "a long press (change the button)".to_owned(),
            },
        ],
        settings_to_change: "The two vJoy buttons, and how long a long press is.".to_owned(),
    }
}

#[test]
fn the_golden_flow_round_trips_byte_for_byte() {
    let (flow, facts) = read_gflow(GOLDEN).unwrap();
    assert_eq!(facts, FolderFacts::default());
    assert_eq!(flow.name, "Short / long press");
    assert_eq!(flow.boxes.len(), 3);
    assert!(flow.osc_targets.is_empty());
    assert_eq!(
        flow.stick.as_deref(),
        Some("11111111-1111-4111-8111-111111111111")
    );
    // A file the program itself writes: in normal form (the lead 2026-12-24).
    assert_eq!(flow.normalized(&places()), flow);
    assert_eq!(write_gflow(&flow, FileUse::Export, "2.0.7"), GOLDEN);
}

#[test]
fn an_exported_file_holds_no_origin_no_saved_time_and_no_texts() {
    let mut flow = press("Short / long press");
    flow.texts = Some(built_in_texts());
    let text = write_gflow(&flow, FileUse::Export, "2.0.7");
    for absent in ["<origin", "<saved", "<texts", "<where-to-use", "<note"] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
    for present in [
        "<name>Short / long press</name>",
        "<description>Short / long press, described.</description>",
        "<level>simple</level>",
        r#"<open-end n="1" to="b1"/>"#,
        "<boxes>",
        &format!(r#"<gremlin-flow format="{FLOW_FORMAT}" program="2.0.7">"#),
    ] {
        assert!(text.contains(present), "{present} not in {text}");
    }
    let (back, _) = read_gflow(&text).unwrap();
    assert_eq!(back.boxes, flow.boxes);
    assert_eq!(back.texts, None);
}

#[test]
fn a_folder_file_names_its_origin_and_saved_time() {
    let flow = press("Toggle");
    let text = write_gflow(
        &flow,
        FileUse::Folder(ItemOrigin::Imported, SavedAt(1_766_577_600)),
        "2.0.7",
    );
    assert!(text.contains(
        "    <level>simple</level>\n    <origin>imported</origin>\n    <saved>1766577600</saved>\n"
    ));
    let (back, facts) = read_gflow(&text).unwrap();
    assert_eq!(back, flow);
    assert_eq!(
        facts,
        FolderFacts {
            origin: Some(ItemOrigin::Imported),
            saved: Some(SavedAt(1_766_577_600)),
        }
    );
    let mine = write_gflow(
        &flow,
        FileUse::Folder(ItemOrigin::Mine, SavedAt(5)),
        "2.0.7",
    );
    assert_eq!(read_gflow(&mine).unwrap().1.origin, Some(ItemOrigin::Mine));
}

#[test]
fn files_that_cant_be_read_say_why() {
    assert!(matches!(
        read_gflow("{ broken"),
        Err(FlowFileError::Damaged(_))
    ));
    assert_eq!(
        read_gflow(r#"<profile version="17"/>"#),
        Err(FlowFileError::NotAFlowFile)
    );
    assert_eq!(
        read_gflow(&file_with("2", "", ONE_TEMPO)),
        Err(FlowFileError::Newer(2))
    );
    assert_eq!(
        read_gflow(&file_with(
            "1",
            "",
            r#"<action id="b1" type="future-gizmo"/>"#
        )),
        Err(FlowFileError::UnknownAction("future-gizmo".to_owned()))
    );
    let dangling =
        r#"<action id="b1" type="tempo"><connect id="c1" point="short" to="b9"/></action>"#;
    assert!(matches!(
        read_gflow(&file_with("1", "", dangling)),
        Err(FlowFileError::Damaged(_))
    ));
    let gap = r#"<open-end n="1" to="b1"/><open-end n="3" to="b1"/>"#;
    assert!(matches!(
        read_gflow(&file_with("1", gap, ONE_TEMPO)),
        Err(FlowFileError::Damaged(_))
    ));
    assert_eq!(
        read_gflow(&file_with("1", "", ONE_TEMPO)).map(|_| ()),
        Ok(())
    );
    // The reasons' words (question A-Q12 a), as "<file> can't be imported: <reason>." uses them.
    assert_eq!(
        FlowFileError::NotAFlowFile.to_string(),
        "it isn't a flow file"
    );
    assert_eq!(
        FlowFileError::Damaged("x".into()).to_string(),
        "it is damaged"
    );
    assert_eq!(
        FlowFileError::Newer(2).to_string(),
        "it was made by a newer version of the program"
    );
    assert_eq!(
        FlowFileError::UnknownAction("g".into()).to_string(),
        "it uses an action this program doesn't have (g)"
    );
}

#[test]
fn a_built_ins_texts_are_read_with_their_notes_in_order() {
    let mut flow = press("Short / long press");
    flow.texts = Some(built_in_texts());
    let text = write_gflow(&flow, FileUse::BuiltIn, "2.0.7");
    assert!(text.contains(r#"<note open-end="1">your control connects here</note>"#));
    let (back, facts) = read_gflow(&text).unwrap();
    assert_eq!(facts, FolderFacts::default());
    let texts = back.texts.unwrap();
    let targets: Vec<NoteTarget> = texts
        .how_it_flows
        .iter()
        .map(|n| n.target.clone())
        .collect();
    assert_eq!(
        targets,
        vec![
            NoteTarget::OpenEnd(1),
            NoteTarget::Box("b2".to_owned()),
            NoteTarget::Box("b3".to_owned()),
        ]
    );
    assert_eq!(texts, built_in_texts());
}

fn osc_flow() -> crate::action_library::SavedFlow {
    let mut flow = press("Gear");
    flow.boxes.push(element(
        r#"<action id="b4" type="send-osc"><property type="string"><name>target</name><value>a1b2c3</value></property></action>"#,
    ));
    flow.osc_targets = vec![FlowOscTarget {
        id: "a1b2c3".to_owned(),
        name: "Mixer".to_owned(),
        host: "192.168.1.20".to_owned(),
        port: 8001,
    }];
    flow
}

#[test]
fn osc_target_rows_round_trip_and_a_flow_with_none_writes_no_osc_targets_part() {
    let flow = osc_flow();
    let folder = write_gflow(
        &flow,
        FileUse::Folder(ItemOrigin::Mine, SavedAt(9)),
        "2.0.7",
    );
    assert!(folder.contains(
        "    </boxes>\n    <osc-targets>\n        <osc-target id=\"a1b2c3\" name=\"Mixer\" host=\"192.168.1.20\" port=\"8001\"/>\n    </osc-targets>\n"
    ), "{folder}");
    assert_eq!(read_gflow(&folder).unwrap().0, flow);

    let exported = write_gflow(&flow, FileUse::Export, "2.0.7");
    assert!(exported
        .contains(r#"<osc-target id="a1b2c3" name="Mixer" host="192.168.1.20" port="8001"/>"#));
    assert_eq!(read_gflow(&exported).unwrap().0, flow);

    assert!(!GOLDEN.contains("osc-targets"));
    let plain = write_gflow(&press("x"), FileUse::Export, "2.0.7");
    assert!(!plain.contains("osc-target"));

    let rows = |row: &str| {
        let file = file_with("1", "", ONE_TEMPO);
        file.replace(
            "</boxes>",
            &format!("</boxes><osc-targets>{row}</osc-targets>"),
        )
    };
    assert!(matches!(
        read_gflow(&rows(r#"<osc-target name="Mixer" host="h" port="9000"/>"#)),
        Err(FlowFileError::Damaged(_))
    ));
    // A missing port is OSC's 8001; a bad one makes the file damaged (the next test).
    let (sparse, _) = read_gflow(&rows(r#"<osc-target id="t1"/>"#)).unwrap();
    assert_eq!(
        sparse.osc_targets,
        vec![FlowOscTarget {
            id: "t1".to_owned(),
            name: String::new(),
            host: String::new(),
            port: 8001,
        }]
    );
}

#[test]
fn an_exported_file_keeps_each_osc_targets_address_and_port() {
    // The user's Q4 a (2026-12-24): "A flow exported with Export Flow... then carries those
    // network addresses and ports to whoever gets the file"; a folder file keeps them too.
    let mut flow = osc_flow();
    flow.osc_targets.push(FlowOscTarget {
        id: "d4e5".to_owned(),
        name: "Lights".to_owned(),
        host: "lights.local".to_owned(),
        port: 9000,
    });
    let exported = write_gflow(&flow, FileUse::Export, "2.0.7");
    let (back, _) = read_gflow(&exported).unwrap();
    let rows: Vec<(&str, &str, u16)> = back
        .osc_targets
        .iter()
        .map(|t| (t.name.as_str(), t.host.as_str(), t.port))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("Mixer", "192.168.1.20", 8001),
            ("Lights", "lights.local", 9000)
        ]
    );
    let mine = write_gflow(
        &flow,
        FileUse::Folder(ItemOrigin::Mine, SavedAt(1)),
        "2.0.7",
    );
    assert!(mine.contains("192.168.1.20") && mine.contains("lights.local"));
}

#[test]
fn open_end_ones_stick_round_trips_and_a_flow_with_none_has_no_stick_part() {
    // The user's Q3 a (A-Q10 d): the file keeps open end 1's stick id, in folder files and
    // exports alike; normalized() keeps it, in its one form.
    let mut flow = press("Toggle");
    flow.stick = Some("{11111111-1111-4111-8111-11111111ABCD}".to_owned());
    let flow = flow.normalized(&places());
    assert_eq!(
        flow.stick.as_deref(),
        Some("11111111-1111-4111-8111-11111111abcd")
    );
    assert_eq!(flow.normalized(&places()), flow, "idempotent");
    for used in [
        FileUse::Export,
        FileUse::Folder(ItemOrigin::Mine, SavedAt(3)),
    ] {
        let text = write_gflow(&flow, used, "2.0.7");
        assert!(
            text.contains(
                "    <open-end n=\"1\" to=\"b1\"/>\n    <stick id=\"11111111-1111-4111-8111-11111111abcd\"/>\n    <boxes>"
            ),
            "{text}"
        );
        assert_eq!(read_gflow(&text).unwrap().0, flow);
    }

    let none = write_gflow(&press("Toggle"), FileUse::Export, "2.0.7");
    assert!(!none.contains("<stick"), "{none}");
    assert_eq!(read_gflow(&none).unwrap().0.stick, None);

    let bad =
        file_with("1", "", ONE_TEMPO).replace("<boxes>", r#"<stick id="not a stick"/><boxes>"#);
    assert!(matches!(read_gflow(&bad), Err(FlowFileError::Damaged(_))));
    let no_id = file_with("1", "", ONE_TEMPO).replace("<boxes>", "<stick/><boxes>");
    assert!(matches!(read_gflow(&no_id), Err(FlowFileError::Damaged(_))));
}

#[test]
fn a_lane_or_an_ignored_hint_in_a_read_file_is_dropped() {
    let boxes = r#"<action id="b1" type="tempo"><place x="0" y="0"/><lane mode="Landing"/><ignore-hint kind="outputTwice"/></action>"#;
    let (flow, _) = read_gflow(&file_with("1", "", boxes)).unwrap();
    let tags: Vec<&str> = flow.boxes[0].elements().map(|e| e.tag.as_str()).collect();
    assert_eq!(tags, vec!["place"]);
}

#[test]
fn a_byte_order_mark_and_unknown_root_parts_are_accepted() {
    let text = format!("\u{feff}{}", file_with("1", "", ONE_TEMPO))
        .replace("<boxes>", "<later-part a=\"1\"/><boxes>");
    assert!(read_gflow(&text).is_ok());
}

#[test]
fn a_bad_osc_target_port_makes_the_file_damaged() {
    // The lead's note (2026-12-24 ~07:05): "the reader refuses a port out of range". No silent
    // 8001 (review s2 finding 6).
    for port in ["70000", "-1", "no", ""] {
        let file = file_with("1", "", ONE_TEMPO).replace(
            "</boxes>",
            &format!(r#"</boxes><osc-targets><osc-target id="t1" port="{port}"/></osc-targets>"#),
        );
        assert_eq!(
            read_gflow(&file),
            Err(FlowFileError::Damaged(
                "an OSC target's port isn't a port number".to_owned()
            )),
            "port {port:?}"
        );
    }
}

#[test]
fn a_stick_id_that_isnt_a_device_id_is_one_rule_for_reader_and_writer() {
    // Review s2 finding 5: the reader and the store's write keep one rule (SavedFlow::check).
    let mut flow = press("Odd stick");
    flow.stick = Some("not-a-device-id".to_owned());
    assert_eq!(
        flow.normalized(&places()).check(),
        Err(crate::action_library::FlowFault::Stick)
    );
    assert_eq!(
        crate::action_library::FlowFault::Stick.to_string(),
        "its stick id isn't a device id"
    );
    let bad =
        file_with("1", "", ONE_TEMPO).replace("<boxes>", r#"<stick id="not a stick"/><boxes>"#);
    assert_eq!(
        read_gflow(&bad),
        Err(FlowFileError::Damaged(
            "its stick id isn't a device id".to_owned()
        ))
    );
}

#[test]
fn osc_input_rows_round_trip_in_folder_files_and_exports() {
    // The lead (2026-12-24, as Q4 a): every file keeps each named OSC input's row, so an insert
    // can Create a missing one with its address; a flow with none writes no <osc-inputs> part.
    use super::support::{osc_row, osc_test};
    let mut flow = osc_flow();
    flow.boxes.push(osc_test("b5", "button", 5, "u-fader"));
    flow.osc_inputs = vec![osc_row("u-fader", "button", 5, "/fader/1")];
    let flow = flow.normalized(&places());
    assert_eq!(flow.osc_inputs.len(), 1);
    for used in [
        FileUse::Export,
        FileUse::Folder(ItemOrigin::Mine, SavedAt(3)),
        FileUse::BuiltIn,
    ] {
        let text = write_gflow(&flow, used, "2.0.7");
        assert!(
            text.contains("</osc-targets>\n    <osc-inputs>\n        <osc-input>{"),
            "{text}"
        );
        assert!(text.contains("/fader/1"), "{text}");
        assert_eq!(read_gflow(&text).unwrap().0, flow);
    }
    let plain = write_gflow(&press("x"), FileUse::Export, "2.0.7");
    assert!(!plain.contains("osc-input"), "{plain}");
    assert!(!GOLDEN.contains("osc-inputs"));
}

#[test]
fn an_osc_input_row_that_cant_be_read_makes_the_file_damaged() {
    for (row, detail) in [
        ("not json", "an OSC input row isn't a set of settings"),
        ("[1, 2]", "an OSC input row isn't a set of settings"),
        (r#"{"type": "button", "id": 5}"#, "an OSC input has no uid"),
        (
            r#"{"uid": " ", "type": "button"}"#,
            "an OSC input has no uid",
        ),
    ] {
        let file = file_with("1", "", ONE_TEMPO).replace(
            "</boxes>",
            &format!("</boxes><osc-inputs><osc-input>{row}</osc-input></osc-inputs>"),
        );
        assert_eq!(
            read_gflow(&file),
            Err(FlowFileError::Damaged(detail.to_owned())),
            "{row}"
        );
    }
}
