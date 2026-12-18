// SPDX-License-Identifier: GPL-3.0-only

//! The Export and window-description fixes of D-XI-FIXES (08 S117-S133) that need the export
//! side's fakes: the safe write, the size limit, the name rule, a vJoy used as an input, what
//! the import window lists (keys, zoom, wire sentences). Each test says why the old code fails
//! it.

use std::collections::BTreeMap;
use std::fs;

use serde_json::json;

use super::*;
use crate::device_pack::describe::{brings, control_lines, moved_actions, wire_lines, zoom_text};
use crate::library_build::{gmap_name, readable_pack, DiskExport};

fn left_plan(fx: &Fixture) -> ExportPlan {
    plan_of(fx, &golden()["left"]["args"]).0.unwrap()
}

fn export_of<'a>(
    store: &'a dyn PackStore,
    env: &'a Env,
    world: &'a World<'a>,
    port: &'a DiskExport,
) -> PackExport<'a> {
    PackExport {
        store,
        env,
        world,
        port,
    }
}

fn empty_world(fx: &Fixture) -> World<'_> {
    World {
        fx,
        live: Vec::new(),
        rows: Vec::new(),
        traces: RefCell::new(Vec::new()),
    }
}

// ---- the name rule (14) ----

#[test]
fn the_extension_is_added_to_the_name_as_typed() {
    // Old code replaced what followed the last dot: "Throttle v2.1" became "Throttle v2.gmap"
    // and overwrote that file without asking.
    assert_eq!(gmap_name("Throttle v2.1"), "Throttle v2.1.gmap");
    assert_eq!(gmap_name("evo.txt"), "evo.txt.gmap");
    assert_eq!(gmap_name("VKB.Gladiator"), "VKB.Gladiator.gmap");
    assert_eq!(gmap_name("kept.gmap"), "kept.gmap");
    assert_eq!(gmap_name("Kept.GMAP"), "Kept.GMAP");
}

// ---- the safe write and the limit (15) ----

#[test]
fn a_file_that_cannot_be_read_back_never_replaces_the_old_one() {
    // Old code renamed the new file over the old one first and read it back after: the good
    // old file was gone and the new one was a file this program refuses to open.
    let fx = Fixture::new();
    let dest = fx.out.0.join("keep.gmap");
    fs::write(&dest, b"OLD").unwrap();
    let port = DiskExport {
        modules: fx.modules.0.clone(),
        ..DiskExport::default()
    };
    let refused = port.write_checked(&dest, b"junk", &readable_pack);
    assert!(
        matches!(refused, Err(SaveFailure::Unreadable(_))),
        "{refused:?}"
    );
    assert_eq!(fs::read(&dest).unwrap(), b"OLD");
    let names: Vec<String> = fs::read_dir(&fx.out.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec!["keep.gmap".to_owned()],
        "no temporary file is left"
    );
    // A readable file does replace it.
    let (_, good, _) = plan_of(&fx, &golden()["left"]["args"]);
    port.write_checked(&dest, &good, &readable_pack).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), good);
}

#[test]
fn a_device_over_the_limit_is_refused_before_anything_is_written() {
    // Old code wrote and renamed first, then said "could not be read back" without the reason.
    let fx = Fixture::new();
    let mut plan = left_plan(&fx);
    plan.note = "a".repeat(65 * 1024 * 1024);
    let (store, env) = (fx.store(), Env::new());
    let world = empty_world(&fx);
    let port = DiskExport {
        modules: fx.modules.0.clone(),
        ..DiskExport::default()
    };
    let export = export_of(&store, &env, &world, &port);
    let dest = fx.out.0.join("big.gmap");
    fs::write(&dest, b"OLD").unwrap();
    let why = export.build_pack(&plan).unwrap_err();
    assert!(
        why.starts_with("This device is too big for one file: "),
        "{why}"
    );
    assert!(
        why.ends_with(" MB, and the limit is 64 MB. Nothing was exported."),
        "{why}"
    );
    let result = export.write_pack(&plan, &dest);
    assert_eq!(result["ok"], json!(false));
    assert_eq!(result["error"], json!(why));
    assert_eq!(fs::read(&dest).unwrap(), b"OLD");
}

#[test]
fn what_export_left_out_is_in_its_answer() {
    // Old code had nowhere to say it: "Wrote" and nothing else.
    let fx = Fixture::new();
    let plan = left_plan(&fx);
    let (store, env) = (fx.store(), Env::new());
    let world = empty_world(&fx);
    let port = DiskExport {
        modules: fx.modules.0.clone(),
        ..DiskExport::default()
    };
    let export = export_of(&store, &env, &world, &port);
    let (data, mut info) = export.build_pack(&plan).unwrap();
    info.left_out = vec!["2 unfinished actions (Play Sound on Button 3)".to_owned()];
    let result = export.save_pack(&data, &info, &fx.out.0.join("said.gmap"));
    assert_eq!(result["ok"], json!(true), "{result}");
    assert_eq!(
        result["leftOut"],
        json!(["2 unfinished actions (Play Sound on Button 3)"])
    );
}

// ---- a vJoy used as an input (24) ----

#[test]
fn the_wires_of_a_vjoy_used_as_an_input_are_exported_like_a_sticks() {
    // Old code asked for the wires of the id "" (a vJoy row has none) and wrote none.
    let fx = Fixture::new();
    let store = fx.store();
    let path = store.module_file("vJoy 1", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        include_bytes!("../device_zip/testdata/inputs_vjoy1/module.json"),
    )
    .unwrap();
    let (env, model) = (Env::new(), profile());
    let world = empty_world(&fx);
    let port = DiskExport {
        modules: fx.modules.0.clone(),
        ..DiskExport::default()
    };
    let export = export_of(&store, &env, &world, &port);
    let plan = export
        .plan_pack("vJoy 1", None, &Doc::new(), Some(&model), "", &env)
        .unwrap();
    let modes = plan.wires["modes"].as_array().unwrap();
    assert!(!modes.is_empty(), "{}", plan.wires);
    assert!(!plan.no_profile);
    // With no profile open the file says so.
    let none = export
        .plan_pack("vJoy 1", None, &Doc::new(), None, "", &env)
        .unwrap();
    assert!(none.no_profile);
}

// ---- a locked module file (G14) ----

#[test]
fn a_locked_module_file_is_not_called_damaged_in_the_refusal_or_the_list() {
    let fx = Fixture::new();
    let mut store = fx.store();
    store.damage_text = "it can't be read ([Errno 13] Permission denied: 'module.json')".into();
    let busy = fx.modules.0.join("Busy stick").join("module.json");
    fs::create_dir_all(busy.parent().unwrap()).unwrap();
    fs::write(&busy, b"not json").unwrap();
    let env = Env::new();
    let world = empty_world(&fx);
    let port = DiskExport {
        modules: fx.modules.0.clone(),
        ..DiskExport::default()
    };
    let export = export_of(&store, &env, &world, &port);
    let why = export.export_refusal(&busy);
    assert!(why.contains("can't be read right now"), "{why}");
    assert!(!why.contains("Start Fresh"), "{why}");
}

// ---- what the import window lists (10, G11, G12, G13) ----

fn doc_of(value: serde_json::Value) -> Doc {
    value.as_object().unwrap().clone()
}

#[test]
fn checked_controls_list_the_keyboards_keys_by_name() {
    // Old code listed buttons, axes and hats only: the chosen keys were not in the file's list.
    let doc = doc_of(json!({"claim": {"buttons": [1], "keys": [30, 65566, 30]}}));
    let lines = control_lines(&doc, &|id| format!("key {id}"));
    assert_eq!(lines, vec!["Button 1", "key 30", "key 65566"]);
    let none = doc_of(json!({"claim": {"keys": [], "keysChosen": true}}));
    assert_eq!(
        control_lines(&none, &|id| id.to_owned()),
        vec!["No keyboard keys"]
    );
}

#[test]
fn the_zoom_is_a_whole_percent_of_the_shown_zoom() {
    // Old code printed "Zoom: 2.434893891201736%"; the editor shows 243 %.
    assert_eq!(zoom_text(&json!(2.434893891201736)), "243%");
    assert_eq!(zoom_text(&json!(1)), "100%");
    assert_eq!(zoom_text(&json!(0.5)), "50%");
}

const BLOCK_ROOT: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
const BLOCK_CHILD: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";

fn vjoy_wire(stored_line: &str, vjoy: i64) -> (Doc, Vec<String>) {
    let block = format!(
        "<input><device-id>11111111-2222-3333-4444-555555555555</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <action-configuration><root-action>{BLOCK_ROOT}</root-action></action-configuration>\
         </input>"
    );
    let actions = vec![
        format!(
            "<action id=\"{BLOCK_ROOT}\" type=\"root\"><actions><action-id>{BLOCK_CHILD}</action-id>\
             </actions></action>"
        ),
        format!(
            "<action id=\"{BLOCK_CHILD}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>{vjoy}</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>3</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
             </action>"
        ),
    ];
    let mode = doc_of(json!({"name": "Default", "lines": [stored_line], "inputs": [block]}));
    (mode, actions)
}

#[test]
fn a_wire_sentence_is_worked_out_here_not_read_from_the_exporting_pc() {
    // Old code showed the line the exporting PC stored, "(no output module)" and all: a fact
    // about another PC.
    let (mode, actions) = vjoy_wire("Button 1 \u{2192} vJoy 2 B3 (no output module)", 2);
    let library = crate::device_zip::action_library(&actions);
    let lines = wire_lines(&mode, &library, &NoWorld);
    assert_eq!(lines, vec!["Button 1 \u{2192} vJoy 2 B3"]);
}

#[test]
fn a_wire_sentence_follows_the_output_when_it_moves() {
    // Old code kept the stored "vJoy 2". (Needs `pack_refs::rewrite` from the merge.)
    let (mode, actions) = vjoy_wire("Button 1 \u{2192} vJoy 2 B3", 2);
    let moves = crate::pack_refs::RefMoves {
        vjoys: BTreeMap::from([(2_i64, 4_i64)]),
        ..crate::pack_refs::RefMoves::default()
    };
    let library = crate::device_zip::action_library(&moved_actions(&actions, &moves));
    assert_eq!(
        wire_lines(&mode, &library, &NoWorld),
        vec!["Button 1 \u{2192} vJoy 4 B3"]
    );
}

#[test]
fn the_window_says_what_a_file_runs_plays_and_loads() {
    // Old code said nothing about them. (Needs `pack_refs::refs_of` from the merge.)
    let run = "<action id=\"11111111-0000-0000-0000-000000000001\" type=\"run-command\">\
               <property type=\"string\"><name>executable</name><value>C:\\Tools\\light.exe</value></property>\
               </action>"
        .to_owned();
    let said = brings(&[run]);
    assert_eq!(
        said,
        vec!["Runs a program: C:\\Tools\\light.exe".to_owned()]
    );
}
