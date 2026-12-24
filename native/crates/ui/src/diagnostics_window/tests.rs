// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics and red debug mode rules against golden.json: what the old program
//! models (the old program's diagnostics and debug mode)
//! did over fakes (the file is kept by hand).

use super::*;
use serde_json::{json, Value};
use std::sync::Mutex;

const GOLDEN: &str = include_str!("testdata/golden.json");

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[derive(Default)]
struct State {
    fail_collect: bool,
    fail_start: bool,
    collects: Vec<bool>,
    starts: Vec<Value>,
    jobs: Vec<String>,
    errors: Vec<String>,
}

#[derive(Default)]
struct Fake {
    state: Mutex<State>,
}

impl DiagnosticsEnv for Fake {
    fn to_local_path(&self, url: &str) -> String {
        let text = url.trim();
        if text.is_empty() {
            ".".into()
        } else {
            text.into()
        }
    }
    fn collect(&self, selection: &Selection) -> bool {
        let include_profile = selection.part_ids().iter().any(|t| t == "profile");
        let mut st = self.state.lock().unwrap();
        st.collects.push(include_profile);
        !st.fail_collect
    }
    fn failure_text(&self, dest: &str) -> String {
        format!("Could not save {}", path_name(dest))
    }
    fn start_save(&self, dest: &str) -> bool {
        let mut st = self.state.lock().unwrap();
        if st.fail_start {
            return false;
        }
        st.starts.push(json!(["Save diagnostics", path_name(dest)]));
        st.jobs.push(dest.to_string());
        true
    }
    fn log_error(&self, text: &str) {
        self.state.lock().unwrap().errors.push(text.to_string());
    }
}

#[test]
fn diagnostics_matches_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for scenario in golden["diagnostics"].as_array().unwrap() {
        let name = str_of(&scenario["name"]);
        let fake = Arc::new(Fake::default());
        let mut model = Diagnostics::new(fake.clone());
        for (n, (op, step)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["steps"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            let mut result = Value::Null;
            match str_of(&op[0]) {
                "save" => {
                    let before = fake.state.lock().unwrap().errors.len();
                    result = json!(model.save_async(
                        str_of(&op[1]),
                        &Selection {
                            files: if op[2].as_bool().unwrap() {
                                vec![("profile".to_string(), "profile.xml".to_string())]
                            } else {
                                vec![]
                            },
                            ..Selection::default()
                        },
                    ));
                    let errors = fake.state.lock().unwrap().errors.clone();
                    if errors.len() > before {
                        // The old program refused the empty name; the Rust slot logs it and returns false.
                        let text = errors.last().unwrap().replace("saveAsync raised", "raised");
                        assert_eq!(result, json!(false));
                        result = json!(text);
                    }
                }
                "flag" => {
                    let mut st = fake.state.lock().unwrap();
                    match str_of(&op[1]) {
                        "fail_collect" => st.fail_collect = op[2].as_bool().unwrap(),
                        _ => st.fail_start = op[2].as_bool().unwrap(),
                    }
                }
                "run_job" => {
                    fake.state.lock().unwrap().jobs.remove(0);
                    model.finish(true, "saved");
                }
                "finish" => model.finish(op[1].as_bool().unwrap(), str_of(&op[2])),
                other => panic!("{other}"),
            }
            let events: Vec<Value> = model
                .take_events()
                .into_iter()
                .map(|e| match e {
                    Event::BusyChanged => json!("busyChanged"),
                    Event::Saved { ok, message } => json!(["saved", ok, message]),
                })
                .collect();
            let (collects, starts) = {
                let mut st = fake.state.lock().unwrap();
                (
                    std::mem::take(&mut st.collects),
                    std::mem::take(&mut st.starts),
                )
            };
            let at = format!("{name} step {n} {op:?}");
            assert_eq!(json!(events), step["events"], "events: {at}");
            assert_eq!(
                json!({"busy": model.busy(), "message": model.message()}),
                step["state"],
                "state: {at}"
            );
            assert_eq!(result, step["result"], "result: {at}");
            assert_eq!(json!(collects), step["collects"], "collects: {at}");
            assert_eq!(json!(starts), step["starts"], "starts: {at}");
        }
    }
}

struct DebugFake {
    feed: bool,
    trace: bool,
    stored: Option<String>,
}

impl DebugModeEnv for DebugFake {
    fn feed_active(&self) -> bool {
        self.feed
    }
    fn tracing(&self) -> bool {
        self.trace
    }
    fn saved_level(&self) -> Option<String> {
        self.stored.clone()
    }
}

#[test]
fn red_debug_mode_matches_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for case in golden["debug_active"].as_array().unwrap() {
        let env = DebugFake {
            feed: case["feed"].as_bool().unwrap(),
            trace: case["trace"].as_bool().unwrap(),
            stored: case["stored"].as_str().map(str::to_string),
        };
        assert_eq!(json!(debug_mode_active(&env)), case["active"], "{case}");
    }
}

#[test]
fn normalize_level_matches_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for row in golden["normalize"].as_array().unwrap() {
        assert_eq!(json!(normalize_level(row[0].as_str())), row[1], "{row}");
    }
}

/// 01 S253: after a save the window knows the zip it wrote, for Show Zip File; nothing while a
/// zip is written or after a failed save. Fails to build on the old code (no `saved_path`).
#[test]
fn show_zip_file_knows_the_zip_only_after_a_good_save() {
    let fake = Arc::new(Fake::default());
    let mut model = Diagnostics::new(fake.clone());
    let selection = Selection {
        files: vec![("logs".to_owned(), "system.log".to_owned())],
        description: "It froze".to_owned(),
        ..Selection::default()
    };
    assert_eq!(model.saved_path(), None);
    assert!(model.save_async("C:\\out\\diag", &selection));
    assert_eq!(model.saved_path(), None, "still being written");
    model.finish(true, "Diagnostics saved to C:\\out\\diag.zip.");
    assert_eq!(model.saved_path(), Some("C:\\out\\diag.zip"));
    assert!(model.save_async("C:\\out\\second.zip", &selection));
    model.finish(false, "Diagnostics not saved.");
    assert_eq!(
        model.saved_path(),
        None,
        "the failed one has no zip to show"
    );
    assert_eq!(selection.part_ids(), ["logs"]);
}

/// SF3 fix 3: a problem that isn't a save's (the files couldn't be listed) goes to the dialog's
/// result line, red as a failed save's is. Fails on the old code: the reason was dropped.
#[test]
fn a_listing_problem_goes_to_the_result_line() {
    let mut model = Diagnostics::new(Arc::new(Fake::default()));
    model.note_problem("The files couldn't be listed: x.");
    assert_eq!(model.message(), "The files couldn't be listed: x.");
    assert!(!model.busy());
    let events = model.take_events();
    assert!(matches!(
        &events[..],
        [Event::BusyChanged, Event::Saved { ok: false, .. }]
    ));
}

/// A quick listing that has parts (a first listing whose slow parts still wait).
fn quick_listing() -> tree::Listing {
    tree::Listing {
        parts: vec![tree::TreePart {
            id: "logs".to_owned(),
            label: "Logs".to_owned(),
            fixed: false,
            files: Vec::new(),
            open: false,
            note: None,
        }],
        pending: vec!["exports".to_owned()],
        ..tree::Listing::default()
    }
}

/// The complete listing.
fn complete_listing() -> tree::Listing {
    tree::Listing {
        pending: Vec::new(),
        ..quick_listing()
    }
}

/// What the list worker told, in order.
fn listed(first: ListJob, job: ListJob) -> (Vec<tree::Listing>, bool) {
    let told = Mutex::new(Vec::new());
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_listing(first, job, |listing| told.lock().unwrap().push(listing));
    }));
    (told.into_inner().unwrap(), outcome.is_err())
}

/// D-THREADS-S2 (01 S252): the list worker tells the quick listing at once (not a blank one),
/// then the complete one, once each. Fails to build on the old code (the worker's steps were in
/// the Qt model; no `run_listing`).
#[test]
fn the_list_worker_tells_the_quick_listing_then_the_complete_one() {
    let (told, panicked) = listed(Box::new(quick_listing), Box::new(complete_listing));
    assert!(!panicked);
    assert_eq!(told, [quick_listing(), complete_listing()]);
    let (told, _) = listed(Box::new(tree::Listing::default), Box::new(complete_listing));
    assert_eq!(
        told,
        [complete_listing()],
        "a blank quick listing isn't told"
    );
}

/// D-THREADS-S2 (01 S252; the program's rule that a worker's failure is told): a list job that
/// panics, in the quick listing or the complete one, still tells the dialog a failed listing,
/// once, with the reason, so the tree is not left waiting and Save is not dead for good; a quick
/// listing told before the panic stays told. The panic goes on to the thread owner, which logs
/// it. Fails on the old code: the worker queued each listing after its job returned, so a panic
/// told nothing.
#[test]
fn a_panic_in_the_list_job_tells_a_failure() {
    let failed =
        tree::Listing::failure("The files couldn't be listed: an internal error (see the log).");
    let (told, panicked) = listed(
        Box::new(quick_listing),
        Box::new(|| -> tree::Listing { panic!("the slow reads raised") }),
    );
    assert!(panicked, "the panic goes on to the thread owner");
    assert_eq!(told, [quick_listing(), failed.clone()]);
    let (told, panicked) = listed(
        Box::new(|| -> tree::Listing { panic!("the quick reads raised") }),
        Box::new(complete_listing),
    );
    assert!(panicked);
    assert_eq!(told, [failed], "told once, as a failure");
}

/// What the check worker told (its answers and the progress it passed on), and whether the
/// check panicked.
fn checked(job: CheckJob) -> (Vec<preview::Preview>, Vec<(u64, u64, String)>, bool) {
    let (told, progress) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_check(
            job,
            &|done, total, file| {
                progress
                    .lock()
                    .unwrap()
                    .push((done, total, file.to_owned()))
            },
            |preview| told.lock().unwrap().push(preview),
        );
    }));
    (
        told.into_inner().unwrap(),
        progress.into_inner().unwrap(),
        outcome.is_err(),
    )
}

/// D-THREADS-S2 (01 S240, S252): the check worker passes its progress on and tells the check's
/// answer once; a check that panics is told as a check that couldn't run, once, so the box's
/// spinner stops ("The privacy check couldn't run: an internal error (see the log).") and the
/// next change of selection checks again. Fails on the old code: the worker queued the answer
/// after the check returned, so a panic left the box checking for good (no `run_check`).
#[test]
fn a_panic_in_the_check_tells_a_failure() {
    let found = preview::Preview {
        lines: 2,
        ..preview::Preview::default()
    };
    let answer = found.clone();
    let (told, progress, panicked) = checked(Box::new(move |tell| {
        tell(5, 10, "logs/system.log");
        answer
    }));
    assert!(!panicked);
    assert_eq!(told, [found]);
    assert_eq!(progress, [(5, 10, "logs/system.log".to_owned())]);
    let (told, progress, panicked) = checked(Box::new(|tell| -> preview::Preview {
        tell(1, 10, "devices.json");
        panic!("the check raised")
    }));
    assert!(panicked, "the panic goes on to the thread owner");
    assert_eq!(progress.len(), 1);
    assert_eq!(told.len(), 1, "told once");
    assert_eq!(
        told[0].check_title(),
        "The privacy check couldn't run: an internal error (see the log)."
    );
}

/// D-SAVE4d (01 S253): the save worker's result reaches the model the way its hand-off gives it
/// ([`Diagnostics::finish_saved`]): the save ends, and the result line is the save's line, with
/// its check's sentence. Fails to build on the old code (the Qt model made the line itself).
#[test]
fn a_saves_result_ends_the_save_with_its_line() {
    let mut model = Diagnostics::new(Arc::new(Fake::default()));
    assert!(model.save_async("C:\\out\\diag.zip", &Selection::default()));
    model.take_events();
    let saved = Saved {
        ok: true,
        message: "Diagnostics saved to C:\\out\\diag.zip.".to_owned(),
        check: Some(preview::Preview {
            lines: 1,
            ..preview::Preview::default()
        }),
    };
    model.finish_saved(&saved);
    assert!(!model.busy());
    assert_eq!(model.message(), saved.line());
    assert_eq!(
        model.message(),
        "Diagnostics saved to C:\\out\\diag.zip. Privacy check: 1 line may hold private details."
    );
    assert_eq!(model.saved_path(), Some("C:\\out\\diag.zip"));
    assert_eq!(
        model.take_events(),
        [
            Event::BusyChanged,
            Event::Saved {
                ok: true,
                message: saved.line()
            }
        ]
    );
}
