// SPDX-License-Identifier: GPL-3.0-only

//! The list (16 S152-S158, S167, S168; 13 S124, 16 S210): the four groups, the rows' keys and
//! `fits`, the Plain rows' order, Find, Show, Level and Fits.

use gremlin_core::action_library::{FlowLevel, ItemKey};
use serde_json::{json, Value};

use super::{curve, fake, flow, group, names, parsed, press, row, vjoy, window};
use crate::action_library_window::rows::{self, LibraryFilter, RowKey};
use crate::flow_editor_window::library_panel::tags_by_heading;

/// 16 S154: "Plain actions (n)", "Built-in flows (n)", "Mine (n)", "Imported (n)" in that order;
/// Plain actions closed at first, the other three open (risk 9, answered b).
#[test]
fn the_list_has_four_groups_with_counts_in_order() {
    let env = fake();
    env.mine(press("Mine one", FlowLevel::Advanced));
    env.imported(&curve("Came in", FlowLevel::Simple));
    let list = parsed(&window(&env).list_json());
    let groups = list["groups"].as_array().unwrap();
    let keys: Vec<&str> = groups.iter().map(|g| g["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["plain", "builtIn", "mine", "imported"]);
    let plain = groups[0]["rows"].as_array().unwrap().len();
    assert!(plain > 10, "{plain}");
    let titles: Vec<&str> = groups
        .iter()
        .map(|g| g["title"].as_str().unwrap())
        .collect();
    let plain_title = format!("Plain actions ({plain})");
    assert_eq!(
        titles,
        [
            plain_title.as_str(),
            "Built-in flows (3)",
            "Mine (1)",
            "Imported (1)"
        ]
    );
    let open: Vec<bool> = groups
        .iter()
        .map(|g| g["open"].as_bool().unwrap())
        .collect();
    assert_eq!(open, [false, true, true, true]);
    let takes: Vec<bool> = groups
        .iter()
        .map(|g| g["takesBoxes"].as_bool().unwrap())
        .collect();
    assert_eq!(takes, [false, false, true, false]);
    // The panel's groups are the same four, from the same builder.
    let filter = LibraryFilter::default();
    let panel = rows::panel_json(&rows::groups(
        &filter,
        &rows::offered(None),
        &env.store.items(),
        false,
    ));
    let panel_titles: Vec<&str> = panel
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["title"].as_str().unwrap())
        .collect();
    assert_eq!(panel_titles, titles);
}

/// 16 S146, S167: every row has `fits`, Plain ones too (`action_registry::accepts`), a flow's
/// from A's `fits_inputs()`; the panel's rows the same.
#[test]
fn every_row_carries_fits_plain_ones_too() {
    let env = fake();
    let list = parsed(&window(&env).list_json());
    assert_eq!(row(&list, "Tempo")["fits"], json!(["button"]));
    assert_eq!(row(&list, "Response Curve")["fits"], json!(["axis"]));
    assert_eq!(row(&list, "Short / long press")["fits"], json!(["button"]));
    assert_eq!(
        row(&list, "Axis curve (gentle centre)")["fits"],
        json!(["axis"])
    );
    let open_ended = flow(
        "Two boxes, no end",
        FlowLevel::Simple,
        vec![vjoy("b1", 1, None)],
        &[],
    );
    env.mine(open_ended);
    let list = parsed(&window(&env).list_json());
    assert_eq!(
        row(&list, "Two boxes, no end")["fits"],
        json!(["button", "axis", "hat"])
    );
    let panel = rows::panel_json(&rows::groups(
        &LibraryFilter::default(),
        &rows::offered(None),
        &env.store.items(),
        false,
    ));
    for g in panel.as_array().unwrap() {
        for r in g["rows"].as_array().unwrap() {
            assert!(r["fits"].is_array(), "{r}");
            assert!(r["key"].is_string(), "{r}");
        }
    }
    let tempo = panel[0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["tag"] == "tempo")
        .unwrap();
    assert_eq!(tempo["fits"], json!(["button"]));
    assert_eq!(tempo["key"], "plain:tempo");
    assert_eq!(tempo["heading"], "Logic and Timing");
}

/// Contract B 3.1: `plain:<tag>` is a Plain action; `builtIn:` and `file:` go through A's
/// `ItemKey::parse`; `text` writes each back the same.
#[test]
fn a_row_key_is_plain_or_a_store_key() {
    crate::binding_pages::testkit::ensure_registry();
    assert_eq!(RowKey::parse("plain:tempo"), Some(RowKey::Plain("tempo")));
    assert_eq!(RowKey::parse("plain:no-such-kind"), None);
    assert_eq!(
        RowKey::parse("builtIn:3"),
        Some(RowKey::Item(ItemKey::BuiltIn(3)))
    );
    let file = "file:Short toggles, long repeats.gflow";
    assert_eq!(
        RowKey::parse(file),
        Some(RowKey::Item(ItemKey::File(
            "Short toggles, long repeats.gflow".to_owned()
        )))
    );
    for text in ["plain:tempo", "builtIn:3", file] {
        assert_eq!(RowKey::parse(text).unwrap().text(), text);
    }
    assert_eq!(RowKey::parse("Tempo"), None);
    assert_eq!(RowKey::parse("builtIn:x"), None);
}

/// 16 S156: the Plain rows in `tags_by_heading`'s order (Map to, Axis and Hat, Logic and
/// Timing, Other), each kind once; with Fits on the same order with the misfits taken out.
#[test]
fn the_plain_rows_keep_the_heading_order() {
    let env = fake();
    let mut win = window(&env);
    let list = parsed(&win.list_json());
    let shown: Vec<String> = names(group(&list, "plain"));
    let expected: Vec<String> = tags_by_heading(&rows::offered(None))
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(shown, expected);
    let headings: Vec<String> = group(&list, "plain")["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let key = r["key"].as_str().unwrap();
            let tag = key.strip_prefix("plain:").unwrap();
            gremlin_core::action_registry::get(tag)
                .unwrap()
                .heading
                .title()
                .to_owned()
        })
        .collect();
    let mut seen: Vec<String> = Vec::new();
    for h in headings {
        if seen.last() != Some(&h) {
            assert!(!seen.contains(&h), "{h} comes back after another heading");
            seen.push(h);
        }
    }
    assert_eq!(win.set_filter(None, None, None, Some("axis")), "");
    let axis = names(group(&parsed(&win.list_json()), "plain"));
    let kept: Vec<String> = expected.into_iter().filter(|n| axis.contains(n)).collect();
    assert_eq!(axis, kept);
}

/// 16 S153: Find matches the name and the four texts: a built-in through Where to use it and a
/// note of How it flows; a Plain action by what it does; Mine by its description.
#[test]
fn find_matches_the_name_and_the_four_texts() {
    let env = fake();
    let mut mine = press("Throttle helper", FlowLevel::Advanced);
    mine.description = "Keeps the afterburner gate in reach.".to_owned();
    env.mine(mine);
    let mut win = window(&env);
    let all_names = |win: &crate::action_library_window::LibraryWindow| -> Vec<String> {
        let list = parsed(&win.list_json());
        list["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(names)
            .collect()
    };
    win.set_filter(Some("  REPEAT "), None, None, None);
    assert!(all_names(&win).contains(&"Hold to repeat a key".to_owned()));
    win.set_filter(Some("scroll"), None, None, None);
    assert_eq!(all_names(&win), ["Hold to repeat a key"]);
    win.set_filter(Some("goes round again"), None, None, None);
    assert_eq!(all_names(&win), ["Hold to repeat a key"]);
    win.set_filter(Some("short press from a long"), None, None, None);
    assert_eq!(all_names(&win), ["Tempo"]);
    win.set_filter(Some("afterburner"), None, None, None);
    assert_eq!(all_names(&win), ["Throttle helper"]);
    win.set_filter(Some("nothing has this"), None, None, None);
    let list = parsed(&win.list_json());
    assert_eq!(group(&list, "mine")["title"], "Mine (0)");
    win.set_filter(Some(""), None, None, None);
    assert!(all_names(&win).len() > 4);
}

fn titles(list: &Value) -> Vec<String> {
    list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["title"].as_str().unwrap().to_owned())
        .collect()
}

/// 16 S152, S168, S167 (B-Q7 a): Show Flows leaves Plain actions out and Actions the flows;
/// Level filters flows only; Fits keeps what fits an axis; the counts follow.
#[test]
fn show_level_and_fits_narrow_one_list_and_the_counts_follow() {
    let env = fake();
    env.mine(press("Mine advanced", FlowLevel::Advanced));
    let mut win = window(&env);
    let plain_count = names(group(&parsed(&win.list_json()), "plain")).len();

    assert_eq!(win.set_filter(None, Some("flows"), None, None), "");
    let list = parsed(&win.list_json());
    assert_eq!(list["show"], "flows");
    assert_eq!(
        titles(&list),
        ["Built-in flows (3)", "Mine (1)", "Imported (0)"]
    );

    win.set_filter(None, Some("actions"), None, None);
    let list = parsed(&win.list_json());
    assert_eq!(titles(&list), [format!("Plain actions ({plain_count})")]);

    win.set_filter(None, Some("all"), Some("simple"), None);
    let list = parsed(&win.list_json());
    assert_eq!(list["level"], "simple");
    assert_eq!(group(&list, "mine")["title"], "Mine (0)");
    assert_eq!(group(&list, "builtIn")["title"], "Built-in flows (3)");
    assert_eq!(names(group(&list, "plain")).len(), plain_count);

    win.set_filter(None, None, Some("advanced"), None);
    let list = parsed(&win.list_json());
    assert_eq!(names(group(&list, "mine")), ["Mine advanced"]);
    assert_eq!(group(&list, "builtIn")["title"], "Built-in flows (0)");

    win.set_filter(None, None, Some("any"), Some("axis"));
    let list = parsed(&win.list_json());
    assert_eq!(list["fits"], "axis");
    assert_eq!(
        names(group(&list, "builtIn")),
        ["Axis curve (gentle centre)"]
    );
    assert_eq!(group(&list, "mine")["title"], "Mine (0)");
    let plain = names(group(&list, "plain"));
    assert!(plain.contains(&"Response Curve".to_owned()));
    assert!(!plain.contains(&"Tempo".to_owned()));
    for r in group(&list, "plain")["rows"].as_array().unwrap() {
        assert!(
            r["fits"].as_array().unwrap().contains(&json!("axis")),
            "{r}"
        );
    }
    assert_eq!(
        group(&list, "plain")["title"],
        format!("Plain actions ({})", plain.len())
    );
    let bad = parsed(&win.set_filter(None, Some("boxes"), None, None));
    assert_eq!(bad["code"], "bad_args");
}

/// 16 S154: Built-in flows keep their order; Mine and Imported keep the store's (newest first):
/// nothing is sorted again here.
#[test]
fn builtins_keep_their_order_and_mine_and_imported_keep_the_stores() {
    let env = fake();
    env.mine(press("Alpha", FlowLevel::Simple));
    env.mine(press("Charlie", FlowLevel::Simple));
    env.mine(press("Bravo", FlowLevel::Simple));
    env.imported(&press("Zulu", FlowLevel::Simple));
    env.imported(&press("Yankee", FlowLevel::Simple));
    let list = parsed(&window(&env).list_json());
    assert_eq!(
        names(group(&list, "builtIn")),
        [
            "Short / long press",
            "Axis curve (gentle centre)",
            "Hold to repeat a key"
        ]
    );
    let store_order = |origin| -> Vec<String> {
        env.store
            .items()
            .into_iter()
            .filter(|i| i.origin == origin)
            .map(|i| i.flow.name)
            .collect()
    };
    use gremlin_core::action_library::ItemOrigin;
    assert_eq!(names(group(&list, "mine")), store_order(ItemOrigin::Mine));
    assert_eq!(names(group(&list, "mine")), ["Bravo", "Charlie", "Alpha"]);
    assert_eq!(
        names(group(&list, "imported")),
        store_order(ItemOrigin::Imported)
    );
    assert_eq!(names(group(&list, "imported")), ["Yankee", "Zulu"]);
}

/// 13 S124, 16 S210: every row has its own key; a name in Mine and in Imported is two rows with
/// two keys, and naming it is `bad_args` listing both; a key names one.
#[test]
fn every_row_has_a_key_and_a_shared_name_still_has_two_keys() {
    let env = fake();
    // Import first: an import takes the next free name of Imported and Mine, a save only Mine's.
    let imported = env.imported(&press("Twins", FlowLevel::Simple));
    let mine = env.mine(press("Twins", FlowLevel::Simple));
    let mut win = window(&env);
    let list = parsed(&win.list_json());
    let mut keys = Vec::new();
    for g in list["groups"].as_array().unwrap() {
        for r in g["rows"].as_array().unwrap() {
            keys.push(r["key"].as_str().unwrap().to_owned());
        }
    }
    let count = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), count, "every key once");
    let twins: Vec<&str> = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap())
        .filter(|r| r["name"] == "Twins")
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(twins, [mine.text(), imported.text()]);
    let answer = parsed(&win.select("twins"));
    assert_eq!(answer["code"], "bad_args");
    let text = answer["error"].as_str().unwrap();
    assert!(
        text.contains(&mine.text()) && text.contains(&imported.text()),
        "{text}"
    );
    assert_eq!(win.select(&imported.text()), "");
    assert_eq!(parsed(&win.list_json())["selected"], imported.text());
    let missing = parsed(&win.select("Nobody"));
    assert_eq!(
        missing,
        json!({"error": "Nothing in the Action Library is called Nobody.", "code": "not_found"})
    );
}
