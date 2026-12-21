// SPDX-License-Identifier: GPL-3.0-only

//! What the import window shows for every piece of a pack.

use super::*;
use std::fs;

// ---- the rest of the import: window rows, warning, drivers, Undo Import, new device ---
// Mirrors `test_device_pack_import` (test_the_warning_says_what_is_replaced,
// test_the_rows_and_notes, test_opening_a_pack_says_the_vjoy_driver_is_missing,
// test_the_warning_names_a_vjoy_device_that_is_not_set_up,
// test_the_xbox_driver_is_checked_when_wires_send_to_xbox, test_undo_import_puts_everything_back,
// test_a_failed_import_leaves_the_last_one_undoable), `test_batch2_b7`
// (test_undo_import_asks_before_losing_a_later_save, ..._does_not_ask,
// ..._keeps_a_logical_input_that_has_actions), `test_audit3_modes`
// (test_undo_import_deletes_a_mode_everywhere), `test_audit3_saving`
// (test_an_import_that_wrote_nothing_keeps_undo_import), `test_b2_PACK`
// (test_import_as_new_device_and_undo, ..._refused_when_its_id_has_a_folder,
// test_peek_says_whether_the_device_has_a_folder) and `test_testlist_packpy`
// (test_the_changed_after_message_names_restore_import); every answer is compared with
// the one the old program gave for the same pack (`testdata/{imp,und,new}*.json`).

/// The old program's driver words (`output.vjoy_driver_problem` / `xbox_driver_problem`) under a
/// state the generator set.
fn world_for(case: &Value) -> FakeWorld {
    let pair = |v: &Value| {
        let a = strings(v);
        (a[0].clone(), a[1].clone())
    };
    let present: Vec<i64> = case["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_i64().unwrap())
        .collect();
    FakeWorld {
        vjoy_problem: pair(&case["vjoy_problem"]),
        xbox_problem: pair(&case["xbox_problem"]),
        vjoy_absent: (1..=16).filter(|n| !present.contains(n)).collect(),
        ..FakeWorld::default()
    }
}

/// The window's rows, the warning, the new-device warning and the driver notes of one
/// scenario against the old program's.
fn run_window(g: &Golden, target: &str, guid: &str, items: &[&str], outputs: &[(&str, &str)]) {
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let importer = PackImport::new(&store, &world);
    let (_pd, pack) = write_pack_file(g.pack);
    let (_n, next) = counter();
    let profile = load_profile(g.input, next);
    let sel = selection_for(items, outputs);
    let w = &want["window"];
    let described = importer.describe(&pack).unwrap();
    same_json(
        &format!("{} describe", g.name),
        &norm_urls(&Value::Object(described)),
        &w["describe"],
    );
    let preview = importer
        .preview_import(&pack, target, &sel, guid, Some(&profile))
        .unwrap();
    same_json(
        &format!("{} preview", g.name),
        &Value::Object(preview),
        &w["preview"],
    );
    let new = importer
        .preview_new(&pack, target, &sel, Some(&profile))
        .unwrap();
    same_json(
        &format!("{} preview_new", g.name),
        &Value::Object(new),
        &w["preview_new"],
    );
    for case in w["drivers"].as_array().unwrap() {
        let world = world_for(case);
        let importer = PackImport::new(&store, &world);
        let described = importer.describe(&pack).unwrap();
        assert_eq!(
            strings(&Value::Array(
                described["drivers"].as_array().unwrap().clone()
            )),
            strings(&case["describe"]),
            "{} drivers (describe) {case}",
            g.name
        );
        let preview = importer
            .preview_import(&pack, target, &sel, guid, Some(&profile))
            .unwrap();
        assert_eq!(
            strings(&preview["drivers"]),
            strings(&case["preview"]),
            "{} drivers (preview) {case}",
            g.name
        );
    }
}

#[test]
fn the_window_shows_what_python_shows_for_every_piece() {
    // test_the_rows_and_notes, test_the_warning_says_what_is_replaced.
    run_window(&golden!("imp1"), "Right stick", RIGHT, &ALL_ITEMS, &[]);
}

#[test]
fn the_window_for_a_fresh_stick_and_a_few_pieces() {
    run_window(
        &golden!("imp2"),
        "Third stick",
        THIRD,
        &["in.checks", "in.names", "wire:Default"],
        &[],
    );
}

#[test]
fn the_window_lists_an_output_module_and_its_move() {
    run_window(
        &golden!("imp3"),
        "Right stick",
        RIGHT,
        &["in.checks", "out:vJoy 1.checks", "wire:Default"],
        &[("vJoy 1", "vJoy 2")],
    );
}
