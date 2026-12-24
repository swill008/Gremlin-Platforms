// SPDX-License-Identifier: GPL-3.0-only

//! The binding edits over connections (16 S2, S4, S9): a removal takes the box and its connections
//! and leaves the boxes after it, a binding whose only box goes goes whole, and an Undo puts the
//! input back. The old program's saved answers (`testdata/expected.json.gz`, whole profile texts
//! after each step in the old layout) no longer describe these edits and are gone; the refusal
//! texts they pinned are checked below.

use std::cell::Cell;
use std::collections::HashMap;

use super::*;
use crate::profile_model::LoadContext;

const STICK: &str = "7e1d2c3b-0000-11eb-8003-444553540000";

struct TestEnv {
    locked: Cell<bool>,
    notices: Cell<u64>,
    targets: HashMap<String, Vec<Target>>,
}

impl TestEnv {
    fn new() -> Self {
        Self {
            locked: Cell::new(false),
            notices: Cell::new(0),
            targets: HashMap::new(),
        }
    }
}

impl EditEnv for TestEnv {
    fn editing_locked(&self) -> bool {
        self.locked.get()
    }

    fn targets(&self, action: &Element) -> Vec<Target> {
        let id = action.attribute("id").unwrap_or_default();
        self.targets.get(id).cloned().unwrap_or_default()
    }

    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String {
        format!("{} {input_id}", input_type.name())
    }

    fn actions_changed(&self) {
        self.notices.set(self.notices.get() + 1);
    }
}

fn vjoy(id: &str, kind: &str, number: u32, connect: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"map-to-vjoy\">\
<property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
<property type=\"input_type\"><name>vjoy-input-type</name><value>{kind}</value></property>\
<property type=\"int\"><name>vjoy-input-id</name><value>{number}</value></property>{connect}</action>"
    )
}

fn input(id: u32, start: &str, connects: &[&str]) -> String {
    let connects: String = connects
        .iter()
        .enumerate()
        .map(|(n, to)| format!("<connect id=\"{start}-{n}\" to=\"{to}\"/>"))
        .collect();
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
<input-id>{id}</input-id><binding id=\"{start}\"><behavior>button</behavior>{connects}</binding></input>"
    )
}

/// Button 1: one Map to vJoy only. Button 2: a Tempo whose short goes to a Map to vJoy that goes on
/// to a second one, and whose long goes to a Map to vJoy. Button 3: a loop of Tempo and Map to vJoy.
fn profile_text() -> String {
    let inputs = [
        input(1, "s1", &["a1"]),
        input(2, "s2", &["t"]),
        input(3, "s3", &["l1"]),
        input(4, "s4", &["p", "sh"]),
        input(5, "s5", &["sh"]),
    ]
    .concat();
    let library = [
        vjoy("a1", "button", 5, ""),
        "<action id=\"t\" type=\"tempo\"><connect id=\"t-0\" point=\"short\" to=\"b1\"/>\
<connect id=\"t-1\" point=\"long\" to=\"b3\"/></action>"
            .to_owned(),
        vjoy("b1", "button", 6, "<connect id=\"b1-0\" point=\"out\" to=\"b2\"/>"),
        vjoy("b2", "button", 7, ""),
        vjoy("b3", "button", 8, ""),
        vjoy("p", "button", 11, ""),
        vjoy("sh", "button", 10, ""),
        vjoy("l1", "button", 9, "<connect id=\"l1-0\" point=\"out\" to=\"l2\"/>"),
        "<action id=\"l2\" type=\"tempo\"><connect id=\"l2-0\" point=\"short\" to=\"l1\"/></action>"
            .to_owned(),
    ]
    .concat();
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings><startup-mode>Default</startup-mode>\
<macro-default-delay>0.05</macro-default-delay></settings><library>{library}</library>\
<modes><mode>Default</mode></modes></profile>"
    )
}

fn fresh() -> ProfileModel {
    let mut model = ProfileModel::load(&profile_text(), None, &LoadContext::default()).unwrap();
    model.mark_clean();
    model
}

fn row(button: i64, tag: &str, vjoy_number: Option<&str>) -> RowRef {
    RowRef {
        device_guid: STICK.into(),
        mode: "Default".into(),
        input_type: Some(InputType::JoystickButton),
        input_id: InputId::Number(button),
        action_tag: tag.into(),
        source: "open".into(),
        input_label: format!("Button {button}"),
        file: String::new(),
        target_keys: vjoy_number
            .map(|n| vec![vec!["vjoy".into(), "1".into(), "button".into(), n.into()]])
            .unwrap_or_default(),
        ..RowRef::default()
    }
}

fn env_with_targets() -> TestEnv {
    let mut env = TestEnv::new();
    for (id, number) in [
        ("a1", "5"),
        ("b1", "6"),
        ("b2", "7"),
        ("b3", "8"),
        ("l1", "9"),
        ("sh", "10"),
        ("p", "11"),
    ] {
        env.targets.insert(
            id.to_owned(),
            vec![vec![
                "vjoy".into(),
                "1".into(),
                "button".into(),
                number.into(),
            ]],
        );
    }
    env
}

fn start_ids(model: &ProfileModel, button: &str) -> Vec<String> {
    model
        .inputs()
        .find(|i| i.input_id == button)
        .map(|i| i.bindings.iter().map(|b| b.id.clone()).collect())
        .unwrap_or_default()
}

fn has_box(model: &ProfileModel, id: &str) -> bool {
    model.action(id).is_some()
}

/// 16 S4: the row of a binding's only box removes the whole binding, and Undo puts it back.
/// Fails on the old code: a binding was a Root action with a list of ids.
#[test]
fn removing_the_only_box_of_a_binding_removes_the_binding_and_undo_puts_it_back() {
    let env = env_with_targets();
    let mut model = fresh();
    let mut record = remove_binding(&mut model, &env, &row(1, "map-to-vjoy", Some("5"))).unwrap();
    assert_eq!(record.kind, UndoKind::RemoveBinding);
    assert!(start_ids(&model, "1").is_empty());
    assert!(model.has_unsaved_changes());
    assert_eq!(env.notices.get(), 1);
    undo(&mut model, &env, &mut record).unwrap();
    assert_eq!(start_ids(&model, "1"), ["s1"]);
    assert!(has_box(&model, "a1"));
    assert!(undo(&mut model, &env, &mut record).is_err(), "undoes once");
}

/// 16 S9: a box in the middle goes with its connections and the boxes after it stay; Undo puts the
/// box and its connections back.
#[test]
fn removing_a_box_leaves_the_boxes_after_it() {
    let env = env_with_targets();
    let mut model = fresh();
    let mut record = remove_binding(&mut model, &env, &row(2, "map-to-vjoy", Some("6"))).unwrap();
    assert_eq!(record.kind, UndoKind::RemoveAction);
    assert!(!has_box(&model, "b1"));
    assert!(has_box(&model, "b2"), "the box after it stays");
    assert!(has_box(&model, "t"), "the Tempo stays");
    undo(&mut model, &env, &mut record).unwrap();
    assert!(has_box(&model, "b1"));
    let graph = FlowGraph::of(model.document());
    assert_eq!(graph.out("t", "short")[0].to, "b1");
    assert_eq!(graph.out("b1", "out")[0].to, "b2");
}

/// 16 S8, S9: two controls reach one box. Removing it from one control takes only that control's
/// connection; the box stays with the other control's connection, and Undo puts back only this
/// control's. Fails on the old code: the box was deleted with every connection into it, and Undo
/// restored this input only. Removing it from the other control too deletes the box.
#[test]
fn a_box_another_control_reaches_stays_with_its_other_connection() {
    let env = env_with_targets();
    let mut model = fresh();
    let mut record = remove_binding(&mut model, &env, &row(4, "map-to-vjoy", Some("10"))).unwrap();
    assert_eq!(record.kind, UndoKind::RemoveAction);
    assert!(has_box(&model, "sh"), "the other control still reaches it");
    let graph = FlowGraph::of(model.document());
    let from: Vec<&str> = graph.ins("sh").iter().map(|c| c.from.as_str()).collect();
    assert_eq!(from, ["s5"], "only the other control's connection is left");
    assert_eq!(graph.starts_reaching("sh").len(), 1);
    undo(&mut model, &env, &mut record).unwrap();
    let graph = FlowGraph::of(model.document());
    let mut from: Vec<&str> = graph.ins("sh").iter().map(|c| c.from.as_str()).collect();
    from.sort_unstable();
    assert_eq!(from, ["s4", "s5"]);
    // The second control's binding is only this box: the whole binding goes, the box stays for
    // the first control.
    let record = remove_binding(&mut model, &env, &row(5, "map-to-vjoy", Some("10"))).unwrap();
    assert_eq!(record.kind, UndoKind::RemoveBinding);
    assert!(has_box(&model, "sh"));
    // Last way in: the box is deleted with this connection, the boxes after it stay.
    remove_binding(&mut model, &env, &row(4, "map-to-vjoy", Some("10"))).unwrap();
    assert!(!has_box(&model, "sh"));
    assert!(has_box(&model, "p"));
}

/// 16 S9, 04 S14 (B-8, the one delete rule): a box this binding's start and another binding's
/// lane box both lead to stays when Search removes this binding's way into it, with the lane
/// box's connection, as `remove_start` keeps it; Undo puts the way back. Fails on the old code:
/// `starts_reaching` found no start once the way was gone (a lane box is no start), so the box
/// was deleted and the other binding's lane box lost its connection.
#[test]
fn a_box_another_bindings_lane_box_leads_to_stays() {
    let library = [
        vjoy("x", "button", 12, ""),
        vjoy("k", "button", 13, ""),
        vjoy("z", "button", 14, ""),
        vjoy(
            "y",
            "button",
            15,
            "<connect id=\"y-0\" point=\"out\" to=\"x\"/><lane mode=\"Default\" binding=\"s7\"/>",
        ),
    ]
    .concat();
    let text = format!(
        "<profile version=\"17\"><inputs>{}{}</inputs><settings><startup-mode>Default</startup-mode>\
<macro-default-delay>0.05</macro-default-delay></settings><library>{library}</library>\
<modes><mode>Default</mode></modes></profile>",
        input(6, "s6", &["x", "k"]),
        input(7, "s7", &["z"]),
    );
    let mut model = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    let mut env = TestEnv::new();
    env.targets.insert(
        "x".to_owned(),
        vec![vec![
            "vjoy".into(),
            "1".into(),
            "button".into(),
            "12".into(),
        ]],
    );
    let mut record = remove_binding(&mut model, &env, &row(6, "map-to-vjoy", Some("12"))).unwrap();
    assert_eq!(record.kind, UndoKind::RemoveAction);
    assert!(
        has_box(&model, "x"),
        "the other binding's lane box still leads to it"
    );
    let graph = FlowGraph::of(model.document());
    let from: Vec<&str> = graph.ins("x").iter().map(|c| c.from.as_str()).collect();
    assert_eq!(from, ["y"], "only this binding's way went");
    assert!(graph.is_covered("x"));
    assert!(has_box(&model, "k"));
    undo(&mut model, &env, &mut record).unwrap();
    let graph = FlowGraph::of(model.document());
    let mut from: Vec<&str> = graph.ins("x").iter().map(|c| c.from.as_str()).collect();
    from.sort_unstable();
    assert_eq!(from, ["s6", "y"]);
}

/// The route the row names finds the box, by ids and by the names Search shows.
#[test]
fn a_row_finds_its_box_by_route_ids_or_names() {
    let env = env_with_targets();
    for path in [
        vec!["t".to_owned(), "b1".to_owned(), "b2".to_owned()],
        vec![
            "Tempo".to_owned(),
            "Map to vJoy".to_owned(),
            "Map to vJoy".to_owned(),
        ],
    ] {
        let mut model = fresh();
        let mut at = row(2, "map-to-vjoy", None);
        at.path = path;
        remove_binding(&mut model, &env, &at).unwrap();
        assert!(!has_box(&model, "b2"));
        assert!(has_box(&model, "b1"));
    }
}

/// 16 S27, 06 S200: a loop of connections ends the lookup (each box once). Fails on the old code:
/// the walk of a binding had no seen-set.
#[test]
fn a_looped_binding_is_found_and_edited_once() {
    let env = env_with_targets();
    let mut model = fresh();
    let at = row(3, "map-to-vjoy", Some("9"));
    let record = remove_binding(&mut model, &env, &at).unwrap();
    assert_eq!(record.kind, UndoKind::RemoveBinding);
    assert!(start_ids(&model, "3").is_empty());
}

#[test]
fn a_running_profile_and_a_library_row_are_refused() {
    let env = env_with_targets();
    let mut model = fresh();
    env.locked.set(true);
    let error = remove_binding(&mut model, &env, &row(1, "map-to-vjoy", Some("5"))).unwrap_err();
    assert_eq!(
        error.0,
        "The profile is running: stop it to change its bindings."
    );
    assert!(!model.has_unsaved_changes());
}

#[test]
fn a_row_whose_box_is_gone_says_so() {
    let env = env_with_targets();
    let mut model = fresh();
    let error = remove_binding(&mut model, &env, &row(1, "map-to-vjoy", Some("99")));
    // The one Map to vJoy of the binding is found by its tag, the target only prefers one.
    assert!(error.is_ok());
    let error = remove_binding(&mut model, &env, &row(1, "map-to-vjoy", Some("5"))).unwrap_err();
    assert!(
        error.0.ends_with("is no longer in the profile."),
        "{}",
        error.0
    );
}

#[test]
fn refusal_texts_are_python_s_byte_for_byte() {
    let env = TestEnv::new();
    let mut model = fresh();
    let at = RowRef {
        source: "library".into(),
        ..row(1, "map-to-vjoy", None)
    };
    let error = remove_binding(&mut model, &env, &at).unwrap_err();
    assert_eq!(
        error.0,
        "A Device Library setup can't be changed from Search."
    );
    let error = change_vjoy_target(&mut model, &env, &RowRef::default(), 1, "key", 1).unwrap_err();
    assert_eq!(
        error.0,
        "A vJoy output is an axis, a button or a hat, not 'key'."
    );
}

#[test]
fn a_change_of_target_writes_the_settings_of_the_new_type_and_undoes() {
    let env = env_with_targets();
    let mut model = fresh();
    let before = model.action("a1").cloned().unwrap();
    let mut record = change_vjoy_target(
        &mut model,
        &env,
        &row(1, "map-to-vjoy", Some("5")),
        2,
        "axis",
        4,
    )
    .unwrap();
    assert_eq!(record.kind, UndoKind::Target);
    let xml = model.xml_text();
    assert!(xml.contains("axis-mode") && xml.contains("axis-scaling"));
    undo(&mut model, &env, &mut record).unwrap();
    assert_eq!(model.action("a1").unwrap(), &before);
}

#[test]
fn a_replaced_box_forgets_the_settings_of_the_types_it_left() {
    let env = env_with_targets();
    let inverted = |m: &ProfileModel| {
        m.action("a1")
            .unwrap()
            .elements()
            .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("button-inverted"))
            .and_then(|p| p.child("value"))
            .and_then(Element::text)
    };
    for replace in [false, true] {
        let mut model = fresh();
        // a1 inverted, as the saved answer's box was: the button setting the round trip keeps.
        let inverted_a1 = vjoy(
            "a1",
            "button",
            5,
            "<property type=\"bool\"><name>button-inverted</name><value>True</value></property>",
        );
        model.add_action(crate::profile_xml::parse_element(&inverted_a1).unwrap());
        let at = row(1, "map-to-vjoy", Some("5"));
        change_vjoy_target(&mut model, &env, &at, 1, "axis", 2).unwrap();
        if replace {
            // Another object under the same id (a History restore, an import).
            let same = model.action("a1").unwrap().clone();
            model.add_action(same);
        }
        let mut again = at.clone();
        again.target_keys = Vec::new();
        change_vjoy_target(&mut model, &env, &again, 1, "button", 60).unwrap();
        let want = if replace { "False" } else { "True" };
        assert_eq!(inverted(&model).as_deref(), Some(want), "replace {replace}");
    }
}

/// 01 S208: Link... writes the picked path into the row's own Run Command (the one whose path is
/// the row's `file`, not the first of the input) and Undo puts the old text back.
#[test]
fn link_file_writes_the_path_into_the_right_action_and_undoes() {
    let prop = |name: &str, value: &str| {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    };
    let run = |id: &str, exe: &str| {
        format!(
            "<action id=\"{id}\" type=\"run-command\">{}{}</action>",
            prop("executable", exe),
            prop("arguments", "--quiet")
        )
    };
    let xml = format!(
        "<profile version=\"17\"><inputs>{}</inputs><settings><startup-mode>Default</startup-mode>\
<macro-default-delay>0.05</macro-default-delay></settings><library>{}{}</library>\
<modes><mode>Default</mode></modes></profile>",
        input(20, "r", &["a1", "a2"]),
        run("a1", "&lt;unlinked&gt;C:\\a.exe"),
        run("a2", "&lt;unlinked&gt;C:\\b.exe"),
    );
    let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    let env = TestEnv::new();
    let at = RowRef {
        action_tag: "run-command".into(),
        file: "<unlinked>C:\\b.exe".into(),
        ..row(20, "run-command", None)
    };
    let exe =
        |model: &ProfileModel, id: &str| property_value(model.action(id).unwrap(), "executable");
    let mut record = link_file(&mut model, &env, &at, "C:\\here\\b.exe").unwrap();
    assert_eq!(exe(&model, "a2").as_deref(), Some("C:\\here\\b.exe"));
    assert_eq!(exe(&model, "a1").as_deref(), Some("<unlinked>C:\\a.exe"));
    assert!(model.has_unsaved_changes());
    assert_eq!(env.notices.get(), 1);
    undo(&mut model, &env, &mut record).unwrap();
    assert_eq!(exe(&model, "a2").as_deref(), Some("<unlinked>C:\\b.exe"));
    // Nothing to link, and nothing else to link.
    let error = link_file(&mut model, &env, &at, " ").unwrap_err();
    assert_eq!(error.0, "Choose the file to link.");
    let other = RowRef {
        action_tag: "map-to-vjoy".into(),
        file: String::new(),
        ..at
    };
    assert!(link_file(&mut model, &env, &other, "C:\\x.exe").is_err());
}

/// An env that gives a device's names with padding and inner double spaces.
struct PaddedNames {
    alias: String,
    internal: Option<String>,
}

impl EditEnv for PaddedNames {
    fn editing_locked(&self) -> bool {
        false
    }
    fn targets(&self, _action: &Element) -> Vec<Target> {
        Vec::new()
    }
    fn input_label(&self, _input_type: InputType, _input_id: &InputId) -> String {
        String::new()
    }
    fn internal_name(&self, _uid: &str) -> Option<String> {
        self.internal.clone()
    }
    fn alias_name(&self, _uid: &str) -> String {
        self.alias.clone()
    }
}

/// 02 S151: `device_name` trims and squeezes inner spaces, for the user's name and for an
/// internal device's name alike. Fails on the old code: the internal name came back untouched
/// and the others were only trimmed at the ends ("My  Stick" kept its two spaces).
#[test]
fn device_name_squeezes_inner_spaces_under_the_naming_rule() {
    let alias = PaddedNames {
        alias: " My  Stick ".to_owned(),
        internal: None,
    };
    assert_eq!(device_name(STICK, None, &alias), "My Stick");
    let internal = PaddedNames {
        alias: String::new(),
        internal: Some("  Logical   device ".to_owned()),
    };
    assert_eq!(device_name(STICK, None, &internal), "Logical device");
}
