// SPDX-License-Identifier: GPL-3.0-only

//! The control API's one save (13 S20, S61; 04 S11): what each outcome answers.

use serde_json::{json, Value};

use super::api_save::{api_save, SaveSteps, Written};

/// A save over scripted steps.
struct Steps {
    path: &'static str,
    written: Written,
    writes: Vec<String>,
    /// The profile was read with replaced characters.
    replaced: bool,
}

fn steps(path: &'static str, written: Written) -> Steps {
    Steps {
        path,
        written,
        writes: Vec::new(),
        replaced: false,
    }
}

impl SaveSteps for Steps {
    fn path(&mut self) -> String {
        self.path.to_owned()
    }
    fn characters_replaced(&mut self) -> bool {
        self.replaced
    }
    fn write(&mut self, path: &str) -> Written {
        self.writes.push(path.to_owned());
        self.written.clone()
    }
}

fn call(s: &mut Steps, args: Value) -> Value {
    api_save(s, Some(&args))
}

/// 04 S11 (to-do 271, 2026-12-25): the save is made as it is, whatever is unfinished, with no
/// question and no left_out. Fails on the old code: the answer carried `left_out`, and a
/// profile with unfinished boxes was busy until `without_unfinished: true`.
#[test]
fn a_save_writes_and_answers_the_path() {
    let mut s = steps("a.xml", Written::Whole);
    let answer = call(&mut s, json!({}));
    assert_eq!(answer, json!({"profile": "a.xml", "saved": true}));
    assert_eq!(s.writes, ["a.xml"]);
}

#[test]
fn a_failed_write_says_why() {
    let mut s = steps("a.xml", Written::Failed("The disk is full.".into()));
    let answer = call(&mut s, json!({}));
    assert_eq!(
        answer,
        json!({"error": "The profile wasn't saved: The disk is full.", "code": "failed"})
    );
    let mut s = steps("a.xml", Written::Failed(String::new()));
    assert_eq!(
        call(&mut s, json!({}))["error"],
        "The profile wasn't saved."
    );
}

#[test]
fn a_partial_save_says_the_profile_was_saved_and_another_file_was_not() {
    let mut s = steps(
        "a.xml",
        Written::Partial("The file b.xml couldn't be written.".into()),
    );
    let answer = call(&mut s, json!({}));
    assert_eq!(answer["code"], "failed");
    assert_eq!(
        answer["error"],
        "The profile was saved to a.xml, but another file wasn't: The file b.xml couldn't be written."
    );
}

#[test]
fn a_profile_with_no_file_is_not_ready() {
    let mut s = steps("", Written::Whole);
    assert_eq!(call(&mut s, json!({}))["code"], "not_ready");
    assert!(s.writes.is_empty());
}

#[test]
fn a_failed_write_whose_text_already_says_it_wasnt_saved_does_not_say_it_twice() {
    let why =
        "The profile wasn't saved: the file 'a.xml' isn't there after saving. Try saving again.";
    let mut s = steps("a.xml", Written::Failed(why.into()));
    let text = call(&mut s, json!({}))["error"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(text, why);
}

/// 04 S110: a profile read with replaced characters is not written without `confirm: true`; the
/// answer is `refused` with the question's sentence. Fails on the old code: the save wrote it.
#[test]
fn replaced_characters_make_the_save_refused_until_confirmed() {
    let mut s = steps("a.xml", Written::Whole);
    s.replaced = true;
    let answer = call(&mut s, json!({}));
    assert_eq!(answer["code"], "refused");
    assert_eq!(
        answer["error"],
        "This file had characters that couldn't be read; saving replaces them with a placeholder. Save anyway?"
    );
    assert!(s.writes.is_empty(), "nothing is written");
    let answer = call(&mut s, json!({"confirm": false}));
    assert_eq!(answer["code"], "refused");
    let answer = call(&mut s, json!({"confirm": true}));
    assert_eq!(answer["saved"], true, "{answer}");
    assert_eq!(s.writes, vec!["a.xml".to_owned()]);
}

/// 04 S110: the window asks the same question in the same words before File > Save (and every
/// save through `saveProfileChecked`) writes a profile opened with replaced characters, and a yes
/// goes to the confirmed save. Fails on the old code: `saveProfileChecked` never asked.
#[test]
fn the_window_asks_the_replaced_characters_question_before_its_save() {
    let qml = crate::qml_text_tests::src(include_str!("../../../../../../qml/MainProfileSave.qml"));
    assert!(qml.contains(gremlin_core::error::CHARACTERS_REPLACED_SAVE_QUESTION));
    assert!(qml.contains("backend.charactersReplaced()"));
    assert!(qml.contains("backend.saveProfileConfirmed(path)"));
    assert!(qml.contains("\"Save Anyway\""));
}
