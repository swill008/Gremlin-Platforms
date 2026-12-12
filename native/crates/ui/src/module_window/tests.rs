// SPDX-License-Identifier: GPL-3.0-only

//! The status card rules against `testdata/golden.json`, which `testdata/gen_golden.py` wrote
//! by running the real `gremlin/ui/module_model.py` (over fakes for the option store, the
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
    for case in g["pure"]["unplugged_reason"].as_array().unwrap() {
        assert_eq!(unplugged_reason(s(&case[0])), s(&case[1]));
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
        "Module file damaged \u{2013} inputs blocked"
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
                "cardMap" => ret = Value::Object(home.card_map(&arg(0))),
                "firstCardMap" => ret = Value::Object(home.first_card_map(&arg(0))),
                "focusedCardMap" => ret = Value::Object(home.focused_card_map()),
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
