// SPDX-License-Identifier: GPL-3.0-only

//! The control API's one save (13 S20, S61; 04 S11): what each outcome answers.

use serde_json::{json, Value};

use super::api_save::{api_save, SaveSteps, Written};
use crate::main_window::MainError;

/// A save over scripted steps; `prunes`: the write takes the unfinished boxes out first, as the
/// profile's save does.
struct Steps {
    path: &'static str,
    boxes: Vec<String>,
    written: Written,
    prunes: bool,
    /// The look after the write fails.
    after_fails: bool,
    writes: Vec<String>,
    /// The profile was read with replaced characters.
    replaced: bool,
}

fn steps(path: &'static str, boxes: &[&str], written: Written) -> Steps {
    Steps {
        path,
        boxes: boxes.iter().map(|b| (*b).to_owned()).collect(),
        written,
        prunes: true,
        after_fails: false,
        writes: Vec::new(),
        replaced: false,
    }
}

impl SaveSteps for Steps {
    fn path(&mut self) -> String {
        self.path.to_owned()
    }
    fn unfinished(&mut self) -> Result<Vec<String>, MainError> {
        if self.after_fails && !self.writes.is_empty() {
            return Err(MainError::Internal("no look".to_owned()));
        }
        Ok(self.boxes.clone())
    }
    fn characters_replaced(&mut self) -> bool {
        self.replaced
    }
    fn write(&mut self, path: &str) -> Written {
        self.writes.push(path.to_owned());
        if self.prunes {
            self.boxes.clear();
        }
        self.written.clone()
    }
}

const TWO: [&str; 2] = [
    "Play Sound in Button 1 (Default): Choose a sound file.",
    "Run Command (Default): Choose a program.",
];

fn call(s: &mut Steps, args: Value) -> Value {
    api_save(s, Some(&args)).unwrap()
}

#[test]
fn unfinished_boxes_make_the_save_busy_and_nothing_is_written() {
    let mut s = steps("a.xml", &TWO, Written::Whole);
    let answer = call(&mut s, json!({"refused": "The profile wasn't saved"}));
    assert_eq!(answer["code"], "busy");
    assert!(
        answer["error"].as_str().unwrap().starts_with(
            "The profile wasn't saved: 2 boxes aren't finished and would be left out: Play Sound"
        ),
        "{answer}"
    );
    assert_eq!(answer["unfinished"], json!(TWO));
    assert!(s.writes.is_empty(), "nothing is written");
    assert_eq!(s.boxes.len(), 2, "nothing is changed");
}

#[test]
fn without_unfinished_saves_and_names_what_it_left_out() {
    let mut s = steps("a.xml", &TWO, Written::Whole);
    let answer = call(&mut s, json!({"without_unfinished": true}));
    assert_eq!(
        answer,
        json!({"profile": "a.xml", "saved": true, "left_out": TWO})
    );
    assert_eq!(s.writes, ["a.xml"]);
}

#[test]
fn a_profile_with_nothing_unfinished_saves_with_an_empty_left_out() {
    let mut s = steps("a.xml", &[], Written::Whole);
    assert_eq!(call(&mut s, json!({}))["left_out"], json!([]));
}

#[test]
fn a_failed_write_still_says_which_boxes_the_save_took_out() {
    // saved.rs prunes before it writes: the file is not written, the boxes are gone.
    let mut s = steps("a.xml", &TWO, Written::Failed("The disk is full.".into()));
    let answer = call(&mut s, json!({"without_unfinished": true}));
    assert_eq!(answer["code"], "failed");
    assert_eq!(answer["left_out"], json!(TWO), "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(
        text.starts_with("The profile wasn't saved: The disk is full."),
        "{text}"
    );
    assert!(
        text.contains("already taken out of the open profile"),
        "{text}"
    );
}

#[test]
fn a_failed_write_that_took_nothing_out_says_nothing_was_taken() {
    // While the profile runs the save deletes nothing (04 S49).
    let mut s = steps("a.xml", &TWO, Written::Failed(String::new()));
    s.prunes = false;
    let answer = call(&mut s, json!({"without_unfinished": true}));
    assert_eq!(answer["left_out"], json!([]));
    assert_eq!(answer["error"], "The profile wasn't saved.");
}

#[test]
fn a_partial_save_says_the_profile_was_saved_and_another_file_was_not() {
    let mut s = steps(
        "a.xml",
        &TWO,
        Written::Partial("The file b.xml couldn't be written.".into()),
    );
    let answer = call(&mut s, json!({"without_unfinished": true}));
    assert_eq!(answer["code"], "failed");
    assert_eq!(answer["left_out"], json!(TWO));
    let text = answer["error"].as_str().unwrap();
    assert!(
        text.starts_with(
            "The profile was saved to a.xml, but another file wasn't: The file b.xml couldn't be written."
        ),
        "{text}"
    );
    assert!(!text.contains("wasn't saved:"), "{text}");
}

#[test]
fn a_profile_with_no_file_is_not_ready() {
    let mut s = steps("", &TWO, Written::Whole);
    assert_eq!(call(&mut s, json!({}))["code"], "not_ready");
    assert!(s.writes.is_empty());
}

#[test]
fn a_failed_write_whose_text_already_says_it_wasnt_saved_does_not_say_it_twice() {
    let why =
        "The profile wasn't saved: the file 'a.xml' isn't there after saving. Try saving again.";
    let mut s = steps("a.xml", &TWO, Written::Failed(why.into()));
    let text = call(&mut s, json!({"without_unfinished": true}))["error"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.starts_with(why), "{text}");
    assert_eq!(text.matches("wasn't saved").count(), 1, "{text}");
}

#[test]
fn a_failed_write_whose_second_look_fails_claims_no_removed_boxes() {
    let mut s = steps("a.xml", &TWO, Written::Failed("The disk is full.".into()));
    s.after_fails = true;
    let answer = call(&mut s, json!({"without_unfinished": true}));
    assert_eq!(answer["left_out"], json!([]), "{answer}");
    assert_eq!(
        answer["error"],
        "The profile wasn't saved: The disk is full."
    );
}

/// 04 S110: a profile read with replaced characters is not written without `confirm: true`; the
/// answer is `refused` with the question's sentence. Fails on the old code: the save wrote it.
#[test]
fn replaced_characters_make_the_save_refused_until_confirmed() {
    let mut s = steps("a.xml", &[], Written::Whole);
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
    let qml = crate::qml_text_tests::src(include_str!("../../../../../../../qml/MainProfileSave.qml"));
    assert!(qml.contains(gremlin_core::error::CHARACTERS_REPLACED_SAVE_QUESTION));
    assert!(qml.contains("backend.charactersReplaced()"));
    assert!(qml.contains("backend.saveProfileConfirmed(path)"));
    assert!(qml.contains("\"Save Anyway\""));
}
