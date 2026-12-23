// SPDX-License-Identifier: GPL-3.0-only

//! Copy to Another Stick (10 S22-S25).

use super::*;
#[test]
fn copy_puts_the_setup_on_the_stick_and_records_it() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, key) = copy_rig(&lib);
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
    let calls = rig.build.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (
            calls[0].name.as_str(),
            calls[0].trigger.as_str(),
            calls[0].reason.as_str()
        ),
        ("Stick B", "copy", "Autosave: before Copy from Stick A")
    );
    assert_eq!(calls[0].profiles, vec![profile.clone()]);
    // The module file once (no profile), then the wires into the profile.
    let applied = rig.packs.applied();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[0].items, vec!["in.checks", "in.names", "in.groups"]);
    assert!(!applied[0].profile);
    assert_eq!(applied[1].items, vec!["wire:Default"]);
    assert!(applied[1].profile);
    assert_eq!(applied[1].target_guid, B);
    assert_eq!(
        r.notes,
        vec!["Imported.", "Two lines.", "Bindings copied into 1 profile."]
    );
    assert_eq!(r.changed, vec![profile]);
    let setup = setup_of(&lib, &key);
    assert_eq!(setup.history.last().unwrap()["text"], "Copied to Stick B");
    let last = lib.last_change().unwrap();
    assert_eq!(last["op"], "copy");
    assert_eq!(last["label"], "Copy DCS F-16 to Stick B");
}

#[test]
fn copy_refusals() {
    let dir = Dir::new();
    let lib = library(&dir, &["{BUILT-IN}"]);
    let (mut rig, key) = copy_rig(&lib);
    let p = parts(&["setup"]);
    let r = rig
        .copier()
        .copy("nope", "Stick B", B, &p, &[], &[], &Choices::default());
    assert_eq!(r.error, "This configuration isn't in the Device Library.");
    let r = rig
        .copier()
        .copy(&key, "  ", B, &p, &[], &[], &Choices::default());
    assert_eq!(r.error, "Choose the stick to copy to.");
    let r = rig.copier().copy(
        &key,
        "Stick B",
        "{BUILT-IN}",
        &p,
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "Stick B is an internal input, so Copy isn't available for it."
    );
    let r = rig.copier().copy(
        &key,
        "Stick C",
        "{CCCCCCCC-1111-2222-3333-444455556666}",
        &p,
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "Stick C isn't set up on this PC. Plug it in once, and you can copy a configuration to it."
    );
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["nonsense"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(r.error, "Select at least one part to copy.");
    // Only bindings and no profile: nothing of what was selected.
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &[],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "The configuration has none of the parts you selected."
    );
    // The autosave fails: nothing is changed.
    lock(&rig.build.fail).push("Stick B".to_owned());
    let r = rig
        .copier()
        .copy(&key, "Stick B", B, &p, &[], &[], &Choices::default());
    assert_eq!(
        r.error,
        "The autosave of Stick B couldn't be kept (disk full), so nothing was changed."
    );
    assert!(rig.packs.applied().is_empty());
    assert!(lib.last_change().is_none());
    // The pack breaks: its error comes back with the autosave kept.
    lock(&rig.build.fail).clear();
    *lock(&rig.packs.fail_apply) = true;
    let r = rig
        .copier()
        .copy(&key, "Stick B", B, &p, &[], &[], &Choices::default());
    assert!(!r.ok);
    assert_eq!((r.error.as_str(), r.autosaves.len()), ("the pack broke", 1));
    rig.sticks.plugged.clear();
    let r = rig
        .copier()
        .copy(&key, "Stick B", B, &p, &[], &[], &Choices::default());
    assert_eq!(
        r.error,
        "Stick B isn't set up on this PC. Plug it in once, and you can copy a configuration to it."
    );
}

#[test]
fn a_damaged_module_file_is_never_copied_to_another_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, _) = copy_rig(&lib);
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Broken",
        false,
        &["setup_damaged", "bindings"],
        None,
        "",
        &[],
    );
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "device_map"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "This configuration's module file is damaged, so only its bindings can be copied."
    );
    let all = parts(&PARTS);
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &all,
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(plan.ok);
    assert!(plan.warnings.contains(
        &"This configuration's module file is damaged, so only its bindings will copy.".to_owned()
    ));
    assert_eq!(plan.items, vec!["wire:Default"]);
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &all,
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    assert!(rig
        .packs
        .applied()
        .iter()
        .all(|a| a.items.iter().all(|i| i.starts_with("wire:"))));
}

#[test]
fn the_autosave_before_a_make_active_quotes_an_autosave_once() {
    assert_eq!(
        active_reason("Evening"),
        "Autosave: before making \u{201c}Evening\u{201d} active"
    );
    assert_eq!(
        active_reason("Autosave: before Import pack"),
        "Autosave: before making \u{201c}before Import pack\u{201d} active"
    );
}

#[test]
fn plan_copy_lists_what_the_target_lacks() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.limits = Some(Controls::from([
        ("button".to_owned(), [1, 2].into()),
        ("axis".to_owned(), [1].into()),
        ("hat".to_owned(), [].into()),
    ]));
    rig.packs.checked = Controls::from([
        ("button".to_owned(), [1, 2, 3].into()),
        ("axis".to_owned(), [1, 2].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    rig.packs.plan = WirePlan {
        left_out: vec!["Button 9".into()],
        modes: vec!["Default".into()],
        counts: HashMap::from([("Default".to_owned(), 4)]),
        missing_logical: vec![("button".into(), 3, "u".into())],
        ..WirePlan::default()
    };
    let profile = write(&dir, "pp.xml", XML.as_bytes());
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(plan.ok);
    assert_eq!(
        plan.warnings,
        vec![
            "Stick B doesn't have these controls, so they won't copy: Button 3, Y Axis, Hat 1.",
            "Bindings for controls that Stick B doesn't have won't be copied: Button 9.",
        ]
    );
    assert_eq!(plan.before.missing_logical, vec!["Button 3"]);
    assert_eq!(
        plan.modes,
        vec![ModeCount {
            name: "Default".into(),
            count: 4
        }]
    );
    assert_eq!(
        (plan.target.as_str(), plan.source.as_str()),
        ("Stick B", "Stick A")
    );
    assert_eq!(
        plan.items,
        vec!["in.checks", "in.names", "in.groups", "wire:Default"]
    );
    // Limits not known: said.
    rig.packs.limits = None;
    rig.packs.plan = WirePlan::default();
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        plan.warnings,
        vec![
            "The program can't tell which controls Stick B has, so it couldn't check the bindings."
        ]
    );
}

#[test]
fn copying_a_devices_current_settings_builds_a_pack_per_profile() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, _) = copy_rig(&lib);
    let dev_key = lib
        .devices()
        .into_iter()
        .find(|d| d.name == "Stick A")
        .unwrap()
        .key;
    *lock(&rig.build.current) = Some(CurrentPack {
        data: GMAP.to_vec(),
        holds: parts(&["setup", "bindings"]),
        modes: parts(&["Default"]),
    });
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let both = parts(&["setup", "bindings"]);
    let plan = rig.copier().plan_copy(
        &dev_key,
        "Stick B",
        B,
        &both,
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(plan.holds, Some(both.clone()));
    assert_eq!(plan.source_modes, Some(parts(&["Default"])));
    let r = rig.copier().copy(
        &dev_key,
        "Stick B",
        B,
        &both,
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    let applied = rig.packs.applied();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[1].items, vec!["wire:Default"]);
    // No line in a saved setup's log for current settings; the label names the device.
    assert_eq!(
        lib.last_change().unwrap()["label"],
        "Copy Stick A to Stick B"
    );
    // The stick can't be copied onto itself.
    let r = rig.copier().copy(
        &dev_key,
        "Stick A",
        A,
        &parts(&["setup"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert!(!r.ok);
}
