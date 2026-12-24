// SPDX-License-Identifier: GPL-3.0-only

//! What an action names (08 S117-S120): every kind is found and moved, in the spelling the
//! action used. On the old code `refs_of` found nothing and `rewrite` moved nothing.

use std::collections::BTreeMap;

use super::*;

const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";
const NEW: &str = "12345678-1234-1234-1234-1234567890ab";
const OTHER: &str = "22222222-2222-2222-2222-2222222222ee";
const UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn action(tag: &str, inside: &str) -> String {
    format!("<action id=\"11111111-1111-4111-8111-111111111111\" type=\"{tag}\">{inside}</action>")
}

fn input(kind: &str, number: &str) -> String {
    prop("input_type", "input-type", kind) + &prop("int", "input-id", number)
}

fn condition(kind: &str, inside: &str) -> String {
    action(
        "condition",
        &format!(
            "<condition>{}{inside}</condition>",
            prop("string", "condition-type", kind)
        ),
    )
}

fn stick(id: &str) -> PackRef {
    PackRef::Stick(id.to_owned())
}

fn logical(uid: &str, kind: &str, number: i64) -> PackRef {
    PackRef::Logical {
        uid: uid.to_owned(),
        kind: kind.to_owned(),
        number,
    }
}

fn osc(uid: &str, kind: &str, number: i64) -> PackRef {
    PackRef::Osc {
        uid: uid.to_owned(),
        kind: kind.to_owned(),
        number,
    }
}

fn own_to_new() -> RefMoves {
    RefMoves {
        sticks: BTreeMap::from([(OWN.to_owned(), NEW.to_owned())]),
        ..RefMoves::default()
    }
}

#[test]
fn both_axes_of_a_merge_or_a_deadzone_are_named_and_moved() {
    for tag in ["merge-axis", "dual-axis-deadzone"] {
        let block = action(
            tag,
            &[
                prop("uuid", "axis1-guid", OWN),
                prop("int", "axis1-axis", "1"),
                prop("uuid", "axis2-guid", OTHER),
                prop("int", "axis2-axis", "2"),
            ]
            .concat(),
        );
        assert_eq!(refs_of(&block), [stick(OWN), stick(OTHER)], "{tag}");
        let moved = rewrite(&block, &own_to_new());
        assert_eq!(refs_of(&moved), [stick(NEW), stick(OTHER)], "{tag}");
    }
}

#[test]
fn a_merge_axis_names_a_logical_axis_by_its_permanent_id_or_number() {
    let block = action(
        "merge-axis",
        &[
            prop("uuid", "axis1-guid", UUID_LOGICAL_DEVICE),
            prop("uuid", "axis1-axis", UID),
            prop("uuid", "axis2-guid", UUID_LOGICAL_DEVICE),
            prop("int", "axis2-axis", "4"),
        ]
        .concat(),
    );
    assert_eq!(
        refs_of(&block),
        [logical(UID, "axis", 0), logical("", "axis", 4)]
    );
}

#[test]
fn every_kind_of_condition() {
    let states = [(OWN, "3"), (UUID_OSC, "5"), (UUID_KEYBOARD, "7")].map(|(id, n)| {
        format!(
            "<input>{}{}{}</input>",
            prop("uuid", "device-guid", id),
            input("button", n),
            prop("string", "osc-uid", UID)
        )
    });
    let block = condition("joystick", &states.concat());
    assert_eq!(refs_of(&block), [stick(OWN), osc(UID, "button", 5)]);
    let moved = rewrite(&block, &own_to_new());
    assert!(moved.contains(NEW) && !moved.contains(OWN), "{moved}");

    let block = condition(
        "vjoy",
        &(prop("int", "vjoy-id", "2") + &input("button", "4")),
    );
    assert_eq!(refs_of(&block), [PackRef::Vjoy(2)]);

    let block = condition(
        "logical_device",
        &(input("Hat", "1") + &prop("string", "uid", UID)),
    );
    assert_eq!(refs_of(&block), [logical(UID, "hat", 1)]);

    for kind in ["keyboard", "current_input"] {
        assert!(refs_of(&condition(kind, "")).is_empty(), "{kind}");
    }
}

#[test]
fn every_kind_of_macro_step() {
    let step = |tag: &str, more: &str, inside: &str| {
        format!("<macro-action type=\"{tag}\"{more}>{inside}</macro-action>")
    };
    let uid = format!(" uid=\"{UID}\"");
    let block = action(
        "macro",
        &[
            step(
                "joystick",
                "",
                &(prop("uuid", "device-guid", OWN) + &input("button", "1")),
            ),
            step(
                "joystick",
                "",
                &(prop("uuid", "device-guid", NO_DEVICE) + &input("button", "1")),
            ),
            step(
                "vjoy",
                "",
                &(prop("int", "vjoy-id", "3") + &input("button", "7")),
            ),
            step("logical-device", &uid, &input("button", "9")),
            step("osc", &uid, &prop("input_type", "input-type", "axis")),
            step("pause", "", &prop("float", "duration", "0.1")),
            step("key", "", &prop("int", "scan-code", "30")),
        ]
        .concat(),
    );
    assert_eq!(
        refs_of(&block),
        [
            stick(OWN),
            PackRef::Vjoy(3),
            logical(UID, "button", 9),
            osc(UID, "axis", 0),
            PackRef::Keys,
        ]
    );
    let mut moves = own_to_new();
    moves.vjoys.insert(3, 1);
    let moved = rewrite(&block, &moves);
    assert_eq!(refs_of(&moved)[..2], [stick(NEW), PackRef::Vjoy(1)]);
    // The step's own numbers stay.
    assert!(moved.contains("<name>input-id</name><value>7</value>"));
}

#[test]
fn outputs_swap_in_one_pass() {
    let moves = RefMoves {
        vjoys: BTreeMap::from([(1, 2), (2, 1)]),
        xboxes: BTreeMap::from([(1, 3)]),
        ..RefMoves::default()
    };
    let vjoy = |n: &str| action("map-to-vjoy", &prop("int", "vjoy-device-id", n));
    assert_eq!(rewrite(&vjoy("1"), &moves), vjoy("2"));
    assert_eq!(rewrite(&vjoy("2"), &moves), vjoy("1"));
    let pad = |n: &str| action("map-to-xbox", &prop("int", "xbox-device-id", n));
    assert_eq!(refs_of(&pad("1")), [PackRef::Xbox(1)]);
    assert_eq!(rewrite(&pad("1"), &moves), pad("3"));
    assert_eq!(rewrite(&pad("2"), &moves), pad("2"));
}

#[test]
fn logical_outputs_osc_targets_modes_and_files() {
    let block = action(
        "map-to-logical-device",
        &[
            prop("int", "logical-input-id", "7"),
            prop("input_type", "logical-input-type", "Button"),
            prop("string", "logical-input-uid", UID),
        ]
        .concat(),
    );
    assert_eq!(refs_of(&block), [logical(UID, "button", 7)]);

    let osc = |target: &str| {
        action(
            "send-osc",
            &(prop("string", "target", target) + &prop("string", "target-name", "Lighting PC")),
        )
    };
    assert_eq!(
        refs_of(&osc("ab12")),
        [PackRef::OscTarget {
            id: "ab12".into(),
            name: "Lighting PC".into()
        }]
    );
    assert!(refs_of(&osc("reply")).is_empty());
    let moves = RefMoves {
        osc_targets: BTreeMap::from([("ab12".to_owned(), "cd34".to_owned())]),
        modes: BTreeMap::from([("Landing".to_owned(), "landing".to_owned())]),
        ..RefMoves::default()
    };
    assert_eq!(rewrite(&osc("ab12"), &moves), osc("cd34"));

    let mode = |kind: &str, name: &str| {
        action(
            "change-mode",
            &format!(
                "{}<target-mode>{}</target-mode>",
                prop("string", "change-type", kind),
                prop("string", "name", name)
            ),
        )
    };
    assert_eq!(
        refs_of(&mode("Switch", "Landing")),
        [PackRef::Mode("Landing".into())]
    );
    assert!(refs_of(&mode("Previous", "Landing")).is_empty());
    assert_eq!(
        rewrite(&mode("Cycle", "Landing"), &moves),
        mode("Cycle", "landing")
    );

    // 16 S41: a Condition's mode test names its modes, and a pack's mode move rewrites them as it
    // rewrites a Change Mode's. Fails on the old code: the test's modes were not looked at.
    let mode_test = |names: &[&str]| {
        let modes: String = names.iter().map(|n| format!("<mode>{n}</mode>")).collect();
        condition("current_mode", &format!("<modes>{modes}</modes>"))
    };
    assert_eq!(
        refs_of(&mode_test(&["Default", "Landing"])),
        [
            PackRef::Mode("Default".into()),
            PackRef::Mode("Landing".into())
        ]
    );
    assert_eq!(
        rewrite(&mode_test(&["Default", "Landing"]), &moves),
        mode_test(&["Default", "landing"])
    );

    let path = r"C:\Tools\light.exe";
    for (tag, name, want) in [
        (
            "run-command",
            "executable",
            PackRef::Program {
                path: path.into(),
                arguments: String::new(),
            },
        ),
        ("play-sound", "filename", PackRef::Sound(path.into())),
        (
            "load-profile",
            "load-profile",
            PackRef::Profile(path.into()),
        ),
    ] {
        assert_eq!(refs_of(&action(tag, &prop("string", name, path))), [want]);
        assert!(refs_of(&action(tag, &prop("string", name, ""))).is_empty());
    }
}

#[test]
fn an_id_is_found_and_written_back_in_the_spelling_the_action_used() {
    let spellings: [fn(&str) -> String; 4] = [
        |id| id.to_owned(),
        |id| format!("{{{}}}", id.to_uppercase()),
        |id| id.replace('-', ""),
        |id| id.to_uppercase(),
    ];
    for spell in spellings {
        let block = |id: &str| action("merge-axis", &prop("uuid", "axis1-guid", &spell(id)));
        assert_eq!(refs_of(&block(OWN)), [stick(OWN)]);
        assert_eq!(rewrite(&block(OWN), &own_to_new()), block(NEW));
    }
    // The moves may be spelled another way than the action too.
    let moves = RefMoves {
        sticks: BTreeMap::from([(
            format!("{{{}}}", OWN.to_uppercase()),
            format!("{{{}}}", NEW.to_uppercase()),
        )]),
        ..RefMoves::default()
    };
    let block = |id: &str| action("merge-axis", &prop("uuid", "axis1-guid", id));
    assert_eq!(rewrite(&block(OWN), &moves), block(NEW));
}

#[test]
fn a_block_nothing_moves_in_stays_byte_for_byte() {
    let block = format!(
        "<action  id='x' type=\"map-to-vjoy\" >\n  {}</action>",
        prop("int", "vjoy-device-id", "1")
    );
    let mut moves = own_to_new();
    moves.vjoys.insert(2, 3);
    assert_eq!(rewrite(&block, &moves), block);
    assert_eq!(rewrite("<broken", &moves), "<broken");
    assert!(refs_of("<broken").is_empty());
}

/// 08 S136-S138: Export takes the user out of every path, Import leaves a program unlinked
/// unless the user linked it, and a kept sound goes where the moves say.
#[test]
fn files_are_hidden_unlinked_linked_and_moved() {
    use crate::file_refs::{is_unlinked, Places};
    let run = |path: &str, arguments: &str| {
        action(
            "run-command",
            &(prop("string", "executable", path) + &prop("string", "arguments", arguments)),
        )
    };
    let out = RefMoves {
        files: FileMoves {
            hide: Some(Places::new(r"C:\Users\Sam", r"C:\Users\Sam\GP\profiles")),
            ..FileMoves::default()
        },
        ..RefMoves::default()
    };
    let sent = rewrite(
        &run(r"C:\Users\Sam\t\a.exe", r"-l C:\Users\Sam\l.txt"),
        &out,
    );
    let hidden = PackRef::Program {
        path: r"<user>\t\a.exe".into(),
        arguments: r"-l <user>\l.txt".into(),
    };
    assert_eq!(refs_of(&sent), [hidden]);

    let mut import = RefMoves::default();
    import.files.unlink = true;
    let path_of = |block: &str| match refs_of(block).pop() {
        Some(PackRef::Program { path, .. }) => path,
        other => panic!("{other:?}"),
    };
    assert!(is_unlinked(&path_of(&rewrite(
        &run(r"D:\a.exe", ""),
        &import
    ))));
    import
        .files
        .linked
        .insert(r"<user>\t\a.exe".into(), r"D:\mine\a.exe".into());
    assert_eq!(path_of(&rewrite(&sent, &import)), r"D:\mine\a.exe");

    let play = |path: &str| {
        let path = path.replace('<', "&lt;");
        action("play-sound", &prop("string", "filename", &path))
    };
    let mut moves = RefMoves::default();
    moves
        .files
        .sounds
        .insert(r"<device>\sounds\b.wav".into(), "new".into());
    assert_eq!(
        refs_of(&rewrite(&play(r"<device>\sounds\b.wav"), &moves)),
        [PackRef::Sound("new".into())]
    );
    assert_eq!(rewrite(&play("other"), &moves), play("other"));
}
