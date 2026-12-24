// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the profile file reader and writer.

use super::*;
use crate::pyfloat::python_float;
use std::collections::BTreeMap;

const SAMPLES: [(&str, &str); 5] = [
    (
        "actions_all.xml",
        include_str!("../../../../../test/golden_files/profile/actions_all.xml"),
    ),
    (
        "v17_sample.xml",
        include_str!("../../../../../test/golden_files/profile/v17_sample.xml"),
    ),
    (
        "devices_mixed.xml",
        include_str!("../../../../../test/golden_files/profile/devices_mixed.xml"),
    ),
    (
        "empty.xml",
        include_str!("../../../../../test/golden_files/profile/empty.xml"),
    ),
    (
        "raw_xml.xml",
        include_str!("../../../../../test/golden_files/profile/raw_xml.xml"),
    ),
];

// ---- The golden comparison `same_xml` (ElementTree view:
// text before the first child, a tail after each child; comments and
// processing instructions dropped, as ElementTree's default parser does).

const MAX_DIFFS: usize = 50;

struct Et {
    tag: String,
    attrib: BTreeMap<String, String>,
    text: Option<String>,
    kids: Vec<(Et, Option<String>)>,
}

fn et(node: roxmltree::Node<'_, '_>) -> Et {
    let name = |ns: Option<&str>, local: &str| match ns {
        Some(ns) => format!("{{{ns}}}{local}"),
        None => local.to_owned(),
    };
    let mut out = Et {
        tag: name(node.tag_name().namespace(), node.tag_name().name()),
        attrib: node
            .attributes()
            .map(|a| (name(a.namespace(), a.name()), a.value().to_owned()))
            .collect(),
        text: None,
        kids: Vec::new(),
    };
    for child in node.children() {
        if child.is_element() {
            out.kids.push((et(child), None));
        } else if child.is_text() {
            let text = child.text().unwrap_or("");
            let slot = match out.kids.last_mut() {
                Some((_, tail)) => tail,
                None => &mut out.text,
            };
            slot.get_or_insert_with(String::new).push_str(text);
        }
    }
    out
}

fn norm(text: &Option<String>) -> String {
    text.as_deref()
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn element_diffs(a: &Et, b: &Et, path: &str, out: &mut Vec<String>) {
    if out.len() >= MAX_DIFFS {
        return;
    }
    if a.tag != b.tag {
        out.push(format!("{path}: tag {:?} != {:?}", a.tag, b.tag));
        return;
    }
    if a.attrib != b.attrib {
        out.push(format!(
            "{path}: attributes {:?} != {:?}",
            a.attrib, b.attrib
        ));
    }
    let has_kids = !a.kids.is_empty() || !b.kids.is_empty();
    if has_kids {
        if norm(&a.text) != norm(&b.text) {
            out.push(format!(
                "{path}: text {:?} != {:?}",
                norm(&a.text),
                norm(&b.text)
            ));
        }
    } else if a.text.as_deref().unwrap_or("") != b.text.as_deref().unwrap_or("") {
        out.push(format!("{path}: text {:?} != {:?}", a.text, b.text));
    }
    if a.kids.len() != b.kids.len() {
        let tags = |e: &Et| e.kids.iter().map(|k| k.0.tag.clone()).collect::<Vec<_>>();
        out.push(format!(
            "{path}: {} children {:?} != {} children {:?}",
            a.kids.len(),
            tags(a),
            b.kids.len(),
            tags(b)
        ));
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for ((ka, tail_a), (kb, tail_b)) in a.kids.iter().zip(b.kids.iter()) {
        let n = seen.entry(ka.tag.as_str()).or_insert(0);
        *n += 1;
        let child_path = format!("{path}/{}[{n}]", ka.tag);
        element_diffs(ka, kb, &child_path, out);
        if has_kids && norm(tail_a) != norm(tail_b) {
            out.push(format!(
                "{child_path}: tail {:?} != {:?}",
                norm(tail_a),
                norm(tail_b)
            ));
        }
    }
}

/// Differences in meaning between two XML texts (empty when the same).
fn same_xml(a: &str, b: &str) -> Vec<String> {
    let a = a.strip_prefix(BOM).unwrap_or(a);
    let b = b.strip_prefix(BOM).unwrap_or(b);
    let da = roxmltree::Document::parse(a).unwrap();
    let db = roxmltree::Document::parse(b).unwrap();
    let (ra, rb) = (et(da.root_element()), et(db.root_element()));
    let mut out = Vec::new();
    element_diffs(&ra, &rb, &format!("/{}", ra.tag), &mut out);
    out
}

// ---- Golden samples

#[test]
fn every_golden_sample_keeps_its_meaning() {
    for (name, text) in SAMPLES {
        let written = write(&read(text).unwrap());
        assert_eq!(same_xml(text, &written), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn read_write_read_gives_an_equal_model() {
    for (name, text) in SAMPLES {
        let first = read(text).unwrap();
        let again = read(&write(&first)).unwrap();
        assert_eq!(first, again, "{name}");
    }
}

#[test]
fn repeated_saves_do_not_grow() {
    // To-do 168 / quirk Q1: the old writer added blank lines to raw XML
    // on every save. This writer gives the same bytes every time.
    for (name, text) in SAMPLES {
        let first = write(&read(text).unwrap());
        let second = write(&read(&first).unwrap());
        let third = write(&read(&second).unwrap());
        assert_eq!(first, second, "{name}");
        assert_eq!(second, third, "{name}");
    }
}

#[test]
fn layout_of_plain_samples_matches_python() {
    // Not required by decision 3a, but the writer follows minidom's
    // layout, so samples without mixed content come out byte for byte.
    for (name, text) in SAMPLES.iter().filter(|(n, _)| *n != "raw_xml.xml") {
        let bytes = to_file_bytes(&read(text).unwrap());
        assert_eq!(String::from_utf8(bytes).unwrap(), *text, "{name}");
    }
}

fn sample(name: &str) -> &'static str {
    SAMPLES.iter().find(|(n, _)| *n == name).unwrap().1
}

fn library_action<'a>(root: roxmltree::Node<'a, 'a>, kind: &str) -> roxmltree::Node<'a, 'a> {
    root.descendants()
        .find(|n| n.has_tag_name("action") && n.attribute("type") == Some(kind))
        .unwrap()
}

#[test]
fn unknown_action_survives_with_the_same_meaning() {
    let text = sample("raw_xml.xml");
    let profile = read(text).unwrap();
    let gizmo = profile
        .library
        .iter()
        .find(|a| a.attribute("type") == Some("future-gizmo"))
        .unwrap();
    let settings = gizmo.child("settings").unwrap();
    let order: Vec<&str> = settings
        .attributes
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(order, ["zeta", "alpha", "mid"]);

    let written = write(&profile);
    let a_doc = roxmltree::Document::parse(text.strip_prefix(BOM).unwrap()).unwrap();
    let b_doc = roxmltree::Document::parse(&written).unwrap();
    for kind in ["future-gizmo", "macro"] {
        let (a, b) = (
            et(library_action(a_doc.root_element(), kind)),
            et(library_action(b_doc.root_element(), kind)),
        );
        let mut diffs = Vec::new();
        element_diffs(&a, &b, "/action", &mut diffs);
        assert_eq!(diffs, Vec::<String>::new(), "{kind}");
    }
    // Mixed content keeps its text exactly, not only its meaning.
    let deep = settings.child("deep").unwrap();
    let again = read(&written).unwrap();
    let deep_again = again
        .action(gizmo.attribute("id").unwrap())
        .and_then(|g| g.child("settings"))
        .and_then(|s| s.child("deep"))
        .unwrap();
    assert_eq!(deep, deep_again);
    assert!(written.contains("zeta=\"1\" alpha=\"2\" mid=\"3\""));
}

#[test]
fn python_number_spellings_are_kept() {
    let written = write(&read(sample("devices_mixed.xml")).unwrap());
    for spelling in [
        "<value>1e-05</value>",
        "<value>inf</value>",
        "<value>True</value>",
        "<lower-limit>-0.30000000000000004</lower-limit>",
    ] {
        assert!(written.contains(spelling), "{spelling}");
    }
    let written = write(&read(sample("actions_all.xml")).unwrap());
    for spelling in ["1e+16", "0.30000000000000004", "inf"] {
        assert!(written.contains(spelling), "{spelling}");
    }
}

#[test]
fn float_repr_matches_python_str() {
    for (value, text) in [
        (1e-5, "1e-05"),
        (0.1 + 0.2, "0.30000000000000004"),
        (1e16, "1e+16"),
        (1.5e16, "1.5e+16"),
        (1e15, "1000000000000000.0"),
        (0.0001, "0.0001"),
        (0.05, "0.05"),
        (1.0, "1.0"),
        (-2.5, "-2.5"),
        (0.0, "0.0"),
        (-0.0, "-0.0"),
        (123.456, "123.456"),
        (1.2345e-7, "1.2345e-07"),
        (1e100, "1e+100"),
        (f64::INFINITY, "inf"),
        (f64::NEG_INFINITY, "-inf"),
        (f64::NAN, "nan"),
    ] {
        assert_eq!(crate::py_repr::float_repr(value), text);
        if !value.is_nan() {
            assert_eq!(python_float(text), Some(value));
        }
    }
    assert_eq!(py_bool(true), "True");
    assert_eq!(py_bool(false), "False");
}

#[test]
fn profile_floats_are_read_by_pythons_float_rules() {
    // Python's float() takes an underscore between digits and any script's digits...
    assert_eq!(python_float("1_0.5"), Some(10.5));
    assert_eq!(python_float("\u{ff11}\u{ff12}.5"), Some(12.5));
    assert_eq!(python_float(" \t-2.5e1\n"), Some(-25.0));
    // ...and refuses what is not a number, including Unicode text that is not a digit.
    assert_eq!(python_float("1__0"), None);
    assert_eq!(python_float("_1"), None);
    assert_eq!(python_float("1_"), None);
    assert_eq!(python_float("\u{1c}1"), None);
    assert_eq!(python_float("1.5\u{e9}"), None);
    assert_eq!(python_float(""), None);
}

#[test]
fn a_changed_value_is_written_in_python_form() {
    let mut profile = read(sample("empty.xml")).unwrap();
    let mut delay = Element::new("delay");
    delay.set_float(0.00001);
    let mut flag = Element::new("flag");
    flag.set_bool(true);
    profile.settings.children.push(Node::Element(delay));
    profile.settings.children.push(Node::Element(flag));
    let written = write(&profile);
    assert!(written.contains("<delay>1e-05</delay>"));
    assert!(written.contains("<flag>True</flag>"));
}

#[test]
fn modes_keep_their_parents() {
    let profile = read(sample("actions_all.xml")).unwrap();
    assert_eq!(
        profile.mode_chain("Landing"),
        ["Landing", "Combat", "Default"]
    );
    assert_eq!(profile.mode_chain("Default"), ["Default"]);
}

/// 07 G12: a mode the profile does not have is its own chain, so no caller has to patch an
/// empty answer (the app's vJoy Viewer did). Old code: `[]`.
#[test]
fn an_unknown_mode_is_its_own_chain() {
    let profile = read(sample("actions_all.xml")).unwrap();
    assert_eq!(profile.mode_chain("Nope"), ["Nope"]);
    assert_eq!(profile.mode_chain(""), [""]);
}

/// 07 G12: a parent loop ends at the first mode met twice; a missing parent ends the chain
/// before it. A loaded profile has neither (`read` cuts them), but the Library's stored
/// files and the editor's chips walk their own mode lists with this rule. Old code: the
/// chips' `parent_chain` gave `["A", "B", "A"]` for the loop and listed the missing "Nope".
#[test]
fn the_mode_chain_stops_at_a_loop_and_at_a_missing_parent() {
    let modes = [
        ("A", Some("B")),
        ("B", Some("A")),
        ("Orphan", Some("Nope")),
        ("Top", None),
    ];
    let parent = |name: &str| modes.iter().find(|(m, _)| *m == name).map(|(_, p)| *p);
    assert_eq!(mode_chain("A", parent), ["A", "B"]);
    assert_eq!(mode_chain("Orphan", parent), ["Orphan"]);
    assert_eq!(mode_chain("Top", parent), ["Top"]);
    assert_eq!(mode_chain("Missing", parent), ["Missing"]);
}

fn with_modes(modes: &str) -> String {
    format!("<profile version=\"17\"><modes>{modes}</modes></profile>")
}

#[test]
fn modes_are_read_as_python_reads_them() {
    let names = |p: &Profile| -> Vec<(String, Option<String>)> {
        p.modes
            .iter()
            .map(|m| (m.name.clone(), m.parent.clone()))
            .collect()
    };
    // Loop, missing parent, duplicate, unnamed; saved depth-first.
    let profile = read(&with_modes(
        "<mode parent=\"C\">B</mode><mode>A</mode><mode parent=\"B\">C</mode>\
         <mode parent=\"Gone\">D</mode><mode>A</mode><mode> </mode>\
         <mode parent=\"A\">E</mode>",
    ))
    .unwrap();
    let own = |n: &str, p: Option<&str>| (n.to_owned(), p.map(str::to_owned));
    assert_eq!(
        names(&profile),
        [
            own("A", None),
            own("E", Some("A")),
            own("C", None),
            own("B", Some("C")),
            own("D", None)
        ]
    );
    let empty = read(&with_modes("")).unwrap();
    assert_eq!(names(&empty), [own("Default", None)]);
}

#[test]
fn versions_outside_the_readable_ones_are_refused() {
    for text in [
        "<profile version=\"13\"/>",
        "<profile version=\"18\"/>",
        "<profile/>",
        "<profile version=\"x\"/>",
    ] {
        assert!(
            matches!(read(text), Err(GremlinError::Profile(_))),
            "{text}"
        );
    }
    assert_eq!(read("<profile version=\"17\"/>").unwrap().version, 17);
}

/// A connection to an id no box has is read as written: the model leaves it out when it opens
/// the profile and says so (04 S26). Old code: a binding to a missing action was refused.
#[test]
fn a_connection_to_a_missing_box_is_read_as_written() {
    let text = "<profile version=\"17\"><inputs><input><device-id>d</device-id>\
        <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
        <binding id=\"s\"><behavior>button</behavior><connect id=\"c\" to=\"nope\"/>\
        </binding></input></inputs></profile>";
    let profile = read(text).unwrap();
    let connections = &profile.inputs[0].bindings[0].connections;
    assert_eq!(connections.len(), 1);
    assert_eq!(connections[0].to, "nope");
}

#[test]
fn new_profile_is_python_empty_profile() {
    let written = String::from_utf8(to_file_bytes(&Profile::default())).unwrap();
    assert_eq!(written, sample("empty.xml"));
}

#[test]
fn awkward_text_and_attributes_round_trip() {
    let mut profile = Profile::default();
    let mut odd = Element::new("odd");
    odd.set_attribute("a", "x\r\n\t\"<&>'y");
    let mut leaf = Element::with_text("leaf", "  a\r\nb <&> \"q\"  ");
    leaf.set_attribute("b", "");
    odd.children.push(Node::Element(leaf));
    odd.children
        .push(Node::Element(Element::with_text("space", " ")));
    profile.settings.children.push(Node::Element(odd));
    let again = read(&write(&profile)).unwrap();
    assert_eq!(profile, again);
}

#[test]
fn compare_helper_sees_differences() {
    let a = "<r x=\"1\" y=\"2\"><c>t</c><c/></r>";
    let same = "<?xml version=\"1.0\" ?>\n<r y=\"2\" x=\"1\">\n  <c>t</c>\n  <c></c>\n</r>";
    assert!(same_xml(a, same).is_empty());
    assert!(!same_xml(a, "<r x=\"1\" y=\"2\"><c>t </c><c/></r>").is_empty());
    assert!(!same_xml(a, "<r x=\"1\" y=\"2\"><c/><c>t</c></r>").is_empty());
    // Mixed content: white space collapsed, text and tails compared.
    assert!(same_xml("<r> a <b/> c </r>", "<r>a<b/>  c</r>").is_empty());
    assert!(!same_xml("<r>a<b/>c</r>", "<r>a<b/>d</r>").is_empty());
}

// ---- Gap fixes: RUST-PROFILE-PRUNE, -VERSION, -SECTIONS, -LOAD-WARNINGS. Expected
// text is what the old writer (ElementTree + minidom) wrote for the same input.

const GAP_FILE: &str = r#"<profile version="17" xmlns:x="urn:a" xmlns:y="urn:b">
    <extra>dropped</extra>
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa">
                <behavior>button</behavior>
                <connect id="dddddddd-dddd-4ddd-8ddd-dddddddddddd" to="bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"/>
            </binding>
        </input>
    </inputs>
    <library>
        <action id="bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb" type="zz" x:foo="1" y:bar="2" xml:lang="en">
            <x:child y:k="v">t</x:child>
        </action>
        <action id="cccccccc-cccc-4ccc-8ccc-cccccccccccc" type="zz"/>
    </library>
</profile>"#;

#[test]
fn write_prunes_unreached_boxes_and_writes_version_17() {
    let profile = read(GAP_FILE).unwrap();
    assert_eq!(profile.version, 17);
    assert_eq!(profile.library.len(), 2);
    let written = write(&profile);
    assert!(written.contains("version=\"17\""), "{written}");
    assert!(!written.contains("cccccccc"), "{written}");
    // The box nothing reaches is gone, the one the binding's connection reaches stays.
    assert!(written.contains("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb\" type=\"zz\""));
    let again = read(&written).unwrap();
    assert_eq!(again.library.len(), 1);
    assert_eq!(again.version, 17);
}

#[test]
fn unknown_sections_go_and_namespaces_are_written_as_elementtree_does() {
    let written = write(&read(GAP_FILE).unwrap());
    assert!(!written.contains("extra"), "{written}");
    assert!(
        written.contains("<profile xmlns:ns0=\"urn:a\" xmlns:ns1=\"urn:b\" version=\"17\">"),
        "{written}"
    );
    assert!(
        written.contains(
            "<action id=\"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb\" type=\"zz\" ns0:foo=\"1\" \
             ns1:bar=\"2\" xml:lang=\"en\">"
        ),
        "{written}"
    );
    assert!(
        written.contains("<ns0:child ns1:k=\"v\">t</ns0:child>"),
        "{written}"
    );
    // Written text reads again to the same model.
    assert_eq!(
        read(&written).unwrap(),
        read(&write(&read(&written).unwrap())).unwrap()
    );
}

#[test]
fn mode_load_warnings_are_the_ones_python_returns() {
    let text = |modes: &str| format!("<profile version=\"17\"><modes>{modes}</modes></profile>");
    let warnings = |modes: &str| -> Vec<String> {
        let (_, said) = read_with_warnings(&text(modes)).unwrap();
        said.iter().map(|w| w.text().to_owned()).collect()
    };
    assert_eq!(
        warnings("<mode>A</mode><mode>A</mode><mode> </mode><mode></mode><mode>B</mode>"),
        [
            "The mode 'A' is listed more than once; it is kept once.",
            "A mode with no name was left out.",
            "A mode with no name was left out.",
        ]
    );
    assert_eq!(
        warnings(""),
        ["This profile has no modes; the mode Default was added."]
    );
    assert_eq!(
        warnings("<mode> </mode>"),
        [
            "A mode with no name was left out.",
            "This profile has no modes; the mode Default was added."
        ]
    );
    // 87: a parent that isn't there, and a loop of parents, are said too.
    assert_eq!(
        warnings("<mode>A</mode><mode parent=\"Nope\">B</mode>"),
        ["Mode 'B' names a parent mode 'Nope' that isn't in the profile; it is kept as a top-level mode."]
    );
    let looped = warnings("<mode parent=\"B\">A</mode><mode parent=\"A\">B</mode>");
    assert_eq!(looped.len(), 1, "{looped:?}");
    assert!(looped[0].contains("makes a loop of parents"), "{looped:?}");
}

/// H9: each mode warning says what the reader did: a mode left out or listed once less is
/// dropped; Default added, or a parent the reader can't use, is a repair.
#[test]
fn mode_load_warnings_declare_their_kind() {
    let kinds = |modes: &str| -> Vec<WarningKind> {
        let text = format!("<profile version=\"17\"><modes>{modes}</modes></profile>");
        let (_, said) = read_with_warnings(&text).unwrap();
        said.iter().map(LoadWarning::kind).collect()
    };
    assert_eq!(
        kinds("<mode>A</mode><mode>A</mode><mode> </mode>"),
        [WarningKind::Dropped, WarningKind::Dropped]
    );
    assert_eq!(kinds(""), [WarningKind::Repaired]);
    assert_eq!(
        kinds("<mode>A</mode><mode parent=\"Nope\">B</mode>"),
        [WarningKind::Repaired]
    );
    assert_eq!(
        kinds("<mode parent=\"B\">A</mode><mode parent=\"A\">B</mode>"),
        [WarningKind::Repaired]
    );
}
