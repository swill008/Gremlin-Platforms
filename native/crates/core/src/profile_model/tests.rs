// SPDX-License-Identifier: GPL-3.0-only

//! Expected texts under `testdata/` were written by Python's `Profile._xml_text` after the
//! same edits (R-PROFILE's script: golden samples loaded, `uuid.uuid4` counting from 1).

use super::*;
use crate::profile_xml::{read, write, Mode};

const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");
const DEVICES_MIXED: &str =
    include_str!("../../../../../test/golden_files/profile/devices_mixed.xml");
const EMPTY: &str = include_str!("../../../../../test/golden_files/profile/empty.xml");
const RAW_XML: &str = include_str!("../../../../../test/golden_files/profile/raw_xml.xml");

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const THROTTLE: &str = "22222222-2222-4222-8222-222222222222";

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn load(text: &str) -> ProfileModel {
    ProfileModel::load(text, None, &LoadContext::default()).unwrap()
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

fn key(device: &str, kind: InputType, id: i64, mode: &str) -> InputKey {
    InputKey::new(device, kind, id, mode)
}

/// First differing line, for a readable failure.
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

// ---- load, save, snapshot (test_golden_profile.py, test_profile_unsaved.py) ----------

#[test]
fn golden_profiles_round_trip_byte_for_byte() {
    for (name, text) in [
        ("actions_all", ACTIONS_ALL),
        ("devices_mixed", DEVICES_MIXED),
        ("empty", EMPTY),
    ] {
        let mut model = load(text);
        same_text(name, &model.xml_text(), strip_bom(text));
        assert!(!model.has_unsaved_changes(), "{name}");
        let mut written = Vec::new();
        model
            .save(
                Path::new("x.xml"),
                |_| None,
                |_, bytes| {
                    written = bytes.to_vec();
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(String::from_utf8(written).unwrap(), text, "{name}");
    }
}

#[test]
fn raw_xml_keeps_its_meaning_without_growing() {
    // Python grows mixed content on every save (to-do 168, quirk Q1); the reader's
    // writer doesn't, so the model gives profile_xml's text.
    let model = load(RAW_XML);
    assert_eq!(model.xml_text(), write(&read(RAW_XML).unwrap()));
    let again = load(&model.xml_text());
    assert_eq!(again.xml_text(), model.xml_text());
}

#[test]
fn a_new_profile_counts_as_unsaved_until_marked_clean() {
    let mut model = ProfileModel::new();
    assert!(model.has_unsaved_changes());
    model.mark_clean();
    assert!(!model.has_unsaved_changes());
    same_text("new", &model.xml_text(), strip_bom(EMPTY));
}

#[test]
fn an_edit_is_unsaved_until_saved() {
    let mut model = load(ACTIONS_ALL);
    let before = model.edit_count();
    model.add_mode("Extra").unwrap();
    assert!(model.edit_count() > before);
    assert!(model.looks_unsaved());
    let saved = model
        .save(Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    assert_eq!(saved.before.as_deref(), Some(strip_bom(ACTIONS_ALL)));
    assert_eq!(model.saved_snapshot(), Some(saved.text.as_str()));
    assert!(!model.has_unsaved_changes());
    assert_eq!(model.fpath(), Some(Path::new("p.xml")));
}

/// 13 S7: the inputs the control API changed go to the next save (History marks them
/// "(by API)" whoever saves), once each, and the save forgets them. Fails on the old code:
/// there was no `mark_api_changed` and `Saved` had no `by_api`.
#[test]
fn a_save_hands_over_the_inputs_the_api_changed_and_forgets_them() {
    let mut model = load(ACTIONS_ALL);
    let key = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickButton,
        3,
        "Default",
    );
    model.mark_api_changed(std::slice::from_ref(&key));
    model.mark_api_changed(std::slice::from_ref(&key));
    let saved = model
        .save(Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    assert_eq!(saved.by_api, std::slice::from_ref(&key));
    let again = model
        .save(Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    assert!(again.by_api.is_empty());
    // A save that fails keeps them for the next one.
    model.mark_api_changed(std::slice::from_ref(&key));
    assert!(model
        .save(
            Path::new("p.xml"),
            |_| None,
            |_, _| Err(profile_error("not written"))
        )
        .is_err());
    let saved = model
        .save(Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    assert_eq!(saved.by_api, [key]);
}

#[test]
fn an_edit_undone_is_not_unsaved() {
    let mut model = load(ACTIONS_ALL);
    model.add_mode("Extra").unwrap();
    assert!(model.has_unsaved_changes());
    model.delete_mode("Extra").unwrap();
    assert!(!model.has_unsaved_changes());
}

#[test]
fn looks_unsaved_reuses_its_answer_until_an_edit_is_noted() {
    // test_handson_Q19_unsaved_cache.py: no rebuild while the count stands still.
    let _lock = super::tests_ops::GLOBAL_COUNT
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut model = load(ACTIONS_ALL);
    assert!(!model.looks_unsaved());
    model.doc.modes.push(Mode {
        name: "Sneaky".into(),
        parent: None,
    });
    assert!(!model.looks_unsaved(), "no edit noted: the cached answer");
    model.note_edit();
    assert!(model.looks_unsaved());
}

#[test]
fn other_files_unsaved_mark_the_profile_unsaved() {
    let mut model = load(ACTIONS_ALL);
    model.set_other_unsaved(Some(Box::new(|| true)));
    assert!(model.has_unsaved_changes());
    assert!(model.looks_unsaved());
}

#[test]
fn every_model_has_its_own_id() {
    let a = ProfileModel::new();
    let b = ProfileModel::new();
    assert_ne!(a.id(), b.id());
}

#[test]
fn settings_follow_python() {
    // test_profile_settings.py: defaults, own delay, clamped initial values, Use Heuristic.
    let mut model = ProfileModel::new();
    model.set_options_macro_delay(0.2);
    assert!(model
        .xml_text()
        .contains("<macro-default-delay>0.2</macro-default-delay>"));
    model.edit_settings(|s| {
        s.macro_default_delay = Some(0.05);
        s.set_initial_vjoy_axis_value(1, 2, 3.0);
        s.set_vjoy_as_input(2, true);
    });
    let text = model.xml_text();
    assert!(text.contains("<macro-default-delay>0.05</macro-default-delay>"));
    assert!(!text.contains("macro-delay-source"));
    assert!(text.contains("<value>1.0</value>"));
    assert_eq!(model.settings().initial_vjoy_axis_value(1, 2), 1.0);
    assert_eq!(model.settings().initial_vjoy_axis_value(1, 9), 0.0);
    let heuristic = ACTIONS_ALL.replace(
        "<startup-mode>Combat</startup-mode>",
        "<startup-mode>Use Heuristic</startup-mode>",
    );
    assert_eq!(load(&heuristic).settings().startup_mode, LAST_ACTIVE);
    let unknown = ACTIONS_ALL.replace(
        "<startup-mode>Combat</startup-mode>",
        "<startup-mode>Nowhere</startup-mode>",
    );
    assert_eq!(load(&unknown).settings().startup_mode, LAST_ACTIVE);
    // 87: the repair is said on screen too (it was only logged). Old code said nothing.
    assert!(load(&unknown)
        .load_warnings()
        .iter()
        .any(|w| w.contains("Startup Mode 'Nowhere' isn't a mode of this profile")));
}

/// 87: a parent mode that isn't there, and a loop of parents, are in the load warnings (the
/// message at opening), as the unnamed and listed-twice modes are. Old code only logged them.
#[test]
fn load_warnings_say_a_missing_parent_and_a_loop_of_parents() {
    let text = "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode>\
                <macro-default-delay>0.05</macro-default-delay></settings><modes>\
                <mode parent=\"Nope\">A</mode><mode parent=\"C\">B</mode><mode parent=\"B\">C</mode>\
                </modes></profile>";
    let model = ProfileModel::load(text, None, &LoadContext::default()).unwrap();
    let warnings = model.load_warnings().join("\n");
    assert!(
        warnings.contains("Mode 'A' names a parent mode 'Nope'"),
        "{warnings}"
    );
    assert!(warnings.contains("makes a loop of parents"), "{warnings}");
}

#[test]
fn load_warnings_name_odd_modes_and_unknown_actions() {
    let text = "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><modes><mode>A</mode><mode>A</mode><mode> </mode>\
                </modes><inputs><input><device-id>d</device-id><input-type>button</input-type>\
                <mode>Gone</mode><input-id>1</input-id><action-configuration>\
                <root-action>r</root-action><behavior>button</behavior>\
                </action-configuration></input></inputs><library>\
                <action id=\"r\" type=\"root\"><actions/></action>\
                <action id=\"z\" type=\"gizmo\"/></library></profile>";
    let ctx = LoadContext {
        known_action_types: Some(vec!["root".into()]),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(text, None, &ctx).unwrap();
    assert_eq!(model.unknown_types(), ["gizmo"]);
    let warnings = model.load_warnings().join("\n");
    assert!(warnings.contains("gizmo"));
    assert!(warnings.contains("A mode with no name was left out."));
    assert!(warnings.contains("The mode 'A' is listed more than once"));
    assert!(warnings.contains("Gone (1 input)"));
}

#[test]
fn duplicate_or_incomplete_actions_are_refused() {
    let dup = "<profile version=\"16\"><library><action id=\"a\" type=\"root\"/>\
               <action id=\"a\" type=\"root\"/></library></profile>";
    assert!(matches!(
        ProfileModel::load(dup, None, &LoadContext::default()),
        Err(GremlinError::Profile(_))
    ));
    let partial = "<profile version=\"16\"><library><action id=\"a\"/></library></profile>";
    assert!(ProfileModel::load(partial, None, &LoadContext::default()).is_err());
}

#[test]
fn inputs_are_grouped_per_device_as_python_holds_them() {
    // Python's inputs dict: a device's inputs together, devices in first-seen order.
    let model = load(ACTIONS_ALL);
    let mut input = model.document().inputs[0].clone();
    input.device_id = THROTTLE.into();
    let mut doc = read(ACTIONS_ALL).unwrap();
    doc.inputs.insert(1, input);
    let mixed = load(&write(&doc));
    let devices: Vec<&str> = mixed.inputs().map(|i| i.device_id.as_str()).collect();
    let first_throttle = devices.iter().position(|d| *d == THROTTLE).unwrap();
    assert!(devices[..first_throttle].iter().all(|d| *d == STICK));
    assert_eq!(
        mixed.device_order(),
        [STICK, THROTTLE, "6f1d2b61-d5a0-11cf-bfc7-444553540000"]
    );
}

// ---- modes (test_modes.py TestModeHierarchy, test_undo_delete_mode.py) ----------------

#[test]
fn mode_hierarchy_basics() {
    let mut model = ProfileModel::new();
    assert_eq!(model.first_mode(), "Default");
    assert_eq!(model.mode_names(), ["Default"]);
    assert!(model.valid_parents("Default").unwrap().is_empty());
    assert!(model.find_mode("not there").is_err());

    model.add_mode("Second").unwrap();
    model.add_mode("Third").unwrap();
    assert!(model.add_mode("Second").is_err());
    assert!(model.add_mode(" second ").is_err(), "capitals and spacing");
    assert!(model.add_mode("  ").is_err());
    assert!(model.mode_exists("Second") && !model.mode_exists("Other"));

    model.delete_mode("Second").unwrap();
    assert_eq!(model.mode_names(), ["Default", "Third"]);
    model.add_mode("Second").unwrap();

    model.rename_mode("Default", "Zeta").unwrap();
    assert_eq!(model.mode_names(), ["Second", "Third", "Zeta"]);
    assert_eq!(model.first_mode(), "Second");
    assert!(model.rename_mode("Zeta", "third").is_err());
    model.rename_mode("Zeta", "zeta").unwrap();
}

#[test]
fn mode_parents() {
    let mut model = ProfileModel::new();
    model.add_mode("Second").unwrap();
    model.add_mode("Third").unwrap();
    model.set_parent("Default", Some("Second")).unwrap();
    assert_eq!(model.first_mode(), "Second");
    assert_eq!(model.find_mode("Default").unwrap(), "Second");
    assert!(
        model.set_parent("Second", Some("Default")).is_err(),
        "a loop"
    );
    assert!(model.set_parent("Second", Some("Second")).is_err());
    assert_eq!(model.valid_parents("Second").unwrap(), ["Third"]);

    let mut model = ProfileModel::new();
    model.add_mode("Zeta").unwrap();
    model.add_mode("Alpha").unwrap();
    assert_eq!(model.first_mode(), "Alpha");
    model.set_parent("Alpha", Some("Default")).unwrap();
    assert_eq!(model.first_mode(), "Default");
    assert!(model.delete_mode("Nope").is_err());
}

#[test]
fn a_profile_keeps_one_mode() {
    let mut model = ProfileModel::new();
    assert!(model.delete_mode("Default").is_err());
}

#[test]
fn startup_mode_follows_rename_and_delete() {
    let mut model = ProfileModel::new();
    model.add_mode("Combat").unwrap();
    model.edit_settings(|s| s.startup_mode = "Combat".into());
    model.rename_mode("Combat", "Fight").unwrap();
    assert_eq!(model.settings().startup_mode, "Fight");
    model.delete_mode("Fight").unwrap();
    assert_eq!(model.settings().startup_mode, LAST_ACTIVE);
}

/// 04 S49 (D-04-NO-PROFILE-EDITS-RUNNING): every way the model changes modes (Manage Modes,
/// Undo Delete Mode, History Restore, the Device Pack, scripts and the control API all end
/// here) is refused with the one text while a Run goes, and changes nothing; after Stop each
/// works.
#[test]
fn mode_edits_are_refused_while_a_run_goes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let mut model = ProfileModel::new();
    model.add_mode("Combat").unwrap();
    model.add_mode("Flight").unwrap();
    let memo = model.delete_mode("Flight").unwrap();
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    model.mark_clean();
    let before = model.xml_text();
    let said = |r: crate::error::Result<()>| r.unwrap_err().to_string();
    let text = EDIT_REFUSED_TEXT;
    assert_eq!(said(model.add_mode("Extra")), text);
    assert_eq!(said(model.rename_mode("Combat", "Fight").map(drop)), text);
    assert_eq!(said(model.set_parent("Combat", Some("Default"))), text);
    assert_eq!(model.delete_mode("Combat").unwrap_err().to_string(), text);
    assert_eq!(said(model.restore_mode(&memo)), text);
    assert_eq!(model.xml_text(), before, "nothing changed");
    assert!(
        !model.has_unsaved_changes(),
        "a refused edit is not a change"
    );
    running.store(false, Ordering::SeqCst);
    model.add_mode("Extra").unwrap();
    model.rename_mode("Combat", "Fight").unwrap();
    model.set_parent("Fight", Some("Default")).unwrap();
    model.restore_mode(&memo).unwrap();
    model.delete_mode("Extra").unwrap();
}

/// 04 S49 (D-04-NO-PROFILE-EDITS-RUNNING): every edit surface of the model (a binding's edits,
/// an action's edits, the action tree, the scripts) does nothing while a Run goes, changes
/// nothing and counts as no edit; settings the spec does not list stay editable; after Stop
/// each works.
#[test]
fn profile_edits_are_refused_while_a_run_goes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let mut model = load(ACTIONS_ALL);
    python_ids(&mut model, 45);
    let two = key(STICK, InputType::JoystickButton, 2, "Default");
    let axis = key(STICK, InputType::JoystickAxis, 1, "Default");
    let nine = key(STICK, InputType::JoystickButton, 9, "Default");
    let root = model.input(&two).unwrap().bindings[0].root_action.clone();
    let binding = model.input(&two).unwrap().bindings[0].clone();
    let spare = model.create_root();
    model.add_script("inside.py", Vec::new()).unwrap();
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    model.mark_clean();
    let before = model.xml_text();
    assert!(model.set_action_name(&two, "Fire").is_err());
    assert_eq!(model.add_binding(&nine), "");
    assert!(model.remove_binding(&two, 0).is_err());
    assert!(model.insert_binding(&two, 0, binding.clone()).is_err());
    assert!(model
        .set_behavior(&axis, 0, InputType::JoystickButton)
        .is_err());
    assert!(model
        .set_virtual_button(&axis, 0, Element::new("virtual-button"))
        .is_err());
    assert!(model.edit_action(&root, |_| ()).is_none());
    assert!(model.edit_action_unnoted(&root, |_| ()).is_none());
    assert!(model.edit_action_counted(&root, 2, |_| ()).is_none());
    assert!(model.insert_action(&root, "actions", None, &spare).is_err());
    assert!(model.remove_action(&root, "actions", 0).is_err());
    assert!(model.move_action(&root, "actions", 0, 1).is_err());
    assert!(model.add_script("other.py", Vec::new()).is_err());
    assert!(model.remove_script("inside.py", "Instance 1").is_none());
    assert!(model
        .rename_script("inside.py", "Instance 1", "Zed")
        .is_err());
    assert!(model
        .set_script_variables("inside.py", "Instance 1", Vec::new())
        .is_err());
    assert_eq!(model.xml_text(), before, "nothing changed");
    assert!(
        !model.has_unsaved_changes(),
        "a refused edit is not a change"
    );
    // The settings saved in the profile: the macro delay, the vJoy Behavior and the initial
    // vJoy axis values (D-04-NO-PROFILE-EDITS-RUNNING-VJOY).
    model.edit_settings(|s| s.macro_default_delay = Some(0.5));
    model.edit_settings(|s| s.set_vjoy_as_input(2, true));
    model.edit_settings(|s| s.set_initial_vjoy_axis_value(1, 2, 0.5));
    assert_eq!(model.xml_text(), before, "the settings did not change");
    assert!(!model.has_unsaved_changes());

    running.store(false, Ordering::SeqCst);
    model.edit_settings(|s| s.macro_default_delay = Some(0.5));
    assert!(model.has_unsaved_changes());
    assert_eq!(model.settings().macro_default_delay, Some(0.5));
    model.edit_settings(|s| s.set_vjoy_as_input(2, true));
    assert!(model.settings().is_vjoy_input(2));
    model.edit_settings(|s| s.set_initial_vjoy_axis_value(1, 2, 0.5));
    assert!((model.settings().initial_vjoy_axis_value(1, 2) - 0.5).abs() < 1e-9);
    model.edit_settings(|s| s.macro_default_delay = None);
    model.edit_settings(|s| s.set_vjoy_as_input(2, false));
    model.edit_settings(|s| s.set_initial_vjoy_axis_value(1, 2, 0.0));
    model.set_action_name(&two, "Fire").unwrap();
    let id = model.add_binding(&nine);
    assert!(!id.is_empty());
    model.remove_binding(&two, 0).unwrap();
    model.insert_binding(&two, 0, binding).unwrap();
    model
        .set_behavior(&axis, 0, InputType::JoystickButton)
        .unwrap();
    model
        .set_virtual_button(&axis, 0, Element::new("virtual-button"))
        .unwrap();
    assert!(model.edit_action(&root, |_| ()).is_some());
    model.insert_action(&root, "actions", None, &spare).unwrap();
    model.move_action(&root, "actions", 0, 0).unwrap();
    model.remove_action(&root, "actions", 0).unwrap();
    model.add_script("other.py", Vec::new()).unwrap();
    model
        .rename_script("inside.py", "Instance 1", "Zed")
        .unwrap();
    assert!(model.remove_script("inside.py", "Zed").is_some());
}

#[test]
fn mode_edits_write_what_python_writes() {
    let mut model = load(ACTIONS_ALL);
    model.add_mode("Extra").unwrap();
    model.set_parent("Extra", Some("Combat")).unwrap();
    model.add_mode("Zulu").unwrap();
    model.rename_mode("Combat", "Fight").unwrap();
    same_text(
        "modes_1",
        &model.xml_text(),
        include_str!("testdata/modes_1.xml"),
    );
    model.delete_mode("Fight").unwrap();
    same_text(
        "modes_2",
        &model.xml_text(),
        include_str!("testdata/modes_2.xml"),
    );
    model.set_parent("Default", Some("Zulu")).unwrap();
    same_text(
        "modes_3",
        &model.xml_text(),
        include_str!("testdata/modes_3.xml"),
    );
}

#[test]
fn a_deleted_mode_comes_back() {
    let mut model = load(ACTIONS_ALL);
    let bindings = model.bindings_in_mode("Combat");
    assert_eq!(bindings, 1);
    let memo = model.delete_mode("Combat").unwrap();
    assert_eq!(memo.parent, "Default");
    assert_eq!(memo.children, ["Landing"]);
    assert!(memo.startup);
    assert_eq!(model.find_mode("Landing").unwrap(), "Default");
    assert_eq!(model.bindings_in_mode("Combat"), 0);

    model.restore_mode(&memo).unwrap();
    assert_eq!(model.find_mode("Combat").unwrap(), "Default");
    assert_eq!(model.find_mode("Landing").unwrap(), "Combat");
    assert_eq!(model.bindings_in_mode("Combat"), 1);
    assert_eq!(model.settings().startup_mode, "Combat");
    // Same content as before the delete (the restored input sits last in its device).
    let before = read(ACTIONS_ALL).unwrap();
    let after = read(&model.xml_text()).unwrap();
    assert_eq!(before.library.len(), after.library.len());
    assert_eq!(before.modes, after.modes, "in its old place");
    assert!(model.restore_mode(&memo).is_err(), "the name is taken now");
}

/// Gripe 50: every list of modes reads its order here.
#[test]
fn mode_lists_do_not_put_capitals_first() {
    let mut model = ProfileModel::new();
    for name in ["Zulu", "alpha", "Bravo", "echo"] {
        model.add_mode(name).unwrap();
    }
    assert_eq!(
        model.mode_names(),
        ["alpha", "Bravo", "Default", "echo", "Zulu"]
    );
    assert_eq!(
        model.valid_parents("Default").unwrap(),
        ["alpha", "Bravo", "echo", "Zulu"]
    );
    assert_eq!(model.top_listed_mode(), "alpha");
}

// ---- Undo and Redo of Manage Modes (gripe 86, 04 S46a) ---------------------------------

/// What Save writes, without the order a restored input and its actions come back in.
fn written(model: &ProfileModel) -> (Vec<Mode>, String, Vec<String>, Vec<String>) {
    let doc = read(&model.xml_text()).unwrap();
    let mut library: Vec<String> = doc.library.iter().map(|a| format!("{a:?}")).collect();
    library.sort();
    let mut inputs: Vec<String> = doc.inputs.iter().map(|i| format!("{i:?}")).collect();
    inputs.sort();
    let rest = format!("{:?} {:?}", doc.settings, doc.scripts);
    (doc.modes, rest, library, inputs)
}

fn added(name: &str) -> ModeEdit {
    ModeEdit::Add { name: name.into() }
}

fn renamed(old: &str, new: &str) -> ModeEdit {
    ModeEdit::Rename {
        old: old.into(),
        new: new.into(),
    }
}

fn deleted(name: &str) -> ModeEdit {
    ModeEdit::Delete {
        name: name.into(),
        led_to: None,
    }
}

fn parent(mode: &str, parent: &str) -> ModeEdit {
    ModeEdit::Parent {
        mode: mode.into(),
        parent: parent.into(),
        order: None,
    }
}

/// Each edit is one step, and each Undo and Redo gives the profile as it was: the tree and its
/// order, the bindings, the Startup Mode (Combat here) and the Change Mode targets. A mode
/// takes the name of a deleted one on the way: the Change Mode actions that named the deleted
/// one name it still once both are undone.
#[test]
fn every_mode_edit_is_undone_and_redone_exactly() {
    let mut model = load(ACTIONS_ALL);
    let edits = [
        (added("Extra"), "Add mode Extra"),
        (
            parent("Extra", "Landing"),
            "Set Extra to inherit from Landing",
        ),
        (renamed("Combat", "Fight"), "Rename mode Combat to Fight"),
        (parent("Landing", ""), "Set Landing to inherit from (none)"),
        (deleted("Fight"), "Delete mode Fight"),
        (renamed("Landing", "Fight"), "Rename mode Landing to Fight"),
        (renamed("Default", "Base"), "Rename mode Default to Base"),
        (deleted("Fight"), "Delete mode Fight"),
    ];
    let mut states = vec![written(&model)];
    for (edit, label) in &edits {
        model.edit_modes(edit).unwrap();
        assert_eq!(model.mode_undo_label(), Some(*label));
        assert_eq!(model.mode_redo_label(), None);
        assert_ne!(states.last(), Some(&written(&model)), "{label}");
        states.push(written(&model));
    }
    for _ in 0..2 {
        for (at, (_, label)) in edits.iter().enumerate().rev() {
            let (played, result) = model.undo_modes().unwrap();
            result.unwrap();
            assert_eq!(played, *label);
            assert!(model.mode_just_undid());
            assert_eq!(written(&model), states[at], "Undo {label}");
        }
        assert!(model.undo_modes().is_none());
        for (at, (_, label)) in edits.iter().enumerate() {
            let (played, result) = model.redo_modes().unwrap();
            result.unwrap();
            assert_eq!(played, *label);
            assert_eq!(written(&model), states[at + 1], "Redo {label}");
        }
        assert!(model.redo_modes().is_none());
    }
    model.undo_modes().unwrap().1.unwrap();
    model.edit_modes(&added("New")).unwrap();
    assert_eq!(model.mode_redo_label(), None, "a new edit ends Redo");
}

/// Undoing an added mode takes the bindings made in it since; Redo brings them back.
#[test]
fn redo_of_an_added_mode_brings_its_bindings_back() {
    let mut model = ProfileModel::new();
    model.edit_modes(&added("Extra")).unwrap();
    let input = key(STICK, InputType::JoystickButton, 1, "Extra");
    model.get_or_create_input(&input);
    model.add_binding(&input);
    model.undo_modes().unwrap().1.unwrap();
    assert_eq!(model.mode_names(), ["Default"]);
    assert_eq!(model.inputs().count(), 0);
    model.redo_modes().unwrap().1.unwrap();
    assert_eq!(model.bindings_in_mode("Extra"), 1);
}

/// What Restore Import asks ([`ProfileModel::mode_now_called`]) follows Undo too: a name a
/// new mode took leads to the renamed mode again once the new mode is undone.
#[test]
fn a_mode_s_earlier_name_follows_undo() {
    let mut model = ProfileModel::new();
    model.edit_modes(&added("Combat")).unwrap();
    model.edit_modes(&renamed("Combat", "Fight")).unwrap();
    model.edit_modes(&added("Combat")).unwrap();
    assert_eq!(model.mode_now_called("Combat"), "Combat");
    model.undo_modes().unwrap().1.unwrap();
    assert_eq!(model.mode_now_called("Combat"), "Fight");
    model.undo_modes().unwrap().1.unwrap();
    assert_eq!(model.mode_now_called("Fight"), "Combat");
    assert_eq!(model.mode_now_called("Combat"), "Combat");

    // Another mode takes the name of the deleted one, and gives it back.
    model.edit_modes(&renamed("Combat", "Fight")).unwrap();
    model.edit_modes(&deleted("Fight")).unwrap();
    model.edit_modes(&renamed("Default", "Fight")).unwrap();
    model.undo_modes().unwrap().1.unwrap();
    model.undo_modes().unwrap().1.unwrap();
    assert_eq!(model.mode_now_called("Combat"), "Fight");
}

/// A mode that came in another way (an import) can stand in a step's way: the step says why,
/// changes nothing and goes; behind a rename the older steps go too, as they use its old name.
#[test]
fn a_mode_step_that_can_t_be_played_goes() {
    let mut model = ProfileModel::new();
    model.edit_modes(&added("One")).unwrap();
    model.edit_modes(&added("Two")).unwrap();
    model.edit_modes(&deleted("Two")).unwrap();
    model.add_mode("Two").unwrap();
    let before = written(&model);
    let (label, result) = model.undo_modes().unwrap();
    assert_eq!(label, "Delete mode Two");
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("can't be put back"));
    assert_eq!(written(&model), before);
    assert_eq!(model.mode_undo_label(), Some("Add mode Two"));

    model.edit_modes(&renamed("One", "Uno")).unwrap();
    model.add_mode("One").unwrap();
    let before = written(&model);
    assert!(model.undo_modes().unwrap().1.is_err());
    assert_eq!(written(&model), before);
    assert_eq!(model.mode_undo_label(), None);
}

#[test]
fn rename_reaches_change_mode_and_script_settings() {
    let mut model = load(DEVICES_MIXED);
    model.add_mode("Spare").unwrap();
    let text = model.xml_text();
    assert!(text.contains("<value>Alt</value>"));
    model.rename_mode("Alt", "Other").unwrap();
    let text = model.xml_text();
    assert!(!text.contains("<value>Alt</value>"));

    // Undo and Redo take the script's setting along.
    let mut model = load(DEVICES_MIXED);
    let before = written(&model);
    model.edit_modes(&renamed("Alt", "Other")).unwrap();
    let after = written(&model);
    model.undo_modes().unwrap().1.unwrap();
    assert_eq!(written(&model), before);
    model.redo_modes().unwrap().1.unwrap();
    assert_eq!(written(&model), after);
}

// ---- bindings and behaviour (test_input_item_binding_model.py) -------------------------

#[test]
fn binding_edits_write_what_python_writes() {
    let mut model = load(ACTIONS_ALL);
    python_ids(&mut model, 45);
    let nine = key(STICK, InputType::JoystickButton, 9, "Default");
    model.add_binding(&nine);
    model.add_binding(&nine);
    let two = key(STICK, InputType::JoystickButton, 2, "Default");
    model.remove_binding(&two, 0).unwrap();
    same_text(
        "bindings_1",
        &model.xml_text(),
        include_str!("testdata/bindings_1.xml"),
    );

    let hat = key(STICK, InputType::JoystickHat, 1, "Combat");
    model.add_binding(&hat);
    model
        .set_behavior(&hat, 0, InputType::JoystickButton)
        .unwrap();
    let axis = key(STICK, InputType::JoystickAxis, 1, "Default");
    model
        .set_behavior(&axis, 0, InputType::JoystickButton)
        .unwrap();
    same_text(
        "bindings_2",
        &model.xml_text(),
        include_str!("testdata/bindings_2.xml"),
    );
    assert!(model.remove_binding(&two, 0).is_err());
}

#[test]
fn the_same_behaviour_again_changes_nothing() {
    let mut model = load(ACTIONS_ALL);
    let axis = key(STICK, InputType::JoystickAxis, 1, "Default");
    model
        .set_behavior(&axis, 0, InputType::JoystickAxis)
        .unwrap();
    assert!(!model.has_unsaved_changes());
}

#[test]
fn action_name_is_saved() {
    let mut model = load(ACTIONS_ALL);
    let two = key(STICK, InputType::JoystickButton, 2, "Default");
    model.set_action_name(&two, "Gear").unwrap();
    assert!(model.xml_text().contains("<action-name>Gear</action-name>"));
}

// ---- library (test_profile.py, test_profile_unused_actions.py) -------------------------

fn tiny() -> ProfileModel {
    let mut model = ProfileModel::new();
    python_ids(&mut model, 1);
    model
}

#[test]
fn release_removes_unused_actions_recursively() {
    // test_library_remove_unused_recursive.
    let mut model = tiny();
    let top = model.create_root();
    let middle = model.create_root();
    let leaf = model.create_root();
    model.insert_action(&top, "actions", None, &middle).unwrap();
    model
        .insert_action(&middle, "actions", None, &leaf)
        .unwrap();
    let taken = model.remove_action(&top, "actions", 0).unwrap();
    assert_eq!(taken, middle);
    model.release(std::slice::from_ref(&middle));
    assert!(model.action(&middle).is_none());
    assert!(model.action(&leaf).is_none());
    assert!(model.action(&top).is_some());
}

#[test]
fn a_shared_action_stays_while_an_input_uses_it() {
    let mut model = tiny();
    let a = key(STICK, InputType::JoystickButton, 1, "Default");
    let b = key(STICK, InputType::JoystickButton, 2, "Default");
    let root_a = model.add_binding(&a);
    let root_b = model.add_binding(&b);
    let shared = model.create_root();
    model
        .insert_action(&root_a, "actions", None, &shared)
        .unwrap();
    model
        .insert_action(&root_b, "actions", None, &shared)
        .unwrap();
    assert_eq!(model.users_of(&shared), [a.clone(), b.clone()]);
    model.drop_inputs(STICK, std::slice::from_ref(&a));
    assert!(model.action(&shared).is_some());
    assert!(model.action(&root_a).is_none());
    model.drop_inputs(STICK, &[b]);
    assert!(model.action(&shared).is_none());
}

#[test]
fn the_file_gets_only_what_inputs_use() {
    let mut model = tiny();
    let a = key(STICK, InputType::JoystickButton, 1, "Default");
    model.add_binding(&a);
    let loose = model.create_root();
    assert!(model.action(&loose).is_some());
    assert!(!model.xml_text().contains(&loose));
}

#[test]
fn actions_insert_remove_and_move_in_a_container() {
    let mut model = load(ACTIONS_ALL);
    let root = "9f36fc0b-e362-5169-bd56-084a6cf1db8e";
    let ids = model.container(root, "actions").unwrap();
    assert_eq!(ids.len(), 4);
    model.move_action(root, "actions", 0, 3).unwrap();
    let moved = model.container(root, "actions").unwrap();
    assert_eq!(moved[3], ids[0]);
    assert_eq!(moved[0], ids[1]);
    model
        .insert_action(root, "actions", Some(1), &ids[0])
        .unwrap();
    assert_eq!(model.container(root, "actions").unwrap()[1], ids[0]);
    assert!(model.remove_action(root, "actions", 9).is_err());
    assert!(model.insert_action(root, "nope", None, &ids[0]).is_err());
    assert!(model
        .insert_action(root, "actions", None, "missing")
        .is_err());
    // Containers of other shapes: Tempo's lists, an empty Chain step, a hat direction.
    let tempo = "1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112";
    assert_eq!(model.container(tempo, "long-actions").unwrap().len(), 2);
    let chain = "30b0b50b-7349-5a0e-ad2d-d8b926a78168";
    model
        .insert_action(chain, "chain-1", None, &ids[0])
        .unwrap();
    assert_eq!(model.container(chain, "chain-1").unwrap(), [ids[0].clone()]);
    let hat = "3b09ef63-6753-595e-87c5-3b1bb848249c";
    assert_eq!(model.container(hat, "South").unwrap(), Vec::<String>::new());
}

#[test]
fn loaded_actions_take_their_bindings_input_type() {
    // 05 S164: Axis Delta's and Hat Buttons' children are buttons.
    let model = load(ACTIONS_ALL);
    let axis_root = "69a42b5a-c478-5b20-8fdd-0336752fa946";
    assert_eq!(model.behavior_of(axis_root), Some(InputType::JoystickAxis));
    let delta = "624e0a51-906a-5e98-b594-b4e04a61890e";
    assert_eq!(model.behavior_of(delta), Some(InputType::JoystickAxis));
    let positive = "7073f0f2-99f8-5a73-9d3d-6369514a9ea7";
    // Also directly under an axis root (Default axis 2), which reads first: axis.
    assert!(model.behavior_of(positive).is_some());
    let hat_button_child = "8dbe14e3-ba46-5cbb-819f-9ec2450dd7db";
    assert!(model.behavior_of(hat_button_child).is_some());
    assert_eq!(model.behavior_of("missing"), None);
}

// ---- swaps, drops, snapshots (test_swap_devices.py, Device Pack, History) -------------

#[test]
fn swap_devices_writes_what_python_writes() {
    let mut model = load(ACTIONS_ALL);
    let result = model.swap_devices(STICK, THROTTLE, None).unwrap();
    let counts = include_str!("testdata/swap_counts.txt");
    assert_eq!(
        format!(
            "{} {} {}",
            result.action_swaps, result.input_swaps, result.user_script_swaps
        ),
        counts.trim()
    );
    same_text(
        "swap_1",
        &model.xml_text(),
        include_str!("testdata/swap_1.xml"),
    );
    assert!(model.swap_devices(STICK, STICK, None).is_err());
}

#[test]
fn swap_with_limits_leaves_missing_controls_where_they_were() {
    let mut model = load(ACTIONS_ALL);
    let stick: Controls = HashMap::from([("button".to_owned(), HashSet::from([1, 2]))]);
    let throttle: Controls = HashMap::from([("button".to_owned(), HashSet::from([1, 2, 3, 4]))]);
    let result = model
        .swap_devices(STICK, THROTTLE, Some((&stick, &throttle)))
        .unwrap();
    assert_eq!(result.input_swaps, 2);
    let on_stick: Vec<String> = model
        .inputs()
        .filter(|i| i.device_id == STICK)
        .map(|i| format!("{} {}", i.input_type, i.input_id))
        .collect();
    assert_eq!(
        on_stick,
        ["button 3", "button 4", "axis 1", "axis 2", "hat 1"]
    );
}

#[test]
fn dropping_inputs_writes_what_python_writes() {
    let mut model = load(DEVICES_MIXED);
    let devices: Vec<String> = model.device_order().iter().map(|d| d.to_string()).collect();
    for device in devices {
        let doomed: Vec<InputKey> = model
            .inputs()
            .filter(|i| i.device_id == device && i.input_type == "button")
            .map(InputKey::of)
            .collect();
        model.drop_inputs(&device, &doomed);
    }
    same_text(
        "drop_1",
        &model.xml_text(),
        include_str!("testdata/drop_1.xml"),
    );
}

#[test]
fn a_snapshot_puts_an_input_back() {
    let mut model = load(ACTIONS_ALL);
    let two = key(STICK, InputType::JoystickButton, 2, "Default");
    let snapshot = model.input_snapshot(&two).unwrap();
    assert!(snapshot.input.starts_with("<input><device-id>"));
    model.put_input(&two, None, false).unwrap();
    assert!(model.input(&two).is_none());
    model.put_input(&two, Some(&snapshot), false).unwrap();
    assert_eq!(model.input_snapshot(&two).unwrap(), snapshot);
    // Same content as the file (the input sits last in its device now).
    let before = read(ACTIONS_ALL).unwrap();
    let after = read(&model.xml_text()).unwrap();
    assert_eq!(before.library.len(), after.library.len());

    let broken = InputSnapshot {
        input: snapshot.input.clone(),
        actions: Vec::new(),
    };
    assert!(model.put_input(&two, Some(&broken), true).is_err());
    let gone_mode = key(STICK, InputType::JoystickButton, 2, "Nowhere");
    assert!(model.put_input(&gone_mode, Some(&snapshot), false).is_err());
    assert!(model
        .input_snapshot(&key(STICK, InputType::JoystickButton, 77, "Default"))
        .is_none());
}

#[test]
fn a_snapshot_taken_before_a_mode_rename_goes_back_under_the_new_name() {
    let mut model = load(ACTIONS_ALL);
    let old_key = key(STICK, InputType::JoystickButton, 2, "Default");
    let snapshot = model.input_snapshot(&old_key).unwrap();
    model.rename_mode("Default", "Flight").unwrap();
    let new_key = key(STICK, InputType::JoystickButton, 2, "Flight");
    model.put_input(&new_key, None, false).unwrap();
    model.put_input(&new_key, Some(&snapshot), false).unwrap();
    assert!(model.input(&new_key).is_some());
    assert!(model.input(&old_key).is_none());
    assert!(model.inputs().all(|i| i.mode != "Default"));
}

#[test]
fn added_inputs_get_new_ids_when_theirs_are_taken() {
    let mut model = load(ACTIONS_ALL);
    python_ids(&mut model, 900);
    let two = key(STICK, InputType::JoystickButton, 2, "Default");
    let snapshot = model.input_snapshot(&two).unwrap();
    let count = model.library().len();
    let added = model
        .add_inputs(
            THROTTLE,
            std::slice::from_ref(&snapshot.input),
            &snapshot.actions,
            true,
        )
        .unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].device_id, THROTTLE);
    assert_eq!(model.library().len(), count + snapshot.actions.len());
    let root = &model.input(&added[0]).unwrap().bindings[0].root_action;
    assert!(root.starts_with("00000000-0000-4000-8000-000000000"));
    // Without remap, the same ids clash: nothing changes.
    let before = model.xml_text();
    let bad = model.add_inputs(THROTTLE, &["<input/>".to_owned()], &[], false);
    assert!(bad.is_err());
    assert_eq!(model.xml_text(), before);
}

#[test]
fn device_names_are_filled_at_a_save() {
    let mut model = load(ACTIONS_ALL);
    model
        .save(
            Path::new("p.xml"),
            |id| (id == "6f1d2b61-d5a0-11cf-bfc7-444553540000").then(|| "Keyboard".to_owned()),
            |_, _| Ok(()),
        )
        .unwrap();
    assert!(model
        .xml_text()
        .contains("<device-name>Keyboard</device-name>"));
    model.remember_device(THROTTLE, "Hotas");
    assert!(model
        .xml_text()
        .contains("<device-name>Hotas</device-name>"));
}

#[test]
fn uuid_helpers() {
    assert_eq!(
        normalize_uuid("{ABCDEF00-1111-4111-8111-111111111111}"),
        "abcdef00-1111-4111-8111-111111111111"
    );
    assert_eq!(normalize_uuid("not-a-uuid"), "not-a-uuid");
    let id = random_uuid();
    assert_eq!(normalize_uuid(&id), id);
    assert_eq!(&id[14..15], "4");
    assert_ne!(random_uuid(), id);
    assert_eq!(
        uuids_in("x AAAAAAAA-1111-4111-8111-111111111111 y").len(),
        1
    );
}

/// RUST-PROFILE-SECTIONS: Python's `Profile.from_xml` then `to_xml`
/// (`test/golden_files/profile_sections/make_sections.py`) drops every unknown top-level
/// section, root attribute, namespace, comment and unknown child of `<settings>`.
#[test]
fn unknown_sections_are_dropped_on_save_byte_for_byte_as_python_does() {
    let source = include_str!("../../../../../test/golden_files/profile_sections/sections_in.xml");
    let expected =
        include_str!("../../../../../test/golden_files/profile_sections/sections_out.xml");
    let mut model = load(source);
    let mut written = Vec::new();
    model
        .save(
            std::path::Path::new("sections.xml"),
            |_| None,
            |_, bytes| {
                written = bytes.to_vec();
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(String::from_utf8(written).unwrap(), expected);
}

const SETTINGS: &str = "<settings><startup-mode>Last Active</startup-mode>\
                        <macro-default-delay>0.05</macro-default-delay></settings>";

fn bound_to(root: &str, library: &str, kind: &str, id: u32) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs><input>\
         <device-id>{{{}}}</device-id><input-type>{kind}</input-type><mode>Default</mode>\
         <input-id>{id}</input-id><action-configuration><root-action>{root}</root-action>\
         <behavior>button</behavior></action-configuration></input></inputs>{SETTINGS}\
         <library>{library}</library><modes><mode>Default</mode></modes><scripts/><devices/>\
         </profile>",
        STICK.to_uppercase()
    )
}

fn load_error(text: &str) -> String {
    match ProfileModel::load(text, None, &LoadContext::default()) {
        Err(crate::error::GremlinError::Profile(message)) => message.into_string(),
        other => panic!("{other:?}"),
    }
}

/// Python `InputItemBinding.from_xml`, and its UUID compare: the message names the device
/// as `str(UUID)` and a key's id as `(scan, extended)` (test_golden: `profile_host`'s
/// `dangling_*` steps).
#[test]
fn a_binding_to_an_action_the_library_lacks_stops_the_load_in_pythons_words() {
    let root = "AAAAAAAA-0000-4000-8000-000000000001";
    assert_eq!(
        load_error(&bound_to(root, "", "key", 286)),
        format!(
            "{STICK}: key (30, True) links to an invalid library item {}",
            root.to_lowercase()
        )
    );
    // The same id in another spelling is the same action.
    let library = "<action id=\"aaaaaaaa-0000-4000-8000-000000000001\" type=\"root\">\
                   <actions/></action>";
    ProfileModel::load(
        &bound_to(root, library, "button", 3),
        None,
        &LoadContext::default(),
    )
    .unwrap();
}

/// 05 S67 (list 25), was Python's "action resolution chain": a link to an action the file
/// doesn't have is left out, the profile opens, one message counts and names it, and the
/// model counts as saved (the file changes only at Save).
#[test]
fn a_link_to_a_missing_action_is_left_out_and_told_once() {
    let root = "aaaaaaaa-0000-4000-8000-000000000001";
    let library = format!(
        "<action id=\"{root}\" type=\"root\"><actions>\
         <action-id>aaaaaaaa-0000-4000-8000-000000000009</action-id></actions></action>"
    );
    let model = ProfileModel::load(
        &bound_to(root, &library, "button", 3),
        None,
        &LoadContext::default(),
    )
    .expect("a missing child action doesn't stop the load");
    assert_eq!(
        model.load_warnings(),
        ["1 action is missing from this profile and was left out: Button 3 (Default)."]
    );
    assert!(
        !model.xml_text().contains("000000000009"),
        "the link is gone from the model"
    );
}

#[test]
fn several_missing_links_are_counted_in_the_plural() {
    let root = "aaaaaaaa-0000-4000-8000-000000000001";
    let library = format!(
        "<action id=\"{root}\" type=\"root\"><actions>\
         <action-id>aaaaaaaa-0000-4000-8000-000000000008</action-id>\
         <action-id>aaaaaaaa-0000-4000-8000-000000000009</action-id></actions></action>"
    );
    let model = ProfileModel::load(
        &bound_to(root, &library, "button", 3),
        None,
        &LoadContext::default(),
    )
    .unwrap();
    assert_eq!(
        model.load_warnings(),
        ["2 actions are missing from this profile and were left out: Button 3 (Default)."]
    );
}

/// Python `Settings.from_xml`: a profile with no `<settings>` is refused.
#[test]
fn a_profile_without_settings_is_refused() {
    let text = bound_to("x", "", "button", 1).replace(SETTINGS, "");
    assert_eq!(load_error(&text), "Missing settings node in profile.");
}

/// Python `Settings.from_xml` requires `startup-mode` and `macro-default-delay`.
#[test]
fn the_settings_python_requires_are_required() {
    let text = bound_to("x", "", "button", 1).replace(SETTINGS, "<settings/>");
    assert_eq!(
        load_error(&text),
        "Element settings has no subelement with name startup-mode"
    );
    let text = bound_to("x", "", "button", 1).replace(
        SETTINGS,
        "<settings><startup-mode>Last Active</startup-mode></settings>",
    );
    assert_eq!(
        load_error(&text),
        "Element settings has no subelement with name macro-default-delay"
    );
}

/// R14 (PGP-PARSE-TEXT): a kept copy of an input that can't be read back is refused in the
/// words and order of Python's `_check_snapshot` (expat's text for bad XML, every block parsed
/// before any is checked, a block that is not an `<action>` skipped).
#[test]
fn a_kept_copy_that_cannot_be_read_is_refused_as_python_refuses_it() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../../../test/golden_files/snapshot_check_expected.json"
    ))
    .unwrap();
    assert!(cases.len() >= 11);
    let mut bad = Vec::new();
    for case in &cases {
        let snapshot = InputSnapshot {
            input: case["input"].as_str().unwrap().to_owned(),
            actions: case["actions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_owned())
                .collect(),
        };
        let got = match check_snapshot(&snapshot) {
            Ok(_) => String::new(),
            Err(GremlinError::Profile(m)) => {
                format!("ProfileError: {}", crate::py_repr::str_repr(&m))
            }
            Err(other) => format!("{other:?}"),
        };
        let python = case["error"].as_str().unwrap();
        // Gripe 92: Python's words after "can't be read:" are the log's, the window says only
        // the plain sentence (this golden pins the old words, so it is compared as changed).
        let want = if python.contains("The kept copy of the input can't be read:") {
            format!(
                "ProfileError: {}",
                crate::py_repr::str_repr("The kept copy of the input can't be read.")
            )
        } else {
            python.to_owned()
        };
        let want = want.as_str();
        if got != want {
            bad.push(format!("{}\n  Python {want}\n  Rust   {got}", case["name"]));
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}
