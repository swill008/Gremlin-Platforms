// SPDX-License-Identifier: GPL-3.0-only

//! The dialog's privacy check box (01 S240, S252; pictures save-diagnostics-tree.png and
//! save-diagnostics-scanning.png). The first ones did not compile before the check existed; the
//! progress ones (S252) don't compile on the code before the tour build (no `Progress`).

use gremlin_os_win::privacy_check::{Finding, Kind, PrivacyReport};
use serde_json::Value;

use super::preview::{Preview, Previews, Progress, CHECKING, FIRST_LINES, HINT, READY_LINE};
use super::Saved;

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

fn json(previews: &Previews) -> Value {
    serde_json::from_str(&previews.to_json()).expect("json")
}

#[test]
fn the_box_counts_each_kind_and_shows_the_first_three_lines_and_the_hint() {
    let preview = Preview::new(&picture_report());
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
    let preview = Preview::new(&report);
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
    let preview = Preview::new(&PrivacyReport::default());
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

/// A tick change while one is worked out: its answer is dropped and one more starts; nothing
/// stale is shown meanwhile.
#[test]
fn an_answer_the_ticks_moved_past_is_dropped_and_worked_out_again() {
    let mut previews = Previews::default();
    assert_eq!(json(&previews)["ready"], false);
    assert!(previews.request(), "the first starts at once");
    assert!(!previews.request(), "one at a time");
    let old = Preview::new(&picture_report());
    assert!(previews.arrived(old), "dropped: start again");
    assert_eq!(json(&previews)["ready"], false);
    let new = Preview::new(&PrivacyReport::default());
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
    previews.failed("its worker couldn't start");
    assert!(
        previews.request(),
        "after a failed start the next one starts"
    );
}

/// 01 S252: while the check runs the box shows the spinner's line, the bar and the file being
/// read with "X of Y MB checked", and says the list is ready. Fails on the old code: the box
/// was hidden until the whole check ended, with nothing saying it was working (no `Progress`).
#[test]
fn a_running_check_shows_its_progress_like_the_scanning_picture() {
    let mb = 1024 * 1024;
    let mut previews = Previews::default();
    assert!(previews.request());
    let waiting = json(&previews);
    assert_eq!(waiting["ready"], false);
    assert_eq!(waiting["checking"], CHECKING);
    assert_eq!(waiting["readyLine"], READY_LINE);
    assert_eq!(waiting["progress"], "", "nothing read yet");
    previews.progress(Progress {
        done: 46 * mb / 10,
        total: 112 * mb / 10,
        file: "logs/system.log".to_owned(),
    });
    let shown = json(&previews);
    assert_eq!(
        shown["progress"],
        "logs/system.log · 4.6 of 11.2 MB checked"
    );
    let fraction = shown["fraction"].as_f64().expect("fraction");
    assert!((fraction - 46.0 / 112.0).abs() < 0.001, "{fraction}");
    // Small files count in KB.
    previews.progress(Progress {
        done: 3 * 1024,
        total: 58 * 1024,
        file: "settings/configuration.json".to_owned(),
    });
    assert_eq!(
        json(&previews)["progress"],
        "settings/configuration.json · 3 of 58 KB checked"
    );
}

/// The progress of a check the selection moved past is not shown (it would jump back).
#[test]
fn a_stale_checks_progress_is_dropped() {
    let mut previews = Previews::default();
    previews.request();
    assert!(!previews.request(), "the second waits");
    previews.progress(Progress {
        done: 5,
        total: 10,
        file: "old".to_owned(),
    });
    assert_eq!(json(&previews)["progress"], "");
    assert!(previews.arrived(Preview::default()), "dropped: start again");
    previews.progress(Progress {
        done: 1,
        total: 10,
        file: "new".to_owned(),
    });
    assert!(json(&previews)["progress"]
        .as_str()
        .is_some_and(|p| p.starts_with("new ·")));
}

/// 01 S240: a check that couldn't run says so and why, and the spinner stops; it never reads as
/// "0 lines may hold private details", which would call the zip clean when nothing was checked.
/// Fails on the old code: `failed()` took no reason and left the spinner and "Checking…" up for
/// good, and a failed plan came back as an empty report ("0 lines").
#[test]
fn a_check_that_could_not_run_says_why_and_stops_the_spinner() {
    let mut previews = Previews::default();
    assert!(previews.request());
    previews.failed("the time cannot be shown");
    let shown = json(&previews);
    assert_eq!(shown["ready"], true, "the spinner stops");
    assert_eq!(shown["failed"], true);
    assert_eq!(
        shown["checkTitle"],
        "The privacy check couldn't run: the time cannot be shown."
    );
    assert_eq!(shown["hint"], "");
    let arrived = Preview::failed("the logs folder couldn't be read.");
    assert_eq!(
        arrived.check_title(),
        "The privacy check couldn't run: the logs folder couldn't be read."
    );
    assert!(previews.request());
    assert!(!previews.arrived(arrived));
    assert_eq!(json(&previews)["failed"], true);
    assert!(!json(&previews)["checkTitle"]
        .as_str()
        .unwrap_or_default()
        .contains("0 lines"));
}

/// 01 S213, S240: a save's check of the zip it wrote shows in the box (a countdown's trace
/// included), and a check still running for the selection before it is dropped when it
/// arrives; the next change of selection checks again. Fails on the old code: the box had no
/// `saved` (the zip's trace was never checked, and the box kept the check from before the
/// countdown).
#[test]
fn a_trace_first_saves_check_shows_in_the_box() {
    let mut previews = Previews::default();
    assert!(previews.request(), "a check of the selection runs");
    previews.save_started();
    assert!(!previews.saved(&written(Some(Preview::new(&picture_report())))));
    let lines = json(&previews)["found"].clone();
    assert_eq!(json(&previews)["ready"], true);
    assert!(
        lines.as_u64().unwrap_or(0) > 0,
        "the save's findings: {lines}"
    );
    assert!(
        !previews.arrived(Preview::new(&PrivacyReport::default())),
        "the older check starts nothing"
    );
    assert_eq!(json(&previews)["found"], lines, "the save's check stays");
    assert!(previews.request(), "a change of selection checks again");
    assert!(!previews.arrived(Preview::new(&PrivacyReport::default())));
    assert_eq!(json(&previews)["found"], 0);
}

/// 01 S213, S240: after a save the result line says what the check found; a clean
/// check, a save without one and a failed save keep the plain line. Fails on the old code: there
/// was no `Saved` (a save brought back only its line).
#[test]
fn the_result_line_says_what_a_trace_first_saves_check_found() {
    let saved = |check: Option<Preview>, ok: bool| Saved {
        ok,
        message: "Diagnostics saved to C:\\out\\d.zip.".to_owned(),
        check,
    };
    assert_eq!(
        saved(Some(Preview::new(&picture_report())), true).line(),
        format!(
            "Diagnostics saved to C:\\out\\d.zip. {}.",
            Preview::new(&picture_report()).check_title()
        )
    );
    assert_eq!(
        saved(Some(Preview::failed("the logs folder couldn't be read")), true).line(),
        "Diagnostics saved to C:\\out\\d.zip. The privacy check couldn't run: the logs folder couldn't be read."
    );
    let plain = "Diagnostics saved to C:\\out\\d.zip.";
    assert_eq!(
        saved(Some(Preview::new(&PrivacyReport::default())), true).line(),
        plain
    );
    assert_eq!(saved(None, true).line(), plain);
    assert_eq!(
        saved(Some(Preview::new(&picture_report())), false).line(),
        plain
    );
}

/// 01 S240, S252 (DIAG-FIX3-LEFT 2): while a save checks its zip the box shows that check's
/// spinner and progress (not the line saying the person can save now), a check of the selection
/// that started before the save tells nothing more, and the save's answer then shows. Fails on
/// the old code: the box kept the check from before the save and showed no progress.
#[test]
fn a_saves_check_shows_its_progress_in_the_box() {
    let mut previews = Previews::default();
    assert!(previews.request());
    assert!(!previews.arrived(Preview::default()), "the dialog's check");
    assert_eq!(json(&previews)["ready"], true);
    previews.save_started();
    let waiting = json(&previews);
    assert_eq!(waiting["ready"], false, "the save's check is running");
    assert_eq!(waiting["checking"], CHECKING);
    assert_eq!(waiting["readyLine"], "", "Save waits for the save");
    previews.save_progress(Progress {
        done: 1024,
        total: 4096,
        file: "logs/trace.log".to_owned(),
    });
    assert_eq!(
        json(&previews)["progress"],
        "logs/trace.log · 1 of 4 KB checked"
    );
    assert!(!previews.saved(&written(Some(Preview::new(&picture_report())))));
    assert_eq!(json(&previews)["ready"], true);
    assert!(json(&previews)["found"].as_u64().unwrap_or(0) > 0);
    // A save that checked nothing: the selection is checked again.
    assert!(previews.request());
    assert!(!previews.arrived(Preview::default()));
    previews.save_started();
    assert!(
        previews.saved(&written(None)),
        "a check of the selection starts"
    );
    assert_eq!(json(&previews)["ready"], false);
}

/// 01 S240 (REVIEW-DIAG3 9): a change of selection after a save started is checked and shown;
/// the save's check, which describes the older selection, is dropped when it comes, and so is
/// only a check of the selection that started before the save. Fails on the old code: `saved`
/// pinned whatever check was running, so the newer selection's answer was dropped and the box
/// kept the zip's check for the older selection.
#[test]
fn a_selection_changed_during_a_save_keeps_its_own_check() {
    let mut previews = Previews::default();
    assert!(previews.request(), "a check of the selection runs");
    previews.save_started();
    // The person changes the selection while the save runs: one more check waits its turn.
    assert!(!previews.request());
    assert!(
        previews.arrived(Preview::new(&picture_report())),
        "the older check is dropped and the newer selection is checked"
    );
    previews.save_progress(Progress {
        done: 1,
        total: 2,
        file: "the save's".to_owned(),
    });
    assert_eq!(
        json(&previews)["progress"],
        "",
        "the box follows the new check"
    );
    assert!(!previews.saved(&written(Some(Preview::new(&picture_report())))));
    assert_eq!(
        json(&previews)["ready"],
        false,
        "the save's check is dropped"
    );
    assert!(!previews.arrived(Preview::new(&PrivacyReport::default())));
    let shown = json(&previews);
    assert_eq!(shown["ready"], true);
    assert_eq!(shown["found"], 0, "the newer selection's own check shows");
}

/// A save's result whose zip was written, with its check.
fn written(check: Option<Preview>) -> Saved {
    Saved {
        ok: true,
        message: "Diagnostics saved to C:\\out\\d.zip.".to_owned(),
        check,
    }
}

/// 01 S240 (REVIEW-DIAG4 7): when the zip couldn't be written, the box doesn't show the check of
/// a zip that doesn't exist: the selection is checked again. While the save runs the box keeps
/// its spinner and progress without the line saying the person can save now. Fails on the old
/// code: `saved` showed the save's check whether or not the zip was written.
#[test]
fn a_save_that_wrote_no_zip_shows_no_zip_check() {
    let mut previews = Previews::default();
    assert!(previews.request());
    assert!(!previews.arrived(Preview::default()), "the dialog's check");
    previews.save_started();
    assert_eq!(json(&previews)["readyLine"], "", "Save waits for the save");
    let failed = Saved {
        ok: false,
        message: "Diagnostics not saved. d.zip couldn't be written to C:\\out: no room.".to_owned(),
        check: Some(Preview::new(&picture_report())),
    };
    assert!(previews.saved(&failed), "the selection is checked again");
    let shown = json(&previews);
    assert_eq!(shown["ready"], false, "no zip's check: {shown}");
    assert_eq!(shown["readyLine"], READY_LINE, "{shown}");
    assert!(!previews.arrived(Preview::default()));
    assert_eq!(json(&previews)["found"], 0, "the selection's own check");
}
