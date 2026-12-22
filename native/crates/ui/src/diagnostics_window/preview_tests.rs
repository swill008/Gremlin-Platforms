// SPDX-License-Identifier: GPL-3.0-only

//! The dialog's file list and privacy check box (01 S240; picture save-diagnostics-future).
//! None of these compile on the old code: there was no `preview` (the dialog listed no files
//! and ran no check).

use gremlin_os_win::privacy_check::{Finding, Kind, PrivacyReport};
use serde_json::Value;

use super::preview::{Preview, Previews, FIRST_LINES, HINT};

fn found(kind: Kind, file: &str, line: usize, text: &str) -> Finding {
    Finding {
        kind,
        file: file.to_owned(),
        line,
        text: text.to_owned(),
    }
}

/// The picture's example: four lines, three shown.
fn picture_report() -> PrivacyReport {
    PrivacyReport {
        findings: vec![
            found(
                Kind::NetworkAddress,
                "settings/configuration.json",
                1204,
                r#"    "value": "192.168.1.23""#,
            ),
            found(
                Kind::Serial,
                "devices.json",
                57,
                r#"  "serial": "205B3A7E4B31""#,
            ),
            found(
                Kind::FullPath,
                "logs/system.log",
                344,
                r"Script D:\Games\Scripts\throttle.py",
            ),
            found(
                Kind::Serial,
                "devices.json",
                90,
                r#"  "serial": "77AA0912C0""#,
            ),
        ],
    }
}

fn files() -> Vec<(String, u64)> {
    vec![
        ("README.txt".to_owned(), 2 * 1024),
        ("versions.json".to_owned(), 700),
    ]
}

fn json(previews: &Previews) -> Value {
    serde_json::from_str(&previews.to_json()).expect("json")
}

#[test]
fn the_box_counts_each_kind_and_shows_the_first_three_lines_and_the_hint() {
    let preview = Preview::new(files(), &picture_report());
    assert_eq!(preview.files_title(), "Files in the zip (2)");
    assert_eq!(
        preview.check_title(),
        "Privacy check: 4 lines may hold private details"
    );
    assert_eq!(
        preview.counts,
        vec![
            ("User name", 0),
            ("Computer name", 0),
            ("Email address", 0),
            ("Network address", 1),
            ("Serial number", 2),
            ("Full path", 1),
        ]
    );
    assert_eq!(preview.first.len(), FIRST_LINES);
    assert_eq!(preview.first[0].place, "settings/configuration.json:1204");
    assert_eq!(preview.first[0].text, r#""value": "192.168.1.23""#);
    assert_eq!(preview.first[2].place, "logs/system.log:344");
    assert_eq!(preview.more_text(), "and 1 more line");
    let mut previews = Previews::default();
    assert!(previews.request());
    assert!(!previews.arrived(preview));
    let shown = json(&previews);
    assert_eq!(shown["ready"], true);
    assert_eq!(shown["hint"], HINT);
    assert_eq!(shown["files"][0]["name"], "README.txt");
    assert_eq!(shown["files"][0]["size"], "2 KB");
    assert_eq!(shown["lines"].as_array().map(Vec::len), Some(3));
}

#[test]
fn a_line_holding_two_kinds_is_one_line() {
    let report = PrivacyReport {
        findings: vec![
            found(
                Kind::UserName,
                "logs/system.log",
                3,
                "zed at zed@example.com",
            ),
            found(Kind::Email, "logs/system.log", 3, "zed at zed@example.com"),
        ],
    };
    let preview = Preview::new(files(), &report);
    assert_eq!(preview.lines, 1);
    assert_eq!(
        preview.check_title(),
        "Privacy check: 1 line may hold private details"
    );
    assert_eq!(preview.first.len(), 1);
    assert_eq!(preview.more_text(), "");
}

#[test]
fn a_clean_check_shows_zero_counts_and_no_hint() {
    let preview = Preview::new(files(), &PrivacyReport::default());
    let mut previews = Previews::default();
    previews.request();
    previews.arrived(preview);
    let shown = json(&previews);
    assert_eq!(shown["found"], 0);
    assert_eq!(shown["hint"], "");
    assert_eq!(shown["more"], "");
    assert!(shown["counts"]
        .as_array()
        .expect("counts")
        .iter()
        .all(|c| c["count"] == 0));
}

#[test]
fn the_pictures_estimate_row_says_about() {
    let preview = Preview::new(
        vec![("screenshots/*.png".to_owned(), 3 * 250 * 1024)],
        &PrivacyReport::default(),
    );
    let mut previews = Previews::default();
    previews.request();
    previews.arrived(preview);
    assert_eq!(json(&previews)["files"][0]["size"], "about 1 MB");
}

/// A tick change while one is worked out: its answer is dropped and one more starts; nothing
/// stale is shown meanwhile.
#[test]
fn an_answer_the_ticks_moved_past_is_dropped_and_worked_out_again() {
    let mut previews = Previews::default();
    assert_eq!(json(&previews)["filesTitle"], "Files in the zip (...)");
    assert!(previews.request(), "the first starts at once");
    assert!(!previews.request(), "one at a time");
    let old = Preview::new(files(), &picture_report());
    assert!(previews.arrived(old), "dropped: start again");
    assert_eq!(json(&previews)["ready"], false);
    let new = Preview::new(files(), &PrivacyReport::default());
    assert!(!previews.arrived(new));
    let shown = json(&previews);
    assert_eq!(shown["ready"], true);
    assert_eq!(
        shown["found"], 0,
        "the second answer, not the dropped first"
    );
    // A new tick hides what was shown until its own answer comes.
    assert!(previews.request());
    assert_eq!(json(&previews)["ready"], false);
    previews.failed();
    assert!(
        previews.request(),
        "after a failed start the next one starts"
    );
}
