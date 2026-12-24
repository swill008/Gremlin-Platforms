// SPDX-License-Identifier: GPL-3.0-only

//! The fake's small paths come from core (`SummaryView::row_paths`, 16 S116, S117, S122), over its
//! inputs as a real profile: a plain output its vJoy can't take carries core's reason, and a
//! binding of two boxes shows both as tags. Fails on 95e5c402e: the fake wrote one plain chip per
//! binding from its label, with no reason and no second box.

use super::*;

#[test]
fn the_fake_s_small_paths_come_from_core_with_the_reason_and_every_box() {
    let golden: Value = serde_json::from_str(include_str!("../testdata/golden.json")).unwrap();
    let setup = &golden["scenarios"][0]["setup"];
    let page = FakePage::new(setup, Rc::new(RefCell::new(Vec::new())));
    let rows = page.paths_of(GUID, &[(InputType::JoystickButton, 1)], "Default");
    let all = rows[0].paths["all"].as_array().unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    // Map to vJoy, vJoy 1 Button 3: the setup says this input can't send to vJoy 1.
    let why = all[0]["plain_cant_send"].as_str().unwrap_or_default();
    assert!(why.starts_with("vJoy 1"), "{:?}", all[0]);
    // Map to Keyboard: the boxes "A + B" and "C", each a tag.
    assert_eq!(all[1]["plain"], Value::Null, "{:?}", all[1]);
    let tags: Vec<&str> = all[1]["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["text"].as_str().unwrap())
        .collect();
    assert_eq!(tags, ["A + B", "C"]);
    // The hover lists the same bindings.
    let starts: Vec<&Value> = all.iter().map(|p| &p["start"]).collect();
    let hover: Vec<&Value> = rows[0].hover["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["start"])
        .collect();
    assert_eq!(starts, hover);
}
