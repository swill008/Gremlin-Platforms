// SPDX-License-Identifier: GPL-3.0-only

//! The update window's rules (16 S277, S283-S285, S288, S294-S301, S303) over a fake program
//! side and the converter's own zip rules. Every test here fails on the old code: there is no
//! update window.

use std::collections::BTreeSet;
use std::sync::Mutex;

use gremlin_core::action_registry;
use gremlin_core::converter::{zip_problem, KeptByHand, Unused};
use gremlin_core::data_folder::DataFolders;

use super::*;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("convert-window-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn item(name: &str, in_place: bool) -> PlanItem {
    PlanItem {
        path: PathBuf::from(format!("C:/Data/Profiles/{name}")),
        shown: name.to_owned(),
        bytes: 2048,
        zip_name: format!("Profiles/{name}"),
        in_place,
    }
}

fn plan_of(names: &[&str]) -> ConvertPlan {
    ConvertPlan {
        profiles: names.iter().map(|n| item(n, false)).collect(),
        data_folder: PathBuf::from("C:/Data"),
        ..ConvertPlan::default()
    }
}

/// The program's side: the converter's own zip rules over a temporary data folder, a report the
/// test hands over, and a record of what the window asked for.
struct Fake {
    folders: DataFolders,
    plan: ConvertPlan,
    report: Mutex<Option<Report>>,
    seen: Mutex<Vec<String>>,
}

impl Fake {
    fn new(dir: &Path, plan: ConvertPlan) -> Arc<Self> {
        Arc::new(Self {
            folders: DataFolders::new(dir.join("home"), None),
            plan,
            report: Mutex::new(None),
            seen: Mutex::new(Vec::new()),
        })
    }

    fn note(&self, what: String) {
        self.seen.lock().unwrap().push(what);
    }

    fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

impl ConvertEnv for Fake {
    fn plan(&self, only: Option<&Path>) -> ConvertPlan {
        self.note(format!("plan {only:?}"));
        self.plan.clone()
    }
    fn suggested_zip(&self) -> String {
        String::new()
    }
    fn zip_problem(&self, plan: &ConvertPlan, zip: &Path) -> Option<String> {
        zip_problem(plan, zip, &self.folders)
    }
    fn run(&self, _: &ConvertPlan, zip: &Path, progress: &dyn Fn(Progress)) -> Report {
        self.note(format!("run {}", zip.display()));
        progress(Progress {
            file: "a.xml".to_owned(),
            n: 1,
            of: 2,
        });
        self.report.lock().unwrap().clone().expect("a report")
    }
    fn delete_old(&self, report: &Report) -> Result<(), String> {
        self.note(format!("delete {:?}", report.old_folder));
        Ok(())
    }
    fn show(&self, path: &Path) {
        self.note(format!("show {}", path.display()));
    }
    fn closed(&self, ran: bool, one_file: bool) {
        self.note(format!("closed {ran} {one_file}"));
    }
}

fn report(converted: &[&str], failed: &[(&str, &str)], old: bool) -> Report {
    Report {
        converted: converted
            .iter()
            .map(|n| (item(n, false), Vec::new()))
            .collect(),
        failed: failed
            .iter()
            .map(|(n, why)| (item(n, false), (*why).to_owned()))
            .collect(),
        zip: PathBuf::from("D:/Docs/old.zip"),
        zip_bytes: 5 * 1024 * 1024,
        old_folder: old.then(|| PathBuf::from("C:/Data").join(OLD_FOLDER)),
        zip_problem: None,
        unused: Vec::new(),
    }
}

/// A window over `plan`, listed, with the zip at `zip`.
fn listed(env: &Arc<Fake>, zip: &Path) -> ConvertFiles {
    let mut window = ConvertFiles::new(env.clone());
    let job = window.open_for(None).expect("a job");
    window.apply(run(&**env, job, &|_| {}));
    window.choose_zip(&zip.display().to_string());
    window
}

/// Converts through the fake: the window's convert job with `report` as what the run did.
fn converted(window: &mut ConvertFiles, env: &Arc<Fake>, report: Report) {
    *env.report.lock().unwrap() = Some(report);
    let job = window.save_zip_and_convert().expect("starts");
    window.apply(run(&**env, job, &|_| {}));
}

/// 16 S284, S285: Save Zip and Convert is greyed out, with one line each, while the path is empty,
/// its folder is missing, or the zip is inside the Old layout folder; nothing is started then.
#[test]
fn save_is_disabled_with_a_line_for_each_zip_problem() {
    let dir = temp("zip");
    let env = Fake::new(&dir, plan_of(&["a.xml"]));
    let data = PathBuf::from(env.folders.data_folder());
    std::fs::create_dir_all(data.join(OLD_FOLDER)).unwrap();
    let mut lines = BTreeSet::new();
    for zip in [
        PathBuf::new(),
        dir.join("nowhere").join("old.zip"),
        data.join(OLD_FOLDER).join("old.zip"),
    ] {
        let window = listed(&env, &zip);
        assert!(!window.can_convert(), "{zip:?}");
        assert!(!window.zip_problem().is_empty(), "{zip:?}");
        lines.insert(window.zip_problem().to_owned());
    }
    assert_eq!(lines.len(), 3, "each problem has its own line: {lines:?}");
    let mut window = listed(&env, &data.join(OLD_FOLDER).join("old.zip"));
    assert_eq!(
        window.save_zip_and_convert().unwrap_err(),
        window.zip_problem()
    );
    assert_eq!(window.phase(), Phase::List, "nothing is started");
    let ok = listed(&env, &dir.join("old.zip"));
    assert!(ok.can_convert());
    assert_eq!(ok.zip_problem(), "");
    assert!(env.seen().iter().all(|s| s.starts_with("plan")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S294: while it converts, Not Now, closing, a second click and a new path are refused, and
/// the progress reads "<file>, n of m".
#[test]
fn nothing_is_accepted_while_converting() {
    let dir = temp("busy");
    let env = Fake::new(&dir, plan_of(&["a.xml", "b.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    *env.report.lock().unwrap() = Some(report(&["a.xml", "b.xml"], &[], true));
    let job = window.save_zip_and_convert().expect("starts");
    assert_eq!(window.phase(), Phase::Converting);
    assert!(!window.not_now());
    assert!(!window.can_close());
    assert!(window.save_zip_and_convert().is_err(), "a second click");
    window.choose_zip("E:/other.zip");
    assert_eq!(window.zip(), dir.join("old.zip").display().to_string());
    window.progress(Progress {
        file: "a.xml".to_owned(),
        n: 1,
        of: 2,
    });
    assert_eq!(window.progress_text(), "a.xml, 1 of 2");
    assert!(!window.closing());
    window.apply(run(&*env, job, &|_| {}));
    assert!(window.can_close());
    assert_eq!(window.phase(), Phase::Cleanup);
}

/// 16 S277: the headings carry their counts, a heading with no file is left out, and OSC is
/// "OSC (1)".
#[test]
fn the_headings_carry_their_counts_and_an_empty_one_is_left_out() {
    let dir = temp("headings");
    let mut plan = plan_of(&["a.xml", "b.xml"]);
    plan.recovery.push(item("autosaved", false));
    plan.osc = Some(item("osc.json", false));
    let env = Fake::new(&dir, plan);
    let window = listed(&env, &dir.join("old.zip"));
    let headings: Vec<String> = window
        .files_json()
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["heading"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        headings,
        ["Profiles (2)", "Recovery copies (1)", "OSC (1)"],
        "no Device Library heading without a configuration"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S295: every file passed: the green sentence, the zip line and each file's words.
#[test]
fn a_clean_run_reports_all_files_with_the_same_words() {
    let dir = temp("green");
    let env = Fake::new(&dir, plan_of(&["a.xml", "b.xml", "c.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    converted(
        &mut window,
        &env,
        report(&["a.xml", "b.xml", "c.xml"], &[], true),
    );
    let json = window.report_json();
    assert_eq!(json["ok"], true);
    assert_eq!(json["summary"], "All 3 files were converted and checked.");
    assert_eq!(
        json["zip_text"],
        "The originals are saved in D:/Docs/old.zip (5.0 MB)."
    );
    let rows = json["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows
        .iter()
        .all(|r| r["ok"] == true && r["text"] == "same controls, actions and outputs"));
    assert!(window.show_zip_file());
    assert!(env.seen().contains(&"show D:/Docs/old.zip".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S296, S297 (and E-4, E-5): a failed file is listed with its reason and the count; what was
/// kept by hand and what no binding used are the amber lines of their file.
#[test]
fn a_failed_file_and_the_kept_by_hand_lines_are_reported() {
    action_registry::with_declarations(vec![declared("tempo", "Tempo")], || {
        failed_and_kept_by_hand()
    });
}

/// A kind the registry shows by name (the real table is the actions crate's).
fn declared(tag: &'static str, name: &'static str) -> action_registry::ActionDeclaration {
    action_registry::ActionDeclaration {
        tag,
        name,
        short_name: "",
        heading: action_registry::Heading::Other,
        inputs: &[],
        points: action_registry::Points::Out,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "",
        form: "",
        icon: "",
        modes: None,
        box_values: &[],
    }
}

fn failed_and_kept_by_hand() {
    let dir = temp("amber");
    let env = Fake::new(&dir, plan_of(&["a.xml", "b.xml", "c.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    let mut done = report(
        &["a.xml", "c.xml"],
        &[("b.xml", "It can't be read: bad")],
        true,
    );
    done.converted[0].1 = vec![KeptByHand {
        kind: "tempo".to_owned(),
        places: 2,
    }];
    done.unused = vec![(
        done.converted[1].0.clone(),
        Unused {
            kept: vec!["tempo".to_owned()],
            left_out: vec![("root".to_owned(), "no input used this Root".to_owned())],
            inputs: vec![
                "Fire wasn't carried over, because none of its actions led anywhere.".to_owned(),
            ],
            notes: vec!["Action 'x' keeps working as button.".to_owned()],
        },
    )];
    converted(&mut window, &env, done);
    let json = window.report_json();
    assert_eq!(json["ok"], false);
    assert_eq!(json["summary"], "2 of 3 files were converted and checked.");
    let rows = json["rows"].as_array().unwrap();
    assert_eq!(
        rows[0]["notes"][0],
        "1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)"
    );
    assert_eq!(rows[1]["ok"], false);
    assert_eq!(rows[1]["text"], "It can't be read: bad");
    let notes = rows[2]["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(notes[0]
        .as_str()
        .unwrap()
        .contains("kept as a box nothing reaches"));
    assert!(notes[1].as_str().unwrap().contains("not carried over"));
    assert!(notes[2].as_str().unwrap().contains("Fire"));
    // H9: the reader's note on the converted file, as it says it.
    assert_eq!(notes[3], "Action 'x' keeps working as button.");
    assert_eq!(rows[2]["text"], "same controls, actions and outputs");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S299: Delete Old Files… asks first; Cancel (no Delete) leaves the window as it was; only
/// the Delete after the question sends the folder to the Recycle Bin and closes the window.
#[test]
fn delete_asks_the_second_question_first_and_cancel_changes_nothing() {
    let dir = temp("delete");
    let env = Fake::new(&dir, plan_of(&["a.xml", "b.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    assert!(
        window.delete_question().is_none(),
        "no clean-up before the report"
    );
    converted(&mut window, &env, report(&["a.xml", "b.xml"], &[], true));
    assert_eq!(
        window.cleanup_json()["detail"],
        "2 files · 4 KB · in your Gremlin Platforms data folder"
    );
    assert!(
        window.delete_old_files().is_err(),
        "Delete before the question"
    );
    let question = window.delete_question().expect("asks");
    assert_eq!(question["title"], "Delete the old files?");
    assert_eq!(
        question["text"],
        "2 files (4 KB) in Old layout (before Binding Flow) go to the Recycle Bin. \
         They also stay in the zip at D:/Docs/old.zip."
    );
    assert_eq!(question["action"], "Delete");
    // Cancel: the window is as it was, and Delete must be asked for again.
    window.cancel_delete();
    assert!(window.delete_old_files().is_err(), "Delete after Cancel");
    assert_eq!(window.phase(), Phase::Cleanup);
    window.delete_question().expect("asks again");
    assert!(!window.closing());
    assert!(env.seen().iter().all(|s| !s.starts_with("delete")));
    // Delete.
    let job = window.delete_old_files().expect("goes");
    assert!(
        window.delete_old_files().is_err(),
        "the question is used up"
    );
    window.apply(run(&*env, job, &|_| {}));
    assert!(window.closing());
    let deleted: Vec<String> = env
        .seen()
        .into_iter()
        .filter(|s| s.starts_with("delete"))
        .collect();
    assert_eq!(deleted.len(), 1);
    assert!(deleted[0].contains(OLD_FOLDER), "{deleted:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S301: with a failed file the clean-up is still offered, counts only the files that were
/// converted, and the window says the failed file's original stays.
#[test]
fn a_failed_file_keeps_its_original_and_the_window_says_so() {
    let dir = temp("failed-cleanup");
    let env = Fake::new(&dir, plan_of(&["a.xml", "b.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    converted(
        &mut window,
        &env,
        report(&["a.xml"], &[("b.xml", "It can't be read")], true),
    );
    assert_eq!(window.phase(), Phase::Cleanup);
    let cleanup = window.cleanup_json();
    assert_eq!(
        cleanup["detail"],
        "1 file · 2 KB · in your Gremlin Platforms data folder"
    );
    assert!(cleanup["failed_note"]
        .as_str()
        .unwrap()
        .starts_with("1 file that failed stays where it is"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S300, S303: Keep Them closes the window and touches nothing; a file converted in its own
/// place has no Old layout folder, so no clean-up is offered.
#[test]
fn keep_them_closes_and_a_file_in_its_own_place_has_no_cleanup() {
    let dir = temp("keep");
    let env = Fake::new(&dir, plan_of(&["a.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    assert!(!window.keep_them(), "nothing to keep before the report");
    converted(&mut window, &env, report(&["a.xml"], &[], true));
    assert!(window.keep_them());
    assert!(window.closing());
    assert!(env.seen().iter().all(|s| !s.starts_with("delete")));

    let mut single = plan_of(&[]);
    single.profiles = vec![item("elsewhere.xml", true)];
    let env = Fake::new(&dir, single);
    let mut window = listed(&env, &dir.join("old.zip"));
    let mut done = report(&[], &[], false);
    done.converted = vec![(item("elsewhere.xml", true), Vec::new())];
    converted(&mut window, &env, done);
    assert_eq!(
        window.phase(),
        Phase::Report,
        "no clean-up for a file in its own place"
    );
    assert!(window.cleanup_json().is_null());
    assert!(window.delete_question().is_none());
    assert!(window.converted_all());
    assert_eq!(
        window.report_json()["summary"],
        "The file was converted and checked."
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 16 S288: a zip that couldn't be written is said in the window, nothing changed, the buttons as
/// they were: the list again, the same path, Save Zip and Convert still possible.
#[test]
fn a_zip_that_could_not_be_saved_leaves_the_window_as_it_was() {
    let dir = temp("zipfail");
    let env = Fake::new(&dir, plan_of(&["a.xml"]));
    let mut window = listed(&env, &dir.join("old.zip"));
    let mut failed = report(&[], &[], false);
    failed.zip_problem = Some("The zip couldn't be saved: disk full".to_owned());
    converted(&mut window, &env, failed);
    assert_eq!(window.phase(), Phase::List);
    assert_eq!(window.zip_problem(), "The zip couldn't be saved: disk full");
    assert!(!window.ran());
    assert!(window.report_json().is_null());
    // The buttons are as they were: the same path can be tried again at once (16 S288).
    assert!(window.can_convert(), "Save Zip and Convert stays on");
    // A new path takes the line away.
    window.choose_zip(&dir.join("other.zip").display().to_string());
    assert_eq!(window.zip_problem(), "");
    assert!(window.can_convert());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S266, 16 S282, S304: Not Now closes and no run happened; the host hears `closed(false)`.
/// After a run the same close says `closed(true)`.
#[test]
fn the_host_hears_whether_a_conversion_ran() {
    let dir = temp("closed");
    let env = Fake::new(&dir, plan_of(&["a.xml"]));
    let window = {
        let mut w = listed(&env, &dir.join("old.zip"));
        assert!(w.not_now());
        assert!(w.closing());
        w
    };
    window.closed();
    assert_eq!(env.seen().last().unwrap(), "closed false false");
    let mut window = listed(&env, &dir.join("old.zip"));
    converted(&mut window, &env, report(&["a.xml"], &[], true));
    window.closed();
    assert_eq!(env.seen().last().unwrap(), "closed true false");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The step 3 texts are this window's constants (picture 12, legend 3), and the line about a
/// file elsewhere is the model's to leave out in the one-file window (16 S292, S293, S303).
#[test]
fn the_step_three_texts_are_constants_and_the_one_file_window_has_no_elsewhere_line() {
    assert!(CHECK_STEP.starts_with("Convert and check every file"));
    assert!(HISTORY_NOTE.starts_with("History keeps its entries"));
    let env = Fake::new(Path::new("no-folder-is-touched"), plan_of(&["a.xml"]));
    let mut every = ConvertFiles::new(env.clone());
    every.open_for(None);
    assert_eq!(every.elsewhere_note(), ELSEWHERE_NOTE);
    let mut one = ConvertFiles::new(env);
    one.open_for(Some(PathBuf::from("D:/Desktop/pack.zip")));
    assert_eq!(one.elsewhere_note(), "");
}
