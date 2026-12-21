// SPDX-License-Identifier: GPL-3.0-only

//! The scripts owner over a fake loader (no interpreter): starts on their own threads and the
//! hooks, what a failed or removed script keeps, duplicate names, a bool holding 1, handles
//! that went stale, and a race of edits against starts. The whole of it against the old program's
//! `_ScriptsBackend` is `app/src/script_owner_tests.rs`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::*;
use crate::logical_rows::{Ident, LogicalRow, LogicalRows, Ref};
use crate::osc_rows::{OscRow, OscRows};
use crate::profile_model::LoadContext;

const EMPTY: &str = include_str!("../../../../../test/golden_files/profile/empty.xml");
const WAIT: Duration = Duration::from_secs(20);

struct FakeLogical(Mutex<LogicalRows>);

impl LogicalRefs for FakeLogical {
    fn inputs_of_type(&self, types: &[InputType]) -> Vec<LogicalRow> {
        lock(&self.0)
            .inputs_of_type(types)
            .into_iter()
            .cloned()
            .collect()
    }
    fn create(&self, kind: InputType) -> Result<LogicalRow, String> {
        lock(&self.0)
            .create(kind, None, None, "", "", None)
            .map_err(|e| e.to_string())
    }
    fn identifier_of_uid(&self, uid: &str) -> Option<Ident> {
        lock(&self.0).identifier_of_uid(uid)
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        lock(&self.0).uid_of(kind, id)
    }
    fn exists(&self, ident: Ident) -> bool {
        lock(&self.0).exists(Ref::Ident(ident))
    }
    fn label_of(&self, ident: Ident) -> Result<String, String> {
        lock(&self.0)
            .get(Ref::Ident(ident))
            .map(|r| r.label.clone())
            .map_err(|e| e.to_string())
    }
    fn resolve_reference(
        &self,
        uid: Option<&str>,
        kind: InputType,
        id: i64,
    ) -> (Option<Ident>, Option<String>) {
        lock(&self.0).resolve_reference(uid, Some(kind), Some(id))
    }
}

struct FakeOsc(Mutex<OscRows>);

impl OscRefs for FakeOsc {
    fn rows(&self) -> Vec<OscRow> {
        lock(&self.0).rows()
    }
    fn by_uid(&self, uid: &str) -> Option<OscRow> {
        lock(&self.0).by_uid(uid).cloned()
    }
}

struct Open(Mutex<ProfileModel>);

impl ScriptProfile for Open {
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        f(Some(&mut lock(&self.0)));
    }
}

struct NoKeys;

impl KeyFromCode for NoKeys {
    fn key_from_code(&self, _: u32, _: bool) -> Result<Key, GremlinError> {
        Err(GremlinError::keyboard("no keys here"))
    }
}

/// What a script file "declares": by file name; a start waits while the gate is closed.
struct Fake {
    open: Mutex<bool>,
    changed: Condvar,
    starts: AtomicUsize,
    /// `bad` was fixed: it declares like any other file.
    fixed: std::sync::atomic::AtomicBool,
}

impl Fake {
    fn set(&self, open: bool) {
        *lock(&self.open) = open;
        self.changed.notify_all();
    }
}

fn declared(name: &str, shape: Shape) -> Declared {
    Declared {
        name: name.to_owned(),
        description: format!("The {name}"),
        is_optional: true,
        shape,
    }
}

impl ScriptLoader for Fake {
    fn declare(&self, path: &Path) -> Result<Vec<Declared>, String> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        let mut open = lock(&self.open);
        let mut rounds = 0;
        while !*open && rounds < 300 {
            open = self
                .changed
                .wait_timeout(open, Duration::from_millis(100))
                .map(|(g, _)| g)
                .unwrap_or_else(|e| e.into_inner().0);
            rounds += 1;
        }
        drop(open);
        match path.file_name().and_then(|n| n.to_str()).unwrap_or("") {
            "bad.py" if !self.fixed.load(Ordering::SeqCst) => {
                Err("ValueError: it fails".to_owned())
            }
            "dup.py" => Ok(vec![
                declared("X", Shape::Bool { value: false }),
                declared("Y", Shape::Bool { value: false }),
                declared("X", Shape::Bool { value: true }),
            ]),
            _ => Ok(vec![
                declared("Flag", Shape::Bool { value: false }),
                declared(
                    "Count",
                    Shape::Int {
                        value: 3,
                        min: 0,
                        max: 10,
                    },
                ),
            ]),
        }
    }
}

/// The "started" hook's runs, counted.
#[derive(Default)]
struct Hooks {
    count: Mutex<usize>,
    changed: Condvar,
}

impl Hooks {
    fn ran(&self) {
        *lock(&self.count) += 1;
        self.changed.notify_all();
    }

    fn count(&self) -> usize {
        *lock(&self.count)
    }

    fn wait_for(&self, runs: usize) {
        let count = lock(&self.count);
        let _ = self
            .changed
            .wait_timeout_while(count, WAIT, |count| *count < runs);
    }
}

struct Rig {
    list: ScriptList,
    model: Arc<Open>,
    fake: Arc<Fake>,
    folder: PathBuf,
    hooks: Arc<Hooks>,
}

fn file(folder: &Path, name: &str) -> String {
    let path = folder.join(name);
    std::fs::write(&path, "# a script\n").expect("the script file");
    path.to_string_lossy().into_owned()
}

fn script_xml(path: &str, name: &str, id: &str, variables: &str) -> String {
    format!(
        "<script id=\"{id}\"><property type=\"path\"><name>path</name><value>{path}</value></property>\
         <property type=\"string\"><name>name</name><value>{name}</value></property>{variables}</script>"
    )
}

fn rig(scripts: &[(&str, &str, &str)], gate_open: bool) -> Rig {
    static FOLDERS: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "gremlin-script-list-{}-{}",
        std::process::id(),
        FOLDERS.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the folder");
    let mut xml_scripts = String::new();
    for (n, (file_name, name, variables)) in scripts.iter().enumerate() {
        let path = file(&folder, file_name);
        xml_scripts.push_str(&script_xml(
            &path,
            name,
            &format!("00000000-0000-4000-8000-{:012}", n + 1),
            variables,
        ));
    }
    let xml = EMPTY.replace("<scripts/>", &format!("<scripts>{xml_scripts}</scripts>"));
    let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).expect("the profile");
    let next = Arc::new(AtomicU64::new(100));
    model.set_id_source(move || {
        format!(
            "00000000-0000-4000-8000-{:012}",
            next.fetch_add(1, Ordering::SeqCst)
        )
    });
    let model = Arc::new(Open(Mutex::new(model)));
    let fake = Arc::new(Fake {
        open: Mutex::new(gate_open),
        changed: Condvar::new(),
        starts: AtomicUsize::new(0),
        fixed: std::sync::atomic::AtomicBool::new(false),
    });
    let ids: crate::osc_rows::IdSource = {
        let n = Arc::new(AtomicU64::new(0));
        Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1))
    };
    let list = ScriptList::new(
        model.clone(),
        fake.clone(),
        Arc::new(FakeLogical(Mutex::new(LogicalRows::new(
            ids.clone(),
            Default::default(),
        )))),
        Arc::new(FakeOsc(Mutex::new(OscRows::new(ids)))),
        Arc::new(NoKeys),
    );
    let hooks = Arc::new(Hooks::default());
    let counted = Arc::clone(&hooks);
    list.on_started(Arc::new(move || counted.ran()));
    Rig {
        list,
        model,
        fake,
        folder,
        hooks,
    }
}

fn variable(kind: &str, name: &str, props: &str) -> String {
    format!(
        "<variable type=\"{kind}\"><property type=\"string\"><name>name</name><value>{name}</value></property>{props}</variable>"
    )
}

fn saved_xml(rig: &Rig) -> String {
    lock(&rig.model.0).xml_text()
}

fn handles(rig: &Rig, row: usize) -> Vec<Handle> {
    rig.list.script(row).expect("the row").variables
}

#[test]
fn a_script_starts_on_its_own_thread_and_the_hook_runs_once_per_start() {
    let rig = rig(&[("a.py", "One", ""), ("b.py", "Two", "")], false);
    rig.list.reload();
    let first = rig.list.script(0).unwrap();
    assert!(first.starting && first.variables.is_empty() && first.load_error.is_empty());
    assert_eq!(rig.hooks.count(), 0);
    rig.fake.set(true);
    assert!(rig.list.wait_started(WAIT));
    // The hooks run after the starts have ended: wait for the second one.
    rig.hooks.wait_for(2);
    assert_eq!(rig.hooks.count(), 2);
    let names: Vec<String> = handles(&rig, 0)
        .into_iter()
        .map(|h| rig.list.info(h).unwrap().1)
        .collect();
    assert_eq!(names, ["Flag", "Count"]);
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_script_that_failed_keeps_what_the_profile_saved_and_says_why() {
    let saved = variable(
        "int",
        "Old",
        "<property type=\"int\"><name>value</name><value>4</value></property>",
    );
    let rig = rig(&[("bad.py", "Broken", saved.as_str())], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    let view = rig.list.script(0).unwrap();
    assert_eq!(view.load_error, "ValueError: it fails");
    assert!(view.variables.is_empty() && !view.starting);
    // What it saved is written back unchanged.
    let text = saved_xml(&rig);
    assert!(text.contains("<value>Old</value>") && text.contains("<value>4</value>"));
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_name_made_twice_keeps_its_first_place_and_the_last_data() {
    let rig = rig(&[("dup.py", "Twice", "")], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    let view = rig.list.script(0).unwrap();
    assert_eq!(view.load_error, "");
    assert_eq!(view.variables.len(), 2);
    let names: Vec<String> = view
        .variables
        .iter()
        .map(|h| rig.list.info(*h).unwrap().1)
        .collect();
    assert_eq!(names, ["X", "Y"]);
    // The later `X` (default True) is the one kept.
    assert_eq!(
        rig.list.value(view.variables[0]).unwrap(),
        Value::Bool(true)
    );
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_bool_holding_one_is_written_as_true_where_python_failed_the_save() {
    let rig = rig(&[("a.py", "One", "")], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    let flag = handles(&rig, 0)[0];
    rig.list.set_value(flag, Value::Int(1)).unwrap();
    assert!(rig.list.is_valid(flag).unwrap());
    let text = saved_xml(&rig);
    assert!(text.contains("<variable type=\"bool\"") && text.contains("<value>True</value>"));
    // Two is no bool: the variable is not valid and is left out.
    rig.list.set_value(flag, Value::Int(2)).unwrap();
    assert!(!rig.list.is_valid(flag).unwrap());
    assert!(!saved_xml(&rig).contains("<variable type=\"bool\""));
    let _ = std::fs::remove_dir_all(&rig.folder);
}

/// 04 S49 (D-04-NO-PROFILE-EDITS-RUNNING): while a Run goes the scripts list and a script's
/// settings do nothing (the value stays, in the list and in the profile); after Stop they work.
#[test]
fn the_scripts_list_and_settings_do_nothing_while_a_run_goes() {
    let rig = rig(&[("a.py", "One", "")], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    let flag = handles(&rig, 0)[0];
    let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let flag_on = Arc::clone(&running);
    rig.model
        .0
        .lock()
        .unwrap()
        .set_edit_lock(Some(Box::new(move || flag_on.load(Ordering::SeqCst))));
    let before = saved_xml(&rig);
    assert!(rig.list.set_value(flag, Value::Int(1)).is_err());
    // A refused add or rename is silent: no error to log (SMOKE4 F2: "addScript raised: ProfileError").
    let _ = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
    assert!(rig.list.add_script("b.py").is_ok());
    assert!(rig.list.rename_script("a.py", "One", "Two").is_ok());
    assert_eq!(
        crate::error::LOGGED.with(|l| l.borrow().clone()),
        Vec::<String>::new(),
        "no error is made for a refused edit"
    );
    rig.list.remove_script("a.py", "One").unwrap();
    assert_eq!(rig.list.script_count(), 1, "the script stays");
    assert_eq!(saved_xml(&rig), before, "nothing changed in the profile");
    assert_ne!(
        rig.list.value(flag).unwrap(),
        Value::Bool(true),
        "nor in the list"
    );
    running.store(false, Ordering::SeqCst);
    rig.list.set_value(flag, Value::Int(1)).unwrap();
    assert!(saved_xml(&rig).contains("<value>True</value>"));
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_script_removed_while_it_starts_is_dropped_and_its_handles_go_stale() {
    let rig = rig(&[("a.py", "One", ""), ("b.py", "Two", "")], false);
    rig.list.reload();
    let view = rig.list.script(1).unwrap();
    let path = view.path.clone();
    rig.list.remove_script(&path, "Two").unwrap();
    rig.fake.set(true);
    assert!(rig.list.wait_started(WAIT));
    assert_eq!(rig.list.script_count(), 1);
    let mine = handles(&rig, 0)[0];
    assert!(rig.list.value(mine).is_ok());
    let stale = mine + 1000;
    let error = rig.list.value(stale).unwrap_err();
    assert_eq!(
        error,
        ScriptError::OutOfRange("no script or variable at that place".to_owned())
    );
    assert!(rig.list.class(stale).is_none());
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_script_added_without_a_file_has_no_error_and_one_read_from_the_profile_does() {
    let rig = rig(&[("a.py", "One", "")], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    let nothing = rig.folder.join("nothing.py").to_string_lossy().into_owned();
    rig.list.add_script(&nothing).unwrap();
    let added = rig.list.script(1).unwrap();
    assert!(!added.starting && added.load_error.is_empty() && added.variables.is_empty());
    // Read from the profile again: not found.
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    assert_eq!(rig.list.script(1).unwrap().load_error, "File not found");
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn renaming_a_script_that_is_not_there_says_what_index_of_says() {
    let rig = rig(&[("a.py", "One", "")], true);
    rig.list.reload();
    let path = rig.list.script(0).unwrap().path;
    let error = rig
        .list
        .rename_script(&path, "Nobody", "Other")
        .unwrap_err();
    assert!(matches!(error, ScriptError::Refused(_)));
    assert_eq!(
        error.detail(),
        format!("Unable to find script {path} with name 'Nobody'")
    );
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn race_edits_and_reads_while_other_scripts_start_and_end() {
    let rig = rig(&[("a.py", "One", "")], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    let flag = handles(&rig, 0)[0];
    let count = handles(&rig, 0)[1];
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for n in 0..20 {
                let path = file(&rig.folder, &format!("r{n}.py"));
                rig.list.add_script(&path).unwrap();
            }
        });
        scope.spawn(|| {
            for n in 0..200 {
                rig.list.set_value(flag, Value::Bool(n % 2 == 0)).unwrap();
                rig.list.set_value(count, Value::Int(n)).unwrap();
                let _ = rig.list.script(0);
                let _ = rig.list.is_valid(count);
            }
        });
    });
    assert!(rig.list.wait_started(WAIT));
    assert_eq!(rig.list.script_count(), 21);
    // The last edits are what the profile holds.
    let text = saved_xml(&rig);
    assert!(
        text.contains("<value>10</value>"),
        "Count clamped to its maximum: {text}"
    );
    assert_eq!(rig.fake.starts.load(Ordering::SeqCst), 21);
    for row in 0..21 {
        assert!(!rig.list.script(row).unwrap().starting);
    }
    let _ = std::fs::remove_dir_all(&rig.folder);
}

const FIRST_ID: &str = "00000000-0000-4000-8000-000000000001";

#[test]
fn the_load_error_by_id_waits_for_a_start_and_is_none_for_a_script_not_in_the_profile() {
    let rig = rig(&[("bad.py", "Broken", ""), ("a.py", "Fine", "")], false);
    rig.list.reload();
    let fake = &rig.fake;
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // Both starts are inside the gate before it opens.
            for _ in 0..5_000_000 {
                if fake.starts.load(Ordering::SeqCst) >= 2 {
                    break;
                }
                std::thread::yield_now();
            }
            fake.set(true);
        });
        // `Script.load_error` waits for the start still going.
        assert_eq!(
            rig.list.load_error(FIRST_ID, WAIT).as_deref(),
            Some("ValueError: it fails")
        );
        assert_eq!(
            rig.list
                .load_error("00000000-0000-4000-8000-000000000002", WAIT)
                .as_deref(),
            Some("")
        );
        assert_eq!(rig.list.load_error("no-such-id", WAIT), None);
    });
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_retry_starts_a_failed_script_again_and_a_loaded_one_not_at_all() {
    let saved = variable(
        "int",
        "Old",
        "<property type=\"int\"><name>value</name><value>4</value></property>",
    );
    let rig = rig(
        &[("bad.py", "Broken", saved.as_str()), ("a.py", "Fine", "")],
        true,
    );
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    assert_eq!(rig.fake.starts.load(Ordering::SeqCst), 2);
    // Still broken: a start, and the reason stays.
    assert!(!rig.list.retry(FIRST_ID, WAIT));
    assert_eq!(rig.fake.starts.load(Ordering::SeqCst), 3);
    assert_eq!(
        rig.list.script(0).unwrap().load_error,
        "ValueError: it fails"
    );
    // A script that loaded is not started again (`if not self.load_error: return True`).
    assert!(rig.list.retry("00000000-0000-4000-8000-000000000002", WAIT));
    assert_eq!(rig.fake.starts.load(Ordering::SeqCst), 3);
    // Fixed since: it loads now, with its variables, and its row keeps its place.
    rig.fake.fixed.store(true, Ordering::SeqCst);
    assert!(rig.list.retry(FIRST_ID, WAIT));
    let view = rig.list.script(0).unwrap();
    assert!(view.load_error.is_empty() && !view.starting);
    assert_eq!(view.name, "Broken");
    assert_eq!(view.variables.len(), 2);
    assert!(!rig.list.retry("no-such-id", WAIT));
    let _ = std::fs::remove_dir_all(&rig.folder);
}

#[test]
fn a_failure_the_run_writes_shows_on_the_page_and_keeps_the_variables_it_had() {
    let flag = variable(
        "bool",
        "Flag",
        "<property type=\"bool\"><name>value</name><value>True</value></property>",
    );
    let rig = rig(&[("a.py", "Fine", flag.as_str())], true);
    rig.list.reload();
    assert!(rig.list.wait_started(WAIT));
    rig.hooks.wait_for(1);
    assert_eq!(rig.list.script(0).unwrap().variables.len(), 2);
    rig.list.mark_failed(FIRST_ID, "RuntimeError: at run");
    let view = rig.list.script(0).unwrap();
    assert_eq!(view.load_error, "RuntimeError: at run");
    assert!(view.variables.is_empty());
    assert_eq!(
        rig.list.load_error(FIRST_ID, WAIT).as_deref(),
        Some("RuntimeError: at run")
    );
    // What it had is what the profile keeps (`_saved_variables`).
    let text = saved_xml(&rig);
    assert!(text.contains("<value>Flag</value>") && text.contains("<value>Count</value>"));
    // The page's models are told, as when a start ends.
    rig.hooks.wait_for(2);
    assert_eq!(rig.hooks.count(), 2);
    // Written again by a later retry that loads.
    assert!(rig.list.retry(FIRST_ID, WAIT));
    assert!(rig.list.script(0).unwrap().load_error.is_empty());
    let _ = std::fs::remove_dir_all(&rig.folder);
}
