// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device rows' owner against what the old program's `LogicalRows` / `LogicalDevice` and
//! `logical_device_file` did (`test/golden_files/logical_rows_expected.json`, made by
//! saved answers, kept by hand), and races: edits against the Run's reads, a reload
//! against edits, the burst notice against hand-sent notices.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{json, Map, Value};

use super::*;
use crate::burst::tests::FakeTurns;
use crate::error::Result as CoreResult;
use crate::event::HatDirection;
use crate::logical_store::LogicalFileHooks;
use crate::notices::hub::Hub;
use crate::notices::MainThread;
use crate::owners::ModuleStoreOwner;

// -- fakes ---------------------------------------------------------------------------------

fn golden() -> Value {
    crate::pyjson::parse(include_str!(
        "../../../../../test/golden_files/logical_rows_expected.json"
    ))
    .expect("the golden file reads")
}

/// `uuid.uuid4().hex` of the generator: 32 hex digits counting from 1.
fn counting_ids() -> IdSource {
    let n = Arc::new(AtomicU64::new(0));
    Arc::new(move || format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1))
}

fn take_logs() -> Vec<String> {
    crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// The hub's main thread is the fake loop's.
struct LoopMain(Arc<FakeTurns>);

impl MainThread for LoopMain {
    fn is_main(&self) -> bool {
        self.0.is_main()
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        self.0.to_main(job);
    }
}

/// The module store over the real file (JSON), refusing a damaged one as the store does.
struct DiskStore;

impl FileOwner for DiskStore {
    fn owner_name(&self) -> &'static str {
        "disk store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

fn read_json(path: &Path) -> Option<Doc> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Value>(&text)
        .ok()?
        .as_object()
        .cloned()
}

impl ModuleStoreOwner for DiskStore {
    fn read_path(&self, path: &Path) -> Doc {
        read_json(path).unwrap_or_default()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        if path.is_file() && read_json(path).is_none() {
            return Ok(false);
        }
        let mut doc = read_json(path).unwrap_or_default();
        if !change(&mut doc) {
            return Ok(false);
        }
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        std::fs::write(path, serde_json::to_string(&doc).expect("json")).expect("written");
        Ok(true)
    }
    fn delete_path(&self, _path: &Path, _who: &str) -> CoreResult<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> CoreResult<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

struct Hooks(PathBuf);

impl LogicalFileHooks for Hooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(self.0.clone())
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        Ok(self.0.clone())
    }
}

struct Fixture {
    home: PathBuf,
    turns: Arc<FakeTurns>,
    owner: Arc<LogicalDeviceRows>,
    modified: Arc<AtomicUsize>,
    sent: Arc<Mutex<Vec<String>>>,
}

impl Fixture {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let home = std::env::temp_dir().join(format!(
            "j2w7-logical-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&home);
        let path = home
            .join("Gremlin Platforms")
            .join("modules")
            .join("Logical Device")
            .join("module.json");
        let turns = FakeTurns::new(true);
        let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::new(LoopMain(Arc::clone(&turns)))));
        let modified = Arc::new(AtomicUsize::new(0));
        let sent: Arc<Mutex<Vec<String>>> = Arc::default();
        let count = Arc::clone(&modified);
        hub.subscribe(
            Topic::LogicalDeviceModified,
            Delivery::Direct,
            Arc::new(move |_| {
                count.fetch_add(1, Ordering::SeqCst);
            }),
        );
        for topic in [Topic::LogicalDeviceReloaded, Topic::ShowNotification] {
            let sent = Arc::clone(&sent);
            hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |notice| lock(&sent).push(format!("{notice:?}"))),
            );
        }
        let file = Arc::new(LogicalFile::new(
            Arc::new(DiskStore),
            Arc::clone(&hub),
            Arc::new(Hooks(path)),
        ));
        let owner = LogicalDeviceRows::new(counting_ids(), file, hub, turns.clone());
        // The notice starts on the main thread (the first `watch()` call), as in the program.
        owner.notify_rows();
        turns.run();
        modified.store(0, Ordering::SeqCst);
        Self {
            home,
            turns,
            owner,
            modified,
            sent,
        }
    }

    /// The loop runs; the notices that went out since the last call.
    fn notices(&self) -> usize {
        self.turns.run();
        self.modified.swap(0, Ordering::SeqCst)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.owner.close();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

// -- the golden replay ----------------------------------------------------------------------

fn kind(text: &Value) -> InputType {
    crate::logical_rows::kind_of(text.as_str().expect("a type")).expect("a control type")
}

fn ident_json(ident: Option<Ident>) -> Value {
    ident.map_or(Value::Null, |i| json!([i.kind.name(), i.id]))
}

fn row_json(row: &LogicalRow) -> Value {
    json!([row.kind.name(), row.id, row.label])
}

const HATS: [(HatDirection, &str); 9] = [
    (HatDirection::Center, "Center"),
    (HatDirection::North, "North"),
    (HatDirection::NorthEast, "NorthEast"),
    (HatDirection::East, "East"),
    (HatDirection::SouthEast, "SouthEast"),
    (HatDirection::South, "South"),
    (HatDirection::SouthWest, "SouthWest"),
    (HatDirection::West, "West"),
    (HatDirection::NorthWest, "NorthWest"),
];

fn value_json(value: InputValue) -> Value {
    match value {
        InputValue::Axis(v) => json!({"axis": v}),
        InputValue::Button(b) => json!({"button": b}),
        InputValue::Hat(h) => json!({"hat": HATS.iter().find(|(d, _)| *d == h).unwrap().1}),
    }
}

fn value_of(op: &Value) -> InputValue {
    if let Some(name) = op.get("hat") {
        let name = name.as_str().unwrap();
        return InputValue::Hat(HATS.iter().find(|(_, n)| *n == name).unwrap().0);
    }
    if let Some(b) = op.get("button") {
        return InputValue::Button(b.as_bool().unwrap());
    }
    InputValue::Axis(op["axis"].as_f64().unwrap())
}

fn answer<T>(result: RowsResult<T>, ok: impl FnOnce(T) -> Value) -> Value {
    match result {
        Ok(v) => json!({"ok": ok(v)}),
        // The golden file (made by the old program) names the old program class.
        Err(e) => json!({"error": [
            match e {
                RowsError::Gremlin(_) => "GremlinError",
                RowsError::Key(_) => "KeyError",
            },
            e.to_string()
        ]}),
    }
}

/// One golden call on the owner; the answer as the golden shows it.
fn call(owner: &LogicalDeviceRows, op: &Value) -> Value {
    let name = op[0].as_str().unwrap();
    let text = |n: usize| op[n].as_str().unwrap_or_default().to_owned();
    let what = |n: usize| -> Ref<'_> {
        match &op[n] {
            Value::Array(pair) => Ref::Ident(Ident::new(kind(&pair[0]), pair[1].as_i64().unwrap())),
            Value::String(label) => Ref::Label(label),
            other => panic!("a reference: {other}"),
        }
    };
    let null = |()| Value::Null;
    match name {
        "create" => answer(
            owner.edit(|rows| {
                rows.create(
                    kind(&op[1]),
                    op[2].as_i64(),
                    op[3].as_str(),
                    &text(4),
                    &text(5),
                    op[6].as_str(),
                )
            }),
            |r| json!([r.kind.name(), r.id, r.label, r.uid]),
        ),
        "create_many" => answer(
            owner.edit(|rows| {
                rows.create_many(kind(&op[1]), op[2].as_i64().unwrap(), &text(3), &text(4))
            }),
            |made| Value::Array(made.iter().map(row_json).collect()),
        ),
        "set_label" => answer(owner.edit(|rows| rows.set_label(&text(1), &text(2))), null),
        "delete" => answer(owner.edit(|rows| rows.delete(what(1))), null),
        "set_user_label" => answer(
            owner.edit(|rows| rows.set_user_label(what(1), &text(2))),
            null,
        ),
        "set_hide" => answer(
            owner.edit(|rows| rows.set_hide_system(what(1), op[2].as_bool().unwrap())),
            null,
        ),
        "set_member_group" => answer(
            owner.edit(|rows| rows.set_member_group(what(1), &text(2))),
            null,
        ),
        "ensure_group" => json!({"ok": owner.edit(|rows| rows.ensure_group(&text(1)))}),
        "rename_group" => answer(
            owner.edit(|rows| rows.rename_group(&text(1), &text(2))),
            null,
        ),
        "delete_group" => {
            owner.edit(|rows| rows.delete_group(&text(1)));
            json!({"ok": null})
        }
        "place" => {
            let before = op[3]
                .as_array()
                .map(|p| Ident::new(kind(&p[0]), p[1].as_i64().unwrap()));
            answer(
                owner.edit(|rows| rows.place(what(1), &text(2), before)),
                null,
            )
        }
        "move_group_before" => {
            owner.edit(|rows| rows.move_group_before(&text(1), op[2].as_str()));
            json!({"ok": null})
        }
        "sort_within" => {
            owner.edit(|rows| rows.sort_within(&text(1)));
            json!({"ok": null})
        }
        "sort_groups" => {
            owner.sort_groups();
            json!({"ok": null})
        }
        "set_groups" => {
            let names: Vec<String> = op[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            owner.edit(|rows| rows.set_groups(&names));
            json!({"ok": null})
        }
        "memento" => json!({"ok": Value::Object(owner.memento())}),
        "restore" => answer(
            owner.restore_checked(op[1].as_object().unwrap_or(&Map::new())),
            null,
        ),
        "load" => {
            owner.edit(|rows| rows.load_dict(&op[1], op[2].as_bool().unwrap()));
            let unreadable: Vec<Value> = owner
                .unreadable()
                .into_iter()
                .map(|(i, e)| json!([i, e]))
                .collect();
            json!({"ok": {"unreadable": unreadable, "warnings": owner.load_warnings()}})
        }
        "reset" => {
            owner.edit(LogicalRows::reset);
            json!({"ok": null})
        }
        "mark_saved" => {
            owner.edit(LogicalRows::mark_saved);
            json!({"ok": null})
        }
        "update" => answer(owner.update(what(1), value_of(&op[2])), null),
        "nudge" => answer(owner.nudge(what(1), op[2].as_f64().unwrap()), |v| json!(v)),
        "to_neutral" => answer(owner.to_neutral(what(1)), null),
        "reset_values" => {
            owner.reset_values();
            json!({"ok": null})
        }
        "value" => answer(owner.value(what(1)), value_json),
        "by_uid" => json!({"ok": owner.by_uid(&text(1)).as_ref().map_or(Value::Null, row_json)}),
        "uid_of" => json!({"ok": owner.uid_of(kind(&op[1]), op[2].as_i64().unwrap())}),
        "identifier_of_uid" => json!({"ok": ident_json(owner.identifier_of_uid(&text(1)))}),
        "exists" => json!({"ok": owner.exists(what(1))}),
        "axis" | "button" | "hat" => answer(
            owner.read(|rows| {
                rows.control(kind(&op[0]), op[1].as_i64().unwrap())
                    .map(row_json)
            }),
            |v| v,
        ),
        "resolve" => {
            let (ident, uid) = owner.resolve_reference(
                op[1].as_str(),
                op[2].as_str().map(|_| kind(&op[2])),
                op[3].as_i64(),
            );
            json!({"ok": [ident_json(ident), uid]})
        }
        "inputs_of_type" => {
            let types: Vec<InputType> = op[1].as_array().unwrap().iter().map(kind).collect();
            json!({"ok": owner.inputs_of_type(&types).iter().map(row_json).collect::<Vec<_>>()})
        }
        "names" => answer(owner.get(what(1)), |r| {
            json!([
                r.system_name(),
                r.second_name(),
                r.row_title(),
                r.choice_label(),
                r.key()
            ])
        }),
        "counts" => json!({"ok": owner.read(|rows| [
            rows.count_of(InputType::JoystickAxis),
            rows.count_of(InputType::JoystickButton),
            rows.count_of(InputType::JoystickHat),
        ])}),
        other => panic!("unknown op {other}"),
    }
}

#[test]
fn every_call_gives_python_s_answer_rows_notice_and_log() {
    let golden = golden();
    let mut checked = 0;
    for (case, steps) in golden["rows"].as_object().unwrap() {
        let fx = Fixture::new();
        take_logs();
        let (mut dict, mut labels) = (Value::Null, Value::Null);
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let at = format!("{case} #{n} {}", step["op"]);
            let changes = fx.owner.read(LogicalRows::changes);
            let got = call(&fx.owner, &step["op"]);
            let edited = fx.owner.read(LogicalRows::changes) != changes;
            let notices = fx.notices();
            let want_answer = if step.get("error").is_some() {
                json!({"error": step["error"]})
            } else {
                json!({"ok": step["ok"]})
            };
            assert_eq!(got, want_answer, "{at}: answer");
            if !step["dict"].is_null() {
                dict = step["dict"].clone();
            }
            if !step["labels"].is_null() {
                labels = step["labels"].clone();
            }
            assert_eq!(fx.owner.to_dict(), dict, "{at}: rows");
            let lookup: Vec<Value> = fx.owner.read(|rows| {
                rows.label_lookup()
                    .iter()
                    .map(|(l, i)| json!([l, ident_json(Some(*i))]))
                    .collect()
            });
            assert_eq!(Value::Array(lookup), labels, "{at}: labels");
            assert_eq!(json!(fx.owner.dirty()), step["dirty"], "{at}: dirty");
            assert_eq!(json!(edited), step["edited"], "{at}: edit note");
            assert_eq!(json!(notices), step["notices"], "{at}: notices");
            assert_eq!(json!(take_logs()), step["logs"], "{at}: log");
            checked += 1;
        }
    }
    assert!(checked > 600, "{checked} steps");
}

#[test]
fn the_file_steps_give_python_s_file_rows_and_notices() {
    let golden = golden();
    let fx = Fixture::new();
    let path = fx.owner.file.path().unwrap();
    let home = fx.home.display().to_string();
    let scrub = |v: Value| -> Value {
        crate::pyjson::parse(&v.to_string().replace(&home.replace('\\', "\\\\"), "<HOME>")).unwrap()
    };
    let file_now = || -> Value {
        match std::fs::read_to_string(&path) {
            Err(_) => Value::Null,
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(doc) => doc
                    .get(crate::logical_store::KEY)
                    .cloned()
                    .unwrap_or(Value::Null),
                Err(_) => json!({"text": text}),
            },
        }
    };
    for step in golden["files"]["steps"].as_array().unwrap() {
        let label = step["step"].as_str().unwrap();
        take_logs();
        let got: Value = match label {
            "load_missing" | "load_with_unreadable" | "load_damaged" => {
                json!({"ok": fx.owner.load_file().unwrap()})
            }
            "save_if_dirty_clean" => json!({"ok": fx.owner.save_if_dirty("").unwrap()}),
            "save_if_dirty" => json!({"ok": fx.owner.save_if_dirty("Edit").unwrap()}),
            "create" => {
                fx.owner.edit(|rows| {
                    rows.create(InputType::JoystickButton, None, None, "", "", None)
                        .unwrap();
                });
                let made = fx.owner.edit(|rows| {
                    rows.create(InputType::JoystickAxis, None, None, "Roll", "G", None)
                        .unwrap()
                });
                json!({"ok": made.label})
            }
            "edit_then_save" => {
                fx.owner.edit(|rows| {
                    rows.create(InputType::JoystickHat, None, None, "", "", None)
                        .unwrap();
                });
                json!({"ok": fx.owner.save("").unwrap()})
            }
            "reload_other_path" => {
                assert!(!fx.owner.file_replaced(&path.with_file_name("other.json")));
                json!({"ok": null})
            }
            "reload_replaced" => {
                assert!(fx.owner.file_replaced(&path));
                json!({"ok": null})
            }
            other => panic!("unknown step {other}"),
        };
        let notices = fx.notices();
        assert_eq!(scrub(got), step["answer"], "{label}: answer");
        assert_eq!(fx.owner.to_dict(), step["dict"], "{label}: rows");
        assert_eq!(json!(fx.owner.dirty()), step["dirty"], "{label}: dirty");
        let unreadable: Vec<Value> = fx
            .owner
            .unreadable()
            .into_iter()
            .map(|(i, e)| json!([i, e]))
            .collect();
        assert_eq!(
            Value::Array(unreadable),
            step["unreadable"],
            "{label}: kept"
        );
        assert_eq!(json!(notices), step["notices"], "{label}: notices");
        assert_eq!(file_now(), step["file"], "{label}: file");
        // The steps that changed the file by hand, between the recorded steps.
        match label {
            "save_if_dirty" => {
                let mut doc = read_json(&path).unwrap();
                let controls = doc
                    .get_mut(crate::logical_store::KEY)
                    .and_then(|l| l.get_mut("controls"))
                    .and_then(Value::as_array_mut)
                    .unwrap();
                controls.insert(1, json!({"type": "keyboard", "id": 1}));
                controls.push(json!({"type": "button", "id": "x"}));
                std::fs::write(&path, Value::Object(doc).to_string()).unwrap();
            }
            "reload_other_path" => std::fs::write(&path, "{ not json").unwrap(),
            "load_damaged" => std::fs::write(
                &path,
                json!({"logical-device": {"controls": [{"type": "axis", "id": 2, "label": "Two"}], "groups": ["Z"]}}).to_string(),
            )
            .unwrap(),
            _ => {}
        }
    }
    // The reload said itself by hand: the Logical page drops its Undo steps and redraws.
    assert!(lock(&fx.sent)
        .iter()
        .any(|s| s.contains("LogicalDeviceReloaded")));
}

// -- the contract --------------------------------------------------------------------------

#[test]
fn the_contract_calls_name_controls_by_label() {
    let fx = Fixture::new();
    let owner: &dyn LogicalStoreOwner = &*fx.owner;
    assert_eq!(
        owner.create_many("button", 3, " Stick ", ""),
        vec!["Button 1", "Button 2", "Button 3"]
    );
    assert!(owner.create_many("keyboard", 1, "", "").is_empty());
    owner.set_user_label("Button 2", " Fire ").unwrap();
    owner.place("Button 3", "", Some("Button 1")).unwrap();
    let err = owner.delete("Nope").unwrap_err();
    assert_eq!(err.to_string(), "No input exists for 'Nope'.");
    let memo = owner.memento();
    owner.delete("Button 1").unwrap();
    owner.delete_group("Stick");
    owner.sort_groups();
    owner.sort_within("user");
    owner.restore(&memo);
    assert_eq!(owner.memento(), memo);
    assert_eq!(owner.owner_name(), "logical_store");
    take_logs();
}

/// R20: `LogicalDevice.changed()` calls `note_edit()`, the one global edit count, so a
/// Logical Device edit moves the open profile's count (the title's "*" and the recovery tick);
/// an edit that changes no row does not.
#[test]
fn a_logical_device_edit_moves_the_open_profiles_edit_count() {
    use crate::profile_model::OutsideEdits;
    let fx = Fixture::new();
    let before = OutsideEdits::program().count();
    fx.owner.edit(|rows| {
        rows.create(InputType::JoystickButton, None, None, "", "", None)
            .unwrap();
    });
    // Other tests share the program's count: at least this edit's one.
    assert!(OutsideEdits::program().count() > before);
    take_logs();
}

// -- 06 S78: the cap, the lowest free number, the numeric sort -----------------------------

fn bare_rows() -> LogicalRows {
    LogicalRows::new(counting_ids(), LogicalValues::default())
}

fn ids_of(rows: &LogicalRows) -> Vec<i64> {
    rows.ordered().iter().map(|r| r.id).collect()
}

/// 06 S78: one "add" makes at most 180 controls; a count past it, or below 0, is clamped.
#[test]
fn adding_controls_stops_at_180_at_once() {
    let mut rows = bare_rows();
    let made = rows
        .create_many(InputType::JoystickButton, 500, "", "")
        .unwrap();
    assert_eq!(made.len(), 180);
    assert_eq!(rows.count_of(InputType::JoystickButton), 180);
    assert_eq!(made.last().map(|r| r.id), Some(180));
    assert!(rows
        .create_many(InputType::JoystickAxis, -3, "", "")
        .unwrap()
        .is_empty());
    take_logs();
}

/// 06 S78: after a delete, the next control takes the lowest free number (not the highest
/// plus one), and a control brought in with a number already taken (Device Pack) also gets
/// the lowest free number.
#[test]
fn a_new_control_takes_the_lowest_free_number() {
    let mut rows = bare_rows();
    rows.create_many(InputType::JoystickButton, 5, "", "")
        .unwrap();
    rows.delete(Ref::Label("Button 2")).unwrap();
    rows.delete(Ref::Label("Button 4")).unwrap();
    let next = rows
        .create(InputType::JoystickButton, None, None, "", "", None)
        .unwrap();
    assert_eq!((next.id, next.label.as_str()), (2, "Button 2"));
    let brought = rows
        .create(
            InputType::JoystickButton,
            Some(5),
            None,
            "",
            "",
            Some("pack-uid"),
        )
        .unwrap();
    assert_eq!(
        brought.id, 4,
        "a taken number gives way to the lowest free one"
    );
    // Numbers are per type: the first axis is Axis 1 however many buttons there are.
    let axis = rows
        .create(InputType::JoystickAxis, None, None, "", "", None)
        .unwrap();
    assert_eq!(axis.id, 1);
    take_logs();
}

/// The numbers a load gives, by label, as Save writes them.
fn saved_numbers(rows: &LogicalRows) -> Vec<(String, i64)> {
    rows.to_dict()["controls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["label"].as_str().unwrap().to_owned(),
                c["id"].as_i64().unwrap(),
            )
        })
        .collect()
}

/// C2 (Q3c's O2): two controls are Button 1, a third is Button 2. The copy gets a number no
/// control of the file has, once, and the load warning names it; Button 2 keeps its number,
/// so the Save writes it as it was.
#[test]
fn a_duplicate_number_is_renumbered_once_and_named_and_no_later_control_moves() {
    let file = crate::pyjson::parse(include_str!(
        "testdata/q3c-O2-logical-two-controls-one-number.json"
    ))
    .expect("the file reads");
    let mut rows = bare_rows();
    rows.load_dict(&file["logical-device"], false);
    let want = [("Button 1", 1), ("Button 1 copy", 3), ("Button 2", 2)];
    assert_eq!(saved_numbers(&rows), want.map(|(l, n)| (l.to_owned(), n)));
    assert_eq!(
        rows.load_warnings,
        [
            "1 Logical Device control had the same number as another; it was given a new number \
          and kept: Button 1 copy (Button 1 is now Button 3)."
        ]
    );
    assert!(rows.unreadable.is_empty());
    assert!(!rows.dirty());
    take_logs();
}

/// Several copies, of two types: each is named once, in file order, and no control that was
/// fine moves.
#[test]
fn every_renumbered_control_is_named_in_one_line() {
    let mut rows = bare_rows();
    rows.load_dict(
        &json!({"controls": [
            {"type": "button", "id": 1, "label": "A"},
            {"type": "button", "id": 1, "label": "B"},
            {"type": "axis", "id": 2, "label": "X"},
            {"type": "axis", "id": 2, "label": "Y"},
            {"type": "button", "id": 2, "label": "C"},
            {"type": "axis", "id": 1, "label": "Z"},
        ], "groups": []}),
        false,
    );
    let want = [("A", 1), ("B", 3), ("X", 2), ("Y", 3), ("C", 2), ("Z", 1)];
    let mut got = saved_numbers(&rows);
    got.sort();
    let mut want = want.map(|(l, n)| (l.to_owned(), n)).to_vec();
    want.sort();
    assert_eq!(got, want);
    assert_eq!(
        rows.load_warnings,
        [
            "2 Logical Device controls had the same number as others; they were given new numbers \
          and kept: B (Button 1 is now Button 3), Y (Axis 2 is now Axis 3)."
        ]
    );
    take_logs();
}

/// V2e: a control's system name ("Button 3") and the "No such control" words come from the one
/// control word. For the three kinds a file can hold the strings are exactly what they were, so
/// no saved label stops matching (a user label equal to the system name is still cleaned away);
/// a kind a file can't hold yet is never named by a code spelling like "Virtual_button".
#[test]
fn a_control_is_named_by_the_one_control_word_in_its_system_name_and_the_missing_words() {
    let row = |kind| LogicalRow {
        kind,
        id: 3,
        label: String::new(),
        uid: String::new(),
        user_label: "Button 3".to_owned(),
        group: String::new(),
        hide_system: false,
    };
    for (kind, name) in [
        (InputType::JoystickAxis, "Axis 3"),
        (InputType::JoystickButton, "Button 3"),
        (InputType::JoystickHat, "Hat 3"),
    ] {
        assert_eq!(row(kind).system_name(), name, "{kind:?}");
    }
    // A user label equal to the system name is not a second name.
    assert_eq!(row(InputType::JoystickButton).second_name(), "");
    assert_eq!(row(InputType::JoystickAxis).second_name(), "Button 3");
    for (kind, word) in [
        (InputType::JoystickAxis, "Axis"),
        (InputType::JoystickButton, "Button"),
        (InputType::JoystickHat, "Hat"),
        (InputType::VirtualButton, "Virtual button"),
        (InputType::Keyboard, "Key"),
        (InputType::Mouse, "Mouse button"),
        (InputType::Invalid, "Input"),
    ] {
        assert_eq!(row(kind).system_name(), format!("{word} 3"), "{kind:?}");
        match Ident::new(kind, 3).missing() {
            RowsError::Key(text) => assert_eq!(text, format!("No such control: {word} 3")),
            other => panic!("{kind:?}: {other:?}"),
        }
    }
}

/// V2e: the name in the renumber line, for every kind (a file can't hold a virtual button, a key
/// or a mouse button yet, but the name is one owner's, and a code spelling like "Virtual_button"
/// is never shown): the words the OSC page's line uses.
#[test]
fn the_renumber_name_of_every_kind_is_the_one_control_word() {
    use crate::logical_rows::moved_name;
    for (kind, word) in [
        (InputType::VirtualButton, "Virtual button"),
        (InputType::Keyboard, "Key"),
        (InputType::Mouse, "Mouse button"),
        (InputType::Invalid, "Input"),
        (InputType::JoystickButton, "Button"),
        (InputType::JoystickAxis, "Axis"),
        (InputType::JoystickHat, "Hat"),
    ] {
        assert_eq!(
            moved_name("", kind, 1, 3),
            format!("{word} 1 is now {word} 3"),
            "{kind:?}"
        );
        assert_eq!(
            moved_name("A", kind, 2, 4),
            format!("A ({word} 2 is now {word} 4)"),
            "{kind:?}"
        );
    }
}

/// V2e: the renumber line names a control by the one control word (`InputType::control_word`).
/// A Logical Device file holds axes, buttons and hats only, so the editor's load is tried with
/// those; the Run's is `wiring::tests::logical::load_names_every_renumbered_kind_by_the_one_control_word`.
#[test]
fn the_renumber_line_names_every_kind_by_the_one_control_word() {
    for (kind, word) in [("button", "Button"), ("axis", "Axis"), ("hat", "Hat")] {
        let mut rows = bare_rows();
        rows.load_dict(
            &json!({"controls": [
                {"type": kind, "id": 1, "label": "A"},
                {"type": kind, "id": 1, "label": "B"},
            ], "groups": []}),
            false,
        );
        assert_eq!(
            rows.load_warnings,
            [format!(
                "1 Logical Device control had the same number as another; it was given a new \
                 number and kept: B ({word} 1 is now {word} 2)."
            )],
            "{kind}"
        );
        take_logs();
    }
}

/// V2b (the lead's b): two controls whose uids differ only in capitals are one uid (C3's
/// canonical case), so the second is skipped, and the note names the first; a true duplicate
/// (the same text) keeps today's note. The editor's load; the Run's is
/// `wiring::tests::logical::a_uid_that_differs_only_in_capitals_is_named_with_the_first_row`.
#[test]
fn a_uid_that_differs_only_in_capitals_is_named_with_the_first_control() {
    let mut rows = bare_rows();
    rows.load_dict(
        &json!({"controls": [
            {"type": "button", "id": 7, "label": "Button 7", "uid": "AAAAAAAA-0000-4000-8000-00000000000B"},
            {"type": "button", "id": 8, "label": "Button 8", "uid": "aaaaaaaa-0000-4000-8000-00000000000b"},
            {"type": "button", "id": 9, "label": "Button 9", "uid": "AAAAAAAA-0000-4000-8000-00000000000B"},
        ], "groups": []}),
        false,
    );
    assert_eq!(saved_numbers(&rows), [("Button 7".to_owned(), 7)]);
    assert_eq!(
        rows.load_warnings,
        [
            "Logical Device control Button 8 skipped: its uid differs from Button 7's only in \
             capitals, so it is the same uid. It is kept in the file as it is.",
            "Logical Device control Button 9 skipped: a control with the same uid is already \
             there. It is kept in the file as it is.",
        ]
    );
    assert_eq!(
        rows.unreadable.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        [1, 2]
    );
    take_logs();
}

/// 06 S78: sorting compares names by number, so "Button 2" comes before "Button 10" (a text
/// sort would put 10, 11 and 12 between 1 and 2), and the same holds for the user's names.
#[test]
fn sorting_by_name_puts_button_2_before_button_10() {
    let mut rows = bare_rows();
    rows.create_many(InputType::JoystickButton, 12, "", "")
        .unwrap();
    // Reverse the order: each control moved to the end, 12 first.
    for id in (1..=12).rev() {
        rows.place(Ref::Label(&format!("Button {id}")), "", None)
            .unwrap();
    }
    assert_eq!(ids_of(&rows), (1..=12).rev().collect::<Vec<_>>());
    rows.sort_within("user");
    assert_eq!(ids_of(&rows), (1..=12).collect::<Vec<_>>());

    // The user's names sort by their numbers too, whatever the control's own number.
    let mut named = bare_rows();
    named
        .create_many(InputType::JoystickButton, 2, "", "")
        .unwrap();
    named
        .set_user_label(Ref::Label("Button 1"), "Flap 10")
        .unwrap();
    named
        .set_user_label(Ref::Label("Button 2"), "Flap 2")
        .unwrap();
    named.sort_within("user");
    assert_eq!(ids_of(&named), vec![2, 1]);
    take_logs();
}

// -- races ---------------------------------------------------------------------------------

/// The Run's threads write values and read the device while the page edits the rows: every
/// read sees whole rows (unique labels and uids, every value of a control the device has),
/// nothing is lost or torn, and Stop's reset reaches the page and the Run alike.
#[test]
fn race_edits_against_the_run_reading_and_writing_values() {
    let fx = Fixture::new();
    fx.owner.edit(|rows| {
        rows.create_many(InputType::JoystickAxis, 4, "", "")
            .unwrap();
    });
    let run = fx.owner.run_device();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reads = Arc::new(AtomicUsize::new(0));
    let torn: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut workers = Vec::new();
    for n in 0..3u32 {
        let owner = Arc::clone(&fx.owner);
        let run = run.clone();
        let (stop, reads, torn) = (Arc::clone(&stop), Arc::clone(&reads), Arc::clone(&torn));
        workers.push(
            crate::threads::start(
                &format!("ld-race-{n}"),
                move || {
                    while !stop.load(Ordering::SeqCst) {
                        run.update(InputType::JoystickAxis, 1, InputValue::Axis(0.5));
                        let _ =
                            owner.nudge(Ref::Ident(Ident::new(InputType::JoystickAxis, 2)), 0.1);
                        let dict = owner.to_dict();
                        let controls = dict["controls"].as_array().unwrap();
                        let mut uids: Vec<&str> = controls
                            .iter()
                            .map(|c| c["uid"].as_str().unwrap())
                            .collect();
                        uids.sort_unstable();
                        uids.dedup();
                        if uids.len() != controls.len() {
                            lock(&torn).push(format!("{dict}"));
                        }
                        let device = owner.run_device();
                        let mut labels: Vec<String> = device
                            .controls()
                            .iter()
                            .map(|c| device.choice_label(c.input_type, c.id))
                            .collect();
                        let all = labels.len();
                        labels.sort_unstable();
                        labels.dedup();
                        if all != labels.len() {
                            lock(&torn).push("a torn Run device".into());
                        }
                        reads.fetch_add(1, Ordering::SeqCst);
                    }
                },
                None,
            )
            .expect("a thread"),
        );
    }
    for round in 0..200 {
        fx.owner.edit(|rows| {
            let made = rows
                .create(InputType::JoystickButton, None, None, "", "", None)
                .unwrap();
            if round % 3 == 0 {
                rows.delete(Ref::Ident(made.ident())).unwrap();
            }
            rows.sort_within("user");
        });
    }
    // Let the readers see the last rows too.
    while reads.load(Ordering::SeqCst) < 30 {
        thread::yield_now();
    }
    stop.store(true, Ordering::SeqCst);
    for worker in workers {
        assert!(worker.wait(Duration::from_secs(20)), "the reader stopped");
    }
    assert!(lock(&torn).is_empty(), "{:?}", lock(&torn));
    // The Run's writes reached the rows, then Stop puts both back to rest.
    assert_eq!(
        fx.owner.value(Ref::Label("Axis 1")).unwrap(),
        InputValue::Axis(0.5)
    );
    fx.owner.reset_values();
    assert_eq!(
        run.value(InputType::JoystickAxis, 2),
        Some(InputValue::Axis(0.0))
    );
    // 200 edits in one burst: one notice.
    assert_eq!(fx.notices(), 1);
    assert_eq!(
        fx.owner.read(|r| r.count_of(InputType::JoystickButton)),
        133
    );
}

/// A reload after Restore while another thread edits: each lands whole; the rows end as one
/// of the two, never a mix, and the uid of every row is unique.
#[test]
fn race_a_reload_against_edits_lands_whole() {
    let fx = Fixture::new();
    let path = fx.owner.file.path().unwrap();
    fx.owner.edit(|rows| {
        rows.create_many(InputType::JoystickButton, 5, "A", "")
            .unwrap();
    });
    assert!(fx.owner.save("").unwrap());
    let editor = {
        let owner = Arc::clone(&fx.owner);
        crate::threads::start(
            "ld-editor",
            move || {
                for _ in 0..100 {
                    owner.edit(|rows| {
                        if let Ok(made) =
                            rows.create(InputType::JoystickHat, None, None, "", "B", None)
                        {
                            let _ = rows.place(Ref::Ident(made.ident()), "A", None);
                        }
                    });
                    thread::yield_now();
                }
            },
            None,
        )
        .expect("a thread")
    };
    for _ in 0..25 {
        let _ = fx.owner.file_replaced(&path);
        let dict = fx.owner.to_dict();
        let controls = dict["controls"].as_array().unwrap();
        let buttons = controls.iter().filter(|c| c["type"] == "button").count();
        assert_eq!(buttons, 5, "the file's rows are there whole");
        let mut uids: Vec<&str> = controls
            .iter()
            .map(|c| c["uid"].as_str().unwrap())
            .collect();
        uids.sort_unstable();
        let all = uids.len();
        uids.dedup();
        assert_eq!(all, uids.len());
    }
    assert!(editor.wait(Duration::from_secs(20)), "the editor stopped");
    // The last reload or the edits after it; the file's rows always.
    let _ = fx.notices();
    assert!(fx.owner.dirty() || fx.owner.read(|r| r.count_of(InputType::JoystickHat)) == 0);
}

/// A save that started before an edit leaves the edit to save (saving and editing never ran at the same time before).
#[test]
fn an_edit_during_a_save_stays_to_save() {
    let fx = Fixture::new();
    fx.owner.edit(|rows| {
        rows.create(InputType::JoystickAxis, None, None, "", "", None)
            .unwrap();
    });
    let (to_dict, unreadable, revision) = fx
        .owner
        .read(|rows| (rows.to_dict(), rows.unreadable.clone(), rows.changes()));
    fx.owner
        .edit(|rows| rows.set_user_label(Ref::Label("Axis 1"), "Roll"))
        .unwrap();
    assert!(fx.owner.file.save_rows(&to_dict, &unreadable, "").unwrap());
    // What `save` does after the write.
    let saved_now = fx.owner.read(|rows| rows.changes()) == revision;
    assert!(!saved_now);
    assert!(fx.owner.save("").unwrap());
    assert!(!fx.owner.dirty());
}

/// The timer: a burst of edits from a worker sends once on the main thread; a page that sends
/// logicalDeviceModified by hand after its change drops the pending send.
#[test]
fn the_notice_is_one_per_burst_and_none_after_a_hand_sent_one() {
    let fx = Fixture::new();
    let owner = Arc::clone(&fx.owner);
    let worker = crate::threads::start(
        "ld-worker",
        move || {
            for _ in 0..10 {
                owner.edit(|rows| rows.ensure_group(&format!("G{}", rows.group_names().len())));
            }
        },
        None,
    )
    .expect("a thread");
    assert!(worker.wait(Duration::from_secs(10)), "joined");
    assert_eq!(fx.notices(), 1);
    fx.owner.edit(|rows| rows.sort_groups());
    fx.owner
        .hub
        .send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
    // The hand-sent one only.
    assert_eq!(fx.notices(), 1);
    fx.owner.edit(LogicalRows::sort_groups);
    assert_eq!(fx.notices(), 1);
}

// -- made in memory, not saved (an insert's Create; contract D-OWNERS 1.1) ------------------
// Each fails on f8c8078d3: there is no `add_unsaved`, `take_out_unsaved` or `put_back_unsaved`.

/// The Logical Device's file as it is now (None: no file yet).
fn file_controls(fx: &Fixture) -> Option<Value> {
    let path = fx.owner.file_path().expect("a path");
    read_json(&path).map(Value::Object)
}

/// 16 S197, 09 S200, D-Q10 a: an input an insert makes is in memory only (the title's `*`), the Logical page is
/// told, and the next save writes it.
#[test]
fn a_logical_input_added_unsaved_is_dirty_and_written_by_the_next_save() {
    let fx = Fixture::new();
    fx.owner.load_file().expect("reads");
    let uid = "4f1c0000000000000000000000000abc";
    let made = fx
        .owner
        .add_unsaved(InputType::JoystickButton, 3, uid)
        .expect("made");
    assert_eq!((made.id, made.uid.as_str()), (3, uid));
    assert!(fx.owner.dirty());
    assert_eq!(fx.notices(), 1);
    assert_eq!(file_controls(&fx), None, "nothing is saved yet");
    assert!(fx.owner.save_if_dirty("").expect("saved"));
    assert!(!fx.owner.dirty());
    let held = file_controls(&fx).expect("the file");
    assert!(held.to_string().contains(uid), "{held}");
}

/// The insert's Undo takes it out in memory, its Redo puts the same control back; each a second time changes
/// nothing.
#[test]
fn an_inserts_logical_input_goes_with_undo_and_comes_back_with_redo() {
    let fx = Fixture::new();
    let uid = "4f1c0000000000000000000000000abc";
    let made = fx
        .owner
        .add_unsaved(InputType::JoystickButton, 3, uid)
        .expect("made");
    fx.owner
        .edit(|rows| rows.set_user_label(Ref::Label(&made.label), "Gear"))
        .expect("named");
    let row = fx.owner.by_uid(uid).expect("there").to_json();
    assert!(fx.owner.save("").expect("saved"));
    fx.notices();
    assert!(fx.owner.take_out_unsaved(uid));
    assert!(fx.owner.by_uid(uid).is_none());
    assert!(fx.owner.dirty(), "taken out in memory, to save");
    assert!(!fx.owner.take_out_unsaved(uid), "not there: nothing");
    assert_eq!(fx.owner.put_back_unsaved(&row), Ok(None));
    assert_eq!(fx.owner.by_uid(uid).expect("back").to_json(), row);
    assert_eq!(
        fx.owner.put_back_unsaved(&row),
        Ok(None),
        "there already: nothing"
    );
    assert_eq!(fx.owner.ordered().len(), 1);
    assert!(fx.notices() >= 1);
}

/// The lead's Q4 d: a Redo whose label another control took meanwhile gets the next free label, and says which.
#[test]
fn a_logical_input_put_back_whose_label_was_taken_comes_back_under_the_next_free_label() {
    let fx = Fixture::new();
    let uid = "4f1c0000000000000000000000000abc";
    let made = fx
        .owner
        .add_unsaved(InputType::JoystickButton, 3, uid)
        .expect("made");
    let row = made.to_json();
    assert!(fx.owner.take_out_unsaved(uid));
    fx.owner
        .edit(|rows| {
            rows.create(
                InputType::JoystickButton,
                Some(7),
                Some(&made.label),
                "",
                "",
                None,
            )
        })
        .expect("another takes the label");
    let came_back = fx.owner.put_back_unsaved(&row).expect("put back");
    let back = fx.owner.by_uid(uid).expect("back");
    assert_ne!(back.label, made.label);
    assert_eq!(came_back, Some(back.label.clone()));
    assert_eq!(back.id, 3);
}

/// An in-place replace that would give a control another's label or number is refused, and nothing changes.
#[test]
fn an_in_place_replace_onto_another_controls_label_is_refused() {
    let fx = Fixture::new();
    for n in 1..=2 {
        fx.owner
            .add_unsaved(InputType::JoystickButton, n, &format!("u{n}"))
            .expect("made");
    }
    let before = fx.owner.to_dict();
    let mut clash = fx.owner.by_uid("u2").expect("2").to_json();
    clash["label"] = json!("Button 1");
    assert!(fx.owner.replace_unsaved(&clash).is_err());
    assert_eq!(fx.owner.to_dict(), before);
    assert_eq!(
        fx.owner
            .replace_unsaved(&json!({"uid": "nope", "type": "button", "id": 9, "label": "X"})),
        Ok(false)
    );
}
