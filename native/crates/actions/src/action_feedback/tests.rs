// SPDX-License-Identifier: GPL-3.0-only

//! `testdata/expected.json` holds saved answers, kept by hand:
//! The old program's `user_feedback()` of every action type in `actions_all.xml` and of variants made
//! for each warning and error branch (a mode that is gone, no steps, a bad address, a file
//! that is not there, ...), with the facts outside the profile fixed per case. The same
//! actions are asked here and must answer the same list of (severity, text). The old program
//! had no Wait box: its two cases (a finished one, one under 10 ms) are written by hand from the
//! Wait rule (16 S29).

use std::collections::HashSet;
use std::sync::Arc;

use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::*;
use crate::testkit::FakeKeyLayout;

const EXPECTED: &str = include_str!("testdata/expected.json");
const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");

/// The facts one case recorded.
struct Facts {
    files: HashSet<String>,
    xbox: bool,
    speech: bool,
    keys: KeyService,
}

impl Facts {
    fn of(case: &Value) -> Self {
        let facts = &case["facts"];
        Self {
            files: facts["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_str().unwrap().to_owned())
                .collect(),
            xbox: facts["xbox"].as_bool().unwrap(),
            speech: facts["speech"].as_bool().unwrap(),
            keys: KeyService::new(Arc::new(FakeKeyLayout)),
        }
    }
}

impl FeedbackFacts for Facts {
    fn file_readable(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    fn xbox_available(&self) -> bool {
        self.xbox
    }

    fn speech_available(&self) -> bool {
        self.speech
    }

    fn keys(&self) -> &KeyService {
        &self.keys
    }
}

fn model(expected: &Value) -> ProfileModel {
    crate::registry::install();
    let extras: String = expected["extra_actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    let text = ACTIONS_ALL.strip_prefix('\u{feff}').unwrap_or(ACTIONS_ALL);
    let text = text.replacen("</library>", &format!("{extras}</library>"), 1);
    let mut model = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    model.set_rules(Some(Arc::new(crate::validity::rules())));
    model
}

fn pairs(list: &[Feedback]) -> Vec<(u8, String)> {
    list.iter()
        .map(|f| (f.severity as u8, f.text.clone()))
        .collect()
}

#[test]
fn every_case_answers_what_was_saved() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let model = model(&expected);
    let cases = expected["cases"].as_array().unwrap();
    assert!(cases.len() > 80);
    let mut wrong = Vec::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let action = model
            .action(id)
            .unwrap_or_else(|| panic!("{id} not loaded"));
        let want: Vec<(u8, String)> = case["feedback"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e[0].as_u64().unwrap() as u8,
                    e[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let got = pairs(&feedback(&model, action, &Facts::of(case)));
        if got != want {
            wrong.push(format!(
                "{}\n  python: {want:?}\n  rust:   {got:?}",
                case["name"]
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every action type the program has is asked in at least one case, with and without
/// something to say.
#[test]
fn every_action_type_is_in_the_golden() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let tags: HashSet<&str> = expected["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["tag"].as_str().unwrap())
        .collect();
    crate::registry::install();
    for declaration in action_registry::all() {
        assert!(
            tags.contains(declaration.tag),
            "no case for {}",
            declaration.tag
        );
    }
}

#[test]
fn json_entries_carry_the_number_and_the_message() {
    let entry = Feedback::warning("x").to_json();
    assert_eq!(entry, serde_json::json!({"type": 2, "message": "x"}));
}

/// 05 S184: a Load Profile that waits to be linked is no fault and no warning, though the
/// file is not on this PC.
#[test]
fn an_unlinked_profile_has_no_warning() {
    crate::registry::install();
    let prop = "<property type=\"string\"><name>load-profile</name><value>";
    let make = |path: &str| {
        let path = path.replace('<', "&lt;").replace('>', "&gt;");
        format!(
            "<profile version=\"17\"><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library><action id=\"u\" type=\"load-profile\">{prop}{path}</value></property></action></library></profile>"
        )
    };
    let facts = Facts {
        files: HashSet::new(),
        xbox: true,
        speech: true,
        keys: KeyService::new(Arc::new(FakeKeyLayout)),
    };
    for (path, warned) in [("<unlinked>C:\\p\\b.xml", false), ("C:\\p\\b.xml", true)] {
        let mut model = ProfileModel::load(&make(path), None, &LoadContext::default()).unwrap();
        model.set_rules(Some(Arc::new(crate::validity::rules())));
        let action = model.action("u").unwrap();
        assert_eq!(
            feedback(&model, action, &facts).is_empty(),
            !warned,
            "{path}"
        );
    }
}

/// 03 S152: the warning for a kept sound that is gone names the file, never the device's id.
#[test]
fn a_missing_kept_sound_is_named_by_its_file() {
    crate::registry::install();
    let path = gremlin_core::file_refs::Kept {
        device: "03357ca0-a6e3-11f1-8001-444553540000".into(),
        file: "beep.wav".into(),
    }
    .path();
    let id = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    let xml = format!(
        "<profile version=\"17\"><inputs></inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library><action id=\"{id}\" type=\"play-sound\">\
         <property type=\"string\"><name>filename</name><value>{}</value></property>\
         <property type=\"int\"><name>volume</name><value>50</value></property></action>\
         </library><modes><mode>Default</mode></modes></profile>",
        path.replace('<', "&lt;").replace('>', "&gt;")
    );
    let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).unwrap();
    model.set_rules(Some(Arc::new(crate::validity::rules())));
    let facts = Facts {
        files: HashSet::new(),
        xbox: true,
        speech: true,
        keys: KeyService::new(Arc::new(FakeKeyLayout)),
    };
    let action = model.action(id).unwrap();
    let said = pairs(&feedback(&model, action, &facts));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].1.contains("'beep.wav'") && !said[0].1.contains("<device"),
        "{said:?}"
    );
}

/// One missing mode is "Mode 'A' isn't ...", two are "Modes 'A' and 'B' aren't ...", three
/// are "Modes 'A', 'B' and 'C' aren't ..." (the program's "a, b and c" list).
#[test]
fn the_missing_modes_are_one_sentence_in_the_singular_or_plural() {
    crate::registry::install();
    let id = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab";
    let facts = Facts {
        files: HashSet::new(),
        xbox: true,
        speech: true,
        keys: KeyService::new(Arc::new(FakeKeyLayout)),
    };
    let said_for = |names: &[&str]| {
        let targets: String = names
            .iter()
            .map(|n| format!("<target-mode><property type=\"string\"><name>name</name><value>{n}</value></property></target-mode>"))
            .collect();
        let xml = format!(
            "<profile version=\"17\"><inputs></inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library><action id=\"{id}\" type=\"change-mode\">\
             <property type=\"string\"><name>change-type</name><value>Cycle</value></property>{targets}</action>\
             </library><modes><mode>Default</mode></modes></profile>"
        );
        let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).unwrap();
        model.set_rules(Some(Arc::new(crate::validity::rules())));
        let action = model.action(id).unwrap();
        pairs(&feedback(&model, action, &facts))
    };
    let tail = "Make {} in Manage Modes or pick another mode.";
    let one = format!(
        "Mode 'A' isn't in this profile. {}",
        tail.replace("{}", "it")
    );
    let two = format!(
        "Modes 'A' and 'B' aren't in this profile. {}",
        tail.replace("{}", "them")
    );
    let three = format!(
        "Modes 'A', 'B' and 'C' aren't in this profile. {}",
        tail.replace("{}", "them")
    );
    assert_eq!(said_for(&["A"]), vec![(2, one)]);
    assert_eq!(said_for(&["A", "B"]), vec![(2, two)]);
    assert_eq!(said_for(&["A", "B", "C"]), vec![(2, three)]);
}
