// SPDX-License-Identifier: GPL-3.0-only

//! The status card rules against `testdata/golden.json`, kept by hand
//! by running the real old program Module model (over fakes for the option store, the
//! Home divider, the module store, the wires and the can't-send bindings). Every case there is
//! replayed here and must come out the same, including the order of the model's calls.

use std::cell::RefCell;

use gremlin_core::modules::Claim;

use super::*;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (s(&p[0]).to_string(), s(&p[1]).to_string()))
        .collect()
}

#[test]
fn small_texts_match_python() {
    let g = golden();
    for case in g["pure"]["osc_friendly_key"].as_array().unwrap() {
        assert_eq!(osc_friendly_key(s(&case[0])), s(&case[1]));
    }
    for case in g["pure"]["cant_send_line"].as_array().unwrap() {
        assert_eq!(cant_send_line(case[0].as_i64().unwrap()), s(&case[1]));
    }
    for case in g["pure"]["photo_ext"].as_array().unwrap() {
        assert_eq!(photo_ext(s(&case[0])), s(&case[1]), "{case}");
    }
    assert_eq!(photo_name(".PNG"), "photo.png");
    assert_eq!(default_view(), g["pure"]["default_view"]);
    assert_eq!(
        DAMAGED_STATUS,
        "This module file is damaged, so its inputs are blocked."
    );
    for case in g["pure"]["takes_image"].as_array().unwrap() {
        let card = Card {
            direction: s(&case[0]).into(),
            slug: s(&case[1]).into(),
            ..Card::default()
        };
        assert_eq!(takes_image(&card), case[2].as_bool().unwrap(), "{case}");
    }
}

#[test]
fn int_sizes_and_clamps_match_python() {
    let g = golden();
    for case in g["pure"]["py_int"].as_array().unwrap() {
        assert_eq!(
            py_int(s(&case[0])).map(|v| v.text()).as_deref(),
            case[1].as_str(),
            "{case}"
        );
    }
    for case in g["pure"]["sizes"].as_array().unwrap() {
        let got = parse_sizes(s(&case[0]));
        let want: Vec<(String, (String, String))> = case[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    s(&p[0]).to_string(),
                    (s(&p[1][0]).to_string(), s(&p[1][1]).to_string()),
                )
            })
            .collect();
        let got: Vec<(String, (String, String))> = got
            .0
            .into_iter()
            .map(|(k, (w, h))| (k, (w.text(), h.text())))
            .collect();
        assert_eq!(got, want, "{case}");
    }
    let packed = &g["pure"]["packed"][0];
    let sizes = Sizes(
        packed[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    s(&p[0]).to_string(),
                    dim(p[1][0].as_i64().unwrap(), p[1][1].as_i64().unwrap()),
                )
            })
            .collect(),
    );
    assert_eq!(pack_sizes(&sizes), s(&packed[1]));
    for case in g["pure"]["clamp"].as_array().unwrap() {
        let got = clamp_size(case[0].as_i64().unwrap(), case[1].as_i64().unwrap());
        assert_eq!(
            [got.0, got.1],
            [case[2][0].as_i64().unwrap(), case[2][1].as_i64().unwrap()]
        );
    }
}

#[test]
fn card_order_rules_match_python() {
    let g = golden();
    for case in g["pure"]["merged_order"].as_array().unwrap() {
        assert_eq!(
            merged_order(&strs(&case[0]), &strs(&case[1])),
            strs(&case[2]),
            "{case}"
        );
    }
    let case = &g["pure"]["renamed_into_order"][0];
    assert_eq!(
        renamed_into_order(&strs(&case[0]), &pairs(&case[1])),
        strs(&case[2])
    );
    for case in g["pure"]["show_unconfigured"].as_array().unwrap() {
        let kept: BTreeSet<String> = strs(&case[3]).into_iter().collect();
        let mut released = BTreeSet::new();
        let shown = show_unconfigured(
            s(&case[0]),
            case[1].as_bool().unwrap(),
            case[2].as_bool().unwrap(),
            &kept,
            &mut released,
        );
        assert_eq!(shown, case[4].as_bool().unwrap(), "{case}");
        assert_eq!(released.into_iter().collect::<Vec<_>>(), strs(&case[5]));
    }
}

#[test]
fn renamed_sticks_keep_their_place_and_layout_like_python() {
    let g = golden();
    for case in g["carry"].as_array().unwrap() {
        let renamed = pairs(&case["renamed"]);
        let got = carry_renamed_layout(&renamed, s(&case["sizes"]), s(&case["stacks"]));
        let mut writes: Vec<Value> = Vec::new();
        if let Some(packed) = got.sizes {
            writes.push(json!([CFG_SIZES, packed]));
        }
        if let Some(packed) = got.stacks {
            writes.push(json!([CFG_STACKS, packed]));
        }
        assert_eq!(Value::Array(writes), case["writes"], "{case}");
    }
    for case in g["renamed_cards"].as_array().unwrap() {
        let rows: Vec<Card> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| Card {
                slug: s(&r[0]).into(),
                direction: s(&r[1]).into(),
                tab: s(&r[2]).into(),
                guid: s(&r[3]).into(),
                ..Card::default()
            })
            .collect();
        let hidden: BTreeSet<String> = strs(&case["hidden"]).into_iter().collect();
        let olds = case["old_keys"].as_object().unwrap();
        let lookup = |guid: &str| -> Option<String> {
            olds.get(guid).and_then(|v| v.as_str().map(str::to_string))
        };
        let got = renamed_cards(&strs(&case["order"]), &rows, &hidden, &lookup);
        assert_eq!(got, pairs(&case["result"]), "{case}");
    }
}

fn card_of(fields: &Value) -> Card {
    let mut card = Card::default();
    for (key, value) in fields.as_object().unwrap() {
        let text = value.as_str().unwrap_or_default().to_string();
        match key.as_str() {
            "direction" => card.direction = text,
            "guid" => card.guid = text,
            "name" => card.name = text,
            "raw_name" => card.raw_name = text,
            "tab" => card.tab = text,
            other => panic!("unknown card field {other}"),
        }
    }
    card
}

fn wires(v: &Value) -> Vec<Wire> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                s(&w[0]).to_string(),
                s(&w[1]).to_string(),
                w[2].as_i64().unwrap(),
            )
        })
        .collect()
}

fn bound_json(b: &Bound) -> Value {
    json!(b)
}

#[test]
fn bound_targets_match_python() {
    let g = golden();
    for case in g["pure"]["collect_bound"].as_array().unwrap() {
        let src: BTreeMap<String, String> = case[0]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), s(v).to_string()))
            .collect();
        let dst: BTreeMap<i64, String> = case[1]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.parse().unwrap(), s(v).to_string()))
            .collect();
        let (a, b) = collect_bound_names(&src, &dst, s(&case[2]), &wires(&case[3]));
        assert_eq!(bound_json(&a), case[4], "{case}");
        assert_eq!(bound_json(&b), case[5], "{case}");
    }
    for case in g["pure"]["bound_targets"].as_array().unwrap() {
        let mut rows: Vec<Card> = case[0].as_array().unwrap().iter().map(card_of).collect();
        apply_bound_targets(&mut rows, &wires(&case[1]));
        let got: Vec<String> = rows.iter().map(|r| r.target.clone()).collect();
        assert_eq!(got, strs(&case[2]));
    }
}

fn cant_send_of(item: &Value) -> CantSend {
    let text = |k: &str| {
        item.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    CantSend {
        device_guid: text("device_guid"),
        input_label: text("input_label"),
        mode: text("mode"),
        text: text("text"),
    }
}

#[test]
fn cant_send_and_status_match_python() {
    let g = golden();
    for case in g["pure"]["cant_send_tip"].as_array().unwrap() {
        let items: Vec<CantSend> = case[0]
            .as_array()
            .unwrap()
            .iter()
            .map(cant_send_of)
            .collect();
        assert_eq!(cant_send_tip(&items), s(&case[1]), "{case}");
    }
    let case = &g["pure"]["cant_send"][0];
    let mut rows: Vec<Card> = case["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Card {
            guid: s(&r[0]).into(),
            direction: s(&r[1]).into(),
            cant_send_count: r[2].as_i64().unwrap(),
            cant_send_tip: s(&r[3]).into(),
            ..Card::default()
        })
        .collect();
    let items: Vec<CantSend> = case["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(cant_send_of)
        .collect();
    let changed = apply_cant_send(&mut rows, &items);
    let want: Vec<usize> = case["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize)
        .collect();
    assert_eq!(changed, want);
    let after: Vec<Value> = rows
        .iter()
        .map(|r| json!([r.cant_send_count, r.cant_send_tip]))
        .collect();
    assert_eq!(Value::Array(after), case["after"]);

    for case in g["pure"]["card_status"].as_array().unwrap() {
        let card = Card {
            damaged: s(&case[0]).into(),
            direction: s(&case[1]).into(),
            vjoy_id: case[2].as_i64().unwrap(),
            is_module: case[3].as_bool().unwrap(),
            ..Card::default()
        };
        let busy = case[4].as_bool().unwrap();
        let got = card_status(&card, &|n| busy && n == 1);
        assert_eq!(got, s(&case[5]), "{case}");
    }
}

#[test]
fn map_parts_match_python() {
    let g = golden();
    let cases = g["pure"]["map_parts"].as_array().unwrap();
    for case in &cases[..cases.len() - 1] {
        let doc = if case[0].is_null() {
            None
        } else {
            Some(&case[0])
        };
        assert_eq!(map_parts(doc), s(&case[1]), "{case}");
    }
}

// ---- Home, replayed ---------------------------------------------------------------------------

/// The option store and the divider of one scenario.
struct Fake {
    values: RefCell<Map<String, Value>>,
    divider: RefCell<Option<f64>>,
}

impl Fake {
    fn new(overrides: &Value) -> Fake {
        let mut values = Map::new();
        for (key, value) in [
            (CFG_HIDDEN, json!("")),
            (CFG_SHOW_STUBS, json!(true)),
            (CFG_ORDER, json!("")),
            (CFG_COMPACT, json!(false)),
            (CFG_SPLIT, json!("none")),
            (CFG_SPLIT_RATIO, json!(0.5)),
            (CFG_STACKS, json!("")),
            (CFG_SIZES, json!("")),
            (CFG_KEPT_STUBS, json!("")),
        ] {
            values.insert(key.to_string(), value);
        }
        if let Some(over) = overrides.as_object() {
            values.extend(over.clone());
        }
        Fake {
            values: RefCell::new(values),
            divider: RefCell::new(None),
        }
    }
}

impl Status for Fake {
    fn value(&self, key: &str) -> Value {
        self.values
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or(Value::Null)
    }
    fn write(&self, key: &str, value: Value) {
        self.values.borrow_mut().insert(key.to_string(), value);
    }
    fn split_ratio(&self, old: f64) -> f64 {
        self.divider.borrow().unwrap_or(old)
    }
    fn save_split(&self, ratio: f64) -> Result<(), String> {
        *self.divider.borrow_mut() = Some(ratio);
        Ok(())
    }
    fn logical_picture(&self) -> Value {
        Value::Null
    }
    fn image_state(&self, _: &str, _: &str) -> Value {
        Value::Null
    }
    fn put_logical_picture(&self, _: &Value) -> Result<(), String> {
        Ok(())
    }
    fn put_image_state(&self, _: &Value) -> Result<(), String> {
        Ok(())
    }
}

fn effect_text(effect: &Effect) -> String {
    match effect {
        Effect::Reload => "Reload".into(),
        Effect::PanesChanged => "PanesChanged".into(),
        Effect::ConfigChanged => "ConfigChanged".into(),
        Effect::StepsChanged => "StepsChanged".into(),
        Effect::SetCardPhoto(slug) => format!("Photo:{slug}"),
        Effect::PersistLog(line) => line.clone(),
        other => panic!("effect {other:?} is not part of the layout scenarios"),
    }
}

fn run_op(home: &mut Home, st: &Fake, op: &[Value]) {
    let arg = |i: usize| op[i + 1].as_str().unwrap_or_default().to_string();
    match s(&op[0]) {
        "ignoreSlug" => home.ignore_slug(st, &arg(0)),
        "hideSelected" => home.hide_selected(st, &arg(0)),
        "unignoreSlug" => home.unignore_slug(st, &arg(0)),
        "unignoreAll" => home.unignore_all(st),
        "dropSlugBefore" => home.drop_slug_before(st, &arg(0), &arg(1)),
        "stackSelected" => home.stack_selected(st, &arg(0), &arg(1)),
        "unstackSlug" => home.unstack_slug(st, &arg(0)),
        "unstackAll" => home.unstack_all(st, &arg(0)),
        "raiseSlug" => home.raise_slug(st, &arg(0)),
        "setPileSize" => home.set_pile_size(
            st,
            &arg(0),
            op[2].as_i64().unwrap(),
            op[3].as_i64().unwrap(),
        ),
        "resetCardSize" => home.reset_card_size(st, &arg(0)),
        "resetSelectedSizes" => home.reset_selected_sizes(st, &arg(0)),
        "clearCardSettings" => home.clear_card_settings(st, &arg(0)),
        "resetAllCardSizes" => home.reset_all_card_sizes(st),
        "setCompactView" => home.set_compact_view(st, op[1].as_bool().unwrap()),
        "setSplitMode" => home.set_split_mode(st, &arg(0)),
        "setSplitRatio" => home.set_split_ratio(st, op[1].as_f64().unwrap()),
        "beginDivider" => home.begin_divider(st),
        "endDivider" => home.end_divider(st, op[1].as_f64().unwrap()),
        "undo" => home.undo(st),
        "redo" => home.redo(st),
        "forgetSteps" => home.forget_steps(),
        other => panic!("unknown op {other}"),
    }
}

fn steps_json(labels: &[Step]) -> Value {
    Value::Array(
        labels
            .iter()
            .map(|st| json!([st.label, st.undo, st.redo]))
            .collect(),
    )
}

fn snapshot(home: &Home, st: &Fake) -> Value {
    let slugs: Vec<String> = home.rows.iter().map(|r| r.slug.clone()).collect();
    let mut members = Map::new();
    for slug in slugs.iter().cloned().chain(["".into(), "nobody".into()]) {
        members.insert(slug.clone(), json!(home.pile_members(st, &slug)));
    }
    let mut widths = Map::new();
    let mut heights = Map::new();
    for slug in &slugs {
        widths.insert(slug.clone(), json!(home.card_width(st, slug)));
        heights.insert(slug.clone(), json!(home.card_height(st, slug)));
    }
    json!({
        "config": Value::Object(st.values.borrow().clone()),
        "divider": *st.divider.borrow(),
        "undo": steps_json(&home.undo_steps),
        "redo": steps_json(&home.redo_steps),
        "focus": home.focus,
        "hiddenList": home.hidden_list(st),
        "hiddenCards": home.hidden_cards(st).iter().map(|(s, n)| json!({"slug": s, "name": n})).collect::<Vec<_>>(),
        "leaders": home.pile_leaders(st, ""),
        "leaders_source": home.pile_leaders(st, "source"),
        "leaders_dest": home.pile_leaders(st, "dest"),
        "members": members,
        "widths": widths,
        "heights": heights,
        "splitMode": home.split_mode(st),
        "splitRatio": home.split_ratio(st),
        "compact": home.compact_view(st),
        "canUndo": home.can_undo(),
        "canRedo": home.can_redo(),
        "visibleCount": home.visible_count(),
    })
}

#[test]
fn every_home_scenario_replays_like_python() {
    let g = golden();
    let scenarios = g["home"].as_array().unwrap();
    assert!(scenarios.len() >= 60);
    let mut ops_run = 0usize;
    for scn in scenarios {
        let st = Fake::new(&scn["config"]);
        let mut home = Home::new();
        home.rows = scn["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| Card {
                slug: s(&r[0]).into(),
                direction: s(&r[1]).into(),
                ..Card::default()
            })
            .collect();
        home.focus = scn["focus"].as_str().unwrap_or_default().to_string();
        if let Some(names) = scn["hidden_names"].as_object() {
            home.hidden_names = names
                .iter()
                .map(|(k, v)| (k.clone(), s(v).to_string()))
                .collect();
        }
        for result in scn["results"].as_array().unwrap() {
            let op = result["op"].as_array().unwrap();
            run_op(&mut home, &st, op);
            ops_run += 1;
            let effects: Vec<String> = home.take_effects().iter().map(effect_text).collect();
            let want = strs(&result["effects"]);
            let name = format!("{} / {}", scn["name"], result["op"]);
            assert_eq!(effects, want, "effects of {name}");
            let got = snapshot(&home, &st);
            for (key, want) in got.as_object().unwrap() {
                assert_eq!(want, &result[key], "{key} after {name}");
            }
        }
    }
    assert!(ops_run > 1000, "ran {ops_run} ops");
}

#[test]
fn undo_keeps_fifty_steps() {
    let st = Fake::new(&Value::Null);
    let mut home = Home::new();
    for i in 0..60 {
        home.set_compact_view(&st, i % 2 == 0);
    }
    assert_eq!(home.undo_labels().len(), HOME_STEPS);
    assert!(home.redo_labels().is_empty());
    assert_eq!(home.undo_labels()[0], "Compact View On");
}

#[test]
fn another_profile_forgets_the_steps() {
    let st = Fake::new(&Value::Null);
    let mut home = Home::new();
    home.forget_steps_on_switch(7);
    home.set_compact_view(&st, true);
    assert!(home.can_undo());
    home.take_effects();
    home.forget_steps_on_switch(7);
    assert!(home.can_undo());
    home.forget_steps_on_switch(8);
    assert!(!home.can_undo());
    assert_eq!(home.take_effects(), vec![Effect::StepsChanged]);
}

// ---- The card list, replayed ------------------------------------------------------------------

fn card_json(c: &Card) -> Value {
    json!({
        "slug": c.slug, "name": c.name, "raw_name": c.raw_name, "guid": c.guid,
        "direction": c.direction, "status": c.status, "bus": c.bus,
        "buttons": c.buttons, "axes": c.axes, "hats": c.hats, "photo": c.photo,
        "is_stub": c.is_stub, "is_module": c.is_module, "tab": c.tab, "target": c.target,
        "vid": c.vid, "pid": c.pid, "last_friendly": c.last_friendly,
        "last_hardware": c.last_hardware, "damaged": c.damaged, "name_key": c.name_key,
        "vjoy_id": c.vjoy_id, "cant_send_count": c.cant_send_count,
        "cant_send_tip": c.cant_send_tip, "has_image": c.has_image,
    })
}

fn any_effect_json(effect: &Effect) -> Value {
    match effect {
        Effect::DataChanged { first, last, roles } => json!(["DataChanged", first, last, roles]),
        other => json!(format!("{other:?}")),
    }
}

/// The scenario's tables as the backend answers them.
struct FakeCards {
    tables: Value,
}

fn table_key(name: &str, guid: &str) -> String {
    format!("{name}|{guid}")
}

fn contains(list: &Value, key: &str) -> bool {
    list.as_array().unwrap().iter().any(|v| v == key)
}

impl Cards for FakeCards {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        self.tables["physical"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| PhysicalDevice {
                name: s(&d["name"]).into(),
                guid: s(&d["guid"]).into(),
                vendor_id: d["vendor_id"].as_i64().unwrap(),
                product_id: d["product_id"].as_i64().unwrap(),
                button_count: d["button_count"].as_i64().unwrap(),
                axis_count: d["axis_count"].as_i64().unwrap(),
                hat_count: d["hat_count"].as_i64().unwrap(),
            })
            .collect()
    }
    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        self.tables["vjoy"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| VJoyDevice {
                vjoy_id: d["vjoy_id"].as_i64().unwrap(),
                guid: s(&d["guid"]).into(),
                button_count: d["button_count"].as_i64().unwrap(),
                axis_count: d["axis_count"].as_i64().unwrap(),
                hat_count: d["hat_count"].as_i64().unwrap(),
            })
            .collect()
    }
    fn disconnected_devices(&self) -> Vec<DisconnectedDevice> {
        // The golden scenarios have none: only a scenario that lists them has any.
        self.tables["disconnected"]
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|d| DisconnectedDevice {
                        name: s(&d["name"]).into(),
                        guid: s(&d["guid"]).into(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn card_key(&self, name: &str) -> String {
        pytext::lower(pytext::strip(name)).replace(' ', "-")
    }
    fn module_exists(&self, name: &str, guid: &str) -> bool {
        contains(&self.tables["saved"], &table_key(name, guid))
    }
    fn shown(&self, key: &str, raw: &str) -> String {
        if key.is_empty() {
            return raw.to_string();
        }
        self.tables["shown"][table_key(key, raw)]
            .as_str()
            .unwrap_or(raw)
            .to_string()
    }
    fn photo(&self, name: &str, guid: &str) -> String {
        self.tables["photos"][table_key(name, guid)]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }
    fn module_damage(&self, name: &str, guid: &str) -> String {
        self.tables["damaged"][table_key(name, guid)]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }
    fn claimed_counts(&self, name: &str, guid: &str) -> (usize, usize, usize) {
        match self.tables["counts"][table_key(name, guid)].as_array() {
            Some(c) => (
                c[0].as_u64().unwrap() as usize,
                c[1].as_u64().unwrap() as usize,
                c[2].as_u64().unwrap() as usize,
            ),
            None => (0, 0, 0),
        }
    }
    fn has_image(&self, row: &Card) -> bool {
        takes_image(row) && contains(&self.tables["images"], &table_key(row.raw(), &row.guid))
    }
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool {
        self.tables["busy"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == id)
    }
    fn old_card_key(&self, guid: &str) -> Option<String> {
        let name = self.tables["store_info"][guid].as_str()?;
        Some(if pytext::strip(name).is_empty() {
            String::new()
        } else {
            self.card_key(name)
        })
    }
    fn wires(&self) -> Vec<Wire> {
        wires(&self.tables["wires"])
    }
    fn cant_send_bindings(&self) -> Vec<CantSend> {
        self.tables["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .map(cant_send_of)
            .collect()
    }
    fn xbox_output_on(&self) -> bool {
        self.tables["xbox_output_off"] != true
    }
    fn vjoy_uses(&self, _vjoys: &[(i64, String)]) -> Vec<VJoyUse> {
        // The golden scenarios have no bound-but-unclaimed data: only the 03 S159 tests do.
        Vec::new()
    }
}

fn kind_named(name: &str) -> modules::Kind {
    match name {
        "axis" => modules::Kind::Axis,
        "hat" => modules::Kind::Hat,
        "key" => modules::Kind::Key,
        _ => modules::Kind::Button,
    }
}

#[test]
fn every_card_list_scenario_replays_like_python() {
    let g = golden();
    let mut steps = 0;
    for scn in g["cards"].as_array().unwrap() {
        let st = Fake::new(&scn["config"]);
        let mut be = FakeCards {
            tables: scn["tables"].clone(),
        };
        let mut home = Home::new();
        for step in scn["steps"].as_array().unwrap() {
            let op = step["op"].as_array().unwrap();
            let arg = |i: usize| s(&op[i + 1]).to_string();
            let mut ret = Value::Null;
            match s(&op[0]) {
                "tables" => {
                    for (k, v) in op[1].as_object().unwrap() {
                        be.tables[k] = v.clone();
                    }
                }
                "reload" => home.reload(&st, &be),
                "setFocus" => home.set_focus(&arg(0)),
                "_follow_names" => home.follow_names(&be),
                "_refresh_targets" => home.refresh_targets(&be.wires(), &be.cant_send_bindings()),
                "_refresh_cant_send" => home.refresh_cant_send(&be.cant_send_bindings()),
                "_refresh_inplace" => home.refresh_inplace(&st, &be),
                "_apply_joy" => {
                    let spec = &op[1];
                    let kind = match spec["type"].as_str().unwrap() {
                        "axis" => "axis",
                        "hat" => "hat",
                        "other" => "key",
                        _ => "button",
                    };
                    let identifier = match &spec["identifier"] {
                        Value::Null => Some(0),
                        Value::Number(n) => n.as_i64(),
                        _ => None,
                    };
                    home.apply_joy(
                        s(&spec["guid"]),
                        kind,
                        identifier,
                        &|direction| {
                            let d = if direction.is_empty() {
                                "source"
                            } else {
                                direction
                            };
                            !["dest", "target", "output"]
                                .contains(&pytext::lower(pytext::strip(d)).as_str())
                        },
                        &|row, kind, hid| {
                            let mut doc = Map::new();
                            if let Some(claim) = be.tables["claims"].get(&row.slug) {
                                doc.insert("claim".into(), claim.clone());
                            }
                            Claim::read(&doc).friendly(kind_named(kind), hid as u32)
                        },
                        &|guid, kind, hid| {
                            if modules::guid_key(guid) == modules::guid_key(&osc_guid()) {
                                be.tables["osc"][format!("{kind}:{hid}")]
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_string()
                            } else {
                                String::new()
                            }
                        },
                    );
                }
                "cardMap" => ret = without_new_card_keys(home.card_map(&arg(0))),
                "firstCardMap" => ret = without_new_card_keys(home.first_card_map(&arg(0))),
                "focusedCardMap" => ret = without_new_card_keys(home.focused_card_map()),
                "shownName" => ret = json!(home.shown_name(&arg(0), &arg(1))),
                "otherDestViews" => ret = json!(home.other_dest_views(&arg(0))),
                "boundLine" => ret = json!(home.bound_line(&be, &arg(0))),
                "hiddenCards" => {
                    ret = json!(home
                        .hidden_cards(&st)
                        .iter()
                        .map(|(s, n)| json!({"slug": s, "name": n}))
                        .collect::<Vec<_>>())
                }
                other => panic!("unknown op {other}"),
            }
            steps += 1;
            let label = format!("{} / {}", scn["name"], step["op"]);
            let effects: Vec<Value> = home.take_effects().iter().map(any_effect_json).collect();
            assert_eq!(Value::Array(effects), step["effects"], "effects of {label}");
            assert_eq!(ret, step["ret"], "result of {label}");
            let rows: Vec<Value> = home.rows.iter().map(card_json).collect();
            let want = step["rows"].as_array().unwrap();
            assert_eq!(rows.len(), want.len(), "row count after {label}");
            for (got, want) in rows.iter().zip(want) {
                assert_eq!(got, want, "row after {label}");
            }
            assert_eq!(
                Value::Object(st.values.borrow().clone()),
                step["config"],
                "config after {label}"
            );
            assert_eq!(home.focus, s(&step["focus"]), "focus after {label}");
            assert_eq!(
                json!(home.hidden_names),
                step["hidden_names"],
                "hidden names after {label}"
            );
            let last: BTreeMap<String, [String; 2]> = home
                .last
                .iter()
                .map(|(k, v)| (k.clone(), [v.0.clone(), v.1.clone()]))
                .collect();
            assert_eq!(json!(last), step["last"], "last after {label}");
        }
    }
    assert!(steps > 40, "ran {steps}");
}

#[test]
fn the_view_text_matches_python() {
    let g = golden();
    for case in g["views"].as_array().unwrap() {
        let doc = case["doc"].as_object();
        assert_eq!(view_config_json(doc), s(&case["json"]), "{case}");
        let incoming = parse_view_incoming(s(&case["incoming"]));
        assert_eq!(
            incoming.is_some(),
            case["accepted"].as_bool().unwrap(),
            "{case}"
        );
        if let Some(incoming) = incoming {
            let mut written = case["doc"].as_object().cloned().unwrap_or_default();
            apply_view(&mut written, &incoming, s(&case["name"]));
            assert_eq!(
                serde_json::to_string(&Value::Object(written)).unwrap(),
                serde_json::to_string(&case["written"]).unwrap(),
                "{case}"
            );
        }
    }
}

// ---- Show disconnected (03 S81, S88, S90a, S96, Q10; the Home band's tick box) ---------------

/// One plugged-in stick, and a pedal set seen before that isn't plugged in.
fn gone_tables() -> Value {
    json!({
        "physical": [{"name": "Alpha Stick", "guid": "G1", "vendor_id": 1, "product_id": 2,
                       "button_count": 5, "axis_count": 3, "hat_count": 1}],
        "vjoy": [],
        "disconnected": [{"name": "Beta Pedals", "guid": "G2"}],
        "saved": ["Alpha Stick|G1", "Beta Pedals|G2"],
        "shown": {}, "photos": {}, "damaged": {},
        "counts": {"Alpha Stick|G1": [5, 3, 1], "Beta Pedals|G2": [2, 3, 1]},
        "images": [], "busy": [], "store_info": {}, "wires": [], "bindings": [],
        "claims": {}, "osc": {}
    })
}

fn slugs(home: &Home) -> Vec<String> {
    home.rows.iter().map(|r| r.slug.clone()).collect()
}

/// Fails on the old code: no card for a device that is not plugged in (S96 said its card
/// goes), so `beta-pedals` is missing; and `connected` and the status did not exist.
#[test]
fn a_device_seen_before_gets_a_greyed_card_in_its_saved_place() {
    let st = Fake::new(&json!({"card-order": "beta-pedals,alpha-stick"}));
    let be = FakeCards {
        tables: gone_tables(),
    };
    let mut home = Home::new();
    home.reload(&st, &be);
    let order = slugs(&home);
    assert_eq!(&order[..2], ["beta-pedals", "alpha-stick"], "{order:?}");
    let beta = &home.rows[0];
    assert!(!beta.connected);
    assert_eq!(beta.status, "Not connected");
    assert!(beta.is_module && !beta.is_stub);
    assert_eq!((beta.buttons, beta.axes, beta.hats), (2, 3, 1));
    assert_eq!(beta.guid, "G2");
    assert!(home.rows[1].connected);
    assert_eq!(home.card_map("beta-pedals")["connected"], json!(false));
    assert_eq!(home.card_map("alpha-stick")["connected"], json!(true));
}

/// Fails on the old code: `show_disconnected` and `set_show_disconnected` did not exist, and
/// an unplugged card never came back to the place it had.
#[test]
fn the_tick_box_hides_and_returns_the_cards_and_keeps_their_places() {
    let st = Fake::new(&json!({"card-order": "alpha-stick,beta-pedals,keyboard"}));
    let be = FakeCards {
        tables: gone_tables(),
    };
    let mut home = Home::new();
    // Never written: on.
    assert!(home.show_disconnected(&st));
    home.reload(&st, &be);
    assert!(slugs(&home).contains(&"beta-pedals".to_string()));
    home.take_effects();

    home.set_show_disconnected(&st, false);
    assert_eq!(st.value(CFG_SHOW_DISCONNECTED), json!(false));
    assert!(!home.show_disconnected(&st));
    // One Home Undo step, then the reload.
    assert_eq!(
        home.take_effects(),
        vec![Effect::StepsChanged, Effect::Reload]
    );
    home.reload(&st, &be);
    assert!(!slugs(&home).contains(&"beta-pedals".to_string()));
    // Its place in the saved order stays while it is not showing.
    let kept = order_slugs(&st);
    let alpha = kept.iter().position(|s| s == "alpha-stick").unwrap();
    let beta = kept.iter().position(|s| s == "beta-pedals").unwrap();
    let keyboard = kept.iter().position(|s| s == "keyboard").unwrap();
    assert!(alpha < beta && beta < keyboard, "{kept:?}");

    home.set_show_disconnected(&st, true);
    home.reload(&st, &be);
    let order = slugs(&home);
    let beta_at = order.iter().position(|s| s == "beta-pedals").unwrap();
    assert_eq!(order[beta_at - 1], "alpha-stick", "{order:?}");
    // Setting it to what it is does nothing.
    home.take_effects();
    home.set_show_disconnected(&st, true);
    assert!(home.take_effects().is_empty());
}

/// Fails on the old code: a stack with an unplugged card in it showed as the one card
/// (`stacks` keeps only showing cards, and the unplugged card was never showing).
#[test]
fn an_unplugged_card_keeps_its_place_in_a_stack() {
    let st = Fake::new(&json!({"card-stacks": "alpha-stick+beta-pedals"}));
    let be = FakeCards {
        tables: gone_tables(),
    };
    let mut home = Home::new();
    home.reload(&st, &be);
    assert_eq!(
        home.pile_members(&st, "alpha-stick"),
        ["alpha-stick", "beta-pedals"]
    );
    // Not showing: the stack stays saved, and returns whole.
    home.set_show_disconnected(&st, false);
    home.reload(&st, &be);
    assert_eq!(home.pile_members(&st, "alpha-stick"), ["alpha-stick"]);
    assert_eq!(st.value(CFG_STACKS), json!("alpha-stick+beta-pedals"));
    home.set_show_disconnected(&st, true);
    home.reload(&st, &be);
    assert_eq!(
        home.pile_members(&st, "alpha-stick"),
        ["alpha-stick", "beta-pedals"]
    );
}

/// Fails on the old code: the first card to focus and the first card of a direction (the
/// toolbar's Module Setup) could be a card of a device that is not plugged in.
#[test]
fn an_unplugged_card_is_never_the_first_pick_and_a_hidden_one_stays_hidden() {
    let st = Fake::new(&json!({"card-order": "beta-pedals,alpha-stick"}));
    let be = FakeCards {
        tables: gone_tables(),
    };
    let mut home = Home::new();
    home.reload(&st, &be);
    assert_eq!(home.focus, "alpha-stick");
    assert_eq!(home.first_card_map("source")["slug"], json!("alpha-stick"));

    let st = Fake::new(&json!({"hidden-slugs": "beta-pedals"}));
    let mut home = Home::new();
    home.reload(&st, &be);
    assert!(!slugs(&home).contains(&"beta-pedals".to_string()));
    assert_eq!(home.hidden_names["beta-pedals"], "Beta Pedals");
}

/// 03 S150: a window finds the card of a device that isn't plugged in also while Show
/// disconnected is off or its card is hidden; a device with no module has none. Fails with the
/// lookup over Home's cards only: no line in the window, and Search could not open the page.
#[test]
fn a_windows_card_does_not_depend_on_what_home_shows() {
    let be = FakeCards {
        tables: gone_tables(),
    };
    for settings in [
        json!({}),
        json!({"show-disconnected": false}),
        json!({"hidden-slugs": "beta-pedals"}),
    ] {
        let st = Fake::new(&settings);
        let mut home = Home::new();
        home.reload(&st, &be);
        let guid = be.disconnected_devices()[0].guid.clone();
        let card = home.card_for_guid(&be, &format!("{{{}}}", guid.to_lowercase()));
        assert_eq!(card["slug"], json!("beta-pedals"), "{settings}");
        assert_eq!(card["connected"], json!(false), "{settings}");
        let alpha = home.rows.iter().find(|r| r.slug == "alpha-stick").unwrap();
        let live = home.card_for_guid(&be, &alpha.guid);
        assert_eq!(live["connected"], json!(true), "{settings}");
    }
    let home = Home::new();
    assert!(home.card_for_guid(&be, "").is_empty());
    assert!(home
        .card_for_guid(&be, "{99999999-0000-4000-8000-000000000009}")
        .is_empty());
}

/// Fails on the old code: Refresh read every card as "Connected" again, so the tag went.
#[test]
fn a_refresh_keeps_the_not_connected_status() {
    let st = Fake::new(&json!({}));
    let be = FakeCards {
        tables: gone_tables(),
    };
    let mut home = Home::new();
    home.reload(&st, &be);
    home.refresh_inplace(&st, &be);
    let beta = home.rows.iter().find(|r| r.slug == "beta-pedals").unwrap();
    assert_eq!(beta.status, "Not connected");
    let alpha = home.rows.iter().find(|r| r.slug == "alpha-stick").unwrap();
    assert_eq!(alpha.status, "Connected");
}

// ---- the QML that shows it (source pins: the pages are not run here) ----------------------

fn qml(src: &str) -> String {
    src.replace("\r\n", "\n")
}

/// Fails on the old source: the Home band had only Compact view and Layout, and the model had
/// no `showDisconnected` for the card to read.
#[test]
fn the_home_band_has_show_disconnected_right_after_compact_view() {
    let home = qml(include_str!("../../../../../qml/StatusPage.qml"));
    // The Home band is its own file (StatusPageBar.qml, split out of StatusPage.qml).
    let page = qml(include_str!("../../../../../qml/StatusPageBar.qml"));
    let compact = page.find("text: \"Compact view\"").expect("Compact view");
    let show = page
        .find("text: \"Show disconnected\"")
        .expect("Show disconnected tick box");
    let layout = page
        .find("objectName: \"homeLayoutLabel\"")
        .expect("Layout label");
    assert!(
        compact < show && show < layout,
        "after Compact view, before Layout"
    );
    assert!(page.contains("objectName: \"homeShowDisconnected\""));
    assert!(page.contains("page.model.showDisconnected"));
    // The box runs the action; the action sets the model.
    assert!(page.contains("page.runAction(\"home.showDisconnected.set\", {on: checked})"));
    assert!(home.contains("_page.model.setShowDisconnected(on)"));
    // The card reads whether its device is plugged in from the model's card map.
    assert!(home.contains("card.connected = info.connected !== false"));
}

/// Fails on the old source: Open Device Bindings, Device Mapping Editor, Auto Mapping Tool,
/// Search, Copy Setup, Change vJoy Output, Export and Import were greyed on an unplugged card
/// and Enter and a double-click left Device Bindings shut (D-OFFLINE-EDIT, 03 S88, S150).
#[test]
fn the_card_menu_has_sensitivity_and_greys_only_what_needs_the_device_itself() {
    let card = qml(include_str!("../../../../../qml/StatusCard.qml"));
    // Each row is built by _row, which names the home.card.menu action.
    assert!(card.contains("o.actionId = \"home.card.menu\""));
    assert!(card.contains("import \"sensitivity_open.js\" as SensitivityOpen"));
    assert!(card.contains("SensitivityOpen.forDevice(_card.guid,"));
    assert!(card.contains("_row(\"Sensitivity\u{2026}\""));
    // Offered for an input module with an axis, not while a profile runs.
    assert!(card.contains("function _sensitivityOffered()"));
    assert!(card.contains("backend.gremlinActive"));
    // What an unplugged card greys: the reason is the tooltip, shown even where
    // unavailable items are hidden.
    assert!(card.contains("o.tip = _card.notConnectedWhy"));
    assert!(card.contains("o.shownOff = true"));
    for item in [
        "Calibration",
        "vJoy Viewer",
        "Device Information",
        "Swap with Another Stick\u{2026}",
    ] {
        assert!(
            card.contains(&format!("_needsDevice(\"{item}\"")),
            "{item} is greyed on an unplugged card"
        );
    }
    assert_eq!(
        card.matches("_needsDevice(\"").count(),
        4,
        "no other item is greyed on an unplugged card"
    );
    for item in [
        "dest ? \"Output View\" : \"Open Device Bindings\"",
        "\"Device Mapping Editor\"",
        "\"Auto Mapping Tool\"",
        "\"Search this device\"",
        "\"Copy Setup to Another Stick\u{2026}\"",
        "\"Change vJoy Output\u{2026}\"",
        "\"Import Device\u{2026}\"",
    ] {
        assert!(
            card.contains(&format!("_row({item}")),
            "{item} works on an unplugged card"
        );
    }
    // Export Device… still needs the module file.
    assert!(card.contains(
        "_row(\"Export Device\u{2026}\", function() { _card.exportDevice() }, _card.isModule)"
    ));
    // What it keeps.
    // The layout items work on an unplugged card too (D-NF2-DC-DETAILS 1).
    for item in [
        "Hide Card",
        "Stack Selected Cards",
        "Hide Selected Cards",
        "Reset Size of Selected Cards",
        "Unstack",
        "Unstack All",
        "Reset Size",
        "Reset All Card Sizes",
        "Reset Card Layout",
    ] {
        assert!(
            card.contains(&format!("_row(\"{item}\"")),
            "{item} stays usable on an unplugged card"
        );
        assert!(
            !card.contains(&format!("_needsDevice(\"{item}\"")),
            "{item} is not greyed"
        );
    }
    for item in ["Module Setup\u{2026}", "Delete Device"] {
        assert!(
            card.contains(&format!("_row(\"{item}\"")),
            "{item} stays on an unplugged card"
        );
        assert!(
            !card.contains(&format!("_needsDevice(\"{item}\"")),
            "{item}"
        );
    }
    assert!(card.contains(
        "_row(_card.hasImage ? \"Change Device Image\u{2026}\" : \"Add Device Image\u{2026}\","
    ));
    assert!(card.contains("_row(\"Remove Device Image\""));
    // The tag, and Enter / double-click open Device Bindings, plugged in or not.
    assert!(card.contains("\"Not connected\""));
    assert!(card.contains("opacity: (_card.connected && !_card.outputOff) ? 1 : 0.55"));
    assert!(card.contains("Keys.onReturnPressed: _openBindings()"));
    assert!(card.contains("_card._openBindings()"));
}

/// Fails on the previous code: ticking or clearing Show disconnected made no Home Undo step
/// (D-NF2-DC-DETAILS 2, 03 S136), so there was nothing to undo and `undo_labels` stayed empty.
#[test]
fn show_disconnected_is_one_home_undo_step_like_compact_view() {
    let st = Fake::new(&json!({"show-disconnected": true}));
    let be = FakeCards {
        tables: gone_tables(),
    };
    let mut home = Home::new();
    home.reload(&st, &be);
    home.set_show_disconnected(&st, false);
    assert_eq!(home.undo_labels(), ["Show Disconnected Off"]);
    home.take_effects();
    home.undo(&st);
    assert_eq!(st.value(CFG_SHOW_DISCONNECTED), json!(true));
    // The undo reloads, so the card is back.
    assert!(home.take_effects().contains(&Effect::Reload));
    home.reload(&st, &be);
    assert!(slugs(&home).contains(&"beta-pedals".to_string()));
    home.redo(&st);
    assert_eq!(st.value(CFG_SHOW_DISCONNECTED), json!(false));
    assert!(home.undo_labels().len() == 1 && home.can_undo());
}

/// Gripe 18: Compact view, Show disconnected and Show devices without a module changed in
/// Options reach the open Home page at once. The rule the Home model applies on a `configChanged`
/// notice; on the old code the model had no such step (it refreshed the cards in place only).
#[test]
fn home_follows_the_three_view_settings_changed_in_options() {
    let st = Fake::new(&json!({}));
    let shown = ViewSnap::read(&st);
    // Nothing changed: nothing to do.
    assert_eq!(
        ViewSnap::follow(Some(shown), ViewSnap::read(&st)),
        ViewFollow {
            panes: false,
            reload: false
        }
    );
    // Compact view: the page re-reads, the cards stay.
    st.write(CFG_COMPACT, json!(true));
    assert_eq!(
        ViewSnap::follow(Some(shown), ViewSnap::read(&st)),
        ViewFollow {
            panes: true,
            reload: false
        }
    );
    // Show disconnected: the tick box and the card list.
    st.write(CFG_COMPACT, json!(false));
    st.write(CFG_SHOW_DISCONNECTED, json!(false));
    assert_eq!(
        ViewSnap::follow(Some(shown), ViewSnap::read(&st)),
        ViewFollow {
            panes: true,
            reload: true
        }
    );
    // Show devices without a module: the card list.
    st.write(CFG_SHOW_DISCONNECTED, json!(true));
    st.write(CFG_SHOW_STUBS, json!(false));
    assert_eq!(
        ViewSnap::follow(Some(shown), ViewSnap::read(&st)),
        ViewFollow {
            panes: false,
            reload: true
        }
    );
    // Before the first reload there is nothing to compare with.
    assert_eq!(
        ViewSnap::follow(None, ViewSnap::read(&st)),
        ViewFollow {
            panes: false,
            reload: false
        }
    );
}

/// Gripe 49: a device whose driver name is blank has a card and a Device Bindings title that
/// read "Unnamed device" (one rule, `modules::or_unnamed`). Fails on the old code: the card's
/// name and `shown_name` were empty.
#[test]
fn a_device_with_no_name_is_shown_as_unnamed_device() {
    let st = Fake::new(&json!({}));
    let be = FakeCards {
        tables: json!({
            "physical": [{"name": "   ", "guid": "G9", "vendor_id": 1, "product_id": 2,
                           "button_count": 5, "axis_count": 3, "hat_count": 1}],
            "vjoy": [], "disconnected": [], "saved": [],
            "shown": {}, "photos": {}, "damaged": {}, "counts": {},
            "images": [], "busy": [], "store_info": {}, "wires": [], "bindings": [],
            "claims": {}, "osc": {}
        }),
    };
    let mut home = Home::new();
    home.reload(&st, &be);
    let card = home
        .rows
        .iter()
        .find(|r| r.guid == "G9")
        .expect("the nameless device's card");
    assert_eq!(card.name, "Unnamed device");
    assert_eq!(home.shown_name("G9", "   "), "Unnamed device");
    // Nothing asked for: nothing to name (Device Bindings with no device selected).
    assert_eq!(home.shown_name("", ""), "");
}

/// Gripe 48: the Keyboard's and OSC's Device Image item is on even with no module file (Add
/// Image makes it). Fails on the old source, where it was on only for `isModule`.
#[test]
fn the_keyboard_card_offers_add_image_without_a_module() {
    let card = qml(include_str!("../../../../../qml/StatusCard.qml"));
    assert!(card.contains("(_card.isModule || notStick) && _card.damaged === \"\""));
    assert!(!card.contains("_card.isModule && _card.damaged === \"\""));
}

/// Gripe 68: the room for the Not connected tag beside the card's name is kept only in Compact
/// view; elsewhere the full width shows the name. Fails on the old source, which kept it for
/// every unplugged card.
#[test]
fn the_card_title_keeps_room_for_the_tag_only_in_compact_view() {
    let card = qml(include_str!("../../../../../qml/StatusCard.qml"));
    assert!(card.contains(
        "Layout.rightMargin: (_card.compactView && _notConnectedTag.visible)\n                        ? _notConnectedTag.width + Style.dp(4) : 0"
    ));
    assert!(!card.contains("Layout.rightMargin: _card.connected ? 0"));
}

// ---- A vJoy card's own states (03 S159) ------------------------------------------------------

fn vjoy_card(id: i64, is_module: bool) -> Card {
    Card {
        direction: "dest".into(),
        vjoy_id: id,
        is_module,
        is_stub: !is_module,
        ..Card::default()
    }
}

/// Fails on the old code: `apply_vjoy_states` and the card's vJoy fields don't exist there.
#[test]
fn a_vjoy_with_a_module_and_unclaimed_outputs_reads_unclaimed_with_its_count_and_tip() {
    let mut rows = vec![vjoy_card(1, true)];
    let uses = [VJoyUse {
        vjoy_id: 1,
        senders: 3,
        unclaimed: vec![
            "Button 5 (sent by A)".into(),
            "Axis 2 (sent by B, C)".into(),
        ],
    }];
    assert_eq!(apply_vjoy_states(&mut rows, &uses), vec![0]);
    assert_eq!(rows[0].vjoy_state, "unclaimed");
    assert_eq!(rows[0].vjoy_count, 2);
    assert_eq!(
        rows[0].vjoy_tip,
        "Button 5 (sent by A)\nAxis 2 (sent by B, C)"
    );
    // Nothing changed: nothing to tell Qt.
    assert!(apply_vjoy_states(&mut rows, &uses).is_empty());
}

/// Fails on the old code (no such state).
#[test]
fn a_vjoy_with_no_module_that_bindings_send_to_reads_no_module_not_sent() {
    let mut rows = vec![vjoy_card(2, false)];
    let uses = [VJoyUse {
        vjoy_id: 2,
        senders: 4,
        unclaimed: Vec::new(),
    }];
    apply_vjoy_states(&mut rows, &uses);
    assert_eq!(rows[0].vjoy_state, "no-module");
    assert_eq!(rows[0].vjoy_count, 4);
}

/// Fails on the old code (no such state).
#[test]
fn a_vjoy_with_no_module_and_nothing_sending_reads_none_yet() {
    let mut rows = vec![vjoy_card(3, false)];
    apply_vjoy_states(&mut rows, &[]);
    assert_eq!(rows[0].vjoy_state, "none-yet");
}

/// Fails on the old code (no such state to be empty).
#[test]
fn a_vjoy_that_is_fine_and_every_other_card_read_nothing_extra() {
    let mut rows = vec![
        vjoy_card(1, true),
        Card {
            direction: "source".into(),
            ..Card::default()
        },
        Card {
            direction: "dest".into(),
            tab: "xbox".into(),
            vjoy_id: 0,
            ..Card::default()
        },
    ];
    // Claimed everything it is sent: no unclaimed list.
    let uses = [VJoyUse {
        vjoy_id: 1,
        senders: 2,
        unclaimed: Vec::new(),
    }];
    apply_vjoy_states(&mut rows, &uses);
    assert!(rows.iter().all(|r| r.vjoy_state.is_empty()));
}

/// The keys the Rust card map has that the old program's golden doesn't (the vJoy state of a card,
/// `the_card_map_carries_the_vjoy_state_to_qml`): left out of the golden comparison only.
const NEW_CARD_KEYS: [&str; 4] = ["vjoyState", "vjoyCount", "vjoyTip", "outputOff"];

fn without_new_card_keys(mut map: Map<String, Value>) -> Value {
    for key in NEW_CARD_KEYS {
        map.remove(key);
    }
    Value::Object(map)
}

/// Fails on the old code: the card's map has no `vjoyState`.
#[test]
fn the_card_map_carries_the_vjoy_state_to_qml() {
    let home = Home::new();
    let mut row = vjoy_card(1, true);
    row.vjoy_state = "unclaimed".into();
    row.vjoy_count = 2;
    row.vjoy_tip = "tip".into();
    let map = home.row_map(&row);
    assert_eq!(map["vjoyState"], json!("unclaimed"));
    assert_eq!(map["vjoyCount"], json!(2));
    assert_eq!(map["vjoyTip"], json!("tip"));
}

#[test]
fn the_tip_keeps_ten_lines_then_says_how_many_more() {
    let lines: Vec<String> = (1..=12).map(|n| format!("Button {n}")).collect();
    let tip = unclaimed_tip(&lines);
    assert_eq!(tip.lines().count(), 11);
    assert!(tip.ends_with("\u{2026} and 2 more"));
}

/// 03 S74 (input cards): the last line shows the claim's friendly name for the input, with the
/// hardware name ("button 3") kept for the hover; with no friendly name it falls back to
/// "Button 3". An input the card's direction says not to show leaves the line alone.
#[test]
fn an_input_cards_last_line_is_the_friendly_name_with_the_hardware_name_on_hover() {
    let stick = "{11111111-2222-3333-4444-555555555555}";
    let mut home = Home::new();
    home.rows = vec![Card {
        slug: "stick".into(),
        guid: stick.into(),
        direction: "source".into(),
        ..Card::default()
    }];
    let shows = |direction: &str| direction != "dest";
    let no_osc = |_: &str, _: &str, _: i64| String::new();
    let line = |home: &Home| {
        let map = home.card_map("stick");
        (map["lastLine"].clone(), map["lastHardware"].clone())
    };

    home.apply_joy(
        stick,
        "button",
        Some(3),
        &shows,
        &|_, _, _| "Trigger".into(),
        &no_osc,
    );
    assert_eq!(line(&home), (json!("Trigger"), json!("button 3")));

    home.apply_joy(
        stick,
        "axis",
        Some(2),
        &shows,
        &|_, _, _| String::new(),
        &no_osc,
    );
    assert_eq!(line(&home), (json!("Axis 2"), json!("axis 2")));

    home.rows[0].direction = "dest".into();
    home.apply_joy(
        stick,
        "button",
        Some(5),
        &shows,
        &|_, _, _| "Fire".into(),
        &no_osc,
    );
    assert_eq!(line(&home), (json!("Axis 2"), json!("axis 2")));
}

/// 03 S143: while Xbox output is off the Xbox card reads off (greyed, tagged Off) and no other
/// card does; on again, it reads on. Fails on the old code: the card map had no `outputOff`
/// and the card list never asked whether Xbox output is on.
#[test]
fn the_xbox_card_reads_off_while_xbox_output_is_off() {
    let st = Fake::new(&json!({}));
    let mut tables = gone_tables();
    tables["xbox_output_off"] = json!(true);
    let mut home = Home::new();
    home.reload(&st, &FakeCards { tables });
    assert_eq!(home.card_map("xbox")["outputOff"], json!(true));
    assert!(home.card_map("xbox")["connected"] == json!(true));
    assert_eq!(home.card_map("alpha-stick")["outputOff"], json!(false));
    assert_eq!(home.card_map("keyboard")["outputOff"], json!(false));

    let mut tables = gone_tables();
    tables["xbox_output_off"] = json!(false);
    home.refresh_inplace(&st, &FakeCards { tables });
    assert_eq!(home.card_map("xbox")["outputOff"], json!(false));

    let card = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../qml/StatusCard.qml"
    ))
    .unwrap();
    assert!(card.contains("property bool outputOff: false"));
    assert!(card.contains("opacity: (_card.connected && !_card.outputOff) ? 1 : 0.55"));
    assert!(card.contains("text: _card.connected ? \"Off\" : \"Not connected\""));
}

// ---- One build reads each module file once and walks the usages once --------------------------

/// The scenario's tables behind a counter: which device files a build asked for, how many usage
/// reports it asked for, and every single-question call (photo, damage, counts, exists, wires,
/// can't-send, vJoy senders) that a card build must no longer make one by one.
struct CountingCards {
    inner: FakeCards,
    file_reads: RefCell<Vec<String>>,
    reports: std::cell::Cell<usize>,
    one_by_one: std::cell::Cell<usize>,
}

impl CountingCards {
    fn new(tables: Value) -> Self {
        CountingCards {
            inner: FakeCards { tables },
            file_reads: RefCell::default(),
            reports: std::cell::Cell::new(0),
            one_by_one: std::cell::Cell::new(0),
        }
    }

    fn one(&self) {
        self.one_by_one.set(self.one_by_one.get() + 1);
    }

    fn forget(&self) {
        self.file_reads.borrow_mut().clear();
        self.reports.set(0);
        self.one_by_one.set(0);
    }
}

impl Cards for CountingCards {
    fn physical_devices(&self) -> Vec<PhysicalDevice> {
        self.inner.physical_devices()
    }
    fn vjoy_devices(&self) -> Vec<VJoyDevice> {
        self.inner.vjoy_devices()
    }
    fn disconnected_devices(&self) -> Vec<DisconnectedDevice> {
        self.inner.disconnected_devices()
    }
    fn card_key(&self, name: &str) -> String {
        self.inner.card_key(name)
    }
    fn module_exists(&self, name: &str, guid: &str) -> bool {
        self.one();
        self.inner.module_exists(name, guid)
    }
    fn shown(&self, key: &str, raw: &str) -> String {
        self.inner.shown(key, raw)
    }
    fn photo(&self, name: &str, guid: &str) -> String {
        self.one();
        self.inner.photo(name, guid)
    }
    fn module_damage(&self, name: &str, guid: &str) -> String {
        self.one();
        self.inner.module_damage(name, guid)
    }
    fn claimed_counts(&self, name: &str, guid: &str) -> (usize, usize, usize) {
        self.one();
        self.inner.claimed_counts(name, guid)
    }
    fn has_image(&self, row: &Card) -> bool {
        self.inner.has_image(row)
    }
    fn vjoy_in_use_elsewhere(&self, id: i64) -> bool {
        self.inner.vjoy_in_use_elsewhere(id)
    }
    fn old_card_key(&self, guid: &str) -> Option<String> {
        self.inner.old_card_key(guid)
    }
    fn wires(&self) -> Vec<Wire> {
        self.one();
        self.inner.wires()
    }
    fn cant_send_bindings(&self) -> Vec<CantSend> {
        self.one();
        self.inner.cant_send_bindings()
    }
    fn vjoy_uses(&self, vjoys: &[(i64, String)]) -> Vec<VJoyUse> {
        self.one();
        self.inner.vjoy_uses(vjoys)
    }
    fn xbox_output_on(&self) -> bool {
        self.inner.xbox_output_on()
    }
    fn module_reads(&self, _reads: &BuildReads, name: &str, guid: &str) -> ModuleReads {
        self.file_reads.borrow_mut().push(table_key(name, guid));
        // The tables answer; the counted questions above are not asked.
        ModuleReads {
            saved: contains(&self.inner.tables["saved"], &table_key(name, guid)),
            photo: self.inner.photo(name, guid),
            damaged: self.inner.module_damage(name, guid),
            counts: self.inner.claimed_counts(name, guid),
            image: None,
        }
    }
    fn usage_report(&self, vjoys: &[(i64, String)]) -> UsageReport {
        self.reports.set(self.reports.get() + 1);
        UsageReport {
            wires: self.inner.wires(),
            cant_send: self.inner.cant_send_bindings(),
            vjoy_uses: self.inner.vjoy_uses(vjoys),
        }
    }
}

/// Fails on the old code: a card build asked the device's photo, damage, counts and whether it
/// is saved one question at a time (each its own read of the module file), and the wires, the
/// can't-send list and the vJoy senders one at a time (each its own walk of the open profile's
/// usages). Now one `module_reads` per device and one `usage_report` per build, and a later
/// build asks again (nothing is kept) so it sees what changed.
#[test]
fn a_card_build_reads_each_device_once_and_walks_the_usages_once() {
    let st = Fake::new(&json!({}));
    let be = CountingCards::new(gone_tables());
    let mut home = Home::new();
    home.reload(&st, &be);
    assert_eq!(be.one_by_one.get(), 0, "no question asked one by one");
    assert_eq!(be.reports.get(), 1, "one walk of the usages");
    let mut reads = be.file_reads.borrow().clone();
    reads.sort();
    let mut unique = reads.clone();
    unique.dedup();
    assert_eq!(reads, unique, "each device's file read once: {reads:?}");
    assert!(reads.contains(&"Alpha Stick|G1".to_string()), "{reads:?}");
    assert!(reads.contains(&"Beta Pedals|G2".to_string()), "{reads:?}");

    // The in-place refresh: one walk, each device's file once.
    be.forget();
    home.refresh_inplace(&st, &be);
    assert_eq!(be.one_by_one.get(), 0);
    assert_eq!(be.reports.get(), 1);
    let mut reads = be.file_reads.borrow().clone();
    reads.sort();
    let mut unique = reads.clone();
    unique.dedup();
    assert_eq!(reads, unique, "{reads:?}");

    // The next build sees a change made in between.
    let mut changed = CountingCards::new(gone_tables());
    changed.inner.tables["damaged"] = json!({"Alpha Stick|G1": "it is not valid JSON"});
    home.reload(&st, &changed);
    assert_eq!(
        home.card_map("alpha-stick")["damaged"],
        json!("it is not valid JSON")
    );
    assert_eq!(changed.reports.get(), 1);
}

/// Fails on the old code: `BuildReads` did not exist, so every question about a module file
/// read it again. The first ask loads the file; the same build gets that read back; a new
/// build starts empty (nothing is kept across builds).
#[test]
fn a_builds_reads_are_kept_for_that_build_only() {
    let loads = std::cell::Cell::new(0);
    let load = || {
        loads.set(loads.get() + 1);
        (std::sync::Arc::new(Map::new()), String::new())
    };
    let build = BuildReads::default();
    let path = std::path::Path::new("a/module.json");
    build.file(path, load);
    build.file(path, load);
    assert_eq!(loads.get(), 1);
    assert_eq!(build.loads(), 1);
    BuildReads::default().file(path, load);
    assert_eq!(loads.get(), 2);
}
