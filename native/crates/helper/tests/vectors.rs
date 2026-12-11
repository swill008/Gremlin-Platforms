// SPDX-License-Identifier: GPL-3.0-only

//! The helper against the answers of today's Python code
//! (`test/golden_files/helper_vectors.json`): the request checks, the answer to each
//! request, the driver jobs (commands issued and results) and the parsers.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use std::collections::HashMap;
use std::path::Path;

use gremlin_helper::drivers::{
    self, check_bundled, check_download, signer_output, subject_cn, DriverInfo, FileChecks,
    JobResult, MemoryRegistry, Signer, VJoyDevice,
};
use gremlin_helper::jobs::{self, run_job, JobEnv, VJoyRun};
use gremlin_helper::protocol::{check_request, valid_device_id, valid_enable_id};
use gremlin_helper::runner::fakes::{FakeCommands, FakeDevices};
use gremlin_helper::serve::handle;
use serde_json::{json, Value};

use common::{temp_dir, vectors};

fn device_from(v: &Value) -> VJoyDevice {
    let axes: Vec<String> = v["axes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().to_owned())
        .collect();
    VJoyDevice::new(
        v["id"].as_i64().unwrap(),
        &axes,
        v["buttons"].as_i64().unwrap(),
        v["hats"].as_i64().unwrap(),
    )
}

#[test]
fn id_checks_match_python() {
    for case in vectors()["protocol"]["valid"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        assert_eq!(valid_device_id(id), case["device"], "device {id:?}");
        assert_eq!(valid_enable_id(id), case["enable"], "enable {id:?}");
    }
}

#[test]
fn check_request_matches_python() {
    let all = vectors();
    for case in all["protocol"]["check"].as_array().unwrap() {
        let req = case["request"].as_object().unwrap();
        let journal = case["journal"].as_object().unwrap();
        let got = check_request(req, journal);
        let allowed: Vec<&str> = case["allowed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(got.allowed, allowed, "{req:?}");
        let refused: Vec<(String, String)> = case["refused"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_owned(),
                    p[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(got.refused, refused, "{req:?}");
    }
}

#[test]
fn answers_to_requests_match_python() {
    let dir = temp_dir("handle");
    let journal_path = dir.join("devices.json");
    for case in vectors()["handle"].as_array().unwrap() {
        let _ = std::fs::remove_file(&journal_path);
        if !case["journal"].is_null() {
            std::fs::write(&journal_path, case["journal"].to_string()).unwrap();
        }
        let devices = FakeDevices::default();
        for (id, answer) in case["answers"].as_object().unwrap() {
            devices.answer(id, answer.as_str().unwrap());
        }
        let req = case["request"].as_object();
        let got = handle(req, &journal_path, &devices);
        assert_eq!(
            serde_json::to_string(&got).unwrap(),
            serde_json::to_string(&case["response"]).unwrap(),
            "{:?}",
            case["request"]
        );
        let calls: Vec<(String, String)> = case["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c[0].as_str().unwrap().to_owned(),
                    c[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(devices.calls(), calls, "{:?}", case["request"]);
    }
}

/// Refuses every file named in `bad` with the given reason.
struct FakeChecks(HashMap<String, String>);

impl FileChecks for FakeChecks {
    fn bundled(&self, path: &str, _: &DriverInfo) -> String {
        self.0.get(path).cloned().unwrap_or_default()
    }
    fn download(&self, path: &str, _: &DriverInfo) -> String {
        self.0.get(path).cloned().unwrap_or_default()
    }
}

fn registry_of(spec: &Value) -> MemoryRegistry {
    let mut reg = MemoryRegistry::default();
    for (path, names) in spec.as_object().unwrap() {
        for (name, value) in names.as_object().unwrap() {
            reg.set(path, name, value.as_str().unwrap());
        }
    }
    reg
}

fn result_json(r: &JobResult) -> Value {
    json!({
        "state": r.state,
        "message": r.message,
        "restart": r.restart,
        "used": r.used,
        "lost": r.lost.iter().map(|d| json!({"id": d.id, "axes": d.axes, "buttons": d.buttons, "hats": d.hats})).collect::<Vec<_>>(),
        "added": r.added,
    })
}

fn push_answers(fake: &FakeCommands, answers: &Value) {
    for a in answers.as_array().unwrap() {
        fake.push(Ok((
            a[0].as_i64().unwrap(),
            a[1].as_str().unwrap().to_owned(),
        )));
    }
}

#[test]
fn driver_jobs_match_python() {
    for case in vectors()["jobs"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let dir = temp_dir("jobs");
        let job_file = dir.join("jobs.json");
        std::fs::write(
            &job_file,
            json!({"version": 1, "jobs": case["jobs"]}).to_string(),
        )
        .unwrap();
        let parsed = drivers::read_jobs(&job_file).unwrap();
        let fake = FakeCommands::default();
        push_answers(&fake, &case["answers"]);
        let bad: HashMap<String, String> = case["bad_files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        let checks = FakeChecks(bad);
        let registry = registry_of(&case["registry"]);
        let env = JobEnv {
            commands: &fake,
            checks: &checks,
            registry: &registry,
            log_dir: Some(r"C:\logs".into()),
            data_dir: dir.clone(),
            program_files: r"C:\PF".to_owned(),
            system_root: r"C:\WIN".to_owned(),
        };
        let mut run = VJoyRun::new(&parsed);
        let results: Vec<Value> = parsed
            .iter()
            .enumerate()
            .map(|(i, job)| result_json(&run_job(job, &env, Some(i), &mut run)))
            .collect();
        assert_eq!(Value::Array(results), case["results"], "{name}: results");
        let expected: Vec<String> = case["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                c.as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p.as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        assert_eq!(fake.commands(), expected, "{name}: commands");
        let lost_path = dir.join(drivers::LOST_FILE);
        let lost_file: Value = std::fs::read_to_string(&lost_path)
            .ok()
            .map_or(Value::Null, |t| serde_json::from_str(&t).unwrap());
        let expected_lost = &case["lost_file"];
        assert_eq!(
            lost_file["devices"]
                .as_array()
                .map(|d| d.iter().map(device_from).collect::<Vec<_>>()),
            expected_lost["devices"]
                .as_array()
                .map(|d| d.iter().map(device_from).collect::<Vec<_>>()),
            "{name}: lost file"
        );
    }
}

#[test]
fn a_whole_run_writes_the_results_file_at_each_step() {
    let all = vectors();
    let case = all["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "update vjoy then set up: the check waits")
        .unwrap();
    let dir = temp_dir("run");
    let job_file = dir.join("jobs.json");
    let results_file = dir.join("results.json");
    std::fs::write(
        &job_file,
        json!({"version": 1, "jobs": case["jobs"]}).to_string(),
    )
    .unwrap();
    let fake = FakeCommands::default();
    push_answers(&fake, &case["answers"]);
    let checks = FakeChecks(HashMap::new());
    let registry = MemoryRegistry::default();
    let env = JobEnv {
        commands: &fake,
        checks: &checks,
        registry: &registry,
        log_dir: Some(r"C:\logs".into()),
        data_dir: dir.clone(),
        program_files: r"C:\PF".to_owned(),
        system_root: r"C:\WIN".to_owned(),
    };
    assert_eq!(jobs::run_jobs(&job_file, &results_file, &env), 0);
    let (results, finished) = drivers::read_results(&results_file);
    assert!(finished);
    let got: Vec<Value> = results.iter().map(result_json).collect();
    assert_eq!(Value::Array(got), case["results"]);
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(&results_file).unwrap()).unwrap();
    assert_eq!(raw["version"], 1);
    assert_eq!(raw["finished"], true);

    // A bad job file is exit 2 and writes no results.
    let bad = dir.join("bad.json");
    std::fs::write(&bad, "{").unwrap();
    let no_results = dir.join("none.json");
    assert_eq!(jobs::run_jobs(&bad, &no_results, &env), 2);
    assert!(!no_results.exists());
    assert_eq!(
        jobs::run_jobs(&dir.join("missing.json"), &no_results, &env),
        2
    );
}

#[test]
fn job_file_validation_matches_python() {
    let dir = temp_dir("jobfiles");
    for case in vectors()["job_files"].as_array().unwrap() {
        let path = dir.join("f.json");
        std::fs::write(&path, case["text"].as_str().unwrap()).unwrap();
        assert_eq!(
            drivers::read_jobs(&path).is_ok(),
            case["ok"].as_bool().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn parsers_match_python() {
    let all = vectors();
    let p = &all["parse"];
    for (i, text) in p["texts"].as_array().unwrap().iter().enumerate() {
        let text = text.as_str().unwrap();
        let reports: Vec<VJoyDevice> = p["reports"][i]
            .as_array()
            .unwrap()
            .iter()
            .map(device_from)
            .collect();
        assert_eq!(jobs::parse_report(text), reports, "report {i}");
        let status: Vec<(i64, String)> = p["status"][i]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (s[0].as_i64().unwrap(), s[1].as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(jobs::parse_status(text), status, "status {i}");
        let list: Vec<i64> = p["status_list"][i]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert_eq!(jobs::parse_status_list(text), list, "status list {i}");
    }
    for pair in p["describe"].as_array().unwrap() {
        assert_eq!(
            jobs::describe_device(&device_from(&pair[1])),
            pair[0].as_str().unwrap()
        );
    }
}

#[test]
fn signer_texts_match_python() {
    let all = vectors();
    for pair in all["signer"]["subjects"].as_array().unwrap() {
        assert_eq!(
            subject_cn(pair[0].as_str().unwrap()),
            pair[1].as_str().unwrap()
        );
    }
    for pair in all["signer"]["outputs"].as_array().unwrap() {
        let (valid, subject) = signer_output(pair[0].as_str().unwrap().as_bytes());
        assert_eq!(
            (valid, subject.as_str()),
            (pair[1][0].as_bool().unwrap(), pair[1][1].as_str().unwrap())
        );
    }
}

struct FixedSigner(bool, &'static str);

impl Signer for FixedSigner {
    fn sign(&self, _: &str) -> (bool, String) {
        (self.0, self.1.to_owned())
    }
}

#[test]
fn file_checks() {
    let dir = temp_dir("checks");
    let file = dir.join("setup.exe");
    std::fs::write(&file, b"abc").unwrap();
    let path = file.to_str().unwrap();
    let mut info = drivers::driver("vjoy").unwrap().clone();
    // SHA-256 of "abc".
    info.sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(check_bundled(path, &info), "");
    info.sha256 = "00";
    assert_eq!(
        check_bundled(path, &info),
        "bundled vJoy file fingerprint (SHA-256) does not match"
    );
    info.sha256 = "";
    assert_eq!(
        check_bundled(path, &info),
        "no SHA-256 is known for the bundled vJoy"
    );
    let missing = dir.join("no.exe");
    let info = drivers::driver("hidhide").unwrap();
    assert!(check_bundled(missing.to_str().unwrap(), info)
        .starts_with("bundled HidHide file not found: "));
    assert_eq!(
        check_download(
            path,
            info,
            &FixedSigner(true, "CN=Nefarius Software Solutions e.U., O=x")
        ),
        ""
    );
    assert_eq!(
        check_download(path, info, &FixedSigner(false, "")),
        "downloaded HidHide has no valid digital signature"
    );
    assert_eq!(
        check_download(path, info, &FixedSigner(true, "CN=Someone Else")),
        "downloaded HidHide is signed by Someone Else, not Nefarius Software Solutions"
    );
    assert_eq!(
        check_download(path, info, &FixedSigner(true, "")),
        "downloaded HidHide is signed by unknown, not Nefarius Software Solutions"
    );
    assert!(
        check_download(missing.to_str().unwrap(), info, &FixedSigner(true, ""))
            .starts_with("downloaded HidHide file not found")
    );
}

#[test]
fn lost_file_operations() {
    let dir = temp_dir("lost");
    let path = dir.join(drivers::LOST_FILE);
    let a = VJoyDevice::full(1);
    let b = VJoyDevice::new(2, &["x".to_owned()], 8, 0);
    assert!(drivers::read_lost(&path).is_empty());
    drivers::write_lost(&path, std::slice::from_ref(&b)).unwrap();
    drivers::write_lost(&path, std::slice::from_ref(&a)).unwrap();
    assert_eq!(drivers::read_lost(&path), vec![a.clone(), b.clone()]);
    // A present device with the same layout is forgotten; a different layout stays.
    drivers::prune_lost(
        &path,
        &[a.clone(), VJoyDevice::new(2, &["y".to_owned()], 8, 0)],
    )
    .unwrap();
    assert_eq!(drivers::read_lost(&path), vec![b.clone()]);
    drivers::clear_lost(&path, &[2]).unwrap();
    assert!(!Path::new(&path).exists());
    let (lost, added) =
        drivers::compare_devices(&[a.clone(), b.clone()], &[a, VJoyDevice::full(5)]);
    assert_eq!((lost, added), (vec![b], vec![5]));
}

#[test]
fn results_file_round_trip() {
    let dir = temp_dir("results");
    let path = dir.join("r.json");
    let mut done = JobResult::new("done", "ok \u{e9}", true, "bundled");
    done.lost = vec![VJoyDevice::full(3)];
    done.added = vec![4];
    drivers::write_results(
        &path,
        &[JobResult::state_only("waiting"), done.clone()],
        false,
    )
    .unwrap();
    let (back, finished) = drivers::read_results(&path);
    assert!(!finished);
    assert_eq!(back, vec![JobResult::state_only("waiting"), done]);
    assert_eq!(
        drivers::read_results(&dir.join("none.json")),
        (Vec::new(), false)
    );
}
