// SPDX-License-Identifier: GPL-3.0-only

//! `doctor.run` (13 S139) over a doctor with fake checks. Every case fails on the old code:
//! the call was not registered (`unknown_call`).

use gremlin_core::clock::SystemClock;
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome};
use serde_json::json;

use super::*;

fn fake(area: &'static str, name: &'static str, result: Outcome) -> DoctorCheck {
    DoctorCheck {
        page: "01",
        area,
        name,
        run: Arc::new(move |_: &Scope| {
            vec![CheckResult::new(area, name, result, "found", "", "a fake")]
        }),
    }
}

/// The API with `doctor.run` over a doctor of its own (kept for the test run).
fn api() -> Arc<ControlApi> {
    let doctor: &'static Doctor = Box::leak(Box::new(Doctor::new()));
    doctor.register(fake("folders", "Inside", Outcome::Problem));
    doctor.register(fake("versions", "One version", Outcome::Ok));
    doctor.register(fake("logs", "Errors", Outcome::Warning));
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, doctor);
    api
}

/// 13 S139: `doctor.run` answers the registered checks, each with ok, warning or problem, and
/// the counts; it only reads.
#[test]
fn doctor_run_answers_the_registered_checks_with_counts() {
    let api = api();
    assert!(api.is_read("doctor.run"));
    let got = api.dispatch("doctor.run", None);
    let result = &got["result"];
    assert_eq!(
        result["counts"],
        json!({"ok": 1, "warning": 1, "problem": 1})
    );
    let checks = result["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 3);
    assert_eq!(
        checks[0],
        json!({
            "area": "folders", "check": "Inside", "result": "problem",
            "detail": "found", "fix": "", "source": "a fake"
        })
    );
    let results: Vec<&str> = checks
        .iter()
        .map(|c| c["result"].as_str().unwrap())
        .collect();
    assert_eq!(results, ["problem", "ok", "warning"]);
}

/// 13 S139: `area` picks one area's checks; an unknown area is `not_found` naming the areas.
#[test]
fn an_area_picks_its_checks_and_an_unknown_one_is_not_found() {
    let api = api();
    let got = api.dispatch("doctor.run", Some(&json!({"area": "logs"})));
    let checks = got["result"]["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["area"], "logs");
    assert_eq!(
        got["result"]["counts"],
        json!({"ok": 0, "warning": 1, "problem": 0})
    );

    let got = api.dispatch("doctor.run", Some(&json!({"area": "nothing"})));
    assert_eq!(got["code"], "not_found");
    let text = got["error"].as_str().unwrap();
    assert!(text.contains("folders, logs, versions"), "{text}");
}
