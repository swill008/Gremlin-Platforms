// SPDX-License-Identifier: GPL-3.0-only

//! What somebody else's setup does, and a Run that is going (10 S41, S48, S69, S71).

use super::*;
/// A saved setup of Stick A that came as a device file (its profile row has no path).
fn from_file(lib: &Library, holds: &[&str]) -> String {
    let draft = crate::library::SetupDraft {
        name: "friend1".to_owned(),
        description: String::new(),
        made_by: "Sam".to_owned(),
        made: String::new(),
        origin: "pack".to_owned(),
        own: false,
        reason: "From Sam's device file".to_owned(),
        holds: parts(holds),
        profiles: vec![json!({"name": "", "path": "", "modes": ["Default", "Landing"]})],
        vjoys: Map::new(),
        covers: None,
        module_file: String::new(),
        pack: GMAP.to_vec(),
        entry: None,
    };
    let answer = lib.keep_setups("Stick A", A, &[draft], false, "kept");
    assert!(answer.ok, "{}", answer.error);
    answer.setups[0].key.clone()
}

/// Old code: the stick's module changed, the open profile refused, and it said "Copied.".
#[test]
fn nothing_is_written_or_kept_while_the_profile_runs() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.sticks.plugged.push(A.to_owned());
    rig.sticks.known.push(("Stick A".to_owned(), A.to_owned()));
    let path = write(&dir, "p.xml", CO1_IN);
    let profiles = Opened {
        open: Some(path.clone()),
        running: true,
        ..Opened::default()
    };
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    let both = parts(&["setup", "bindings"]);
    let files = std::slice::from_ref(&path);
    let answers = [
        copier.copy(
            &key,
            "Stick B",
            B,
            &both,
            files,
            &parts(&["Default"]),
            &none,
        ),
        copier.make_active(&key, &none, ""),
        copier.change_output("Left stick", LEFT_ID, &moves(&[(1, 2)]), false, files),
        copier.undo_last(),
    ];
    for r in answers {
        assert_eq!((r.ok, r.error.as_str()), (false, "The profile is running."));
    }
    assert!(rig.build.calls().is_empty(), "no autosave was kept");
    assert!(rig.packs.applied().is_empty());
    assert!(lib.last_change().is_none());
    assert_eq!(fs::read(&path).unwrap(), CO1_IN);
    // The window can say it before.
    let plan = copier.plan_copy(&key, "Stick B", B, &both, files, &[], &none);
    assert_eq!(plan.before.refused, "The profile is running.");
    assert_eq!(
        copier.plan_active(&key, &none).before.refused,
        "The profile is running."
    );
}

/// Old code: its empty profile path was skipped, so only the module came back and the
/// answer was "Restored." with no word about the bindings.
#[test]
fn a_device_files_configuration_is_made_active_in_the_open_profile() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.packs.plan.modes = parts(&["Default", "Landing"]);
    let key = from_file(&lib, &["setup", "bindings"]);
    let open = write(&dir, "b profile.xml", XML.as_bytes());
    let profiles = Opened {
        open: Some(open.clone()),
        ..Opened::default()
    };
    let choices = Choices::of(Some(&json!({
        "links": {"<user>\\a.exe": "D:\\a.exe"},
        "createLogical": true,
    })));
    let plan = rig
        .copier_over(&profiles)
        .plan_active(&key, &Choices::default());
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(
        plan.notes,
        vec!["Its bindings go into the open profile, b profile, and replace this stick's bindings in 2 modes: Default, Landing."]
    );
    let r = rig.copier_over(&profiles).make_active(&key, &choices, "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.changed, vec![open.clone()]);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(
        r.notes.last().unwrap(),
        "Its bindings are in the open profile, b profile."
    );
    assert_eq!(rig.build.calls()[0].profiles, vec![open]);
    let applied = rig.packs.applied();
    assert!(applied[1].profile);
    for call in applied {
        assert!(!call.keep_links, "somebody else's programs wait for a link");
        assert_eq!(call.choices, choices);
    }
}

/// Old code: "Restored.", and the bindings were nowhere.
#[test]
fn with_no_profile_open_the_bindings_left_behind_are_said() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let key = from_file(&lib, &["setup", "bindings"]);
    let profiles = Opened::default();
    let none = Choices::default();
    let copier = rig.copier_over(&profiles);
    let plan = copier.plan_active(&key, &none);
    assert_eq!(
        plan.notes,
        vec![
            "Its settings replace the ones of this stick.",
            "No profile is open, so its bindings won't be restored.",
        ]
    );
    let r = copier.make_active(&key, &none, "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(
        r.warnings,
        vec!["No profile is open, so its bindings weren't restored."]
    );
    // Active with no bindings to compare.
    let mark = stick_a(&lib).active.unwrap();
    assert_eq!((mark.setup, mark.bindings), (key, String::new()));
    // Nothing but bindings: it can't be.
    let only = from_file(&lib, &["bindings"]);
    let calls = rig.build.calls().len();
    let r = copier.make_active(&only, &none, "");
    assert_eq!(
        (r.ok, r.error.as_str()),
        (
            false,
            "No profile is open, so its bindings can't be restored."
        )
    );
    assert_eq!(rig.build.calls().len(), calls, "no autosave for nothing");
}

#[test]
fn the_users_own_configuration_keeps_its_links_and_a_redo_its_profiles() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "bindings"],
        None,
        "",
        &[String::new()],
    );
    let open = write(&dir, "open.xml", XML.as_bytes());
    let profiles = Opened {
        open: Some(open.clone()),
        ..Opened::default()
    };
    let r = rig
        .copier_over(&profiles)
        .make_active(&key, &Choices::default(), "");
    assert_eq!(r.changed, vec![open]);
    assert!(rig.packs.applied().iter().all(|a| a.keep_links));
    // Redo goes where its Undo went, not into whatever is open.
    let other = write(&dir, "other.xml", XML.as_bytes());
    let choices = Choices::of(Some(&json!({"profiles": [other]})));
    let r = rig.copier_over(&profiles).make_active(&key, &choices, "");
    assert_eq!(r.changed, choices.profiles.unwrap());
}

/// Old code: a Copy passed no choices on. A missing vJoy's actions may go to a vJoy the
/// setup uses already: on a PC with one vJoy there is no other way.
#[test]
fn the_choice_of_an_output_reaches_the_import() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    let output = |name: &str| OutputUse {
        name: name.to_owned(),
        to: name.to_owned(),
        actions: 2,
        ..OutputUse::default()
    };
    rig.packs.plan.outputs = vec![output("vJoy 1"), output("vJoy 2")];
    let profile = write(&dir, "p.xml", XML.as_bytes());
    for to in ["vJoy 1", "vJoy 3"] {
        let r = rig.copier().copy(
            &key,
            "Stick B",
            B,
            &parts(&["setup", "bindings"]),
            std::slice::from_ref(&profile),
            &parts(&["Default"]),
            &Choices::of(Some(&json!({"outputs": {"vJoy 2": to}}))),
        );
        assert!(r.ok, "{}", r.error);
        let applied = rig.packs.applied();
        assert_eq!(applied.last().unwrap().choices.outputs["vJoy 2"], to);
    }
}

/// The plan counts what isn't per profile once, and names the modes of each profile.
#[test]
fn a_plan_over_two_profiles_says_each_thing_once() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    let link = crate::device_pack::LinkFact {
        kind: "program".to_owned(),
        path: "<user>\\a.exe".to_owned(),
        arguments: "--quiet".to_owned(),
        inputs: parts(&["Button 20 in Keys"]),
    };
    rig.packs.plan = WirePlan {
        modes: parts(&["Landing"]),
        missing_logical: vec![("button".into(), 3, "u".into())],
        facts: Facts {
            links: vec![link],
            does: parts(&["Types keys: Button 1 in Keys"]),
        },
        outputs: vec![OutputUse {
            name: "vJoy 2".to_owned(),
            actions: 36,
            to: "vJoy 1".to_owned(),
            choices: parts(&["vJoy 1"]),
            ..OutputUse::default()
        }],
        makes_modes: parts(&["Landing"]),
        osc_inputs: parts(&["Fader"]),
        osc_targets: parts(&["Desk"]),
        other_devices: parts(&["Throttle"]),
        ..WirePlan::default()
    };
    let files = [
        write(&dir, "a.xml", XML.as_bytes()),
        write(&dir, "b.xml", XML.as_bytes()),
    ];
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &files,
        &parts(&["Landing"]),
        &Choices::default(),
    );
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(
        Value::Object(plan.before.json()),
        json!({
            "facts": {
                "links": [{"kind": "program", "path": "<user>\\a.exe",
                           "arguments": "--quiet", "inputs": ["Button 20 in Keys"]}],
                "does": ["Types keys: Button 1 in Keys"],
            },
            "outputs": [{"name": "vJoy 2", "actions": 36, "here": false, "to": "vJoy 1",
                         "choices": ["vJoy 1"], "shared": 0, "inUse": 0}],
            "missingLogical": ["Button 3"],
            "makesModes": [{"profile": "a", "modes": ["Landing"]},
                           {"profile": "b", "modes": ["Landing"]}],
            "addsOsc": {"inputs": ["Fader"], "targets": ["Desk"]},
            "otherDevices": ["Throttle"],
            "refused": "",
        })
    );
}

/// 10 S69, 16 S195 (contract D 2.2): Copy's and Restore's Before box gain only `"inUse": 0` on
/// each output; only inserting a flow fills it. Old code: the outputs have no "inUse".
#[test]
fn copy_and_restore_json_only_gain_in_use_zero() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.plan = WirePlan {
        modes: parts(&["Default"]),
        outputs: vec![OutputUse {
            name: "vJoy 2".to_owned(),
            actions: 3,
            to: "vJoy 1".to_owned(),
            choices: parts(&["vJoy 1"]),
            shared: 1,
            ..OutputUse::default()
        }],
        ..WirePlan::default()
    };
    let files = [write(&dir, "a.xml", XML.as_bytes())];
    let copy = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &files,
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(copy.ok, "{}", copy.error);
    assert_eq!(
        Value::Object(copy.before.json()),
        json!({
            "facts": {"links": [], "does": []},
            "outputs": [{"name": "vJoy 2", "actions": 3, "here": false, "to": "vJoy 1",
                         "choices": ["vJoy 1"], "shared": 1, "inUse": 0}],
            "missingLogical": [],
            "makesModes": [],
            "addsOsc": {"inputs": [], "targets": []},
            "otherDevices": [],
            "refused": "",
        })
    );
    rig.sticks.plugged.push(A.to_owned());
    rig.sticks.known.push(("Stick A".to_owned(), A.to_owned()));
    let profiles = Opened {
        open: Some(write(&dir, "open.xml", XML.as_bytes())),
        ..Opened::default()
    };
    let restore = rig
        .copier_over(&profiles)
        .plan_active(&key, &Choices::default());
    assert!(restore.ok, "{}", restore.error);
    assert_eq!(
        Value::Object(restore.before.json())["outputs"],
        json!([{"name": "vJoy 2", "actions": 3, "here": false, "to": "vJoy 1",
                "choices": ["vJoy 1"], "shared": 1, "inUse": 0}]),
        "Restore"
    );
}

/// Old code: Undo put the stick back and left the new modes and Logical Device inputs. The
/// record is read from `library.json`, as after a restart.
#[test]
fn undo_takes_back_what_the_copy_made_outside_the_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.makes = Made {
        logical: parts(&["uid-7"]),
        modes: vec![(String::new(), parts(&["Flight", "Landing"]))],
        ..Made::default()
    };
    rig.packs.used = parts(&["in-use"]);
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let modes_of = |path: &str| model_of(path).mode_names();
    let before = modes_of(&profile);
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    assert!(r.logical_changed);
    assert!(modes_of(&profile).contains(&"Flight".to_owned()));
    // Saved under another name since: its modes are taken back there too.
    let renamed = write(&dir, "renamed.xml", &fs::read(&profile).unwrap());
    assert!(lib.note_profile_renamed(&profile, &renamed, "").ok);

    rig.packs.makes = Made::default();
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(r.logical_changed);
    assert_eq!(modes_of(&profile), before);
    assert_eq!(modes_of(&renamed), before);
    let taken = lock(&rig.packs.taken).clone();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].0.logical, parts(&["uid-7"]));
    assert!(taken[0].1.contains("in-use"), "what is used is told");
    // Undo doesn't make Logical Device inputs; Redo from the autosaves does.
    assert!(rig
        .packs
        .applied()
        .iter()
        .all(|a| !a.choices.create_logical));
    let done = rig.packs.applied().len();
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(rig.packs.applied()[done..]
        .iter()
        .all(|a| a.choices.create_logical && a.keep_links));
}

/// A file the Copy wrote outside the stick that was saved again since is asked about before
/// Undo changes anything; after a yes it goes back (10 S41, question 8 a). Old code: Undo never
/// asked (its packs port had no `changed_since`, so this does not compile on it) and left
/// such a file as it was.
#[test]
fn undo_asks_first_when_a_file_was_saved_again_since() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.makes = Made {
        logical: parts(&["uid-7"]),
        ..Made::default()
    };
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    rig.packs.makes = Made::default();
    rig.packs.changed = parts(&["vJoy 1\\module.json"]);
    let autosaves = rig.build.calls().len();

    let asked = rig.copier().undo_last();
    assert!(!asked.ok);
    assert_eq!(asked.ask, "Undo the Copy?");
    assert_eq!(
        asked.error,
        "These files changed after the copy: vJoy 1\\module.json. Undo discards those changes."
    );
    assert_eq!(asked.json()["ask"], "Undo the Copy?");
    // Nothing changed: no autosave, nothing taken back, still an Undo.
    assert_eq!(rig.build.calls().len(), autosaves);
    assert!(lock(&rig.packs.taken).is_empty());
    let undone = lib.last_change().unwrap().get("undone").cloned();
    assert_ne!(undone, Some(serde_json::json!(true)));

    let r = rig.copier().undo_change_anyway(None);
    assert!(r.ok, "{}", r.error);
    assert!(r.ask.is_empty());
    assert_eq!(lock(&rig.packs.taken).len(), 1);
    assert_eq!(lib.last_change().unwrap()["undone"], true);
}

/// No Undo is kept for a Copy that changed nothing, so what it made goes at once.
#[test]
fn a_copy_that_fails_leaves_nothing_behind() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.makes = Made {
        logical: parts(&["uid-7"]),
        ..Made::default()
    };
    // The change itself goes through and the file can't be saved.
    struct Unsaved(DiskProfiles);
    impl ProfilePort for Unsaved {
        fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
            self.0.read(path, f)
        }
        fn batch(&self, paths: &[String], _: &str, change: &mut ChangeFn<'_>) -> BatchResult {
            let mut profile = self.0.load(&paths[0]).unwrap();
            assert!(!change(&mut profile, false).failed);
            BatchResult {
                failed: paths.to_vec(),
                error: "no profile could be changed.".to_owned(),
                ..BatchResult::default()
            }
        }
        fn exists(&self, stored: &str) -> bool {
            self.0.exists(stored)
        }
    }
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let r = rig.copier_over(&Unsaved(DiskProfiles::default())).copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(!r.ok);
    assert_eq!(lock(&rig.packs.taken)[0].0.logical, parts(&["uid-7"]));
    assert!(lib.last_change().is_none());
}

/// Gripe 38 (10 S34): the result line is the only line the window shows when no profile could
/// be changed, so it names the profile that couldn't be read and why. Old code: it said only
/// "Copy to Stick B: no profile could be changed." and the name stayed in the warnings.
#[test]
fn a_copy_into_a_profile_that_cant_be_read_names_it_in_the_result_line() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, key) = copy_rig(&lib);
    let profile = write(&dir, "bad.xml", b"<profile");
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(!r.ok);
    assert!(
        r.error
            .contains("no profile could be changed. bad.xml couldn't be read"),
        "{}",
        r.error
    );
    assert!(r.error.ends_with("It was left as it was."), "{}", r.error);
}

/// 10 LIB-DUP-INPUT-WORD: the words a Copy message gives each kind of input stay exactly as
/// they were now that it takes them from the pack's own (`base_name`). Passes on the old code
/// too: it pins the text.
#[test]
fn copy_input_words_keep_their_text() {
    let input = |kind: &str, id: &str| crate::profile_xml::Input {
        device_id: A.to_owned(),
        input_type: kind.to_owned(),
        mode: "Default".to_owned(),
        input_id: id.to_owned(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: String::new(),
    };
    let word = |kind: &str, id: &str| crate::library_copy::helpers::input_word(&input(kind, id));
    assert_eq!(
        word("axis", "2"),
        crate::references::control_word(A, "axis", "2")
    );
    assert_eq!(word("Hat", "1"), "Hat 1");
    assert_eq!(word("button", "3"), "Button 3");
    assert_eq!(word("key", "30"), "Control 30");
    assert_eq!(word("mouse", "1"), "Control 1");
}
