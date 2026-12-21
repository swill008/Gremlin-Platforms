// SPDX-License-Identifier: GPL-3.0-only

//! The editor drafts, copies, `change` rollback, save-time pruning, OSC refresh and script
//! editing of the profile model. Expected texts under `testdata/` were written by Python's
//! `Profile._xml_text` after the same steps (saved answers, kept by hand,
//! `uuid.uuid4` counting from 1 after the profile was loaded).

use std::sync::Mutex;

use super::*;
use crate::profile_xml::{parse_element, Mode, Node};

const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");
const DEVICES_MIXED: &str =
    include_str!("../../../../../test/golden_files/profile/devices_mixed.xml");
const OPS_IN: &str = include_str!("testdata/ops_in.xml");
const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Tests that read the global part of the edit count run one at a time.
pub(super) static GLOBAL_COUNT: Mutex<()> = Mutex::new(());

fn value_blank(action: &Element, name: &str) -> bool {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .is_none_or(|t| t.trim().is_empty())
}

/// The rules the scenario needs (the real ones are in the actions crate).
fn mini_rules() -> Arc<ActionRules> {
    let mut rules = ActionRules::new();
    rules.register("play-sound", "Play Sound", |a| {
        if value_blank(a, "filename") {
            vec!["Choose a sound file.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("text-to-speech", "Text to Speech", |a| {
        if value_blank(a, "text") {
            vec!["The text field is empty. Type some text.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("run-command", "Run Command", |a| {
        if value_blank(a, "executable") {
            vec!["Choose the program to run.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("dual-axis-deadzone", "Dual Axis Deadzone", |a| {
        let number = |name: &str| {
            a.elements()
                .filter(|e| e.tag == "property")
                .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
                .and_then(|p| p.child("value"))
                .and_then(Element::text)
                .and_then(|t| t.trim().parse::<f64>().ok())
                .unwrap_or(0.0)
        };
        if (number("outer-deadzone") - number("inner-deadzone")).abs() < 0.01 {
            vec!["Outer and inner deadzone are too close to each other.".to_owned()]
        } else {
            Vec::new()
        }
    });
    rules.register("reference", "Reference", |_| {
        vec!["Always invalid, use to insert an existing action into the profile.".to_owned()]
    });
    Arc::new(rules)
}

fn ctx() -> LoadContext {
    LoadContext {
        rules: Some(mini_rules()),
        ..LoadContext::default()
    }
}

fn ops() -> ProfileModel {
    let mut model = ProfileModel::load(OPS_IN, None, &ctx()).unwrap();
    python_ids(&mut model, 1);
    model
}

/// Ids as the Python run made them: `00000000-0000-4000-8000-<n>` from `first`.
fn python_ids(model: &mut ProfileModel, first: u64) {
    let mut n = first;
    model.set_id_source(move || {
        let id = format!("00000000-0000-4000-8000-{n:012}");
        n += 1;
        id
    });
}

fn fid(n: u32) -> String {
    format!("aaaaaaaa-0000-4000-8000-{n:012}")
}

fn button(n: i64) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, "Default")
}

fn same_text(name: &str, got: &str, want: &str) {
    if got == want {
        return;
    }
    let at = got
        .lines()
        .zip(want.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| got.lines().count().min(want.lines().count()));
    panic!(
        "{name}: line {} differs\n got: {:?}\nwant: {:?}",
        at + 1,
        got.lines().nth(at),
        want.lines().nth(at)
    );
}

fn set_label(model: &mut ProfileModel, id: &str, text: &str) {
    model
        .edit_action(id, |action| {
            for node in &mut action.children {
                let Node::Element(p) = node else { continue };
                let named =
                    p.child("name").and_then(Element::text).as_deref() == Some("action-label");
                if p.tag == "property" && named {
                    for inner in &mut p.children {
                        if let Node::Element(value) = inner {
                            if value.tag == "value" {
                                value.set_text(text);
                            }
                        }
                    }
                }
            }
        })
        .unwrap();
}

fn root_of(model: &ProfileModel, key: &InputKey, index: usize) -> String {
    model.input(key).unwrap().bindings[index]
        .root_action
        .clone()
}

fn first_child(model: &ProfileModel, root: &str) -> String {
    model.container(root, "actions").unwrap()[0].clone()
}

// ---- save-time clean-up (Library.to_xml, unfinished_actions, prune_for_save) -------------

#[test]
fn unfinished_actions_are_left_out_of_the_text_but_stay_in_the_profile() {
    // test_library_invalid_children.py::test_library_check_does_not_drop_unfinished_actions
    // and Library.to_xml: an invalid action isn't written, the open profile is untouched.
    let model = ops();
    same_text(
        "ops_filter",
        &model.xml_text(),
        include_str!("testdata/ops_filter.xml"),
    );
    assert_eq!(model.container(&fid(6), "actions").unwrap().len(), 2);
    assert!(model.action(&fid(3)).is_some());
    assert!(model.action(&fid(15)).is_some());
}

#[test]
fn unfinished_actions_name_their_first_error() {
    // test_data_safety.py::test_unfinished_actions_are_named_with_their_first_error: only
    // what an input uses is listed (the unused 15 is not), in the library's order.
    let model = ops();
    let want = include_str!("testdata/ops_unfinished.txt");
    assert_eq!(model.unfinished_actions().join("\n"), want);
    assert_eq!(
        model.unfinished_actions(),
        [
            "Play Sound: Choose a sound file.",
            "Text to Speech: The text field is empty. Type some text.",
            "Run Command: Choose the program to run.",
        ]
    );
}

#[test]
fn a_save_prunes_unfinished_actions_like_python() {
    let mut model = ops();
    model.prune_for_save();
    same_text(
        "ops_pruned",
        &model.xml_text(),
        include_str!("testdata/ops_pruned.xml"),
    );
    // The unfinished actions themselves stay for Undo.
    assert!(model.action(&fid(3)).is_some());
    assert_eq!(model.container(&fid(6), "actions").unwrap().len(), 0);

    let mut model = ops();
    let saved = model
        .save(Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    same_text(
        "saved",
        &saved.text,
        include_str!("testdata/ops_pruned.xml"),
    );
    assert!(!model.has_unsaved_changes());
}

#[test]
fn a_save_without_prune_leaves_the_actions_in_the_containers() {
    let mut model = ops();
    model
        .save_with(Path::new("p.xml"), false, |_| None, |_, _| Ok(()))
        .unwrap();
    assert_eq!(model.container(&fid(6), "actions").unwrap().len(), 2);
}

/// test_library_invalid_children.py::test_library_save_removes_every_invalid_child: removing
/// the early one first used to crash on a position that no longer existed.
#[test]
fn dropping_invalid_children_removes_every_one() {
    let mut model = ProfileModel::new();
    model.set_rules(Some(mini_rules()));
    let root = model.create_root();
    let mut ids = Vec::new();
    for i in 0..13 {
        let id = format!("bbbbbbbb-0000-4000-8000-{i:012}");
        let filename = if i == 0 || i == 12 { "" } else { "x.wav" };
        model.add_action(
            parse_element(&format!(
                "<action id=\"{id}\" type=\"play-sound\"><property type=\"string\"><name>filename</name><value>{filename}</value></property></action>"
            ))
            .unwrap(),
        );
        model.insert_action(&root, "actions", None, &id).unwrap();
        ids.push(id);
    }
    model.drop_invalid_actions();
    assert_eq!(model.container(&root, "actions").unwrap(), ids[1..12]);
}

#[test]
fn a_child_missing_from_the_library_goes_at_a_save() {
    let mut model = ProfileModel::new();
    let root = model.create_root();
    model.add_action(
        parse_element(&format!(
            "<action id=\"{}\" type=\"description\"/>",
            fid(40)
        ))
        .unwrap(),
    );
    model
        .insert_action(&root, "actions", None, &fid(40))
        .unwrap();
    model
        .edit_action(&root, |r| {
            if let Some(c) = actions::container_mut(r, "actions") {
                c.children
                    .push(Node::Element(Element::with_text("action-id", &fid(41))));
            }
        })
        .unwrap();
    model.drop_invalid_actions();
    assert_eq!(model.container(&root, "actions").unwrap(), [fid(40)]);
}

// ---- drafts (test_pane_draft.py) --------------------------------------------------------

#[test]
fn drafts_follow_python() {
    let mut model = ops();
    let item4 = button(4);

    // OK writes an edit of a shared action back for every input using it (decision A1).
    let d = model
        .open_draft(Some(&item4), Some(0), None, false)
        .unwrap();
    let root_copy = model.draft(d).unwrap().item().bindings[0]
        .root_action
        .clone();
    assert_ne!(root_copy, fid(9));
    assert_eq!(model.draft(d).unwrap().index(), Some(0));
    let shared_copy = first_child(&model, &root_copy);
    assert_eq!(
        model.draft(d).unwrap().original_of(&shared_copy),
        Some(fid(10).as_str())
    );
    set_label(&mut model, &shared_copy, "edited shared");
    // Nothing reaches the input until OK.
    assert_eq!(first_child(&model, &fid(9)), fid(10));
    assert!(model.action(&fid(10)).is_some());
    assert_eq!(model.commit(d, &item4, CommitAt::Own).unwrap(), 0);
    same_text(
        "drafts_commit",
        &model.xml_text(),
        include_str!("testdata/drafts_commit.xml"),
    );
    assert!(model.drafts().is_empty());

    // Cancel leaves everything.
    let d = model
        .open_draft(Some(&item4), Some(0), None, false)
        .unwrap();
    let root_copy = model.draft(d).unwrap().item().bindings[0]
        .root_action
        .clone();
    let copy = first_child(&model, &root_copy);
    set_label(&mut model, &copy, "never");
    model.discard(Some(d));
    same_text(
        "drafts_discard",
        &model.xml_text(),
        include_str!("testdata/drafts_discard.xml"),
    );
    // What the pane made went with it.
    assert!(model.action(&root_copy).is_none());
    assert!(model.action(&copy).is_none());

    // test_pane_draft.py: a blank draft is a new binding, written at the end.
    let d = model.open_draft(Some(&item4), None, None, true).unwrap();
    let root_copy = model.draft(d).unwrap().item().bindings[0]
        .root_action
        .clone();
    set_label(&mut model, &root_copy, "second");
    let index = model.commit(d, &item4, CommitAt::Own).unwrap();
    assert_eq!(
        index.to_string(),
        include_str!("testdata/drafts_blank_index.txt")
    );
    same_text(
        "drafts_blank",
        &model.xml_text(),
        include_str!("testdata/drafts_blank.xml"),
    );

    // The whole input, a new binding added in the pane.
    let item5 = button(5);
    let d = model.open_draft(Some(&item5), None, None, false).unwrap();
    assert!(model.draft(d).unwrap().whole());
    model.draft_add_binding(d).unwrap();
    let first = model.draft(d).unwrap().item().bindings[0]
        .root_action
        .clone();
    set_label(&mut model, &first, "top");
    model.commit(d, &item5, CommitAt::Own).unwrap();
    same_text(
        "drafts_whole",
        &model.xml_text(),
        include_str!("testdata/drafts_whole.xml"),
    );

    // A pane for an input that has nothing yet, written to the new input.
    let new_key = button(20);
    let d = model.open_draft(None, None, Some(&new_key), false).unwrap();
    assert!(!model.draft(d).unwrap().whole());
    assert!(model.input(&new_key).is_none());
    model.get_or_create_input(&new_key);
    model.commit(d, &new_key, CommitAt::Own).unwrap();
    same_text(
        "drafts_new_input",
        &model.xml_text(),
        include_str!("testdata/drafts_new_input.xml"),
    );

    // The input changed under an open pane: OK is refused and writes nothing (05 Q8).
    let d = model
        .open_draft(Some(&item5), Some(0), None, false)
        .unwrap();
    let root5 = root_of(&model, &item5, 0);
    set_label(&mut model, &root5, "changed under it");
    let before = model.xml_text();
    let error = model.commit(d, &item5, CommitAt::Own).unwrap_err();
    assert!(is_draft_outdated(&error), "{error}");
    assert_eq!(model.xml_text(), before);
    same_text(
        "drafts_outdated",
        &before,
        include_str!("testdata/drafts_outdated.xml"),
    );
    model.discard(Some(d));
    // A closed pane can't be committed.
    assert!(model.commit(d, &item5, CommitAt::Own).is_err());
}

#[test]
fn a_draft_holds_its_actions_against_release() {
    let mut model = ops();
    let item5 = button(5);
    let d = model
        .open_draft(Some(&item5), Some(0), None, false)
        .unwrap();
    let copy_root = model.draft(d).unwrap().item().bindings[0]
        .root_action
        .clone();
    // Not users, but not removed under the pane: release leaves them.
    assert!(!model.in_use().contains(&copy_root));
    model.release(std::slice::from_ref(&copy_root));
    assert!(model.action(&copy_root).is_some());
    assert!(model.draft_held().contains(&copy_root));
    // Written to a file they stay out: the text is the same as without the pane.
    assert_eq!(model.xml_text(), ops().xml_text());
    model.discard(Some(d));
    assert!(model.action(&copy_root).is_none());
}

#[test]
fn shared_actions_are_seen_from_the_pane() {
    let mut model = ops();
    let item4 = button(4);
    let item5 = button(5);
    // The shared action is used by the inputs 4 and 5.
    assert_eq!(model.users_of(&fid(10)), [item4.clone(), item5.clone()]);
    assert_eq!(
        model.shared_with(&fid(10), Some(&ItemRef::Input(item4.clone()))),
        std::slice::from_ref(&item5)
    );
    assert!(model.used_elsewhere(&fid(10), Some(&ItemRef::Input(item4.clone()))));
    assert!(!model.used_elsewhere(&fid(13), Some(&ItemRef::Input(item5.clone()))));
    // In a pane the copy counts as its original; the pane's own input doesn't count.
    let d = model
        .open_draft(Some(&item4), Some(0), None, false)
        .unwrap();
    let root_copy = model.draft(d).unwrap().item().bindings[0]
        .root_action
        .clone();
    let copy = first_child(&model, &root_copy);
    assert_eq!(
        model.shared_with(&copy, Some(&ItemRef::Draft(d))),
        std::slice::from_ref(&item5)
    );
    // An action the pane made itself isn't shared.
    let own = model.create_root();
    assert!(model.shared_with(&own, Some(&ItemRef::Draft(d))).is_empty());
}

#[test]
fn adopting_copies_live_actions_into_a_pane() {
    let mut model = ops();
    let item4 = button(4);
    let d = model
        .open_draft(Some(&item4), Some(0), None, false)
        .unwrap();
    // A live action (an input uses it) comes in as a copy until OK (decision A4).
    let picked = model.adopt(Some(d), &fid(13));
    assert_ne!(picked, fid(13));
    assert_eq!(
        model.draft(d).unwrap().original_of(&picked),
        Some(fid(13).as_str())
    );
    // Again: the same copy; the copy itself comes back as it is.
    assert_eq!(model.adopt(Some(d), &fid(13)), picked);
    assert_eq!(model.adopt(Some(d), &picked), picked);
    // A new action (nothing uses it) comes back as it is, and so does any action with no pane.
    let new = model.create_root();
    assert_eq!(model.adopt(Some(d), &new), new);
    assert_eq!(model.adopt(None, &fid(13)), fid(13));
}

#[test]
fn drafts_stay_current_through_a_mode_rename() {
    // Library.keeping_drafts_current: a Change Mode target follows a rename in the pane's
    // copy too, so OK isn't refused.
    let text = OPS_IN.replace(
        "<modes><mode>Default</mode></modes>",
        "<modes><mode>Default</mode><mode>Combat</mode></modes>",
    );
    let text = text.replace(
        &format!("<action-id>{}</action-id></actions>", fid(5)),
        &format!(
            "<action-id>{}</action-id><action-id>{}</action-id></actions>",
            fid(5),
            fid(50)
        ),
    );
    let change = format!(
        "<action id=\"{}\" type=\"change-mode\"><property type=\"string\"><name>change-type</name><value>Switch</value></property><target-mode><property type=\"string\"><name>name</name><value>Combat</value></property></target-mode><property type=\"string\"><name>action-label</name><value/></property><property type=\"activation-mode\"><name>activation-mode</name><value>press</value></property></action>",
        fid(50)
    );
    let text = text.replace("</library>", &format!("{change}</library>"));
    let mut model = ProfileModel::load(&text, None, &ctx()).unwrap();
    let item1 = button(1);
    let d = model
        .open_draft(Some(&item1), Some(0), None, false)
        .unwrap();
    model.rename_mode("Combat", "Fight").unwrap();
    assert_eq!(model.commit(d, &item1, CommitAt::Own).unwrap(), 0);
    assert!(model.xml_text().contains("<value>Fight</value>"));
    assert!(!model.xml_text().contains("Combat"));
}

// ---- copies ------------------------------------------------------------------------------

#[test]
fn duplicate_copies_everything_inside_under_new_ids() {
    let mut model = ops();
    let dup = model.duplicate(&fid(12)).unwrap();
    model
        .insert_action(&fid(14), "actions", None, &dup)
        .unwrap();
    same_text(
        "drafts_duplicate",
        &model.xml_text(),
        include_str!("testdata/drafts_duplicate.xml"),
    );
    // Editing the copy never changes the original.
    let inner = first_chain_child(&model, &dup);
    let original = first_chain_child(&model, &fid(12));
    assert_ne!(inner, original);
    set_label(&mut model, &inner, "copy only");
    assert!(actions::et_tostring(model.action(&inner).unwrap()).contains("copy only"));
    assert!(!actions::et_tostring(model.action(&original).unwrap()).contains("copy only"));
    assert!(model.duplicate("not an action").is_none());
}

fn first_chain_child(model: &ProfileModel, id: &str) -> String {
    model.container(id, "chain-0").unwrap()[0].clone()
}

#[test]
fn a_reference_is_copied_with_its_label_and_one_new_id() {
    // action_plugins/reference/__init__.py: copy_unfinished draws one id (a writable action
    // draws two: the map's and the new object's).
    let mut model = ProfileModel::new();
    let text = format!(
        "<action id=\"{}\" type=\"reference\"><property type=\"string\"><name>action-label</name><value>pick me</value></property><property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property></action>",
        fid(60)
    );
    model.add_action(parse_element(&text).unwrap());
    python_ids(&mut model, 1);
    let copy = model.duplicate(&fid(60)).unwrap();
    assert_eq!(copy, "00000000-0000-4000-8000-000000000001");
    let element = model.action(&copy).unwrap();
    assert_eq!(element.attribute("type"), Some("reference"));
    assert!(actions::et_tostring(element).contains("pick me"));
    // The next draw is the 2nd id: nothing else was drawn.
    assert_eq!(model.create_root(), "00000000-0000-4000-8000-000000000002");
}

#[test]
fn copies_of_a_shared_child_are_one_copy() {
    let mut model = ProfileModel::new();
    for (id, kids) in [(70u32, vec![71u32, 71]), (71, vec![])] {
        let ids: String = kids
            .iter()
            .map(|k| format!("<action-id>{}</action-id>", fid(*k)))
            .collect();
        model.add_action(
            parse_element(&format!(
                "<action id=\"{}\" type=\"root\"><actions>{ids}</actions></action>",
                fid(id)
            ))
            .unwrap(),
        );
    }
    let copy = model.duplicate(&fid(70)).unwrap();
    let kids = model.container(&copy, "actions").unwrap();
    assert_eq!(kids.len(), 2);
    assert_eq!(kids[0], kids[1]);
    assert_ne!(kids[0], fid(71));
}

#[test]
fn put_back_returns_released_actions_to_their_places() {
    let mut model = ops();
    let order: Vec<String> = model
        .entries()
        .iter()
        .map(|a| a.attribute("id").unwrap().to_owned())
        .collect();
    let before = model.entries();
    let released: Vec<Element> = before
        .iter()
        .filter(|a| {
            a.attribute("id") == Some(fid(10).as_str())
                || a.attribute("id") == Some(fid(13).as_str())
        })
        .cloned()
        .collect();
    model.delete_action(&fid(10));
    model.delete_action(&fid(13));
    model
        .add_action(parse_element(&format!("<action id=\"{}\" type=\"root\"/>", fid(90))).unwrap());
    model.put_back(&released, &order);
    let now: Vec<String> = model
        .library()
        .iter()
        .map(|a| a.attribute("id").unwrap().to_owned())
        .collect();
    let mut want = order;
    want.push(fid(90));
    assert_eq!(now, want);
}

// ---- pick lists --------------------------------------------------------------------------

#[test]
fn pick_lists_follow_python() {
    let mut model = ops();
    let item = button(5);
    let d = model.open_draft(Some(&item), Some(0), None, false).unwrap();
    let is_vjoy = |a: &Element| a.attribute("type") == Some("map-to-vjoy");
    let join = |ids: Vec<String>| ids.join(",");
    let got = [
        format!(
            "item={}",
            join(model.pick_list(is_vjoy, None, Some(&ItemRef::Input(item.clone()))))
        ),
        format!(
            "draft={}",
            join(model.pick_list(is_vjoy, None, Some(&ItemRef::Draft(d))))
        ),
        format!(
            "all={}",
            join(model.pick_list(|_| true, None, Some(&ItemRef::Draft(d))))
        ),
        format!("none={}", join(model.pick_list(is_vjoy, None, None))),
    ]
    .join("\n");
    same_text(
        "picklist",
        &got,
        include_str!("testdata/drafts_picklist.txt"),
    );
    let map: Vec<String> = {
        let draft = model.draft(d).unwrap();
        let mut pairs: Vec<(String, String)> = model
            .library()
            .iter()
            .filter_map(|a| a.attribute("id"))
            .filter_map(|c| draft.original_of(c).map(|o| (c.to_owned(), o.to_owned())))
            .collect();
        pairs.sort();
        pairs.into_iter().map(|(c, o)| format!("{c}={o}")).collect()
    };
    same_text(
        "picklist map",
        &map.join("\n"),
        include_str!("testdata/drafts_picklist_map.txt"),
    );
    // The current action is offered first, even when no input uses it; then those in use.
    let current = model.pick_list(
        |a| a.attribute("type") == Some("text-to-speech"),
        Some(&fid(15)),
        None,
    );
    assert_eq!(current, [fid(15), fid(7)]);
}

// ---- Library.change ----------------------------------------------------------------------

#[test]
fn a_failed_change_puts_everything_back() {
    // Library.change: the library, inputs and their bindings, the modes and the device list.
    let mut model = ops();
    model.remember_device(STICK, "Stick");
    let before = model.xml_text();
    let library = model.entries();
    let result: Result<()> = model.change(|m| {
        m.add_binding(&button(30));
        m.add_binding(&button(1));
        m.add_mode("Extra")?;
        m.remember_device("33333333-3333-4333-8333-333333333333", "Other");
        m.release(&[fid(1)]);
        m.drop_inputs(STICK, &[button(2)]);
        let _ = m.open_draft(Some(&button(4)), Some(0), None, false)?;
        Err(profile_error("undo"))
    });
    assert_eq!(result.unwrap_err().to_string(), "undo");
    assert_eq!(model.xml_text(), before);
    assert_eq!(model.entries(), library);
    assert!(model.drafts().is_empty());
    assert!(model.input(&button(30)).is_none());
    assert!(!model.mode_exists("Extra"));
}

#[test]
fn a_failed_change_keeps_an_action_edited_in_place() {
    // Library.change keeps the dict's objects: an action edited in place keeps the edit,
    // a deleted action and one replaced by another object come back as they were.
    let mut model = ops();
    let thirteen = model.action(&fid(13)).unwrap().clone();
    let five = model.action(&fid(5)).unwrap().clone();
    let result: Result<()> = model.change(|m| {
        set_label(m, &fid(10), "edited in place");
        m.add_action(
            parse_element(&format!("<action id=\"{}\" type=\"root\"/>", fid(13))).unwrap(),
        );
        m.delete_action(&fid(5));
        Err(profile_error("undo"))
    });
    assert!(result.is_err());
    assert!(actions::et_tostring(model.action(&fid(10)).unwrap()).contains("edited in place"));
    assert_eq!(model.action(&fid(13)), Some(&thirteen));
    assert_eq!(model.action(&fid(5)), Some(&five));
    let ids: Vec<&str> = model
        .library()
        .iter()
        .filter_map(|a| a.attribute("id"))
        .collect();
    assert_eq!(ids.iter().position(|i| *i == fid(5)), Some(4));
}

#[test]
fn a_change_that_works_is_kept() {
    let mut model = ops();
    let added = model
        .change(|m| {
            m.add_mode("Extra")?;
            Ok(m.add_binding(&button(30)))
        })
        .unwrap();
    assert!(model.action(&added).is_some());
    assert!(model.mode_exists("Extra"));
}

#[test]
fn a_panic_in_a_change_also_puts_everything_back() {
    // Python catches BaseException.
    let mut model = ops();
    let before = model.xml_text();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = model.change(|m| -> Result<()> {
            m.add_binding(&button(30));
            panic!("stop");
        });
    }));
    assert!(caught.is_err());
    assert_eq!(model.xml_text(), before);
}

#[test]
fn change_guards_put_back_what_the_model_doesnt_hold() {
    // test_osc_profile.py::test_library_change_rollback_restores_osc_rows: OSC's and the
    // Logical Device's rows come back with the profile.
    let rows = Arc::new(Mutex::new(vec!["/keep".to_owned()]));
    let mut model = ops();
    let held = Arc::clone(&rows);
    model.add_change_guard(move || {
        let saved = held.lock().unwrap().clone();
        let held = Arc::clone(&held);
        Box::new(move || *held.lock().unwrap() = saved)
    });
    let gone: Result<()> = model.change(|_| {
        rows.lock().unwrap().push("/gone".to_owned());
        Err(profile_error("undo"))
    });
    assert!(gone.is_err());
    assert_eq!(*rows.lock().unwrap(), ["/keep"]);
    model
        .change(|_| {
            rows.lock().unwrap().push("/kept".to_owned());
            Ok(())
        })
        .unwrap();
    assert_eq!(*rows.lock().unwrap(), ["/keep", "/kept"]);
}

// ---- the edit count ----------------------------------------------------------------------

#[test]
fn edits_outside_the_profile_move_its_count_too() {
    // Python's count is global: the Logical Device's and OSC's edits (logical_device.py:63)
    // reach the open profile's "*" check and recovery tick.
    let _lock = GLOBAL_COUNT.lock().unwrap_or_else(|e| e.into_inner());
    let mut model = ops();
    assert!(!model.looks_unsaved());
    model.doc.modes.push(Mode {
        name: "Sneaky".into(),
        parent: None,
    });
    assert!(!model.looks_unsaved(), "no edit noted: the cached answer");
    let before = model.edit_count();
    note_outside_edit();
    assert_eq!(model.edit_count(), before + 1);
    assert!(
        model.looks_unsaved(),
        "an outside edit asks the question again"
    );
}

// ---- vJoy outputs used -------------------------------------------------------------------

#[test]
fn vjoy_outputs_used_follow_python() {
    // test_usages.py / test_new_action_defaults.py: Map to vJoy inside others count, per mode.
    let model = ProfileModel::load(ACTIONS_ALL, None, &LoadContext::default()).unwrap();
    let want = include_str!("testdata/vjoy_used.txt");
    let got: Vec<String> = ["Default", "Combat", "Landing", "Nope"]
        .iter()
        .map(|mode| {
            let used: Vec<String> = model
                .vjoy_outputs_used(mode)
                .iter()
                .map(|u| format!("{}/{}/{}", u.vjoy_id, u.input_type.name(), u.input_id))
                .collect();
            format!("{mode}: {}", used.join(","))
        })
        .collect();
    same_text("vjoy_used", &got.join("\n"), want);
    assert!(want.contains("1/button/12"), "the scenario uses something");
}

// ---- OSC ---------------------------------------------------------------------------------

const OSC_UID: &str = "osc-uid-1";

fn osc_profile(uid: Option<&str>, number: i64) -> String {
    let uid_node = uid.map_or(String::new(), |u| format!("<osc-uid>{u}</osc-uid>"));
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs><input><device-id>{}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{number}</input-id>{uid_node}<action-configuration><root-action>{}</root-action><behavior>button</behavior></action-configuration></input></inputs><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings><library><action id=\"{}\" type=\"root\"><actions/></action></library><modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        crate::modules::UUID_OSC,
        fid(1),
        fid(1)
    )
}

/// OSC's rows as `resolve_osc_reference` sees them: (uid, kind, number).
fn osc_rows(rows: Arc<Mutex<Vec<(String, InputType, i64)>>>) -> OscLookup {
    OscLookup::new(move |uid, kind, number| {
        let rows = rows.lock().unwrap();
        if let Some(uid) = uid.filter(|u| !u.is_empty()) {
            let ident = rows.iter().find(|r| r.0 == uid).map(|r| (r.1, r.2));
            return (ident, Some(uid.to_owned()));
        }
        let (Some(kind), Some(number)) = (kind, number) else {
            return (None, None);
        };
        match rows.iter().find(|r| r.1 == kind && r.2 == number) {
            Some(r) => (Some((r.1, r.2)), Some(r.0.clone())),
            None => (None, None),
        }
    })
}

#[test]
fn osc_inputs_follow_their_uid_and_missing_ones_are_kept() {
    // test_osc_profile.py::test_binding_on_deleted_input_never_fires_on_its_number
    let rows = Arc::new(Mutex::new(vec![(
        OSC_UID.to_owned(),
        InputType::JoystickButton,
        3,
    )]));
    let ctx = LoadContext {
        osc: Some(osc_rows(Arc::clone(&rows))),
        ..LoadContext::default()
    };
    // Saved with an old number: the uid's current number is taken on load.
    let mut model = ProfileModel::load(&osc_profile(Some(OSC_UID), 9), None, &ctx).unwrap();
    let key = InputKey::new(
        crate::modules::UUID_OSC,
        InputType::JoystickButton,
        3,
        "Default",
    );
    let input = model.input(&key).unwrap();
    assert_eq!(input.osc_uid.as_deref(), Some(OSC_UID));
    assert!(!model.is_osc_missing(&key));
    assert!(model.load_warnings().is_empty());

    // Deleted; a new input takes the same number: the binding stays on its uid (missing)
    // and is kept in the file.
    *rows.lock().unwrap() = vec![("osc-uid-2".to_owned(), InputType::JoystickButton, 3)];
    model.refresh_osc_items();
    assert!(model.is_osc_missing(&key));
    assert_eq!(model.input(&key).unwrap().osc_uid.as_deref(), Some(OSC_UID));
    assert!(model.xml_text().contains("<osc-uid>osc-uid-1</osc-uid>"));

    // The row comes back under another number: the input follows.
    *rows.lock().unwrap() = vec![(OSC_UID.to_owned(), InputType::JoystickButton, 7)];
    let before = model.edit_count();
    model.refresh_osc_items();
    assert!(model.edit_count() > before);
    let moved = InputKey::new(
        crate::modules::UUID_OSC,
        InputType::JoystickButton,
        7,
        "Default",
    );
    assert!(model.input(&moved).is_some());
    assert!(!model.is_osc_missing(&moved));
}

#[test]
fn a_missing_osc_input_is_named_in_the_load_warning() {
    // Profile._warn_missing_osc
    let rows = Arc::new(Mutex::new(Vec::new()));
    let ctx = LoadContext {
        osc: Some(osc_rows(rows)),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&osc_profile(Some(OSC_UID), 3), None, &ctx).unwrap();
    assert_eq!(
        model.load_warnings(),
        ["1 binding in this profile is on OSC inputs that no longer exist; they are kept but do nothing."]
    );
}

#[test]
fn an_osc_input_without_a_uid_gets_one_at_a_save() {
    // InputItem.to_xml: the uid is looked up by type and number when the input has none.
    let rows = Arc::new(Mutex::new(vec![(
        OSC_UID.to_owned(),
        InputType::JoystickButton,
        3,
    )]));
    let ctx = LoadContext {
        osc: Some(osc_rows(rows)),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&osc_profile(None, 3), None, &ctx).unwrap();
    assert!(model.xml_text().contains("<osc-uid>osc-uid-1</osc-uid>"));
}

// ---- scripts -----------------------------------------------------------------------------

fn scripts_ctx() -> LoadContext {
    LoadContext {
        scripts_dir: Some(r"C:\GremlinTest\scripts".to_owned()),
        ..LoadContext::default()
    }
}

#[test]
fn a_script_in_the_scripts_folder_is_saved_relative_through_the_load_context() {
    // 04 S86 / D-04-S86-RELATIVE: the profile the window edits gets the folder from the
    // LoadContext of its load (File > New: `new_in`), not from a later setter.
    let mut loaded = ProfileModel::load(DEVICES_MIXED, None, &scripts_ctx()).unwrap();
    let mut fresh = ProfileModel::new_in(&scripts_ctx());
    for model in [&mut loaded, &mut fresh] {
        model
            .add_script(r"C:\GremlinTest\scripts\example.py", Vec::new())
            .unwrap();
        model
            .add_script(r"C:\Elsewhere\outside.py", Vec::new())
            .unwrap();
        let xml = model.xml_text();
        assert!(xml.contains("<value>example.py</value>"), "{xml}");
        assert!(
            xml.contains(r"<value>C:\Elsewhere\outside.py</value>"),
            "{xml}"
        );
        assert!(!xml.contains(r"GremlinTest\scripts\example.py"), "{xml}");
    }
}

#[test]
fn scripts_follow_python() {
    // ScriptManager: add (named "Instance n"), order by (path, name), rename, remove.
    let mut model = ProfileModel::load(DEVICES_MIXED, None, &scripts_ctx()).unwrap();
    python_ids(&mut model, 1);
    for path in [
        r"C:\Scripts\golden_a.py",
        r"C:\Scripts\aaa.py",
        r"C:\Scripts\aaa.py",
        "inside.py",
    ] {
        model.add_script(path, Vec::new()).unwrap();
    }
    same_text(
        "scripts_1",
        &model.xml_text(),
        include_str!("testdata/scripts_1.xml"),
    );
    model
        .rename_script(r"C:\Scripts\aaa.py", "Instance 2", "Zed")
        .unwrap();
    // A name the file already has: nothing happens (as in Python).
    model
        .rename_script(r"C:\Scripts\aaa.py", "Instance 1", "Zed")
        .unwrap();
    let removed = model
        .remove_script(r"C:\Scripts\golden_a.py", "Instance 2")
        .unwrap();
    assert!(!removed.is_empty());
    assert_eq!(
        model
            .script_position(r"C:\Scripts\aaa.py", "Zed")
            .unwrap()
            .to_string(),
        include_str!("testdata/scripts_index.txt")
    );
    same_text(
        "scripts_2",
        &model.xml_text(),
        include_str!("testdata/scripts_2.xml"),
    );
    assert!(model.script_position(r"C:\Scripts\gone.py", "x").is_err());
    assert!(model
        .rename_script(r"C:\Scripts\gone.py", "x", "y")
        .is_err());
    assert!(model.remove_script(r"C:\Scripts\gone.py", "x").is_none());
}

#[test]
fn script_settings_are_set_and_counted_as_an_edit() {
    let mut model = ProfileModel::new_in(&scripts_ctx());
    model.add_script("inside.py", Vec::new()).unwrap();
    let variable = parse_element(
        "<variable type=\"bool\"><property type=\"string\"><name>name</name><value>flag</value></property><property type=\"bool\"><name>value</name><value>True</value></property></variable>",
    )
    .unwrap();
    model.mark_clean();
    let before = model.edit_count();
    model
        .set_script_variables(
            r"C:\GremlinTest\scripts\inside.py",
            "Instance 1",
            vec![variable],
        )
        .unwrap();
    assert!(model.edit_count() > before);
    assert!(model.has_unsaved_changes());
    assert!(model.xml_text().contains("<value>flag</value>"));
    let scripts = model.scripts();
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].path, r"C:\GremlinTest\scripts\inside.py");
    assert_eq!(scripts[0].name, "Instance 1");
}

#[test]
fn an_unfinished_action_is_left_out_but_what_it_holds_is_written() {
    // Library.to_xml leaves the unfinished action out; the valid actions inside it are still
    // used by an input, so they are written. A save prunes it from its parent, and they go.
    const INPUT: &str = include_str!("testdata/orphan_in.xml");
    let mut model = ProfileModel::load(INPUT, None, &ctx()).unwrap();
    same_text(
        "orphan_filter",
        &model.xml_text(),
        include_str!("testdata/orphan_filter.xml"),
    );
    assert!(model.xml_text().contains("kept one"));
    assert!(!model.xml_text().contains("dual-axis-deadzone"));
    model.prune_for_save();
    same_text(
        "orphan_pruned",
        &model.xml_text(),
        include_str!("testdata/orphan_pruned.xml"),
    );
    assert!(!model.xml_text().contains("kept one"));
}

#[test]
fn a_draft_behaviour_change_follows_python() {
    // InputItemBindingModel._set_behavior on a pane's copy: a new virtual button, the root
    // emptied, and OK writes it.
    let mut model = ProfileModel::load(ACTIONS_ALL, None, &LoadContext::default()).unwrap();
    python_ids(&mut model, 1);
    let axis = InputKey::new(STICK, InputType::JoystickAxis, 1, "Default");
    let d = model.open_draft(Some(&axis), Some(0), None, false).unwrap();
    model
        .draft_set_behavior(d, 0, InputType::JoystickButton)
        .unwrap();
    // The same behaviour again changes nothing; a binding that isn't there is refused.
    model
        .draft_set_behavior(d, 0, InputType::JoystickButton)
        .unwrap();
    assert!(model
        .draft_set_behavior(d, 5, InputType::JoystickButton)
        .is_err());
    model.commit(d, &axis, CommitAt::Own).unwrap();
    same_text(
        "drafts_behavior",
        &model.xml_text(),
        include_str!("testdata/drafts_behavior.xml"),
    );
}

#[test]
fn a_snapshot_keeping_empty_is_none_only_for_an_input_that_is_not_there() {
    // `Library.snapshot(item, keep_empty=True)` (the pages' Undo steps, KBD-REDO-LAST-ACTION).
    let mut model = ops();
    let held = button(1);
    let snap = model.input_snapshot_keeping_empty(&held).unwrap();
    assert!(!snap.actions.is_empty());
    assert_eq!(model.input_snapshot(&held), Some(snap));
    let empty = button(9);
    model.get_or_create_input(&empty);
    assert!(model.input_snapshot(&empty).is_none());
    let kept = model.input_snapshot_keeping_empty(&empty).unwrap();
    assert!(kept.actions.is_empty());
    assert!(kept.input.contains("<input-id>9</input-id>"));
    assert!(model.input_snapshot_keeping_empty(&button(77)).is_none());
    // Putting it back keeps the input; putting back "none" takes it out.
    model.put_input(&empty, Some(&kept), false).unwrap();
    assert!(model.input(&empty).is_some());
    model.put_input(&empty, None, false).unwrap();
    assert!(model.input(&empty).is_none());
}

#[test]
fn a_draft_tells_its_fingerprint_and_follows_a_renamed_mode() {
    let mut model = ops();
    let key = button(1);
    let d = model.open_draft(Some(&key), None, None, false).unwrap();
    let fingerprint = model.draft_fingerprint(d).unwrap();
    assert!(fingerprint.contains("map-to-vjoy"));
    assert_eq!(model.draft(d).unwrap().item().mode, "Default");
    model.draft_set_mode(d, "Main");
    assert_eq!(model.draft(d).unwrap().item().mode, "Main");
    assert_eq!(model.draft_fingerprint(d).unwrap(), fingerprint);
    model.discard(Some(d));
    assert!(model.draft_fingerprint(d).is_none());
    model.draft_set_mode(d, "Other");
}

#[test]
fn a_copy_takes_its_originals_input_type_and_an_unnoted_edit_notes_nothing() {
    // Python `type(action)(action.behavior_type)` / `ReferenceData(self.behavior_type)`.
    let _one_at_a_time = GLOBAL_COUNT.lock().unwrap_or_else(|e| e.into_inner());
    let mut model = ops();
    let root = model.add_binding(&button(1));
    model.bind_behavior(&root, InputType::JoystickButton, "test");
    let dup = model.duplicate(&root).unwrap();
    assert_eq!(model.behavior_of(&dup), Some(InputType::JoystickButton));
    let again = model.duplicate(&dup).unwrap();
    assert_eq!(model.behavior_of(&again), Some(InputType::JoystickButton));
    // Macro's step lists: Python changed the list and noted no edit.
    let before = model.edit_count();
    assert!(model.edit_action_unnoted(&dup, |_| ()).is_some());
    assert_eq!(model.edit_count(), before);
    assert!(model.edit_action(&dup, |_| ()).is_some());
    assert_eq!(model.edit_count(), before + 1);
}

/// 04 gap 22 (to-do 55): Undo Delete Mode after the mode its Change Mode names was renamed.
/// Every mode edit is one Manage Modes step, so Undo takes the rename back first and the
/// restored action names the mode as it is then; Redo and Undo again keep them in step.
/// Passes on today's code (the gap was checked, not fixed): a stale name needs a rename
/// outside Manage Modes' steps, and no program path makes one.
#[test]
fn undo_delete_mode_after_a_rename_names_the_mode_as_it_is() {
    let text = OPS_IN.replace(
        "<modes><mode>Default</mode></modes>",
        "<modes><mode>Default</mode><mode>Combat</mode><mode>Spare</mode></modes>",
    );
    let text = text.replacen(
        "<mode>Default</mode><input-id>1</input-id>",
        "<mode>Spare</mode><input-id>1</input-id>",
        1,
    );
    let text = text.replace(
        &format!("<action-id>{}</action-id></actions>", fid(5)),
        &format!(
            "<action-id>{}</action-id><action-id>{}</action-id></actions>",
            fid(5),
            fid(50)
        ),
    );
    let change = format!(
        "<action id=\"{}\" type=\"change-mode\"><property type=\"string\"><name>change-type</name><value>Switch</value></property><target-mode><property type=\"string\"><name>name</name><value>Combat</value></property></target-mode><property type=\"string\"><name>action-label</name><value/></property><property type=\"activation-mode\"><name>activation-mode</name><value>press</value></property></action>",
        fid(50)
    );
    let text = text.replace("</library>", &format!("{change}</library>"));
    let mut model = ProfileModel::load(&text, None, &ctx()).unwrap();
    let spare = InputKey::new(STICK, InputType::JoystickButton, 1, "Spare");
    assert!(model.input(&spare).is_some());

    model
        .edit_modes(&ModeEdit::Delete {
            name: "Spare".to_owned(),
            led_to: None,
        })
        .unwrap();
    model
        .edit_modes(&ModeEdit::Rename {
            old: "Combat".to_owned(),
            new: "Fight".to_owned(),
        })
        .unwrap();
    // Undo: the rename first, then the delete.
    model.undo_modes().unwrap().1.unwrap();
    assert!(model.mode_exists("Combat"));
    model.undo_modes().unwrap().1.unwrap();
    assert!(model.input(&spare).is_some(), "the mode's binding is back");
    let text = model.xml_text();
    assert!(text.contains("<value>Combat</value>"), "{text}");
    assert!(!text.contains("Fight"));
    // Redo both, then Undo both again: the restored action follows the rename.
    model.redo_modes().unwrap().1.unwrap();
    model.redo_modes().unwrap().1.unwrap();
    assert!(model.mode_exists("Fight") && !model.mode_exists("Spare"));
    model.undo_modes().unwrap().1.unwrap();
    model.undo_modes().unwrap().1.unwrap();
    let text = model.xml_text();
    assert!(model.input(&spare).is_some());
    assert!(
        text.contains("<value>Combat</value>") && !text.contains("Fight"),
        "{text}"
    );
}
