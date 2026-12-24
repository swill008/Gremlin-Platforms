// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use serde_json::{json, Value};

/// What the real old program's `Tools` did over fake collaborators (saved answers,
/// kept by hand): its result and every call it made, in order.
const GOLDEN: &str = include_str!("testdata/golden.json");

/// Fakes that write the same log lines the generator's fakes wrote.
struct Fake {
    profile: bool,
    remember: Option<bool>,
    used: Option<bool>,
    log: Mutex<Vec<String>>,
}

const REMEMBER: &str = "auto-mapping-tool/mapper/remember-overwrite";
const USED: &str = "auto-mapping-tool/mapper/overwrite-used-inputs";

impl Fake {
    fn push(&self, line: String) {
        self.log.lock().unwrap().push(line);
    }
}

impl ToolsBackend for Fake {
    fn profile_open(&self) -> bool {
        self.profile
    }
    fn run_mapper(
        &self,
        mode: &str,
        sources: &[String],
        dests: &[String],
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: &str,
    ) -> Result<String, String> {
        self.push("mapper".into());
        // The old program's `json.dumps` escapes non-ASCII as \uXXXX
        let text = json!([
            sources,
            dests,
            mode,
            repeat,
            overwrite,
            claim_outputs,
            toolbar_mode
        ])
        .to_string();
        self.push(format!("generate {}", ascii_json(&text)));
        Ok("Made 2 actions".into())
    }
    fn emit_changed(&self) {
        for name in ["profileChanged", "reloadCurrentInputItem", "configChanged"] {
            self.push(format!("emit {name}"));
        }
    }
    fn remember_overwrite(&self) -> bool {
        self.push(format!("exists {REMEMBER}"));
        match self.remember {
            None => false,
            Some(v) => {
                self.push(format!("value {REMEMBER}"));
                v
            }
        }
    }
    fn set_overwrite_used(&self, overwrite: bool) {
        self.push(format!(
            "set [\"auto-mapping-tool\", \"mapper\", \"overwrite-used-inputs\", {overwrite}]"
        ));
    }
    fn overwrite_used(&self) -> bool {
        self.push(format!("exists {USED}"));
        match self.used {
            None => false,
            Some(v) => {
                self.push(format!("value {USED}"));
                v
            }
        }
    }
}

/// `json.dumps` with its default `ensure_ascii` and `, `/`: ` separators.
fn ascii_json(compact: &str) -> String {
    let mut out = String::new();
    let mut in_string = false;
    let mut escaped = false;
    for c in compact.chars() {
        if in_string {
            if escaped {
                escaped = false;
                out.push(c);
            } else if c == '\\' {
                escaped = true;
                out.push(c);
            } else if c == '"' {
                in_string = false;
                out.push(c);
            } else if c.is_ascii() {
                out.push(c);
            } else {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        } else {
            match c {
                '"' => {
                    in_string = true;
                    out.push(c);
                }
                ',' => out.push_str(", "),
                _ => out.push(c),
            }
        }
    }
    out
}

fn pairs(v: &Value) -> Vec<(String, bool)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_bool().unwrap()))
        .collect()
}

fn opt_bool(v: &Value) -> Option<bool> {
    v.as_bool()
}

#[test]
fn every_call_and_result_matches_the_python_class() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden.as_object().unwrap();
    assert_eq!(cases.len(), 42);
    for (name, case) in cases {
        let fake = Fake {
            profile: case["profile"].as_bool().unwrap(),
            remember: opt_bool(&case["remember"]),
            used: opt_bool(&case["used"]),
            log: Mutex::new(Vec::new()),
        };
        let args = case["args"].as_array().unwrap();
        let result = if args.is_empty() {
            Ok(last_overwrite_used_inputs(&fake).to_string())
        } else {
            create_mappings(
                &fake,
                args[0].as_str().unwrap(),
                &pairs(&args[1]),
                &pairs(&args[2]),
                args[3].as_bool().unwrap(),
                args[4].as_bool().unwrap(),
                args.get(5).and_then(Value::as_bool).unwrap_or(false),
                args.get(6).and_then(Value::as_str).unwrap_or(""),
            )
        };
        let want = &case["result"];
        let got = match want {
            Value::Bool(_) => Value::Bool(result.unwrap() == "true"),
            _ => Value::String(result.unwrap()),
        };
        assert_eq!(&got, want, "{name}: result");
        let log: Vec<Value> = fake
            .log
            .lock()
            .unwrap()
            .iter()
            .map(|l| Value::String(l.clone()))
            .collect();
        assert_eq!(Value::Array(log), case["log"], "{name}: calls");
    }
}

#[test]
fn a_mapper_that_raised_stops_before_the_notices_and_the_setting() {
    struct Raises;
    impl ToolsBackend for Raises {
        fn profile_open(&self) -> bool {
            true
        }
        fn run_mapper(
            &self,
            _: &str,
            _: &[String],
            _: &[String],
            _: bool,
            _: bool,
            _: bool,
            _: &str,
        ) -> Result<String, String> {
            Err("not found: 'x'".into())
        }
        fn emit_changed(&self) {
            panic!("notices after a raise");
        }
        fn remember_overwrite(&self) -> bool {
            panic!("setting after a raise");
        }
        fn set_overwrite_used(&self, _: bool) {}
        fn overwrite_used(&self) -> bool {
            false
        }
    }
    let got = create_mappings(&Raises, "m", &[], &[], false, false, false, "");
    assert_eq!(got, Err("not found: 'x'".to_string()));
}

/// 08 S24, S97: while History is still writing, Undo this run stays on (whether the run can be
/// taken back isn't known yet) and pressing it answers "History is still writing; try again in
/// a moment." with the control API's busy code; the pages are not told of a change. A run that
/// can't be taken back answers its reason with the code `refused`, so `action.run` answers an
/// error and not success. Fails on 649c41ed1: the backend could only answer "can't" (false) and
/// a reason with no code (`action.run` reported success); the `refused` code fails on d951fe36e.
#[test]
fn while_history_is_still_writing_undo_this_run_stays_on_and_answers_busy() {
    struct Writing(bool);
    impl ToolsBackend for Writing {
        fn profile_open(&self) -> bool {
            true
        }
        fn run_mapper(
            &self,
            _: &str,
            _: &[String],
            _: &[String],
            _: bool,
            _: bool,
            _: bool,
            _: &str,
        ) -> Result<String, String> {
            Ok(String::new())
        }
        fn can_undo_run(&self) -> Result<bool, StillWriting> {
            if self.0 {
                Err(StillWriting)
            } else {
                Ok(false)
            }
        }
        fn undo_run(&self) -> Result<String, UndoRefused> {
            Err(if self.0 {
                UndoRefused::StillWriting
            } else {
                UndoRefused::Cannot("This run can't be undone anymore.".into())
            })
        }
        fn emit_changed(&self) {
            panic!("notices after a refusal");
        }
        fn remember_overwrite(&self) -> bool {
            false
        }
        fn set_overwrite_used(&self, _: bool) {}
        fn overwrite_used(&self) -> bool {
            false
        }
    }
    assert!(can_undo_run(&Writing(true)));
    assert_eq!(
        Value::Object(undo_run_answer(&Writing(true))),
        json!({"text": "History is still writing; try again in a moment.", "code": "busy"})
    );
    assert!(!can_undo_run(&Writing(false)));
    assert_eq!(
        Value::Object(undo_run_answer(&Writing(false))),
        json!({"text": "This run can't be undone anymore.", "code": "refused"})
    );
}
