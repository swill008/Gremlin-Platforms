// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/chips_golden.json` ("delete" and "open_paths") was made by running the
//! real the old hardware_profile code delete functions (saved answers, kept by hand) over a fake Device
//! Library and store; the calls made, in order, and the answers must be the same.

use std::cell::RefCell;
use std::fs;

use super::*;

const GOLDEN: &str = include_str!("../testdata/chips_golden.json");

struct Env {
    root: PathBuf,
    state: RefCell<Value>,
    log: RefCell<Vec<Value>>,
    profile: RefCell<Option<Option<PathBuf>>>,
}

impl Env {
    fn s(&self, key: &str) -> Value {
        self.state.borrow()[key].clone()
    }
    fn norm(&self, text: &str) -> String {
        text.replace('\\', "/")
            .replace(&self.root.to_string_lossy().replace('\\', "/"), "<R>")
    }
}

thread_local! {
    /// Per Library change the body ended: the log's length then, and whether it went.
    static ENDED: RefCell<Vec<(usize, bool)>> = const { RefCell::new(Vec::new()) };
}

impl DeleteEnv for Env {
    fn module_file(&self, name: &str, _guid: &str) -> PathBuf {
        self.root.join(name).join("module.json")
    }
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[PathBuf],
    ) -> Result<Value, String> {
        let shown: Vec<String> = profiles
            .iter()
            .map(|p| {
                let t = self.norm(&p.display().to_string());
                if t.is_empty() {
                    ".".to_owned()
                } else {
                    t
                }
            })
            .collect();
        self.log
            .borrow_mut()
            .push(json!(["autosave", name, guid, trigger, reason, shown]));
        match self.s("autosave").as_str().unwrap() {
            "ok" => Ok(json!({"ok": true, "paths": ["<R>/a.gmap", "<R>/b.gmap"]})),
            "ok_nopaths" => Ok(json!({"ok": true, "paths": []})),
            "fail" => Ok(json!({"ok": false, "error": "disk full"})),
            "fail_prefixed" => {
                Ok(json!({"ok": false, "error": "The autosave couldn't be kept: locked"}))
            }
            "fail_empty" => Ok(json!({"ok": false})),
            "raise" => Err("boom".to_owned()),
            "raise_empty" => Err("RuntimeError".to_owned()),
            _ => Ok(json!("not a dict")),
        }
    }
    fn in_one_library_change(&self, body: &mut dyn FnMut() -> String) -> String {
        // The log stays as the golden file has it: what the change ended with is kept apart.
        let text = body();
        ENDED.with(|e| {
            e.borrow_mut()
                .push((self.log.borrow().len(), text.is_empty()))
        });
        text
    }
    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str) {
        self.log.borrow_mut().push(json!([
            "trace",
            action,
            who,
            function,
            self.norm(target),
            result
        ]));
    }
    fn store_delete(&self, name: &str, guid: &str, pictures: bool, who: &str) -> String {
        self.log
            .borrow_mut()
            .push(json!(["delete", name, guid, pictures, who]));
        let err = self.s("delete_error").as_str().unwrap().to_owned();
        if err.is_empty() && self.s("left") == json!(false) {
            let _ = fs::remove_file(self.root.join(name).join("module.json"));
        }
        err
    }
    fn profile_running(&self) -> bool {
        self.s("running") == json!(true)
    }
    fn plugged_in(&self, name: &str, _guid: &str) -> bool {
        self.log.borrow_mut().push(json!(["listed", name]));
        self.s("listed") == json!(true)
    }
    fn open_profile(&self) -> Option<Option<PathBuf>> {
        self.profile.borrow().clone()
    }
    fn drop_profile_wires(&self, name: &str, guid: &str) {
        self.log
            .borrow_mut()
            .push(json!(["drop_wires", name, guid]));
    }
    fn profile_saved(&self) -> bool {
        if self.profile.borrow().is_none() {
            return true;
        }
        self.log.borrow_mut().push(json!(["unsaved?"]));
        self.s("unsaved") != json!(true)
    }
    /// The user's name when the state holds one ("alias"), else the raw name.
    fn shown_name(&self, _guid: &str, raw: &str) -> String {
        self.s("alias").as_str().unwrap_or(raw).to_owned()
    }
}

fn root() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin_h23_del_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(dir.join("Has File")).unwrap();
    fs::write(dir.join("Has File").join("module.json"), "{}").unwrap();
    dir.canonicalize().unwrap()
}

/// Fails on old code: the preview and the result said the raw module name ("Has File"), not the
/// user's name for the stick (and `shown_name` did not exist).
#[test]
fn the_dialog_and_the_notice_say_the_users_name_for_the_stick() {
    let dir = root();
    let env = Env {
        root: PathBuf::from(dir.to_string_lossy().trim_start_matches(r"\\?\")),
        state: RefCell::new(
            json!({"running": false, "autosave": "ok", "delete_error": "", "listed": false, "unsaved": false, "left": true, "alias": "Ace Stick"}),
        ),
        log: RefCell::new(vec![]),
        profile: RefCell::new(None),
    };
    let preview: Value = serde_json::from_str(&delete_preview(&env, "Has File", "G")).unwrap();
    assert_eq!(preview["name"], json!("Ace Stick"));
    let done: Value = serde_json::from_str(&delete_device(&env, "Has File", "G")).unwrap();
    assert_eq!(done["ok"], json!(true));
    assert_eq!(done["name"], json!("Ace Stick"));
    // The files are still found by the raw name.
    assert!(env
        .log
        .borrow()
        .iter()
        .any(|l| l == &json!(["delete", "Has File", "G", true, "Delete Device"])));
    let _ = fs::remove_dir_all(&env.root);
}

#[test]
fn delete_matches_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let dir = root();
    let env = Env {
        root: PathBuf::from(dir.to_string_lossy().trim_start_matches(r"\\?\")),
        state: RefCell::new(
            json!({"running": false, "autosave": "ok", "delete_error": "", "listed": false, "unsaved": false, "left": true}),
        ),
        log: RefCell::new(vec![]),
        profile: RefCell::new(None),
    };
    for (n, step) in golden["delete"].as_array().unwrap().iter().enumerate() {
        for (k, v) in step["change"].as_object().unwrap() {
            if k == "profile" {
                *env.profile.borrow_mut() = v.as_object().map(|o| {
                    o["fpath"]
                        .as_str()
                        .filter(|p| !p.is_empty())
                        .map(|p| env.root.join(p.trim_start_matches("<R>/")))
                });
            } else {
                env.state.borrow_mut()[k] = v.clone();
            }
        }
        env.log.borrow_mut().clear();
        let name = step["name"].as_str().unwrap();
        let guid = step["guid"].as_str().unwrap();
        let result = match step["op"].as_str().unwrap() {
            "preview" => serde_json::from_str(&delete_preview(&env, name, guid)).unwrap(),
            "module_file" => json!(delete_module_file(&env, name, guid)),
            _ => serde_json::from_str(&delete_device(&env, name, guid)).unwrap(),
        };
        let result = match result {
            Value::String(s) => Value::String(env.norm(&s)),
            other => other,
        };
        assert_eq!(result, step["result"], "step {n}: {step}");
        assert_eq!(
            Value::Array(env.log.borrow().clone()),
            step["log"],
            "step {n}: log"
        );
    }
    for case in golden["open_paths"].as_array().unwrap() {
        *env.profile.borrow_mut() = case["profile"].as_object().map(|o| {
            o["fpath"]
                .as_str()
                .filter(|p| !p.is_empty())
                .map(|p| env.root.join(p.trim_start_matches("<R>/")))
        });
        let got: Vec<String> = open_profile_paths(&env)
            .iter()
            .map(|p| {
                let t = env.norm(&p.display().to_string());
                if t.is_empty() {
                    ".".to_owned()
                } else {
                    t
                }
            })
            .collect();
        let want: Vec<String> = case["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(got, want, "{case}");
    }
    let _ = fs::remove_dir_all(&env.root);
}

/// Fails on old code: Delete File's autosave and delete ran as separate Library changes, so a
/// failed delete could not be taken back as a whole (`in_one_library_change` did not exist).
#[test]
fn delete_file_runs_its_autosave_and_delete_as_one_library_change() {
    let dir = root();
    let env = Env {
        root: PathBuf::from(dir.to_string_lossy().trim_start_matches(r"\\?\")),
        state: RefCell::new(
            json!({"running": false, "autosave": "ok", "delete_error": "The module file couldn't be deleted. In use.", "listed": false, "unsaved": false, "left": true}),
        ),
        log: RefCell::new(vec![]),
        profile: RefCell::new(None),
    };
    let text = delete_module_file(&env, "Has File", "G");
    assert!(
        text.starts_with("The module file couldn't be deleted"),
        "{text}"
    );
    let log = env.log.borrow();
    let at = |what: &str| log.iter().position(|l| l[0] == json!(what)).unwrap();
    // The autosave and the delete both ran inside the one change, which ended with the error.
    let ended = ENDED.with(|e| e.borrow().clone());
    assert_eq!(ended.len(), 1);
    assert!(at("autosave") < ended[0].0 && at("delete") < ended[0].0);
    assert!(!ended[0].1);
    let _ = fs::remove_dir_all(&env.root);
}
