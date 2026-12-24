// SPDX-License-Identifier: GPL-3.0-only

//! Make Active, its edit tracking and Undo of it (10 S81, S82).

use super::*;

/// Two configurations of Stick A, the first one active and its bindings in the open
/// profile `path`.
fn two_kept(rig: &Rig<'_>, profiles: &Opened) -> (String, String) {
    let path = profiles.open.clone().unwrap();
    let both = ["setup", "bindings"];
    let held = std::slice::from_ref(&path);
    let hat = keep(
        rig.lib,
        "Stick A",
        A,
        "Hat layer",
        false,
        &both,
        None,
        "",
        held,
    );
    let two = keep(
        rig.lib,
        "Stick A",
        A,
        "Two-stage trigger",
        false,
        &both,
        None,
        "",
        held,
    );
    rig.build.stick_is("m1", "b1");
    let dev = stick_a(rig.lib);
    let marked = rig.copier_over(profiles).mark_active(&dev.key, &hat, &path);
    assert!(marked.ok, "{}", marked.error);
    (hat, two)
}

fn keys_of(lib: &Library) -> Vec<String> {
    stick_a(lib).setups.into_iter().map(|s| s.key).collect()
}

fn opened(dir: &Dir) -> Opened {
    Opened {
        open: Some(write(dir, "open.xml", XML.as_bytes())),
        ..Opened::default()
    }
}

/// Old code: the bindings went into the profiles the setup came from, and nothing said
/// which modes they replaced or which setup the stick has.
#[test]
fn make_active_puts_the_bindings_into_the_open_profile_only() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.packs.plan.modes = parts(&["Default", "Landing"]);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "calibration", "bindings"],
        None,
        "",
        std::slice::from_ref(&there),
    );
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    let plan = copier.plan_active(&key, &none);
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(
        plan.notes,
        vec!["Its bindings go into the open profile, open, and replace this stick's bindings in 2 modes: Default, Landing."]
    );
    assert_eq!(plan.replaced_modes, parts(&["Default", "Landing"]));
    assert_eq!(plan.edited, None);
    let r = copier.make_active(&key, &none, "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.changed, vec![open.clone()]);
    assert_eq!(fs::read(&there).unwrap(), XML.as_bytes());
    assert_eq!(r.replaced_modes, parts(&["Default", "Landing"]));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(
        r.notes.last().unwrap(),
        "Its bindings are in the open profile, open."
    );
    let call = rig.build.calls().remove(0);
    assert_eq!(
        call.reason,
        "Autosave: before making \u{201c}Evening\u{201d} active"
    );
    assert_eq!(call.profiles, vec![open.clone()]);
    // The image comes back with it (10 S62), calibration too.
    let applied = rig.packs.applied();
    assert_eq!(
        applied[0].items,
        vec![
            "in.checks",
            "in.names",
            "in.groups",
            "in.image",
            "in.calibration"
        ]
    );
    assert_eq!(applied[1].items, vec!["wire:Default", "wire:Landing"]);
    assert_eq!(
        setup_of(&lib, &key).history.last().unwrap()["text"],
        "Made active"
    );
    assert_eq!(
        lib.last_change().unwrap()["label"],
        "Make \u{201c}Evening\u{201d} active"
    );
    let dev = stick_a(&lib);
    assert_eq!(
        dev.active,
        Some(Active {
            setup: key,
            profile: open,
            module: "m1".to_owned(),
            bindings: "b1".to_owned(),
            model: String::new(),
        })
    );
    // Not edited right after; then each part by itself.
    assert!(!copier.edited(&dev).unwrap().any());
    rig.build.stick_is("m1", "b2");
    let edited = copier.edited(&dev).unwrap();
    assert_eq!((edited.module, edited.bindings), (false, true));
    rig.build.stick_is("m2", "b1");
    let edited = copier.edited(&dev).unwrap();
    assert_eq!((edited.module, edited.bindings), (true, false));
}

#[test]
fn make_active_refusals() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    let none = Choices::default();
    let bad = keep(
        &lib,
        "Stick A",
        A,
        "Bad",
        false,
        &["setup_damaged"],
        None,
        "",
        &[],
    );
    let error = |rig: &Rig<'_>, key: &str| rig.copier().make_active(key, &none, "").error;
    assert_eq!(
        error(&rig, &bad),
        "This configuration's module file is damaged and it has no bindings, so it can't be made active."
    );
    assert_eq!(
        error(&rig, "nope"),
        "This configuration isn't in the Device Library."
    );
    rig.sticks.plugged.clear();
    assert_eq!(
        error(&rig, &bad),
        "Stick A isn't set up on this PC. Plug it in once, and you can make this configuration active."
    );
    assert_eq!(stick_a(&lib).active, None);
    assert!(rig.build.calls().is_empty());
}

#[test]
fn the_edits_are_asked_about_before_anything_changes() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    assert_eq!(copier.plan_active(&two, &none).edited, None);
    rig.build.stick_is("m2", "b1");
    assert_eq!(
        copier.plan_active(&two, &none).edited,
        Some(Edited {
            setup: hat.clone(),
            module: true,
            bindings: false,
        })
    );
    let r = copier.make_active(&two, &none, "");
    assert_eq!(
        (r.ok, r.error.as_str()),
        (false, "Choose what to do with your edits.")
    );
    assert!(rig.build.calls().is_empty() && rig.packs.applied().is_empty());
    assert_eq!(stick_a(&lib).active.unwrap().setup, hat);
}

/// Undo puts everything back: the active mark (edited, as it was) and the list. Redo, the
/// window's way (the same call again), saves the edits once more, never twice.
#[test]
fn edits_saved_as_a_new_configuration_go_again_with_undo() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    rig.build.stick_is("m2", "b1");
    let own = || -> Vec<String> {
        stick_a(&lib)
            .setups
            .into_iter()
            .filter(|s| s.own)
            .map(|s| s.name)
            .collect()
    };
    let mut choices = Choices::default();
    for _ in 0..2 {
        let r = copier.make_active(&two, &choices, "new");
        assert!(r.ok, "{}", r.error);
        assert_eq!(own().len(), 3);
        assert!(own().contains(&"Hat layer (edited)".to_owned()));
        let dev = stick_a(&lib);
        assert_eq!(dev.active.as_ref().unwrap().setup, two);
        assert!(!copier.edited(&dev).unwrap().any());
        let r = copier.undo_last();
        assert!(r.ok, "{}", r.error);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(own().len(), 2);
        let dev = stick_a(&lib);
        let mark = dev.active.clone().unwrap();
        assert_eq!((mark.setup.as_str(), mark.module.as_str()), (&*hat, "m1"));
        assert!(copier.edited(&dev).unwrap().module, "edited, as it was");
        choices.profiles = Some(vec![open.clone()]);
    }
    assert_eq!(
        rig.build.saved(),
        vec![(Some(open), "Hat layer (edited)".to_owned(), String::new()); 2]
    );
    // Redo from the record: the other one is active again, and the edits are kept once.
    let r = copier.undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(stick_a(&lib).active.unwrap().setup, two);
    let edited = |name: &String| name == "Hat layer (edited)";
    assert_eq!(own().iter().filter(|n| edited(n)).count(), 1);
    assert!(copier.undo_last().ok);
    assert!(!own().iter().any(edited));
}

/// Undo puts back what the configuration held, and Redo (both ways) replaces it again.
#[test]
fn edits_that_replaced_the_active_one_are_taken_out_again_by_undo() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    rig.build.stick_is("m2", "b2");
    let held = |lib: &Library| {
        let row = setup_of(lib, &hat);
        let bytes = fs::read(&row.pack).unwrap();
        (bytes, row.pack, row.holds, row.profiles, row.made)
    };
    let files = |lib: &Library| {
        let rows = stick_a(lib).setups;
        assert!(rows.iter().all(|s| fs::metadata(&s.pack).is_ok()));
        rows.iter()
            .filter(|s| s.name.starts_with("Autosave: before replacing"))
            .count()
    };
    let replaced = |lib: &Library| {
        // It keeps its key and name; what it holds is the fake draft's.
        let row = setup_of(lib, &hat);
        assert_eq!(row.name, "Hat layer");
        assert_eq!(row.holds, parts(&["setup"]));
        assert!(row.profiles.is_empty());
        assert_eq!(stick_a(lib).active.unwrap().setup, two);
        assert_eq!(files(lib), 1, "its earlier contents, once");
    };
    let before = held(&lib);
    let again = Choices {
        profiles: profiles.open.clone().map(|p| vec![p]),
        ..Choices::default()
    };
    for choices in [Choices::default(), again] {
        let r = copier.make_active(&two, &choices, "replace");
        assert!(r.ok, "{}", r.error);
        replaced(&lib);
        let r = copier.undo_last();
        assert!(r.ok, "{}", r.error);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(held(&lib), before);
        assert_eq!(files(&lib), 0);
        let dev = stick_a(&lib);
        assert_eq!(dev.active.as_ref().unwrap().setup, hat);
        let edited = copier.edited(&dev).unwrap();
        assert_eq!((edited.module, edited.bindings), (true, true));
    }
    // Redo and Undo from the record.
    assert!(copier.undo_last().ok);
    replaced(&lib);
    assert!(copier.undo_last().ok);
    assert_eq!(held(&lib), before);
    assert!(rig.build.saved().is_empty());
}

#[test]
fn edits_dropped_stay_in_the_autosave_only() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    rig.build.stick_is("m2", "b1");
    let copier = rig.copier_over(&profiles);
    let r = copier.make_active(&two, &Choices::default(), "drop");
    assert!(r.ok, "{}", r.error);
    assert_eq!(setup_of(&lib, &hat).holds, parts(&["setup", "bindings"]));
    assert!(rig.build.saved().is_empty());
    assert_eq!(keys_of(&lib).len(), 3, "the two and the autosave");
    assert_eq!(r.autosaves.len(), 1);
}

#[test]
fn the_name_of_the_edits_is_never_longer_than_a_name() {
    assert_eq!(edited_name("Hat layer"), "Hat layer (edited)");
    assert_eq!(edited_name(""), "");
    let long = edited_name(&"x".repeat(NAME_LIMIT));
    assert_eq!(long.chars().count(), NAME_LIMIT);
    assert!(long.ends_with(" (edited)"));
}

/// Old code: a saved setup's "." was read as a file name, so after the first save its Undo
/// changed no profile.
#[test]
fn make_active_in_a_never_saved_profile_and_its_undo_after_the_first_save() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    rig.build.stick_is("m1", "b1");
    let path = write(&dir, "blank.xml", XML.as_bytes());
    let blank = Opened {
        open: Some(String::new()),
        blank: Some(path.clone()),
        ..Opened::default()
    };
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "bindings"],
        None,
        "",
        &[".".to_owned()],
    );
    let r = rig
        .copier_over(&blank)
        .make_active(&key, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.changed, vec![String::new()]);
    let dev = stick_a(&lib);
    let mark = dev.active.clone().unwrap();
    assert_eq!((mark.profile.as_str(), mark.bindings.as_str()), (".", "b1"));
    assert!(!rig.copier_over(&blank).edited(&dev).unwrap().any());
    // Saved for the first time: Undo goes to the file.
    let saved = write(&dir, "first.xml", XML.as_bytes());
    assert!(lib.note_profile_renamed("", &saved, "").ok);
    let spy = Spy::new(false);
    let r = rig.copier_over(&spy).undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![saved]]);
    assert_eq!(stick_a(&lib).active, None, "none was active before");
}

/// Old code: Undo followed the first save of any never-saved profile, so the configuration
/// active before came back with another profile's file as its own.
#[test]
fn undo_puts_the_earlier_mark_back_on_its_own_never_saved_profile_only() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    rig.build.stick_is("m1", "b1");
    let path = write(&dir, "blank.xml", XML.as_bytes());
    let blank = Opened {
        open: Some(String::new()),
        blank: Some(path),
        ..Opened::default()
    };
    let setup = |name: &str| {
        keep(
            &lib,
            "Stick A",
            A,
            name,
            false,
            &["setup", "bindings"],
            None,
            "",
            &[".".to_owned()],
        )
    };
    let (morning, evening) = (setup("Morning"), setup("Evening"));
    let device = stick_a(&lib).key;
    let earlier = Active {
        setup: morning,
        profile: ".".to_owned(),
        module: "m1".to_owned(),
        bindings: "b0".to_owned(),
        model: "run-1".to_owned(),
    };
    assert!(lib.set_active(&device, Some(&earlier)).ok);
    let r = rig
        .copier_over(&blank)
        .make_active(&evening, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    // Another never-saved profile is saved for the first time.
    let other = write(&dir, "other.xml", XML.as_bytes());
    assert!(lib.note_profile_renamed("", &other, "run-2").ok);
    let r = rig.copier_over(&Spy::new(false)).undo_last();
    assert!(r.ok, "{}", r.error);
    let back = stick_a(&lib).active.unwrap();
    assert_eq!(
        (
            back.setup.as_str(),
            back.profile.as_str(),
            back.model.as_str()
        ),
        (earlier.setup.as_str(), ".", "run-1")
    );
}

/// Old code: the settings stayed changed and the answer said it went well.
#[test]
fn when_the_bindings_cant_go_in_nothing_is_changed() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    rig.build.stick_is("m2", "b1");
    let before = keys_of(&lib);
    *lock(&rig.packs.fail_wires) = true;
    let copier = rig.copier_over(&profiles);
    let r = copier.make_active(&two, &Choices::default(), "new");
    assert!(!r.ok);
    assert!(!r.error.contains("Undo"), "{}", r.error);
    // The module file as the autosave had it; the Library as it was.
    assert_eq!(
        lock(&rig.sticks.modules).get("Stick A").cloned().unwrap(),
        exact_module_bytes(GMAP, "module.json").unwrap()
    );
    assert_eq!(keys_of(&lib), before);
    assert!(r.autosaves.is_empty() && lib.last_change().is_none());
    let mark = stick_a(&lib).active.unwrap();
    assert_eq!((mark.setup.as_str(), mark.module.as_str()), (&*hat, "m1"));
}

/// Old code: the answer was the error alone, with the module file changed and no Undo.
#[test]
fn a_module_write_that_fails_half_way_leaves_a_working_undo() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    *lock(&rig.packs.fail_apply) = true;
    // Nothing was written: nothing is kept either.
    let r = copier.make_active(&two, &Choices::default(), "");
    assert_eq!((r.ok, r.error.as_str()), (false, "the pack broke"));
    assert!(r.autosaves.is_empty() && lib.last_change().is_none());
    assert_eq!(keys_of(&lib).len(), 2);
    // Changed, and it can't be put back now: the stick's digest differs after the write.
    *lock(&rig.build.modules) = parts(&["m1", "m1", "half"]);
    let r = copier.make_active(&two, &Choices::default(), "");
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "the pack broke Some of the stick's settings were changed. Undo puts them back."
    );
    assert_eq!(
        lib.last_change().unwrap()["autosaves"],
        json!(r.autosaves.clone())
    );
    assert_eq!(stick_a(&lib).active.unwrap().setup, hat);
    *lock(&rig.packs.fail_apply) = false;
    let r = copier.undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(lock(&rig.sticks.modules).contains_key("Stick A"));
    assert_eq!(stick_a(&lib).active.unwrap().setup, hat);
}

/// Old code: the autosave before it pushed the oldest autosave over the limit, the one that
/// was being put back.
#[test]
fn an_autosaved_configuration_made_active_survives_the_limit() {
    let dir = Dir::new();
    let (lib, clock) = library_clocked(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    assert!(lib.set_settings(Some(1), None).ok);
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Autosave: before Copy from Stick B",
        true,
        &["setup", "bindings"],
        Some(&["setup", "bindings"]),
        "module.json",
        &[],
    );
    clock.step(std::time::Duration::from_secs(60));
    let r = rig
        .copier_over(&profiles)
        .make_active(&key, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(stick_a(&lib).active.unwrap().setup, key);
    assert_eq!(
        rig.build.calls()[0].reason,
        "Autosave: before making \u{201c}before Copy from Stick B\u{201d} active"
    );
}

#[test]
fn make_active_of_a_built_in_input_needs_no_plugged_in_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &["{BUILT-IN}"]);
    let mut rig = Rig::new(&lib);
    rig.packs.plan.modes = parts(&["Default"]);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let key = keep(
        &lib,
        "Logical Device",
        "{BUILT-IN}",
        "Kept",
        false,
        &["setup", "bindings"],
        None,
        "",
        std::slice::from_ref(&there),
    );
    let copier = rig.copier_over(&profiles);
    let plan = copier.plan_active(&key, &Choices::default());
    assert_eq!(
        plan.notes,
        vec!["Its bindings go into the open profile, open, and replace this input's bindings in 1 mode: Default."]
    );
    let r = copier.make_active(&key, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.autosaves.len(), 1);
    assert_eq!(fs::read(&there).unwrap(), XML.as_bytes());
    let calls = rig.build.calls();
    assert_eq!(
        calls[0].reason,
        "Autosave: before making \u{201c}Kept\u{201d} active"
    );
    assert_eq!(calls[0].trigger, "copy");
    assert_eq!(calls[0].profiles, vec![open.clone()]);
    assert_eq!(
        lib.last_change().unwrap()["label"],
        "Make \u{201c}Kept\u{201d} active"
    );
    let (dev, _) = copier.find_setup(&key).unwrap();
    let mark = dev.active.unwrap();
    assert_eq!((mark.setup, mark.profile), (key, open));
}

/// 10 S85: a configuration in the old layout is not made active. It is refused, with the
/// program's one sentence alone, by the plan, Make Active and Copy, before any edit is kept or
/// autosave made, and nothing changes. Old code: the refusal read "The configuration couldn't
/// be read: " before the sentence, and Make Active went on to keep the edits first.
#[test]
fn a_configuration_in_the_old_layout_is_not_made_active() {
    let sentence = crate::error::OLD_LAYOUT_SENTENCE;
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Before",
        false,
        &["setup", "bindings"],
        None,
        "",
        std::slice::from_ref(&there),
    );
    rig.packs.old_layout = true;
    let profiles = opened(&dir);
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    let plan = copier.plan_active(&key, &none);
    assert!(!plan.ok);
    assert_eq!(plan.error, sentence);
    for edits in ["", "new"] {
        let made = copier.make_active(&key, &none, edits);
        assert!(!made.ok);
        assert_eq!(made.error, sentence);
    }
    assert!(rig.build.calls().is_empty(), "no autosave was made");
    assert!(
        rig.packs.applied().is_empty(),
        "nothing was put on the stick"
    );
    assert_eq!(stick_a(&lib).active, None);
    assert_eq!(fs::read(&there).unwrap(), XML.as_bytes());

    let (mut rig, key) = copy_rig(&lib);
    rig.packs.old_layout = true;
    let copied = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        &[],
        &[],
        &none,
    );
    assert!(!copied.ok);
    assert_eq!(copied.error, sentence);
    assert!(rig.packs.applied().is_empty());
}

/// What each put of bindings into a profile was told about places (the fake pack's record).
fn kept_places(rig: &Rig<'_>) -> Vec<bool> {
    rig.packs
        .applied()
        .into_iter()
        .filter(|call| call.profile)
        .map(|call| call.keep_places)
        .collect()
}

/// 16 S97, 10 S87 (the user, question 36 a: "the Swap's automatic backup puts its boxes back
/// where they were, like a restore. Configurations from another profile still land as one
/// block"): Make Active of the program's own backup (origin "autosave", not the user's own)
/// keeps its places only in a profile it was saved from; into another profile its bindings land
/// as one block below everything; an autosave the user kept for good (its own) and a user's
/// configuration never keep them. Through the real setups and Make Active, not the flag. Fails
/// on 7954723e5: an autosave kept its places in any profile, a kept-for-good one too.
#[test]
fn make_active_of_an_autosave_keeps_places_only_in_its_own_profile() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.packs.plan.modes = parts(&["Default"]);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let none = Choices::default();
    for (path, how, name, kept) in [
        (
            there.as_str(),
            (true, false),
            "Autosave: before a Swap (there)",
            false,
        ),
        (
            open.as_str(),
            (true, false),
            "Autosave: before a Swap (open)",
            true,
        ),
        (
            open.as_str(),
            (true, true),
            "Autosave: kept for good",
            false,
        ),
        (open.as_str(), (false, true), "Evening", false),
    ] {
        let key = keep_as(
            &lib,
            "Stick A",
            A,
            name,
            how,
            &["setup", "bindings"],
            None,
            "",
            &[path.to_owned()],
        );
        let before = kept_places(&rig).len();
        let r = rig.copier_over(&profiles).make_active(&key, &none, "drop");
        assert!(r.ok, "{name}: {}", r.error);
        assert_eq!(&kept_places(&rig)[before..], [kept], "{name}");
    }
}

/// 16 S97, 10 S87 (question 36 a; the Opus check's B2): the same on a built-in input (its own
/// put-back path): an autosave of the open profile keeps its places, one of another profile
/// doesn't. Fails on 1b01602e2: a built-in input's Make Active never kept them.
#[test]
fn make_active_of_a_built_in_inputs_autosave_keeps_places_in_its_own_profile() {
    let dir = Dir::new();
    let lib = library(&dir, &[BUILT_IN_GUID]);
    let mut rig = Rig::new(&lib);
    rig.packs.plan.modes = parts(&["Default"]);
    // The pack's own modes: what the put-back brings in (`restore_one`).
    rig.packs.ids.modes = parts(&["Default"]);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    for (path, name, kept) in [
        (open.as_str(), "Autosave: before a change (open)", true),
        (there.as_str(), "Autosave: before a change (there)", false),
    ] {
        let key = keep_as(
            &lib,
            "Keyboard",
            BUILT_IN_GUID,
            name,
            (true, false),
            &["setup", "bindings"],
            None,
            "",
            &[path.to_owned()],
        );
        let before = kept_places(&rig).len();
        let r = rig
            .copier_over(&profiles)
            .make_active(&key, &Choices::default(), "drop");
        assert!(r.ok, "{name}: {}", r.error);
        assert_eq!(&kept_places(&rig)[before..], [kept], "{name}");
    }
}

/// 16 S97 ("Restore ... keep their points"; the Opus check's S1): Undo of a Make Active puts the
/// bindings back from its autosave where they were, like a restore, not as a block below
/// everything. Fails on 1b01602e2: the Undo's put-back landed them as one block.
#[test]
fn undo_of_a_make_active_keeps_the_places() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.packs.plan.modes = parts(&["Default"]);
    rig.build.stick_is("m1", "b1");
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "bindings"],
        None,
        "",
        std::slice::from_ref(&open),
    );
    let copier = rig.copier_over(&profiles);
    assert!(copier.make_active(&key, &Choices::default(), "").ok);
    assert_eq!(
        kept_places(&rig),
        [false],
        "a user's configuration lands as a block"
    );
    let undone = copier.undo_last();
    assert!(undone.ok, "{}", undone.error);
    let puts = kept_places(&rig);
    assert!(puts.len() > 1, "the Undo put bindings back: {puts:?}");
    assert!(puts[1..].iter().all(|kept| *kept), "{puts:?}");
}
