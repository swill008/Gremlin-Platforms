// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the steps in `testdata/options_golden.json` were run through the real
//! The old device_map_options code (saved answers, kept by hand); every step's result, raise
//! and changed settings must be the same here.

use std::collections::BTreeMap;
use std::sync::Arc;

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::{Config, Value};
use serde_json::{json, Value as Json};

use super::*;

const GOLDEN: &str = include_str!("../testdata/options_golden.json");

struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_config() -> (Dir, Config) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin_h23_opts_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let clock = VirtualClock::new(std::time::SystemTime::UNIX_EPOCH, std::time::Duration::ZERO);
    let cfg = Config::open(dir.join("configuration.json"), Arc::new(clock));
    (Dir(dir), cfg)
}

/// Every setting of the section as `group/name -> value`.
fn snapshot(cfg: &Config) -> BTreeMap<String, Json> {
    let mut out = BTreeMap::new();
    for g in cfg.groups(SECTION, false) {
        for n in cfg.entries(SECTION, &g, false) {
            out.insert(
                format!("{g}/{n}"),
                json_of(&cfg.value(SECTION, &g, &n).unwrap()),
            );
        }
    }
    out
}

fn arg_str(a: &[Json], i: usize) -> String {
    a[i].as_str().unwrap_or("").to_owned()
}

fn arg(a: &[Json], i: usize) -> Json {
    match &a[i] {
        Json::String(s) if s == "NaN" => Json::Null, // NaN never reaches a stored number
        other => other.clone(),
    }
}

/// A NaN argument (the golden spells it "NaN"): handled by the callers that take numbers.
fn nan_arg(a: &[Json], i: usize) -> bool {
    a[i] == json!("NaN")
}

fn ok_json<T: Into<Json>>(r: Res<T>) -> Result<Json, OptionError> {
    r.map(Into::into)
}

fn run(cfg: &Config, op: &str, a: &[Json]) -> Result<Json, OptionError> {
    match op {
        "registered" => register(cfg).map(|()| Json::Null),
        "value" => value(cfg, &arg_str(a, 0)),
        "set_value" => set_value(cfg, &arg_str(a, 0), &a[1]).map(|()| Json::Null),
        "set" => set_slot(cfg, &arg_str(a, 0), &a[1]).map(|_| Json::Null),
        "favourites" => ok_json(favourites(cfg)),
        "toggle_favourite" => ok_json(toggle_favourite(cfg, &arg_str(a, 0))),
        "remove_favourite" => ok_json(remove_favourite(cfg, &arg_str(a, 0))),
        "favourites_shown" => Ok(json!(favourites_shown(cfg))),
        "side_panel_state" => side_panel_state(cfg, &arg_str(a, 0)).map(Json::Object),
        "set_side_panel_state" => ok_json(set_side_panel_state(cfg, &arg_str(a, 0), &a[1])),
        "props_split" => ok_json(props_split(cfg)),
        "set_props_split" => {
            if nan_arg(a, 0) {
                // float('nan') is a float: clamp_split treats NaN as the default, but
                // set_props_split compares it with the stored share.
                return ok_json(set_props_split_f64(cfg, f64::NAN));
            }
            ok_json(set_props_split(cfg, &arg(a, 0)))
        }
        "print_area_shown" => ok_json(print_area_shown(cfg)),
        "set_print_area_shown" => ok_json(set_print_area_shown(cfg, &a[0])),
        "props_shown" => ok_json(props_shown(cfg)),
        "set_props_shown" => ok_json(set_props_shown(cfg, &a[0])),
        "options_groups_width" => ok_json(options_groups_width(cfg)),
        "set_options_groups_width" => {
            if nan_arg(a, 0) {
                return Ok(json!(false)); // round(nan) is a ValueError: caught, False
            }
            ok_json(set_options_groups_width(cfg, &arg(a, 0)))
        }
        "reset_panels" => reset_panels(cfg).map(|()| Json::Null),
        "styles" => ok_json(styles(cfg)),
        "save_style" => ok_json(save_style(cfg, &arg_str(a, 0), &arg_str(a, 1), &a[2])),
        "delete_style" => ok_json(delete_style(cfg, &arg_str(a, 0), &arg_str(a, 1))),
        "rename_style" => ok_json(rename_style(
            cfg,
            &arg_str(a, 0),
            &arg_str(a, 1),
            &arg_str(a, 2),
        )),
        "raw" => {
            let v = raw_value(&a[2]);
            cfg.set(SECTION, &arg_str(a, 0), &arg_str(a, 1), v)
                .map(|()| Json::Null)
                .map_err(|e| OptionError::Refused(e.to_string()))
        }
        "raw_global" => cfg
            .set(
                "global",
                "internal",
                &arg_str(a, 0),
                Value::Text(arg_str(a, 1)),
            )
            .map(|()| Json::Null)
            .map_err(|e| OptionError::Refused(e.to_string())),
        "values" => Ok(Json::Array(
            values(cfg)
                .into_iter()
                .map(|(k, v)| json!([k, v]))
                .collect(),
        )),
        "groups" => Ok(Json::Array(groups(&|g| {
            GOLDEN_TITLES.with(|t| t.borrow().1[g].clone())
        }))),
        "entries" => Ok(Json::Array(entries(&|n| {
            GOLDEN_TITLES.with(|t| t.borrow().0[n].clone())
        }))),
        "pane_group" => ok_json(pane_group(cfg)),
        "set_pane_group" => ok_json(set_pane_group(cfg, &arg_str(a, 0)).map(|_| Json::Null)),
        other => panic!("unknown op {other}"),
    }
}

/// `cfg.set(S, group, name, <python object>)` as the generator's "raw" step does it.
fn raw_value(v: &Json) -> Value {
    match v {
        Json::Number(n) if n.is_f64() => Value::Float(n.as_f64().unwrap()),
        Json::Number(n) => Value::Int(n.as_i64().unwrap()),
        other => Value::Json(other.clone()),
    }
}

/// `set_props_split(float('nan'))`: no float conversion error, the share is the default.
fn set_props_split_f64(cfg: &Config, share: f64) -> Res<bool> {
    let new = if share.is_nan() {
        PROPS_SPLIT_DEFAULT
    } else {
        share
    };
    if new == props_split(cfg)? {
        return Ok(false);
    }
    cfg.set(SECTION, PANELS_GROUP, PROPS_SPLIT_KEY, Value::Float(new))
        .map_err(|e| OptionError::Refused(e.to_string()))?;
    Ok(true)
}

thread_local! {
    static GOLDEN_TITLES: std::cell::RefCell<(BTreeMap<String, String>, BTreeMap<String, String>)> =
        const { std::cell::RefCell::new((BTreeMap::new(), BTreeMap::new())) };
}

fn same_value(rust: &Json, python: &Json) -> bool {
    // The old program's JSON has 1.0 as a float and 1 as an int; so does serde (kept apart).
    rust == python
}

#[test]
fn every_step_matches_python() {
    let golden: Json = gremlin_core::pyjson::parse(GOLDEN).unwrap();
    let titles = |key: &str| -> BTreeMap<String, String> {
        golden["titles"][key]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect()
    };
    GOLDEN_TITLES.with(|t| *t.borrow_mut() = (titles("entries"), titles("groups")));
    let (_dir, cfg) = temp_config();
    let mut prev = snapshot(&cfg);
    for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let op = step["op"].as_str().unwrap();
        let args = step["args"].as_array().unwrap();
        let got = run(&cfg, op, args);
        let label = format!("step {n}: {op} {args:?}");
        match (&got, step.get("raised")) {
            (Ok(v), None) => {
                if op == "set" || op == "registered" || op == "raw" || op == "raw_global" {
                    // These return None in the old program.
                    assert_eq!(step["result"], Json::Null, "{label}");
                } else if op == "set_value" || op == "reset_panels" || op == "set_pane_group" {
                    assert_eq!(step["result"], Json::Null, "{label}");
                } else {
                    assert!(
                        same_value(v, &step["result"]),
                        "{label}: {v} != {}",
                        step["result"]
                    );
                }
            }
            (Err(e), Some(raised)) => {
                let (what, text) = (raised[0].as_str().unwrap(), raised[1].as_str().unwrap());
                match e {
                    OptionError::NotFound(k) => {
                        assert_eq!(what, "not found", "{label}");
                        assert_eq!(text, format!("'{k}'"), "{label}");
                    }
                    OptionError::Refused(t) => {
                        assert_eq!(what, "refused", "{label}");
                        // The core settings word their type error in plain words, not
                        // as the saved answer does ("expted: 'PropertyType.Int' got
                        // '<class ...>'"; questions 13 a / 22 a).
                        assert!(t.starts_with("The setting needs "), "{label}: {t}");
                        assert!(!t.contains("PropertyType") && !t.contains("<class"), "{t}");
                    }
                }
            }
            (Ok(v), Some(raised)) => {
                panic!("{label}: Rust returned {v}, the golden raised {raised}")
            }
            (Err(e), None) => panic!(
                "{label}: Rust raised {e:?}, the golden returned {}",
                step["result"]
            ),
        }
        let now = snapshot(&cfg);
        let changed: BTreeMap<String, Json> = now
            .iter()
            .filter(|(k, v)| prev.get(*k) != Some(*v))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let want: BTreeMap<String, Json> = step["changed"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        assert_eq!(changed, want, "{label}: settings changed");
        prev = now;
    }
}

#[test]
fn python_numbers() {
    use super::super::pynum::*;
    assert_eq!(float_of_str(" 1_0.5 "), Some(10.5));
    assert_eq!(float_of_str("_1"), None);
    assert_eq!(float_of_str("1__0"), None);
    assert_eq!(float_of_str("-Infinity"), Some(f64::NEG_INFINITY));
    assert!(float_of_str("nan").unwrap().is_nan());
    assert_eq!(float_of_str("e5"), None);
    assert_eq!(float_of_str("1e5"), Some(1e5));
    assert_eq!(float_of_str("."), None);
    assert_eq!(float_of_str(""), None);
    assert_eq!(round_half_even(2.5), Some(2));
    assert_eq!(round_half_even(3.5), Some(4));
    assert_eq!(round_half_even(-2.5), Some(-2));
    assert_eq!(round_half_even(f64::NAN), None);
}

/// SUB-OPTIONS (01 S202, 07 S163, D-07-FIND-POOL-PLACE): Find axes and Filter the pool name
/// Press to find as their parent, and each follows it directly in the Editing rows. The old
/// code had no `parent` key and listed Filter the pool after Chip only.
#[test]
fn sub_options_follow_their_parent_in_the_rows() {
    let rows = entries(&|n| n.to_owned());
    let editing: Vec<(&str, Option<&str>)> = rows
        .iter()
        .filter(|r| r["group"] == "editing")
        .map(|r| (r["key"].as_str().unwrap(), r["parent"].as_str()))
        .collect();
    assert_eq!(
        editing,
        vec![
            ("undo-steps", None),
            ("rotate-snap", None),
            ("press-to-find", None),
            ("find-axes", Some("press-to-find")),
            ("find-filters-pool", Some("press-to-find")),
            ("mirror-pictures", None),
            ("chip-only", None),
        ]
    );
    // Every parent is a Bool of the same group that comes before its children.
    for (i, r) in rows.iter().enumerate() {
        if let Some(p) = r["parent"].as_str() {
            let at = rows
                .iter()
                .position(|x| x["key"] == p && x["group"] == r["group"]);
            assert!(
                at.is_some_and(|a| a < i && rows[a]["kind"] == "bool"),
                "{p}"
            );
        }
    }
}

/// LAST-DEVICE (07 S2, gripe 74): the window opens on the device it was last on. Nothing kept
/// reads as empty; a device is kept with its id; the same device again changes nothing; a
/// nameless one is refused.
/// The old code had no such setting, so the window always opened empty.
#[test]
fn the_last_device_is_kept_and_read_back() {
    let (dir, cfg) = temp_config();
    assert_eq!(last_device(&cfg).unwrap(), (String::new(), String::new()));
    assert!(set_last_device(&cfg, "Throttle", "{T-1}").unwrap());
    assert_eq!(
        last_device(&cfg).unwrap(),
        ("Throttle".to_owned(), "{T-1}".to_owned())
    );
    assert!(!set_last_device(&cfg, "Throttle", "{T-1}").unwrap());
    assert!(!set_last_device(&cfg, "", "{X}").unwrap());
    assert!(set_last_device(&cfg, "Stick", "").unwrap());
    assert_eq!(
        last_device(&cfg).unwrap(),
        ("Stick".to_owned(), String::new())
    );
    // The window's own settings are not touched (the golden's snapshot covers its section only).
    assert!(!snapshot(&cfg).keys().any(|k| k.contains("last-device")));
    drop(dir);
}

/// 2.1 (approved pictures 03, 04, 05, 07): the Binding Flow Editor's Setup and Action Library
/// panels open pinned the first time; the Device Mapping Editor's keep their own defaults.
/// Fails on the old code: every id but `chips` and `layers` read as closed and not pinned.
#[test]
fn the_flow_panels_open_pinned_the_first_time() {
    let (dir, cfg) = temp_config();
    let setup = side_panel_state(&cfg, "flow-setup").unwrap();
    assert_eq!(
        Json::Object(setup),
        json!({"width": 260, "pinned": true, "open": true})
    );
    let library = side_panel_state(&cfg, "flow-library").unwrap();
    assert_eq!(
        Json::Object(library),
        json!({"width": 300, "pinned": true, "open": true})
    );
    let layers = side_panel_state(&cfg, "layers").unwrap();
    assert_eq!(
        Json::Object(layers),
        json!({"width": 300, "pinned": false, "open": false})
    );
    drop(dir);
}

/// 2.1, 16 S59: the Device Mapping Editor's Reset Panels leaves the Binding Flow Editor's
/// panels alone, and the editor's Reset Panels (`reset_side_panels`) leaves the Device Mapping
/// Editor's, nor the editor's Keyboard Shortcuts pin. Fails on the old code: Reset Panels dropped every id but `shortcuts` and
/// `options`, and there was no `reset_side_panels`.
#[test]
fn each_editors_reset_panels_keeps_the_others() {
    let (dir, cfg) = temp_config();
    let narrow = json!({"width": 444, "pinned": false, "open": false});
    for id in ["chips", "flow-setup", "flow-library", "flow-shortcuts"] {
        assert!(set_side_panel_state(&cfg, id, &narrow).unwrap(), "{id}");
    }
    reset_panels(&cfg).unwrap();
    let chips = side_panel_state(&cfg, "chips").unwrap();
    assert_eq!(
        chips["width"],
        json!(260),
        "the Mapping Editor's own panel is reset"
    );
    for id in ["flow-setup", "flow-library", "flow-shortcuts"] {
        assert_eq!(
            side_panel_state(&cfg, id).unwrap()["width"],
            json!(444),
            "{id}"
        );
    }
    assert!(set_side_panel_state(&cfg, "chips", &narrow).unwrap());
    // The editor's Reset Panels: its two panels; its Keyboard Shortcuts pin stays.
    reset_side_panels(&cfg, &["flow-setup", "flow-library"]).unwrap();
    assert_eq!(
        side_panel_state(&cfg, "flow-shortcuts").unwrap()["width"],
        json!(444)
    );
    assert_eq!(
        side_panel_state(&cfg, "flow-setup").unwrap()["width"],
        json!(260)
    );
    assert_eq!(
        side_panel_state(&cfg, "flow-library").unwrap()["pinned"],
        json!(true)
    );
    assert_eq!(
        side_panel_state(&cfg, "chips").unwrap()["width"],
        json!(444)
    );
    drop(dir);
}
