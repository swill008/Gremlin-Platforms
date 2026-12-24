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
}

fn steps(path: &'static str, boxes: &[&str], written: Written) -> Steps {
    Steps {
        path,
        boxes: boxes.iter().map(|b| (*b).to_owned()).collect(),
        written,
        prunes: true,
        after_fails: false,
        writes: Vec::new(),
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
