// SPDX-License-Identifier: GPL-3.0-only

//! The item menu (16 S171, S175), in the window and the docked panel.

use std::sync::atomic::Ordering;

use gremlin_core::action_library::FlowLevel;
use serde_json::Value;

use super::{fake, parsed, press, window};
use crate::action_library_window::menu::MenuPlace;

/// (text, actionId) of each row of a menu.
fn rows(menu: &Value) -> Vec<(String, String)> {
    menu["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["text"].as_str().unwrap().to_owned(),
                r["actionId"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(t, a)| ((*t).to_owned(), (*a).to_owned()))
        .collect()
}

/// 16 S171 at S2-2: in the window Mine and Imported 6 rows, a built-in 2, a Plain action none,
/// with no Use row (it lands at D2, contract B 2.3); in the panel S171's 7, 3 and 1, its Use row
/// running the editor's `flowEditor.flow.insert`; every row with its action.
#[test]
fn the_menu_rows_of_each_kind_of_item() {
    let env = fake();
    let mine = env.mine(press("Mine one", FlowLevel::Simple));
    let imported = env.imported(&press("Came in", FlowLevel::Simple));
    let win = window(&env);

    let own_window = pairs(&[
        ("Duplicate to Mine", "actionLibrary.duplicateToMine"),
        ("Rename...", "actionLibrary.rename"),
        ("Edit Description...", "actionLibrary.describe"),
        ("Export Flow...", "actionLibrary.export"),
        ("Show in Folder", "actionLibrary.showInFolder"),
        ("Delete...", "actionLibrary.delete"),
    ]);
    for key in [mine.text(), imported.text()] {
        let menu = parsed(&win.menu_json(&key, MenuPlace::Window));
        assert_eq!(menu["row"], key);
        assert_eq!(rows(&menu), own_window);
    }
    assert_eq!(
        rows(&parsed(&win.menu_json("builtIn:0", MenuPlace::Window))),
        pairs(&[
            ("Duplicate to Mine", "actionLibrary.duplicateToMine"),
            ("Export Flow...", "actionLibrary.export"),
        ])
    );
    assert_eq!(
        rows(&parsed(&win.menu_json("Tempo", MenuPlace::Window))),
        Vec::<(String, String)>::new()
    );

    let own_panel = pairs(&[
        ("Use in Flow Editor", "flowEditor.flow.insert"),
        ("Duplicate to Mine", "flowEditor.library.duplicateToMine"),
        ("Rename...", "flowEditor.library.rename"),
        ("Edit Description...", "flowEditor.library.describe"),
        ("Export Flow...", "flowEditor.flow.export"),
        ("Show in Folder", "flowEditor.library.showInFolder"),
        ("Delete...", "flowEditor.library.delete"),
    ]);
    for key in [mine.text(), imported.text()] {
        assert_eq!(
            rows(&parsed(&win.menu_json(&key, MenuPlace::Panel))),
            own_panel
        );
    }
    assert_eq!(
        rows(&parsed(&win.menu_json("builtIn:1", MenuPlace::Panel))),
        pairs(&[
            ("Use in Flow Editor", "flowEditor.flow.insert"),
            ("Duplicate to Mine", "flowEditor.library.duplicateToMine"),
            ("Export Flow...", "flowEditor.flow.export"),
        ])
    );
    assert_eq!(
        rows(&parsed(&win.menu_json("plain:tempo", MenuPlace::Panel))),
        pairs(&[("Use in Flow Editor", "flowEditor.flow.insert")])
    );
    let text = win.menu_json("builtIn:0", MenuPlace::Window);
    assert!(!text.contains("useInFlowEditor"), "{text}");
    assert_eq!(
        parsed(&win.menu_json("Nobody", MenuPlace::Window))["code"],
        "not_found"
    );
}

/// 16 S175 at S2-2: while the profile runs nothing in the window's menu is greyed; in the panel
/// only Use in Flow Editor is, saying "The profile is running." (16 S164).
#[test]
fn library_work_goes_on_while_the_profile_is_running() {
    let env = fake();
    let mine = env.mine(press("Mine one", FlowLevel::Simple));
    env.running.store(true, Ordering::SeqCst);
    let win = window(&env);
    assert_eq!(parsed(&win.list_json())["running"], true);
    for key in [mine.text(), "builtIn:0".to_owned()] {
        let menu = parsed(&win.menu_json(&key, MenuPlace::Window));
        for r in menu["rows"].as_array().unwrap() {
            assert_eq!(r["enabled"], true, "{r}");
            assert_eq!(r["reason"], "", "{r}");
        }
        let panel = parsed(&win.menu_json(&key, MenuPlace::Panel));
        for r in panel["rows"].as_array().unwrap() {
            let use_row = r["actionId"] == "flowEditor.flow.insert";
            assert_eq!(r["enabled"], !use_row, "{r}");
            let reason = if use_row {
                "The profile is running."
            } else {
                ""
            };
            assert_eq!(r["reason"], reason, "{r}");
        }
    }
    env.running.store(false, Ordering::SeqCst);
    let panel = parsed(&win.menu_json("plain:tempo", MenuPlace::Panel));
    assert_eq!(panel["rows"][0]["enabled"], true);
}
