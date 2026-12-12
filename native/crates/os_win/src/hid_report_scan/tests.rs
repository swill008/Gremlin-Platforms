// SPDX-License-Identifier: GPL-3.0-only

//! Golden and logic tests for the devices check. Windows is faked: no test opens a HID
//! device, and the real `Win32Hid` is checked to refuse. The golden file is made by today's
//! Python (`test/golden_files/make_ssm_scan_expected.py`); Python's scripted clock carries
//! float noise that this crate's nanosecond clock does not, so time-driven cases compare
//! the result, the lifecycle calls and the trace with tolerances, and the cases with no
//! time in them compare every call.

use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::sync::Event;
use gremlin_core::threads::TimerHandle;
use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/ssm_scan.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("ssm_scan.json"))
        .expect("valid JSON")
}

/// A clock only `sleep` and the fake's `wait` move.
struct FakeClock {
    t: Mutex<f64>,
    sleeps: Mutex<Vec<f64>>,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            t: Mutex::new(100.0),
            sleeps: Mutex::new(Vec::new()),
        }
    }
    fn at(&self) -> f64 {
        *self.t.lock().unwrap()
    }
    fn advance(&self, seconds: f64) {
        *self.t.lock().unwrap() += seconds;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> std::time::SystemTime {
        std::time::UNIX_EPOCH
    }
    fn monotonic(&self) -> Duration {
        Duration::from_secs_f64(self.at())
    }
    fn sleep(&self, duration: Duration) {
        self.sleeps.lock().unwrap().push(duration.as_secs_f64());
        self.advance(duration.as_secs_f64());
    }
    fn wait_timeout(&self, _: &Event, _: Duration) -> bool {
        false
    }
    fn call_after(&self, name: &str, _: Duration, f: gremlin_core::clock::TimerFn) -> TimerHandle {
        // Never used by the scan: a real timer, cancelled at once.
        let handle =
            gremlin_core::clock::SystemClock.call_after(name, Duration::from_secs(3600), f);
        handle.cancel();
        handle
    }
}

struct Dev {
    path: String,
    rate: f64,
    info: Option<(u16, u16, u16)>,
    product: String,
    openable: bool,
    fail_after: Option<u64>,
    delivered: RefCell<u64>,
}

struct FakeHid<'a> {
    devices: Vec<Dev>,
    clock: &'a FakeClock,
    start: f64,
    raise_read: bool,
    calls: RefCell<Vec<String>>,
    waits: RefCell<Vec<u32>>,
}

struct FakeOp(usize);

impl<'a> FakeHid<'a> {
    fn from_case(case: &Value, clock: &'a FakeClock) -> Self {
        let devices = case["devices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                let info = match d.get("info") {
                    None => Some((1, 4, 9)),
                    Some(Value::Null) => None,
                    Some(i) => Some((
                        i[0].as_u64().unwrap() as u16,
                        i[1].as_u64().unwrap() as u16,
                        i[2].as_u64().unwrap() as u16,
                    )),
                };
                Dev {
                    path: d["path"].as_str().unwrap().to_owned(),
                    rate: d["rate"].as_f64().unwrap(),
                    info,
                    product: d
                        .get("product")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    openable: d.get("openable").and_then(Value::as_bool).unwrap_or(true),
                    fail_after: d.get("fail_after").and_then(Value::as_u64),
                    delivered: RefCell::new(0),
                }
            })
            .collect();
        Self {
            devices,
            clock,
            start: clock.at(),
            raise_read: case["raise_in"].as_str() == Some("read"),
            calls: RefCell::new(Vec::new()),
            waits: RefCell::new(Vec::new()),
        }
    }

    fn state(&self, op: &FakeOp) -> Result<ReadState, HidError> {
        let dev = &self.devices[op.0];
        if self.raise_read {
            return Err(HidError::os_message("boom"));
        }
        let mut delivered = dev.delivered.borrow_mut();
        if dev.fail_after.is_some_and(|n| *delivered >= n) {
            return Ok(ReadState::Error);
        }
        let ready = (dev.rate * (self.clock.at() - self.start)) as u64;
        if *delivered < ready {
            *delivered += 1;
            return Ok(ReadState::Done);
        }
        Ok(ReadState::Pending)
    }

    fn note(&self, text: String) {
        self.calls.borrow_mut().push(text);
    }
}

impl HidApi for FakeHid<'_> {
    type Handle = usize;
    type Op = FakeOp;

    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        self.note("interfaces".to_owned());
        Ok(self
            .devices
            .iter()
            .map(|d| {
                (
                    d.path.clone(),
                    format!("HID\\{}", d.path),
                    format!("desc {}", d.path),
                )
            })
            .collect())
    }
    fn open(&self, path: &str) -> Option<usize> {
        self.note(format!("open {path}"));
        let i = self.devices.iter().position(|d| d.path == path)?;
        self.devices[i].openable.then_some(i)
    }
    fn info(&self, handle: &usize) -> Option<(u16, u16, u16)> {
        self.note(format!("info {}", self.devices[*handle].path));
        self.devices[*handle].info
    }
    fn product(&self, handle: &usize) -> String {
        self.note(format!("product {}", self.devices[*handle].path));
        self.devices[*handle].product.clone()
    }
    fn new_read(&self, handle: &usize, length: u16) -> Result<FakeOp, HidError> {
        self.note(format!("new_read {} {length}", self.devices[*handle].path));
        Ok(FakeOp(*handle))
    }
    fn submit(&self, op: &mut FakeOp) -> Result<ReadState, HidError> {
        self.note(format!("submit {}", self.devices[op.0].path));
        self.state(op)
    }
    fn check(&self, op: &mut FakeOp) -> Result<ReadState, HidError> {
        self.note(format!("check {}", self.devices[op.0].path));
        self.state(op)
    }
    fn wait(&self, ops: &[&FakeOp], timeout_ms: u32) {
        self.note(format!("wait {}", ops.len()));
        assert!((1..=50).contains(&timeout_ms), "bounded wait");
        self.waits.borrow_mut().push(timeout_ms);
        self.clock.advance(f64::from(timeout_ms) / 1000.0);
    }
    fn cancel(&self, op: &mut FakeOp) {
        self.note(format!("cancel {}", self.devices[op.0].path));
    }
    fn free(&self, op: FakeOp) {
        self.note(format!("free {}", self.devices[op.0].path));
    }
    fn close(&self, handle: usize) {
        self.note(format!("close {}", self.devices[handle].path));
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// "12.4 reports/s" -> "N reports/s": the counts carry the clock's float noise.
fn without_rates(line: &str) -> String {
    match line.find(" reports/s") {
        Some(end) => {
            let head = &line[..end];
            let start = head.rfind(' ').map_or(0, |i| i + 1);
            format!("{}N{}", &line[..start], &line[end..])
        }
        None => line.to_owned(),
    }
}

fn only_lifecycle(calls: &[String]) -> Vec<String> {
    calls
        .iter()
        .filter(|c| {
            [
                "interfaces",
                "open ",
                "info ",
                "product ",
                "new_read ",
                "cancel ",
                "free ",
                "close ",
            ]
            .iter()
            .any(|p| c.starts_with(p))
        })
        .cloned()
        .collect()
}

#[test]
fn scan_matches_python() {
    let exact = ["stops_at_once", "raises", "zero_seconds", "no_devices"];
    for case in golden()["scan"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let clock = FakeClock::new();
        let api = FakeHid::from_case(case, &clock);
        let lines = RefCell::new(Vec::new());
        let trace = |t: &str| lines.borrow_mut().push(t.to_owned());
        let stop_at = case["stop_at"].as_f64();
        let stop = || stop_at.is_some_and(|s| clock.at() >= s);
        let result = scan(
            &api,
            case["seconds"].as_f64().unwrap(),
            &stop,
            &clock,
            &trace,
        );
        match (&result, case["error"].as_str()) {
            (Err(e), Some(want)) => assert_eq!(e.to_string(), want, "{name}"),
            (Ok(_), None) => {}
            (got, want) => panic!("{name}: got {got:?}, python error {want:?}"),
        }
        let rates = result.unwrap_or_default();
        let want_rates = case["rates"].as_array().unwrap();
        assert_eq!(rates.len(), want_rates.len(), "{name}: how many");
        for (got, want) in rates.iter().zip(want_rates) {
            assert_eq!(got.name, want[0].as_str().unwrap(), "{name}");
            assert_eq!(got.instance_id, want[1].as_str().unwrap(), "{name}");
            assert_eq!(
                u64::from(got.usage_page),
                want[2].as_u64().unwrap(),
                "{name}"
            );
            assert_eq!(u64::from(got.usage), want[3].as_u64().unwrap(), "{name}");
            let diff = (got.reports_per_s - want[4].as_f64().unwrap()).abs();
            assert!(
                diff <= 0.6_f64.max(got.reports_per_s * 0.01),
                "{name}: rate {} vs {}",
                got.reports_per_s,
                want[4]
            );
        }
        let end = clock.at() - 100.0;
        assert!(
            (end - case["end"].as_f64().unwrap()).abs() <= 0.06,
            "{name}: end {end}"
        );
        let calls = api.calls.borrow().clone();
        let python_calls = strings(&case["calls"]);
        if exact.contains(&name) {
            let python_waits: Vec<u32> = case["waits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_u64().unwrap() as u32)
                .collect();
            assert_eq!(calls, python_calls, "{name}: every call");
            assert_eq!(*api.waits.borrow(), python_waits, "{name}: waits");
        } else {
            assert_eq!(
                only_lifecycle(&calls),
                only_lifecycle(&python_calls),
                "{name}: opens and closes"
            );
        }
        let got_trace: Vec<String> = lines.borrow().iter().map(|l| without_rates(l)).collect();
        let want_trace: Vec<String> = strings(&case["trace"])
            .iter()
            .map(|l| without_rates(l))
            .collect();
        assert_eq!(got_trace, want_trace, "{name}: trace");
    }
}

#[test]
fn scan_logs_a_failure_like_python() {
    let case = golden()["scan"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "raises")
        .unwrap()
        .clone();
    assert_eq!(
        strings(&case["log"]),
        ["WARNING: Screen Saver Mode: Refresh Devices failed: OSError('boom')"]
    );
}

#[test]
fn scan_has_one_bounded_wait_per_round() {
    let clock = FakeClock::new();
    let case: Value = serde_json::json!({
        "devices": [{"path": "pad", "rate": 10.0}],
        "raise_in": null,
    });
    let api = FakeHid::from_case(&case, &clock);
    let rates = scan(&api, 1.0, &|| false, &clock, &|_| {}).unwrap();
    assert_eq!(rates.len(), 1);
    assert!(api.waits.borrow().iter().all(|w| *w <= 50));
    let calls = api.calls.borrow();
    let tail: Vec<&str> = calls.iter().rev().take(3).map(String::as_str).collect();
    assert_eq!(tail, ["close pad", "free pad", "cancel pad"]);
}

#[test]
fn present_and_device_name_open_only_for_the_name() {
    let clock = FakeClock::new();
    let case: Value = serde_json::json!({
        "devices": [
            {"path": "pad", "rate": 0.0, "product": "Pad Pro"},
            {"path": "nameless", "rate": 0.0},
            {"path": "kbd", "rate": 0.0, "openable": false},
        ],
        "raise_in": null,
    });
    let api = FakeHid::from_case(&case, &clock);
    let here = present(&api).unwrap();
    assert_eq!(here.len(), 3);
    assert_eq!(*api.calls.borrow(), ["interfaces"]);
    assert_eq!(device_name(&here[0], &api), "Pad Pro");
    assert_eq!(device_name(&here[1], &api), "desc nameless");
    assert_eq!(device_name(&here[2], &api), "");
    let bare = PresentDevice {
        instance_id: "HID\\x".to_owned(),
        ..PresentDevice::default()
    };
    assert_eq!(device_name(&bare, &api), "");
}

#[test]
fn format_g_is_python_g() {
    for (value, text) in [
        (4.0, "4"),
        (0.2, "0.2"),
        (0.01, "0.01"),
        (2.5, "2.5"),
        (0.0, "0"),
        (123456.0, "123456"),
        (1234567.0, "1.23457e+06"),
        (0.0001, "0.0001"),
        (0.00001, "1e-05"),
        (4.123456789, "4.12346"),
        (100.0, "100"),
    ] {
        assert_eq!(format_g(value), text, "{value}");
    }
}

#[test]
fn the_real_api_refuses_under_a_test() {
    let error = Win32Hid::new().unwrap_err();
    assert!(error
        .to_string()
        .contains("tests never read the real HID devices"));
    let clock = FakeClock::new();
    let lines = RefCell::new(Vec::new());
    let trace = |t: &str| lines.borrow_mut().push(t.to_owned());
    assert!(scan_real(1.0, &|| false, &clock, &trace).is_err());
    assert_eq!(lines.borrow().len(), 1);
    assert!(lines.borrow()[0].starts_with("Refresh Devices: failed ("));
    // Even a hand-made one opens nothing.
    let made = Win32Hid { _private: () };
    assert!(made.interfaces().is_err());
    assert!(made.open("\\\\?\\hid#vid_1234").is_none());
}

#[test]
fn error_repr_is_pythons() {
    // Made with Python 3.13: repr(OSError(5, "it's")) and the others.
    assert_eq!(
        HidError::os(5, "CreateEventW failed").repr(),
        "OSError(5, 'CreateEventW failed')"
    );
    assert_eq!(HidError::os(5, "it's").repr(), "OSError(5, \"it's\")");
    assert_eq!(HidError::os_message("boom").repr(), "OSError('boom')");
    assert_eq!(
        HidError::runtime("tests never read the real HID devices").repr(),
        "RuntimeError('tests never read the real HID devices')"
    );
    assert_eq!(HidError::os_message("a'b\"c").repr(), "OSError('a\\'b\"c')");
    assert_eq!(
        HidError::os_message("x\\y\n\t").repr(),
        "OSError('x\\\\y\\n\\t')"
    );
    assert_eq!(HidError::os(5, "c\u{1}").repr(), "OSError(5, 'c\\x01')");
}
