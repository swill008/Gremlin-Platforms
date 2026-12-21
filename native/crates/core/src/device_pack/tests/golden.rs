// SPDX-License-Identifier: GPL-3.0-only

//! Import golden tests: the module and profile files the old program writes for the same packs.

use super::*;
use std::fs;

/// Runs one generator scenario and compares everything the old program wrote.
fn run_golden(
    g: &Golden,
    target: &str,
    guid: &str,
    items: &[&str],
    fresh: bool,
    outputs: &[(&str, &str)],
) {
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next.clone());
    let importer = PackImport {
        store: &store,
        world: &NoWorld,
        new_id: &next,
        places: Places::default(),
    };
    // item_ids, device_limits and plan_wires agree with the saved answers on the same pack.
    let loaded = read_zip(g.pack).unwrap();
    let ids = item_ids(&loaded).unwrap();
    assert_eq!(
        ids.input,
        strings(&want["ids"]["input"]),
        "{}: item ids",
        g.name
    );
    assert_eq!(ids.modes, strings(&want["ids"]["modes"]));
    let limits = device_limits(&store.live, guid);
    match want["limits"].as_object() {
        None => assert!(limits.is_none()),
        Some(o) => {
            let limits = limits.unwrap();
            for (kind, nums) in o {
                let mut got: Vec<i64> = limits[kind].iter().copied().collect();
                got.sort_unstable();
                let have: Vec<i64> = nums
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_i64().unwrap())
                    .collect();
                assert_eq!(got, have, "{}: limits {kind}", g.name);
            }
        }
    }
    let chosen: HashSet<String> = items
        .iter()
        .filter(|i| i.starts_with("wire:"))
        .map(|i| (*i).to_owned())
        .collect();
    let plan = importer.plan_wires(&loaded, &chosen, device_limits(&store.live, guid).as_ref());
    let p = &want["plan"];
    assert_eq!(plan.modes, strings(&p["modes"]), "{}: plan modes", g.name);
    assert_eq!(plan.left_out, strings(&p["leftOut"]));
    for (mode, count) in p["counts"].as_object().unwrap() {
        assert_eq!(
            plan.count(mode),
            count.as_i64().unwrap(),
            "{}: count {mode}",
            g.name
        );
    }
    assert_eq!(plan.inputs.len() as u64, p["inputs"].as_u64().unwrap());
    assert_eq!(plan.actions.len() as u64, p["actions"].as_u64().unwrap());
    let selection = Selection {
        items: items.iter().map(|s| (*s).to_owned()).collect(),
        outputs: outputs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
        ..Selection::default()
    };
    let out = importer.apply_zip(g.pack, target, &selection, Some(&mut profile), fresh, guid);
    let ans = &want["answer"];
    assert_eq!(
        out.ok,
        ans["ok"].as_bool().unwrap(),
        "{}: {}",
        g.name,
        out.error
    );
    assert_eq!(
        out.report,
        ans["report"].as_str().unwrap(),
        "{}: report",
        g.name
    );
    assert_eq!(out.device, ans["device"].as_str().unwrap());
    let got = tree_files(&dir.0);
    let wanted = b64(&want["files_after"]);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{}: files",
        g.name
    );
    for (rel, bytes) in &wanted {
        same_text(&format!("{} {rel}", g.name), &got[rel], bytes);
    }
    same_text(
        &format!("{} profile", g.name),
        &saved_bytes(&mut profile),
        g.profile,
    );
}

#[test]
fn golden_every_piece_onto_a_stick_with_a_file() {
    // The saved answer: apply_zip of imp1 (limits cut Button 5 and Axis 3, Combat is made, the
    // other device's actions keep their ids).
    run_golden(
        &golden!("imp1"),
        "Right stick",
        RIGHT,
        &[
            "in.checks",
            "in.names",
            "in.calibration",
            "in.view",
            "in.groups",
            "in.layout",
            "in.mapview",
            "in.print",
            "in.image",
            "pic:map.png",
            "pic:bg.png",
            "wire:Default",
            "wire:Combat",
        ],
        false,
        &[],
    );
}

#[test]
fn golden_fresh_module_file_and_one_mode() {
    run_golden(
        &golden!("imp2"),
        "Third stick",
        THIRD,
        &["in.checks", "in.names", "wire:Default"],
        true,
        &[],
    );
}

#[test]
fn golden_output_module_put_on_another_vjoy() {
    // Wires to vJoy 1 follow the output put on vJoy 2 (test_wires_follow_the_output...).
    run_golden(
        &golden!("imp3"),
        "Right stick",
        RIGHT,
        &["in.checks", "out:vJoy 1.checks", "wire:Default"],
        false,
        &[("vJoy 1", "vJoy 2")],
    );
}
