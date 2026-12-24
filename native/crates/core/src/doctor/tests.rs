// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's owner (01 S236, 13 S139) over fake checks. Every case fails on the old code:
//! there was no doctor (`gremlin_core::doctor` did not exist).

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::*;

fn check(
    page: &'static str,
    area: &'static str,
    name: &'static str,
    result: Outcome,
) -> DoctorCheck {
    DoctorCheck {
        page,
        area,
        name,
        run: Arc::new(move |_: &Scope| {
            vec![CheckResult::new(
                area,
                name,
                result,
                format!("{name} found {}", result.word()),
                if result == Outcome::Ok { "" } else { "do this" },
                "a fake",
            )]
        }),
    }
}

/// 01 S236: each part registers its own checks; one registered again (same page and name)
/// replaces the old one, and the list comes in page order.
#[test]
fn a_check_registered_again_replaces_the_old_one_and_pages_come_in_order() {
    let doctor = Doctor::new();
    doctor.register(check("04", "profile", "Health", Outcome::Warning));
    doctor.register(check("01", "folders", "Inside", Outcome::Problem));
    doctor.register(check("01", "folders", "Inside", Outcome::Ok));
    doctor.register(check("01", "versions", "One version", Outcome::Ok));
    let report = doctor.run(None, &Scope::FULL);
    let names: Vec<(&str, Outcome)> = report
        .checks
        .iter()
        .map(|c| (c.check.as_str(), c.result))
        .collect();
    assert_eq!(
        names,
        [
            ("Inside", Outcome::Ok),
            ("One version", Outcome::Ok),
            ("Health", Outcome::Warning)
        ]
    );
    assert_eq!(
        report.counts,
        Counts {
            ok: 2,
            warning: 1,
            problem: 0
        }
    );
}

/// 01 S236: a check that panics gives one problem line "check failed" and the others still
/// run.
#[test]
fn a_panicking_check_gives_one_problem_and_the_others_still_run() {
    let doctor = Doctor::new();
    doctor.register(DoctorCheck {
        page: "01",
        area: "logs",
        name: "Errors since this start",
        run: Arc::new(|_: &Scope| -> Vec<CheckResult> { panic!("the log could not be parsed") }),
    });
    doctor.register(check("01", "versions", "One version", Outcome::Ok));
    let report = doctor.run(None, &Scope::FULL);
    assert_eq!(report.checks.len(), 2);
    let failed = &report.checks[0];
    assert_eq!(failed.result, Outcome::Problem);
    assert_eq!(failed.area, "logs");
    assert_eq!(failed.check, "Errors since this start");
    assert!(
        failed.detail.starts_with("check failed"),
        "{}",
        failed.detail
    );
    assert!(failed.detail.contains("the log could not be parsed"));
    assert_eq!(failed.fix, FAILED_FIX);
    assert_eq!(report.checks[1].result, Outcome::Ok);
    assert_eq!(report.counts.problem, 1);
}

/// 13 S139: `doctor.run {area}` runs only that area's checks; the areas are listed once each.
#[test]
fn an_area_runs_only_its_own_checks() {
    let doctor = Doctor::new();
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    doctor.register(DoctorCheck {
        page: "06",
        area: "drivers",
        name: "Services",
        run: Arc::new(move |_: &Scope| {
            counted.fetch_add(1, Ordering::SeqCst);
            Vec::<CheckResult>::new()
        }),
    });
    doctor.register(check("01", "folders", "Inside", Outcome::Ok));
    doctor.register(check("01", "folders", "Written", Outcome::Ok));
    assert_eq!(doctor.areas(), ["drivers", "folders"]);
    let report = doctor.run(Some("folders"), &Scope::FULL);
    assert_eq!(report.checks.len(), 2);
    assert!(report.checks.iter().all(|c| c.area == "folders"));
    assert_eq!(
        runs.load(Ordering::SeqCst),
        0,
        "the drivers check did not run"
    );
    assert!(doctor.run(Some("nothing"), &Scope::FULL).checks.is_empty());
}

/// 01 S236: each check is handed the scope, so a line with profile details can give counts
/// only when the profile is not included.
#[test]
fn each_check_is_handed_the_scope() {
    let doctor = Doctor::new();
    doctor.register(DoctorCheck {
        page: "04",
        area: "profile",
        name: "Health",
        run: Arc::new(|scope: &Scope| {
            let detail = if scope.profile {
                "2 bindings point at a missing vJoy device"
            } else {
                "profile: 2 problems, not included"
            };
            vec![CheckResult::new(
                "profile",
                "Health",
                Outcome::Problem,
                detail,
                "",
                "Health",
            )]
        }),
    });
    let part = Scope {
        profile: false,
        settings: true,
    };
    assert_eq!(
        doctor.run(None, &part).checks[0].detail,
        "profile: 2 problems, not included"
    );
    assert!(doctor.run(None, &Scope::FULL).checks[0]
        .detail
        .starts_with("2 bindings"));
}

/// 01 S236 (setting 31): the README block starts "Doctor:" with the counts, then each line
/// with its fix and where it was read.
#[test]
fn the_text_starts_with_the_counts_then_each_line_with_its_fix() {
    let doctor = Doctor::new();
    doctor.register(check("01", "folders", "Inside", Outcome::Problem));
    doctor.register(check("01", "versions", "One version", Outcome::Ok));
    let text = doctor.run(None, &Scope::FULL).text();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "Doctor: 1 problem, 0 warnings, 1 ok");
    assert_eq!(lines[1], "problem  Inside: Inside found problem");
    assert_eq!(lines[2], "         fix: do this");
    assert_eq!(lines[3], "         read from: a fake");
    assert_eq!(lines[4], "ok       One version: One version found ok");
    assert_eq!(lines[5], "         read from: a fake");
    assert_eq!(lines.len(), 6);
}

/// 13 S139: the answer's shape: `{checks: [{area, check, result, detail, fix, source}],
/// counts: {ok, warning, problem}}` with the results in lower case.
#[test]
fn the_answer_names_each_field_and_result_in_lower_case() {
    let report = Report::new(vec![CheckResult::new(
        "copies",
        "Other copies",
        Outcome::Warning,
        "Another copy is running.",
        "Close it.",
        "the process list",
    )]);
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "checks": [{
                "area": "copies", "check": "Other copies", "result": "warning",
                "detail": "Another copy is running.", "fix": "Close it.",
                "source": "the process list"
            }],
            "counts": {"ok": 0, "warning": 1, "problem": 0}
        })
    );
}

/// The program has one doctor.
#[test]
fn the_program_has_one_doctor() {
    assert!(std::ptr::eq(global(), global()));
}

/// 01 S236: the report shows the last-run line under its check name "Last run", not under the
/// area id "previous-run" (the id itself stays in the answer). Fails on the old code: the line
/// read `previous-run · Last run: ...`.
#[test]
fn the_text_shows_the_last_run_check_by_its_name_not_its_id() {
    let doctor = Doctor::new();
    doctor.register(check("01", "previous-run", "Last run", Outcome::Ok));
    let report = doctor.run(None, &Scope::FULL);
    assert_eq!(report.checks[0].area, "previous-run");
    let text = report.text();
    assert!(text.contains("ok       Last run: "), "{text}");
    assert!(!text.contains("previous-run"), "{text}");
}

/// 01 S236 (A-DC-3): no line shows an area id; every line shows its check's name (the id stays
/// in the answer). Fails on the old code: the line read
/// `log-when-not-responding · Log When Not Responding: ...`.
#[test]
fn the_report_line_shows_the_check_name_not_the_area_id() {
    let doctor = Doctor::new();
    doctor.register(check(
        "01",
        "log-when-not-responding",
        "Log When Not Responding",
        Outcome::Warning,
    ));
    let report = doctor.run(None, &Scope::FULL);
    assert_eq!(report.checks[0].area, "log-when-not-responding");
    let text = report.text();
    assert!(
        text.contains("warning  Log When Not Responding: "),
        "{text}"
    );
    assert!(!text.contains("log-when-not-responding"), "{text}");
}
