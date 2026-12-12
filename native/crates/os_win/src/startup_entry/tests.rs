// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/startup_entry_expected.json` (made by today's
//! Python, `make_startup_entry_expected.py`) with fake stores; the real registry and Windows
//! settings are checked to refuse. Nothing here reads or writes the registry.

use std::cell::RefCell;

use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/startup_entry_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn access_denied() -> io::Error {
    io::Error::from_raw_os_error(5)
}

struct FakeStore {
    value: RefCell<Option<String>>,
    fail: bool,
    calls: RefCell<Vec<Vec<String>>>,
}

impl FakeStore {
    fn new(value: Option<&str>, fail: bool) -> Self {
        Self {
            value: RefCell::new(value.map(str::to_owned)),
            fail,
            calls: RefCell::new(Vec::new()),
        }
    }
}

impl Store for FakeStore {
    fn get(&self, name: &str) -> io::Result<Option<String>> {
        self.calls
            .borrow_mut()
            .push(vec!["get".into(), name.into()]);
        Ok(self.value.borrow().clone())
    }
    fn set(&self, name: &str, value: &str) -> io::Result<()> {
        // The golden records the command as a placeholder.
        let _ = value;
        self.calls
            .borrow_mut()
            .push(vec!["set".into(), name.into(), "<command>".into()]);
        if self.fail {
            return Err(access_denied());
        }
        *self.value.borrow_mut() = Some(value.to_owned());
        Ok(())
    }
    fn delete(&self, name: &str) -> io::Result<()> {
        self.calls
            .borrow_mut()
            .push(vec!["delete".into(), name.into()]);
        if self.fail {
            return Err(access_denied());
        }
        *self.value.borrow_mut() = None;
        Ok(())
    }
}

struct FakeApproved {
    data: Option<Vec<u8>>,
    raises: bool,
}

impl ApprovedStore for FakeApproved {
    fn get(&self, _name: &str) -> io::Result<Option<Vec<u8>>> {
        if self.raises {
            return Err(access_denied());
        }
        Ok(self.data.clone())
    }
}

fn approved_of(label: &str) -> Option<FakeApproved> {
    let (data, raises) = match label {
        "none" | "str" => (None, false),
        "empty" => (Some(vec![]), false),
        "even" => (Some(vec![2, 0, 0, 0]), false),
        "odd" => (Some(vec![3, 0, 0, 0]), false),
        "one" => (Some(vec![1]), false),
        "zero" => (Some(vec![0]), false),
        "high_odd" => (Some(vec![0xff]), false),
        "raises" => (None, true),
        _ => return None,
    };
    Some(FakeApproved { data, raises })
}

#[test]
fn the_names_and_the_command_match_python() {
    let g = golden();
    let c = &g["constants"];
    assert_eq!(RUN_KEY, c["run_key"].as_str().expect("run_key"));
    assert_eq!(VALUE_NAME, c["value_name"].as_str().expect("value_name"));
    assert_eq!(
        APPROVED_KEY,
        c["approved_key"].as_str().expect("approved_key")
    );
    assert_eq!(
        NOTE_OFF_IN_WINDOWS,
        c["note_off"].as_str().expect("note_off")
    );
    assert_eq!(
        SETTINGS_URI,
        c["settings_uri"].as_str().expect("settings_uri")
    );
    for row in g["command"].as_array().expect("commands") {
        assert_eq!(
            command(row[0].as_str().expect("exe")),
            row[1].as_str().expect("command")
        );
    }
}

#[test]
fn state_and_is_enabled_match_python() {
    let g = golden();
    let rows = g["state"].as_array().expect("rows");
    assert_eq!(rows.len(), 27);
    for row in rows {
        let store = FakeStore::new(row["entry"].as_str(), false);
        let approved = approved_of(row["approved"].as_str().expect("label")).expect("label");
        let got = state(&store, &approved).expect("state");
        assert_eq!(got.text(), row["state"].as_str().expect("state"), "{row}");
        assert_eq!(
            is_enabled(&store, &approved).expect("enabled"),
            row["enabled"].as_bool().expect("enabled"),
            "{row}"
        );
    }
}

#[test]
fn set_enabled_calls_the_store_and_logs_as_python_does() {
    let g = golden();
    for row in g["set_enabled"].as_array().expect("rows") {
        let on = row["on"].as_bool().expect("on");
        let fail = row["fail"].as_bool().expect("fail");
        let store = FakeStore::new(if on { None } else { Some(r#""C:\old.exe""#) }, fail);
        let mut lines: Vec<(String, String)> = Vec::new();
        let result = set_enabled_to(on, &store, &command(r"C:\x.exe"), &mut |level, text| {
            lines.push((level.to_owned(), text));
        });
        assert_eq!(result, row["result"].as_bool().expect("result"), "{row}");
        let calls: Vec<Vec<String>> = row["calls"]
            .as_array()
            .expect("calls")
            .iter()
            .map(|c| {
                c.as_array()
                    .expect("call")
                    .iter()
                    .map(|v| v.as_str().expect("s").to_owned())
                    .collect()
            })
            .collect();
        assert_eq!(*store.calls.borrow(), calls, "{row}");
        let want: Vec<(String, String)> = row["log"]
            .as_array()
            .expect("log")
            .iter()
            .map(|l| {
                (
                    l[0].as_str().expect("level").to_owned(),
                    l[1].as_str().expect("text").to_owned(),
                )
            })
            .collect();
        assert_eq!(lines, want, "{row}");
    }
}

#[test]
fn the_real_registry_and_windows_settings_refuse_under_test() {
    assert!(RunStore::new().is_err());
    assert!(ApprovedRun::new().is_err());
    let refused = ShellOpener.open(SETTINGS_URI);
    assert!(refused.is_err());
}

struct FailingOpener(i32);

impl Opener for FailingOpener {
    fn open(&self, _uri: &str) -> io::Result<()> {
        if self.0 == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(self.0))
        }
    }
}

#[test]
fn opening_windows_settings_answers_whether_it_was_asked() {
    let mut lines: Vec<(String, String)> = Vec::new();
    assert!(open_windows_startup_settings_to(
        &FailingOpener(0),
        &mut |l, t| lines.push((l.to_owned(), t))
    ));
    assert!(lines.is_empty());
    assert!(!open_windows_startup_settings_to(
        &FailingOpener(2),
        &mut |l, t| lines.push((l.to_owned(), t))
    ));
    // Python: `could not open Windows settings: [WinError 2] <text>: 'ms-settings:startupapps'`.
    assert_eq!(
        lines,
        vec![(
            "WARNING".to_owned(),
            "Start with Windows: could not open Windows settings: [WinError 2] The system cannot find the file specified: 'ms-settings:startupapps'".to_owned()
        )]
    );
}
