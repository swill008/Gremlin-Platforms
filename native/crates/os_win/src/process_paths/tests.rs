// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/process_paths_expected.json` (made by today's
//! Python, `make_process_paths_expected.py`) plus the seam's own checks. Nothing here opens a
//! process other than the read-only list check at the end.

use std::collections::HashSet;

use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/process_paths_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn strs(v: &Value) -> Vec<&str> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

/// ISO text (`2026-01-01T08:30:00.250000`) as a [`LocalTime`].
fn time_of(v: &Value) -> Option<LocalTime> {
    let t = v.as_str()?;
    let (date, clock) = t.split_once('T')?;
    let d: Vec<&str> = date.split('-').collect();
    let (hms, frac) = clock.split_once('.').unwrap_or((clock, "0"));
    let c: Vec<&str> = hms.split(':').collect();
    let micro = format!("{frac:0<6}");
    Some(LocalTime {
        year: d[0].parse().ok()?,
        month: d[1].parse().ok()?,
        day: d[2].parse().ok()?,
        hour: c[0].parse().ok()?,
        minute: c[1].parse().ok()?,
        second: c[2].parse().ok()?,
        microsecond: micro.parse().ok()?,
    })
}

fn iso(t: LocalTime) -> String {
    let base = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    );
    if t.microsecond == 0 {
        base
    } else {
        format!("{base}.{:06}", t.microsecond)
    }
}

#[test]
fn path_keys_and_names_match_python() {
    let g = golden();
    let rows = g["key"].as_array().expect("key rows");
    assert!(rows.len() > 30);
    for row in rows {
        assert_eq!(key(s(&row[0])), s(&row[1]), "key of {:?}", row[0]);
        assert_eq!(name(s(&row[0])), s(&row[2]), "name of {:?}", row[0]);
    }
}

#[test]
fn game_path_problems_match_python() {
    let g = golden();
    let cases = g["game_path_problems"].as_array().expect("cases");
    assert_eq!(cases.len(), 16);
    for case in cases {
        let games: Vec<&str> = case["games"]
            .as_array()
            .expect("games")
            .iter()
            .map(|row| row.get("path").map_or("", s))
            .collect();
        let images = strs(&case["images"]);
        let want: Vec<&str> = strs(&case["result"]);
        assert_eq!(game_path_problems(&games, &images), want, "{case}");
    }
}

#[test]
fn tester_checks_match_python() {
    let g = golden();
    let cases = g["tester"].as_array().expect("cases");
    assert_eq!(cases.len(), 32);
    for case in cases {
        let apps = strs(&case["apps"]);
        let current = s(&case["current"]);
        assert_eq!(old_tester_entry(&apps, current), s(&case["old"]), "{case}");
        assert_eq!(
            tester_path_problem(&apps, current),
            s(&case["problem"]),
            "{case}"
        );
    }
}

#[test]
fn started_before_matches_python() {
    let g = golden();
    let cases = g["started_before"].as_array().expect("cases");
    assert_eq!(cases.len(), 24);
    for case in cases {
        let programs: Vec<Program> = case["programs"]
            .as_array()
            .expect("programs")
            .iter()
            .map(|p| (s(&p[0]).to_owned(), time_of(&p[1])))
            .collect();
        let got: Vec<(String, String)> =
            started_before(&programs, &strs(&case["listed"]), time_of(&case["when"]))
                .into_iter()
                .map(|(p, t)| (p, iso(t)))
                .collect();
        let want: Vec<(String, String)> = case["result"]
            .as_array()
            .expect("result")
            .iter()
            .map(|r| (s(&r[0]).to_owned(), s(&r[1]).to_owned()))
            .collect();
        assert_eq!(got, want, "{case}");
    }
}

#[test]
fn stale_text_matches_python() {
    let g = golden();
    let cases = g["stale_text"].as_array().expect("cases");
    assert_eq!(cases.len(), 10);
    for case in cases {
        let got = stale_text(
            s(&case["path"]),
            time_of(&case["start"]).expect("start"),
            time_of(&case["change"]).expect("change"),
        );
        assert_eq!(got, s(&case["text"]), "{case}");
    }
}

#[test]
fn filetime_conversion_matches_python_in_a_fixed_zone() {
    // The golden was made with TZ=XYZ-5 (UTC+5, no daylight saving).
    let plus_five = |_unix: i64| Some(5 * 3600);
    let g = golden();
    for row in g["filetime"].as_array().expect("rows") {
        let ticks = row[0].as_i64().expect("ticks");
        let got = filetime_to_local(ticks, &plus_five).map(iso);
        match row[1].as_str() {
            // Python raises here (before 1970, after the year 3000); this is "unknown".
            Some(text) if text.starts_with("error:") => assert_eq!(got, None, "{ticks}"),
            other => assert_eq!(got.as_deref(), other, "{ticks}"),
        }
    }
}

struct FakeProcesses(Vec<(String, Program)>);

impl ProcessSource for FakeProcesses {
    fn processes(&self, wanted: Option<&HashSet<String>>) -> Vec<Program> {
        self.0
            .iter()
            .filter(|(exe, _)| is_wanted(exe, wanted))
            .map(|(_, program)| program.clone())
            .collect()
    }
}

#[test]
fn the_name_filter_asks_for_the_wanted_exe_names_only() {
    let at = Some(LocalTime {
        year: 2026,
        month: 1,
        day: 1,
        hour: 9,
        minute: 0,
        second: 0,
        microsecond: 0,
    });
    let source = FakeProcesses(vec![
        ("Sim.EXE".into(), (r"C:\Games\Sim.exe".into(), at)),
        ("other.exe".into(), (r"C:\x\other.exe".into(), None)),
    ]);
    // Names compare as Python's `_name`: base name, case-folded.
    let got = running_programs(&source, Some(&[r"D:\any\sim.exe", ""]));
    assert_eq!(got, vec![(r"C:\Games\Sim.exe".to_owned(), at)]);
    // An empty list asks for nothing (Python returns [] without a walk).
    assert!(running_programs(&source, Some(&[])).is_empty());
    assert!(running_programs(&source, Some(&[""])).is_empty());
    assert_eq!(running_images(&source).len(), 2);
}

#[test]
fn the_real_list_holds_this_test_program_with_a_start_time() {
    let me = std::env::current_exe().expect("exe");
    let exe_name = me
        .file_name()
        .expect("file name")
        .to_string_lossy()
        .into_owned();
    let found = running_programs(&WinProcesses, Some(&[exe_name.as_str()]));
    let mine: Vec<&Program> = found
        .iter()
        .filter(|(path, _)| key(path) == key(&me.display().to_string()))
        .collect();
    assert!(!mine.is_empty(), "{found:?}");
    assert!(mine.iter().all(|(_, start)| start.is_some()));
}
