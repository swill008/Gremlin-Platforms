// SPDX-License-Identifier: GPL-3.0-only

//! 08 S136, export half: the sounds the actions play are in the file (`sounds/<file>`) and the
//! actions name them there. On the old code no `sounds/` member was written and the actions
//! kept the sender's paths, so each test fails.

use serde_json::{json, Value};

use super::tests::{Env, BRACED, LEFT};
use super::*;
use crate::stores::PackMembers;

const KEPT: &str = r"<device 03357ca0-a6e3-11f1-8001-444553540000>\sounds\beep.wav";
const OTHER: &str = r"C:\Users\Sam\sounds\beep.wav";
const COPY: &str = r"E:\more\beep.wav";
const GONE: &str = r"D:\gone\lost.wav";

fn play(path: &str) -> String {
    let path = path.replace('<', "&lt;");
    format!(
        "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"play-sound\">\
         <property type=\"string\"><name>filename</name><value>{path}</value></property></action>"
    )
}

fn wires(paths: &[&str]) -> Value {
    json!({
        "modes": [{"name": "Default", "inputs": []}],
        "actions": paths.iter().map(|p| play(p)).collect::<Vec<_>>(),
        "outputs": [],
        "tree": {},
    })
}

fn env() -> Env {
    let env = Env::new();
    *env.sounds.borrow_mut() = vec![
        (KEPT.into(), b"sound A".to_vec()),
        (OTHER.into(), b"sound B".to_vec()),
        (COPY.into(), b"sound A".to_vec()),
    ];
    env
}

fn sound_paths(members: &Members) -> Vec<String> {
    let (_, wires) = members.iter().find(|(n, _)| n == WIRES_ENTRY).unwrap();
    let wires: Value = serde_json::from_slice(wires).unwrap();
    wires["actions"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|a| refs_of(a.as_str().unwrap()))
        .filter_map(|r| match r {
            PackRef::Sound(path) => Some(path),
            _ => None,
        })
        .collect()
}

fn files(members: &Members) -> Vec<(&str, &[u8])> {
    members
        .iter()
        .filter_map(|(n, b)| n.strip_prefix("sounds/").map(|f| (f, b.as_slice())))
        .collect()
}

#[test]
fn the_sounds_are_in_the_file_and_the_actions_name_them_there() {
    let wires = wires(&[KEPT, OTHER, KEPT, COPY, GONE]);
    let (members, left_out) =
        gmap_members_report(&env(), LEFT, BRACED, Some(&wires), &GmapOptions::default()).unwrap();
    // The same sound twice is one file; a different sound with the same name gets a free
    // name; the same sound under another path (same name, same bytes) is the first file.
    assert_eq!(
        files(&members),
        [
            ("beep.wav", b"sound A".as_slice()),
            ("beep (2).wav", b"sound B".as_slice())
        ]
    );
    assert_eq!(
        sound_paths(&members),
        [
            r"<device>\sounds\beep.wav",
            r"<device>\sounds\beep (2).wav",
            r"<device>\sounds\beep.wav",
            r"<device>\sounds\beep.wav",
            // A sound this PC can't read is left as it is (the clean step hides the user).
            GONE,
        ]
    );
    // It is named after Export, as an unread image is.
    assert!(
        left_out
            .iter()
            .any(|t| t.contains("1 sound that couldn't be read") && t.contains("lost.wav")),
        "{left_out:?}"
    );
}

#[test]
fn a_saved_setup_holds_its_sounds_and_the_size_counts_them() {
    let wires = wires(&[OTHER]);
    let built = build_setup(&env(), LEFT, BRACED, Some(&wires), true).unwrap();
    let pack = PackMembers::read(&built.data).unwrap();
    assert_eq!(pack.get("sounds/beep.wav"), Some(b"sound B".as_slice()));
    // The size an export shows is of what it writes: all of it, sounds too.
    let (members, _) =
        gmap_members_report(&env(), LEFT, BRACED, Some(&wires), &GmapOptions::default()).unwrap();
    assert!(members
        .iter()
        .any(|(n, b)| n == "sounds/beep.wav" && !b.is_empty()));
}

#[test]
fn a_file_with_no_sounds_has_no_sounds_folder() {
    let (members, left_out) = gmap_members_report(
        &env(),
        LEFT,
        BRACED,
        Some(&wires(&[])),
        &GmapOptions::default(),
    )
    .unwrap();
    assert!(files(&members).is_empty());
    assert!(
        !left_out.iter().any(|t| t.contains("sound")),
        "{left_out:?}"
    );
}
