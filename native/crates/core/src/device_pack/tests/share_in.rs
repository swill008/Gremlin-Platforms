// SPDX-License-Identifier: GPL-3.0-only

//! A device file from somebody else (D-SHARE-DEVICES, the import half; 08 S116, S132, S136,
//! S137, S139). Each test says why it fails on the code before it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;

use super::*;
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;

const RIGHT: &str = "{12345678-1234-1234-1234-1234567890AB}";
const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";
const LABEL: &str = r#"{"format":"gremlin-device","version":1,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;
const MODULE: &str = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;
const BEEP: &str = r"<device>\sounds\beep.wav";

fn id(n: usize) -> String {
    format!("33333333-3333-4333-8333-{n:012}")
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    let value = value.replace('&', "&amp;").replace('<', "&lt;");
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn action(n: usize, tag: &str, inside: &str) -> String {
    format!("<action id=\"{}\" type=\"{tag}\">{inside}</action>", id(n))
}

/// The box that the inputs' starts connect to and that passes a press on: a Smart Toggle.
const HOLDER: &str = "smart-toggle";

/// A box with a connection to each of `below`, from its first point (a Tempo's `short`, any
/// other kind's `out`).
fn holds(n: usize, tag: &str, below: &[usize]) -> String {
    let point = if tag == "tempo" { "short" } else { "out" };
    let connects: String = below
        .iter()
        .enumerate()
        .map(|(k, b)| {
            format!(
                "<connect id=\"c3333333-{k:04}-4333-8333-{n:012}\" point=\"{point}\" to=\"{}\"/>",
                id(*b)
            )
        })
        .collect();
    action(n, tag, &connects)
}

fn play(n: usize, path: &str) -> String {
    action(n, "play-sound", &prop("string", "filename", path))
}

fn run(n: usize, path: &str, arguments: &str) -> String {
    let inside = prop("string", "executable", path) + &prop("string", "arguments", arguments);
    action(n, "run-command", &inside)
}

fn load(n: usize, path: &str) -> String {
    action(n, "load-profile", &prop("string", "load-profile", path))
}

/// A button's input whose one binding start connects to the box `first`.
fn on_button(number: i64, mode: &str, first: usize) -> String {
    let code = mode.bytes().map(u32::from).sum::<u32>() & 0xffff;
    format!(
        "<input><device-id>{OWN}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{number}</input-id><binding id=\"5{number:07}-{code:04x}-4333-8333-{first:012}\">\
         <behavior>button</behavior><connect id=\"c{number:07}-{code:04x}-4333-8333-{first:012}\" \
         to=\"{}\"/></binding></input>",
        id(first)
    )
}

fn file(wires: &Value, sounds: &[(&str, &[u8])]) -> Vec<u8> {
    let mut members: Vec<(String, Vec<u8>)> = vec![
        ("gmap.json".into(), LABEL.into()),
        ("module.json".into(), MODULE.into()),
        ("bindings/wires.json".into(), wires.to_string().into()),
    ];
    members.extend(sounds.iter().map(|(n, d)| ((*n).to_owned(), d.to_vec())));
    PackMembers { members }.write().unwrap()
}

/// Button 1 in Default over these actions (1, 2...).
fn on_one_button(actions: &[String]) -> Value {
    let below: Vec<usize> = (1..=actions.len()).collect();
    let mut blocks = vec![holds(0, HOLDER, &below)];
    blocks.extend(actions.iter().cloned());
    serde_json::json!({
        "modes": [{"name": "Default", "inputs": [on_button(1, "Default", 0)]}],
        "actions": blocks,
        "tree": {"Default": ""},
    })
}

fn empty_profile() -> ProfileModel {
    ProfileModel::load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn wires_only() -> Selection {
    Selection {
        items: vec!["wire:Default".into()],
        ..Selection::default()
    }
}

/// The path texts the profile's actions hold: sounds, programs (with their arguments), profiles.
fn paths(profile: &ProfileModel) -> Vec<String> {
    profile
        .library()
        .iter()
        .flat_map(|a| refs_of(&et_tostring(a)))
        .filter_map(|named| match named {
            PackRef::Sound(path) | PackRef::Profile(path) => Some(path),
            PackRef::Program { path, arguments } => Some(format!("{path} {arguments}")),
            _ => None,
        })
        .collect()
}

/// Right stick's folder, with its id, and the store over it.
fn right_stick() -> (Dir, FakeStore, PathBuf) {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let home = dir.0.join("Right stick");
    fs::create_dir_all(&home).unwrap();
    fs::write(
        home.join("device.json"),
        format!("{{\"format\":1,\"id\":\"{RIGHT_ID}\",\"name\":\"Right stick\"}}"),
    )
    .unwrap();
    (dir, store, home)
}

fn onto_right(
    imp: &PackImport<'_>,
    undo: &mut ImportUndo,
    bytes: &[u8],
    selection: &Selection,
    profile: &mut ProfileModel,
) -> ApplyOutcome {
    let (out, _) = imp.apply_recorded(
        undo,
        "p",
        bytes,
        "Right stick",
        selection,
        Some(profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    out
}

fn right_sound(file: &str) -> String {
    format!(r"<device {RIGHT_ID}>\sounds\{file}")
}

// ---- sounds (08 S136) --------------------------------------------------------------------

/// Fails on the old code: `sounds/` was never read.
#[test]
fn only_plain_sound_files_are_read() {
    let wires = on_one_button(&[play(1, BEEP)]);
    let good: &[u8] = b"RIFF";
    let loaded = read_zip(&file(
        &wires,
        &[
            ("sounds/beep.wav", good),
            ("sounds/Long Name.FLAC", good),
            ("sounds/a.mp3", good),
            ("sounds/b.ogg", good),
            ("sounds/run.exe", good),
            ("sounds/noext", good),
            ("sounds/../up.wav", good),
            ("sounds/in/side.wav", good),
            ("sounds/back\\slash.wav", good),
            ("sounds/stream.txt:x.wav", good),
            ("sounds/con.wav", good),
            ("sounds/what?.wav", good),
            ("other/beep2.wav", good),
        ],
    ))
    .unwrap();
    let names: Vec<&String> = loaded.sounds.keys().collect();
    assert_eq!(names, ["beep.wav", "Long Name.FLAC", "a.mp3", "b.ogg"]);
    assert!(
        loaded.files.keys().next().is_none(),
        "no sound is a picture"
    );
}

/// Fails on the old code: the sounds stayed in the file and the actions kept its paths.
#[test]
fn an_import_keeps_its_sounds_in_the_devices_folder_and_restore_takes_them_out() {
    let (_dir, store, home) = right_stick();
    let imp = PackImport::new(&store, &NoWorld);
    let elsewhere = r"<device 22222222-2222-2222-2222-222222222222>\sounds\beep.wav";
    let wires = on_one_button(&[
        play(1, BEEP),
        play(2, r"<device>\sounds\gone.wav"),
        play(3, elsewhere),
        play(4, r"<device>\sounds\BEEP.wav"),
    ]);
    let bytes = file(
        &wires,
        &[
            ("sounds/beep.wav", b"RIFF1"),
            ("sounds/unused.wav", b"RIFF2"),
        ],
    );
    let (mut undo, mut profile) = (ImportUndo::new(), empty_profile());
    let out = onto_right(&imp, &mut undo, &bytes, &wires_only(), &mut profile);
    assert_eq!(fs::read(home.join("sounds/beep.wav")).unwrap(), b"RIFF1");
    assert!(!home.join("sounds/unused.wav").exists());
    assert_eq!(
        paths(&profile),
        [
            right_sound("beep.wav"),
            r"<device>\sounds\gone.wav".to_owned(),
            elsewhere.to_owned(),
            right_sound("beep.wav"),
        ]
    );
    assert!(
        out.report
            .ends_with("Added to Right stick's sounds: beep.wav."),
        "{}",
        out.report
    );
    let back = undo.undo_import(false, &store, &NoWorld, Some(("p", &mut profile)));
    assert_eq!(
        back.report,
        "Restored the device as it was before the import."
    );
    assert!(!home.join("sounds").exists(), "the emptied folder goes too");
    assert!(home.join("device.json").is_file());
    assert!(paths(&profile).is_empty());
}

/// Fails on the old code: no sound was written. The same sound is used as it is, another one
/// of its name is never replaced, and two sounds of the file never get one name.
#[test]
fn a_sound_of_a_taken_name_gets_a_free_one() {
    let (_dir, store, home) = right_stick();
    fs::create_dir_all(home.join("sounds")).unwrap();
    fs::write(home.join("sounds/beep.wav"), b"MINE").unwrap();
    fs::write(home.join("sounds/same.wav"), b"SAME").unwrap();
    let imp = PackImport::new(&store, &NoWorld);
    let wires = on_one_button(&[
        play(1, BEEP),
        play(2, r"<device>\sounds\beep (2).wav"),
        play(3, r"<device>\sounds\same.wav"),
    ]);
    let bytes = file(
        &wires,
        &[
            ("sounds/beep.wav", b"ONE"),
            ("sounds/beep (2).wav", b"TWO"),
            ("sounds/same.wav", b"SAME"),
        ],
    );
    let (mut undo, mut profile) = (ImportUndo::new(), empty_profile());
    onto_right(&imp, &mut undo, &bytes, &wires_only(), &mut profile);
    assert_eq!(
        paths(&profile),
        [
            right_sound("beep (2).wav"),
            right_sound("beep (2) (2).wav"),
            right_sound("same.wav"),
        ]
    );
    for (name, data) in [
        ("beep.wav", "MINE"),
        ("beep (2).wav", "ONE"),
        ("beep (2) (2).wav", "TWO"),
    ] {
        let held = fs::read_to_string(home.join("sounds").join(name)).unwrap();
        assert_eq!(held, data, "{name}");
    }
    undo.undo_import(false, &store, &NoWorld, Some(("p", &mut profile)));
    let left: Vec<String> = fs::read_dir(home.join("sounds"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left.len(), 2, "what was here stays: {left:?}");
}

/// Fails on the old code, which wrote no sounds: nothing may stay when they can't all be
/// written, and none comes when its actions don't.
#[test]
fn sounds_that_have_no_actions_leave_nothing_behind() {
    let (_dir, store, home) = right_stick();
    let imp = PackImport::new(&store, &NoWorld);
    let wires = on_one_button(&[play(1, BEEP), play(2, r"<device>\sounds\full.wav")]);
    let bytes = file(
        &wires,
        &[("sounds/beep.wav", b"ONE"), ("sounds/full.wav", b"TWO")],
    );
    let all = Selection {
        items: vec!["in.checks".into(), "wire:Default".into()],
        ..Selection::default()
    };
    // No profile is open: the module file goes in, the actions and their sounds don't.
    let out = imp.apply_zip(&bytes, "Right stick", &all, None, false, RIGHT);
    assert!(out.ok && out.partial, "{}", out.error);
    assert!(!home.join("sounds").exists());
    let before = fs::read(home.join("module.json")).unwrap();
    store
        .fail_pictures
        .lock()
        .unwrap()
        .push("sounds/full.wav".into());
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &all,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert!(
        out.error.starts_with("The sounds couldn't be written"),
        "{}",
        out.error
    );
    assert!(!home.join("sounds").exists());
    assert_eq!(fs::read(home.join("module.json")).unwrap(), before);
    assert_eq!(profile.inputs().count(), 0);
}

/// Fails on the old code, which wrote no sounds.
#[test]
fn a_new_device_gets_its_sounds_and_restore_removes_its_folder() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let bytes = file(
        &on_one_button(&[play(1, BEEP)]),
        &[("sounds/beep.wav", b"RIFF")],
    );
    let pack = dir.0.join("sam.gmap");
    fs::write(&pack, bytes).unwrap();
    let (mut undo, mut profile) = (ImportUndo::new(), empty_profile());
    let (out, folder) = imp.import_as_new(
        &mut undo,
        "p",
        &pack.to_string_lossy(),
        "",
        &wires_only(),
        Some(&mut profile),
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(folder, "Left stick");
    let home = dir.0.join("Left stick");
    assert_eq!(fs::read(home.join("sounds/beep.wav")).unwrap(), b"RIFF");
    assert_eq!(
        paths(&profile),
        [format!(r"<device {OWN}>\sounds\beep.wav")]
    );
    undo.undo_import(false, &store, &NoWorld, Some(("p", &mut profile)));
    assert!(!home.exists());
}

/// Fails on the old code, which wrote no sounds. Restore Import never takes a sound away from
/// an action that plays it.
#[test]
fn restore_import_leaves_a_sound_that_is_played_now() {
    let bytes = file(
        &on_one_button(&[play(1, BEEP)]),
        &[("sounds/beep.wav", b"RIFF")],
    );
    let (_dir, store, home) = right_stick();
    let imp = PackImport::new(&store, &NoWorld);
    let (mut undo, mut profile) = (ImportUndo::new(), empty_profile());
    onto_right(&imp, &mut undo, &bytes, &wires_only(), &mut profile);
    // The user plays the same sound on Button 2.
    let own = on_button(2, "Default", 8).replace(OWN, RIGHT_ID);
    let actions = [holds(8, HOLDER, &[9]), play(9, &right_sound("beep.wav"))];
    profile
        .add_inputs(RIGHT_ID, &[own], &actions, &HashSet::new())
        .unwrap();
    let back = undo.undo_import(false, &store, &NoWorld, Some(("p", &mut profile)));
    assert!(
        back.report
            .contains("These sounds stay because actions play them now: beep.wav."),
        "{}",
        back.report
    );
    assert!(home.join("sounds/beep.wav").is_file());

    // Another profile is open: the one with the imported actions still plays it.
    let (_dir, store, home) = right_stick();
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    onto_right(&imp, &mut undo, &bytes, &wires_only(), &mut profile);
    undo.undo_import(
        false,
        &store,
        &NoWorld,
        Some(("other", &mut empty_profile())),
    );
    assert!(home.join("sounds/beep.wav").is_file());
}

// ---- programs and profiles (08 S137) -------------------------------------------------------

/// Fails on the old code: a program of the file was ready to run, its path as it came.
#[test]
fn programs_and_profiles_wait_until_the_user_links_them() {
    let wires = on_one_button(&[
        run(1, r"<user>\tools\hello.exe", "--quiet"),
        run(2, r"C:\Windows\notepad.exe", ""),
        load(3, r"<profiles>\fly.xml"),
    ]);
    let bytes = file(&wires, &[]);
    let imported = |selection: &Selection| {
        let (_dir, store, _) = right_stick();
        let imp = PackImport::new(&store, &NoWorld);
        let mut profile = empty_profile();
        let out = onto_right(
            &imp,
            &mut ImportUndo::new(),
            &bytes,
            selection,
            &mut profile,
        );
        // A program that waits is nothing to warn about.
        assert!(!out.report.contains("linked"), "{}", out.report);
        paths(&profile)
    };
    assert_eq!(
        imported(&wires_only()),
        [
            r"<unlinked><user>\tools\hello.exe --quiet",
            r"<unlinked>C:\Windows\notepad.exe ",
            r"<unlinked><profiles>\fly.xml",
        ]
    );
    let linked = Selection {
        links: BTreeMap::from([(
            r"<user>\tools\hello.exe".to_owned(),
            r"D:\Apps\hello.exe".to_owned(),
        )]),
        ..wires_only()
    };
    assert_eq!(imported(&linked)[0], r"D:\Apps\hello.exe --quiet");
    assert_eq!(imported(&linked)[2], r"<unlinked><profiles>\fly.xml");
    // A setup the user saved keeps what it had.
    let own = Selection {
        keep_links: true,
        ..wires_only()
    };
    assert_eq!(imported(&own)[1], r"C:\Windows\notepad.exe ");
}

// ---- the user's own file again (08 S116, S133) ----------------------------------------------

/// Fails on the old code: the file says `<user>\tools\hello.exe` and `<device>\sounds\beep.wav`
/// where the profile has the real path and the device's id, so the same file asked to replace
/// everything.
#[test]
fn the_users_own_exported_file_changes_nothing() {
    let (dir, store, home) = right_stick();
    fs::create_dir_all(home.join("sounds")).unwrap();
    fs::write(home.join("sounds/beep.wav"), b"OTHER").unwrap();
    let mut imp = PackImport::new(&store, &NoWorld);
    imp.places = Places::new(r"C:\Users\Sam", r"C:\Users\Sam\GP\profiles");
    let actions = |program: &str, arguments: &str, profile: &str| {
        on_one_button(&[
            run(1, program, arguments),
            load(2, profile),
            play(3, BEEP),
            play(4, r"<device>\sounds\gone.wav"),
        ])
    };
    let beep: &[(&str, &[u8])] = &[("sounds/beep.wav", b"RIFF")];
    // What the user has: real paths, and the sound as "beep (2).wav".
    let mine = actions(
        r"C:\Users\Sam\tools\hello.exe",
        r"--log C:\Users\Sam\a.txt",
        r"C:\Users\Sam\GP\profiles\fly.xml",
    );
    let own = Selection {
        keep_links: true,
        ..wires_only()
    };
    let mut profile = empty_profile();
    onto_right(
        &imp,
        &mut ImportUndo::new(),
        &file(&mine, beep),
        &own,
        &mut profile,
    );
    assert_eq!(paths(&profile)[2], right_sound("beep (2).wav"));
    let exported = actions(
        r"<user>\tools\hello.exe",
        r"--log <user>\a.txt",
        r"<profiles>\fly.xml",
    );
    let unchanged = |bytes: &[u8], profile: &ProfileModel| {
        let pack = dir.0.join("mine.gmap");
        fs::write(&pack, bytes).unwrap();
        let asked = imp
            .preview_import(
                &pack.to_string_lossy(),
                "Right stick",
                &wires_only(),
                RIGHT,
                Some(profile),
            )
            .unwrap();
        asked["unchanged"] == Value::Bool(true)
    };
    let before = profile.xml_text();
    assert!(unchanged(&file(&exported, beep), &profile));
    assert_eq!(profile.xml_text(), before, "looking changes nothing");
    // Another sound under the same name, another program, another argument: a change.
    assert!(!unchanged(
        &file(&exported, &[("sounds/beep.wav", b"NEW")]),
        &profile
    ));
    for (program, arguments) in [
        (r"<user>\tools\other.exe", r"--log <user>\a.txt"),
        (r"<user>\tools\hello.exe", "--loud"),
    ] {
        let other = actions(program, arguments, r"<profiles>\fly.xml");
        assert!(
            !unchanged(&file(&other, beep), &profile),
            "{program} {arguments}"
        );
    }
    // A file from somebody else, put in twice: its programs still wait to be linked.
    let bytes = file(&exported, beep);
    let mut profile = empty_profile();
    onto_right(
        &imp,
        &mut ImportUndo::new(),
        &bytes,
        &wires_only(),
        &mut profile,
    );
    assert!(unchanged(&bytes, &profile));
    // The sound here is gone: the import brings it back.
    fs::remove_file(home.join("sounds/beep (2).wav")).unwrap();
    assert!(!unchanged(&bytes, &profile));
}

// ---- what the question says (08 S132, S137, S139) ---------------------------------------------

fn vjoy(n: usize, kind: &str, number: i64) -> String {
    let inside = prop("int", "vjoy-device-id", "2")
        + &prop("int", "vjoy-input-id", &number.to_string())
        + &prop("input_type", "vjoy-input-type", kind);
    action(n, "map-to-vjoy", &inside)
}

/// Fails on the old code: a program was one sentence without its input or arguments, and keys,
/// addresses and the controls the vJoy here lacks were not said.
#[test]
fn the_question_says_what_the_file_does_here() {
    let hello = r"<user>\tools\hello.exe";
    let step = format!(
        "<macro-action type=\"vjoy\">{}{}{}</macro-action>",
        prop("int", "vjoy-id", "2"),
        prop("input_type", "input-type", "hat"),
        prop("int", "input-id", "1")
    );
    let mut actions = vec![
        holds(0, HOLDER, &[1]),
        run(1, hello, "--quiet"),
        // The same program below a Tempo on another input.
        holds(2, HOLDER, &[3]),
        holds(3, "tempo", &[1, 4]),
        load(4, r"<profiles>\fly.xml"),
        holds(5, HOLDER, &[6]),
        action(6, "map-to-keyboard", ""),
        holds(7, HOLDER, &[8, 9, 10, 11]),
        play(8, BEEP),
        play(9, r"<device>\sounds\gone.wav"),
        action(
            10,
            "send-osc",
            &(prop("string", "target", "t1") + &prop("string", "target-name", "Panel")),
        ),
        action(11, "macro", &step),
        holds(20, HOLDER, &(21..=29).collect::<Vec<_>>()),
    ];
    // The vJoy 2 here has 3 buttons, an X Axis and no hat.
    actions.extend((1..=8).map(|n| vjoy(20 + n as usize, "button", n)));
    actions.push(vjoy(29, "axis", 2));
    let wires = serde_json::json!({
        "modes": [
            {"name": "Keys", "inputs": [
                on_button(20, "Keys", 0),
                on_button(1, "Keys", 5),
                on_button(2, "Keys", 5),
                on_button(3, "Keys", 5),
            ]},
            {"name": "Default", "inputs": [
                on_button(4, "Default", 2),
                on_button(5, "Default", 5),
                on_button(6, "Default", 7),
                on_button(7, "Default", 20),
            ]},
        ],
        "actions": actions,
        "oscTargets": [{"id": "t1", "name": "Panel", "host": "192.168.1.20", "port": 9000}],
    });
    let bytes = file(&wires, &[("sounds/beep.wav", b"RIFF")]);
    let (dir, store, _) = right_stick();
    let imp = PackImport::new(&store, &NoWorld);
    let loaded = read_zip(&bytes).unwrap();
    let chosen: HashSet<String> = ["wire:Keys", "wire:Default"].map(str::to_owned).into();
    let plan = imp.plan_wires(&loaded, &chosen, None);
    let facts = imp.facts(&loaded, &plan, &Selection::default());
    let link = |kind: &str, path: &str, arguments: &str, inputs: &[&str]| LinkFact {
        kind: kind.into(),
        path: path.into(),
        arguments: arguments.into(),
        inputs: inputs.iter().map(|i| (*i).to_owned()).collect(),
    };
    assert_eq!(
        facts.links,
        [
            link(
                "program",
                hello,
                "--quiet",
                &["Button 20 in Keys", "Button 4 in Default"]
            ),
            link(
                "profile",
                r"<profiles>\fly.xml",
                "",
                &["Button 4 in Default"]
            ),
        ]
    );
    assert_eq!(
        facts.does,
        [
            "Types keys: Button 1, Button 2 and Button 3 in Keys; Button 5 in Default",
            "Sends to a network address: 192.168.1.20, port 9000 (Send OSC)",
            "Brings 1 sound: beep.wav",
            "Plays a sound: gone.wav (not on this PC)",
            "vJoy 2 here doesn't have Button 4 to Button 8, Y Axis and Hat 1. Actions that send \
             to them do nothing.",
        ]
    );
    // Only the selected modes count, and a saved setup asks only about what isn't linked.
    let one: HashSet<String> = HashSet::from(["wire:Keys".to_owned()]);
    let plan = imp.plan_wires(&loaded, &one, None);
    let facts = imp.facts(&loaded, &plan, &Selection::default());
    assert_eq!(
        facts.does,
        ["Types keys: Button 1, Button 2 and Button 3 in Keys"]
    );
    let own = on_one_button(&[run(1, r"C:\a.exe", ""), run(2, r"<unlinked>C:\b.exe", "")]);
    let saved = read_zip(&file(&own, &[])).unwrap();
    let plan = imp.plan_wires(&saved, &HashSet::from(["wire:Default".to_owned()]), None);
    let keep = Selection {
        keep_links: true,
        ..Selection::default()
    };
    let asked = imp.facts(&saved, &plan, &keep).links;
    assert_eq!(
        asked,
        [link("program", r"C:\b.exe", "", &["Button 1 in Default"])]
    );
    // The question has them for both targets.
    let pack = dir.0.join("sam.gmap");
    fs::write(&pack, &bytes).unwrap();
    let selection = Selection {
        items: vec!["wire:Keys".into()],
        ..Selection::default()
    };
    let pack = pack.to_string_lossy();
    for asked in [
        imp.preview_import(&pack, "Left stick", &selection, "", None),
        imp.preview_new(&pack, "", &selection, None),
    ] {
        let asked = asked.unwrap();
        assert_eq!(asked["facts"]["links"][0]["path"], hello);
        assert_eq!(asked["facts"]["does"].as_array().unwrap().len(), 1);
    }
}
