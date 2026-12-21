// SPDX-License-Identifier: GPL-3.0-only

//! What feeds each vJoy output of the open profile (15 S47): for every vJoy button, axis and
//! hat the open profile drives, the physical stick inputs bound to it, read from the Search
//! index's "open" rows (the layer rule: no plugin reads the profile itself). It works for
//! sticks that are not plugged in: the rows keep each binding's device guid and name.
//!
//! The reducer only restates rows (it is `control_facts::outputs_of` turned around); whether a
//! stick is plugged in is the caller's answer.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{json, Value};

use super::SearchRow;
use crate::modules::guid_key;
use crate::references::{IdKey, Target};

fn kind_name(input_type: i64) -> Option<&'static str> {
    match input_type {
        2 => Some("axis"),
        3 => Some("button"),
        4 => Some("hat"),
        _ => None,
    }
}

/// What the caller knows about the devices plugged in now.
pub struct Plugged<'a> {
    /// The vendor and product id of a plugged-in device by its guid; `None` when that guid is
    /// not plugged in.
    pub by_guid: &'a dyn Fn(&str) -> Option<(u16, u16)>,
    /// The vendor and product ids of every (physical) device plugged in now: a stick whose
    /// guid changed (another USB port) still counts as plugged when its model is here.
    pub models: &'a [(u16, u16)],
}

/// One physical input bound to a vJoy output.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Feed {
    device_name: String,
    device: String,
    kind: &'static str,
    id: i64,
    mode: String,
}

/// `{"ok": true, "outputs": [{"vjoy", "kind": "button"|"axis"|"hat", "id", "feeds": [{"device":
/// guid, "deviceName", "vid", "pid", "plugged", "kind", "id", "label", "mode"}]}]}` from the
/// open profile's rows (`source == "open"`).
///
/// Only a stick's axes, buttons and hats count as feeds, and only a binding's own mode (a
/// child mode's inherited copy would list the binding twice). `vid`/`pid` are numbers, null
/// when neither the row nor a plugged-in device knows them. A stick is `plugged` when its guid
/// is plugged in, or its model (vid/pid) is. Outputs are ordered by vJoy number, kind, id;
/// feeds by device name, kind, id, mode; the same input in the same mode is listed once.
pub fn vjoy_feeds(rows: &[Arc<SearchRow>], plugged: &Plugged<'_>) -> Value {
    // Per output, its feeds; per feed, the row it was first seen in (label, ids).
    let mut outputs: BTreeMap<(i64, &'static str, i64), BTreeMap<Feed, &SearchRow>> =
        BTreeMap::new();
    for row in rows {
        if row.source != "open" || !row.inherited_from.is_empty() {
            continue;
        }
        let Some(kind) = kind_name(row.input_type) else {
            continue;
        };
        let IdKey::Num(id) = row.input_id else {
            continue;
        };
        for target in &row.target_keys {
            let Target::Vjoy(vjoy, output_type, output_id) = target else {
                continue;
            };
            let Some(output_kind) = kind_name(*output_type) else {
                continue;
            };
            let feed = Feed {
                device_name: row.device_name.clone(),
                device: guid_key(&row.device_guid),
                kind,
                id,
                mode: row.mode.clone(),
            };
            outputs
                .entry((*vjoy, output_kind, *output_id))
                .or_default()
                .entry(feed)
                .or_insert(row);
        }
    }
    let outputs: Vec<Value> = outputs
        .into_iter()
        .map(|((vjoy, kind, id), feeds)| {
            let feeds: Vec<Value> = feeds
                .into_iter()
                .map(|(feed, row)| {
                    let here = (plugged.by_guid)(&row.device_guid);
                    let ids = row.vid_pid.or(here);
                    let is_plugged =
                        here.is_some() || ids.is_some_and(|ids| plugged.models.contains(&ids));
                    json!({
                        "device": row.device_guid,
                        "deviceName": feed.device_name,
                        "vid": ids.map(|(v, _)| v),
                        "pid": ids.map(|(_, p)| p),
                        "plugged": is_plugged,
                        "kind": feed.kind,
                        "id": feed.id,
                        "label": row.input_label,
                        "mode": feed.mode,
                    })
                })
                .collect();
            json!({"vjoy": vjoy, "kind": kind, "id": id, "feeds": feeds})
        })
        .collect();
    json!({"ok": true, "outputs": outputs})
}

#[cfg(test)]
mod tests {
    use super::*;

    const STICK: &str = "{11111111-0000-0000-0000-000000000001}";
    const THROTTLE: &str = "{22222222-0000-0000-0000-000000000002}";

    fn row(source: &str, guid: &str, name: &str, input_type: i64, id: i64) -> SearchRow {
        SearchRow {
            source: source.to_owned(),
            source_name: "Ship".to_owned(),
            source_path: String::new(),
            device_guid: guid.to_owned(),
            device_name: name.to_owned(),
            mode: "Default".to_owned(),
            input_type,
            input_id: IdKey::Num(id),
            input_label: format!("{} {id}", kind_name(input_type).unwrap_or("?")),
            custom_name: String::new(),
            action_tag: "remap".to_owned(),
            action_name: "Remap".to_owned(),
            text: String::new(),
            targets: Vec::new(),
            target_keys: Vec::new(),
            role: String::new(),
            binding_index: 0,
            path: Vec::new(),
            kinds: Vec::new(),
            notes: Vec::new(),
            inherited_from: String::new(),
            references: Vec::new(),
            unlinked: None,
            link: None,
            vid_pid: None,
            stamp_ms: None,
            key_values: Vec::new(),
        }
    }

    fn to(mut r: SearchRow, targets: &[(i64, i64, i64)]) -> Arc<SearchRow> {
        r.target_keys = targets
            .iter()
            .map(|&(vjoy, kind, id)| Target::Vjoy(vjoy, kind, id))
            .collect();
        Arc::new(r)
    }

    fn nobody() -> Plugged<'static> {
        Plugged {
            by_guid: &|_| None,
            models: &[],
        }
    }

    fn output<'a>(got: &'a Value, vjoy: i64, kind: &str, id: i64) -> &'a Value {
        got["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["vjoy"] == vjoy && o["kind"] == kind && o["id"] == id)
            .unwrap_or_else(|| panic!("no vJoy {vjoy} {kind} {id} in {got}"))
    }

    #[test]
    fn a_stick_feeding_a_vjoy_button_and_axis_is_listed_under_each() {
        let rows = vec![
            to(
                row("open", STICK, "VKBsim Gladiator EVO R", 3, 5),
                &[(1, 3, 5)],
            ),
            to(
                row("open", STICK, "VKBsim Gladiator EVO R", 2, 1),
                &[(1, 2, 1)],
            ),
        ];
        let got = vjoy_feeds(&rows, &nobody());
        assert_eq!(got["ok"], true);
        assert_eq!(got["outputs"].as_array().unwrap().len(), 2, "{got}");
        let button = output(&got, 1, "button", 5);
        assert_eq!(
            button["feeds"],
            json!([{
                "device": STICK,
                "deviceName": "VKBsim Gladiator EVO R",
                "vid": null,
                "pid": null,
                "plugged": false,
                "kind": "button",
                "id": 5,
                "label": "button 5",
                "mode": "Default",
            }])
        );
        let axis = output(&got, 1, "axis", 1);
        assert_eq!(axis["feeds"][0]["kind"], "axis");
        assert_eq!(axis["feeds"][0]["id"], 1);
        // Ordered by vJoy, kind, id: the axis first.
        assert_eq!(got["outputs"][0]["kind"], "axis");
    }

    #[test]
    fn two_sticks_feeding_one_vjoy_are_both_listed() {
        let rows = vec![
            to(row("open", STICK, "Right", 3, 1), &[(1, 3, 1)]),
            to(row("open", THROTTLE, "Left", 3, 2), &[(1, 3, 2)]),
            to(row("open", THROTTLE, "Left", 3, 3), &[(1, 3, 1)]),
        ];
        let got = vjoy_feeds(&rows, &nobody());
        let one = output(&got, 1, "button", 1);
        let names: Vec<&str> = one["feeds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["deviceName"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Left", "Right"]);
        assert_eq!(output(&got, 1, "button", 2)["feeds"][0]["device"], THROTTLE);
    }

    #[test]
    fn rows_from_other_profiles_and_the_library_are_left_out() {
        let rows = vec![
            to(row("profile", STICK, "Right", 3, 1), &[(1, 3, 1)]),
            to(row("library", STICK, "Right", 3, 2), &[(2, 3, 2)]),
        ];
        assert_eq!(vjoy_feeds(&rows, &nobody())["outputs"], json!([]));
    }

    #[test]
    fn plugged_comes_from_the_device_list_by_guid_or_by_model() {
        let mut moved = row("open", THROTTLE, "Left", 3, 2);
        moved.vid_pid = Some((0x231D, 0x0201));
        let rows = vec![
            to(row("open", STICK, "Right", 3, 1), &[(1, 3, 1)]),
            to(moved, &[(1, 3, 2)]),
            to(
                row(
                    "open",
                    "{33333333-0000-0000-0000-000000000003}",
                    "Gone",
                    3,
                    3,
                ),
                &[(2, 3, 3)],
            ),
        ];
        let by_guid =
            |guid: &str| (guid_key(guid) == guid_key(STICK)).then_some((0x231D_u16, 0x0200_u16));
        let plugged = Plugged {
            by_guid: &by_guid,
            models: &[(0x231D, 0x0200), (0x231D, 0x0201)],
        };
        let got = vjoy_feeds(&rows, &plugged);
        let here = &output(&got, 1, "button", 1)["feeds"][0];
        assert_eq!(here["plugged"], true);
        assert_eq!(here["vid"], 0x231D);
        assert_eq!(here["pid"], 0x0200);
        // Its guid is not plugged in, but its model is (another USB port).
        let moved = &output(&got, 1, "button", 2)["feeds"][0];
        assert_eq!(moved["plugged"], true);
        assert_eq!(moved["pid"], 0x0201);
        let gone = &output(&got, 2, "button", 3)["feeds"][0];
        assert_eq!(gone["plugged"], false);
        assert_eq!(gone["vid"], Value::Null);
    }

    #[test]
    fn inherited_copies_are_not_listed_twice_but_other_modes_are_listed() {
        let mut copy = row("open", STICK, "Right", 3, 1);
        copy.mode = "Combat".to_owned();
        copy.inherited_from = "Default".to_owned();
        let mut own = row("open", STICK, "Right", 3, 1);
        own.mode = "Landing".to_owned();
        let rows = vec![
            to(row("open", STICK, "Right", 3, 1), &[(1, 3, 1)]),
            to(copy, &[(1, 3, 1)]),
            to(own, &[(1, 3, 1)]),
            // The same binding read twice (two actions) is one feed.
            to(row("open", STICK, "Right", 3, 1), &[(1, 3, 1)]),
        ];
        let got = vjoy_feeds(&rows, &nobody());
        let modes: Vec<&str> = output(&got, 1, "button", 1)["feeds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["mode"].as_str().unwrap())
            .collect();
        assert_eq!(modes, ["Default", "Landing"]);
    }

    #[test]
    fn hats_count_and_keys_or_other_targets_do_not() {
        let mut key = row("open", STICK, "Right", 1, 0);
        key.input_id = IdKey::Key(30, false);
        let mut to_key = row("open", STICK, "Right", 3, 4);
        to_key.target_keys = vec![Target::Mouse("Left".to_owned())];
        let rows = vec![
            to(row("open", STICK, "Right", 4, 1), &[(1, 4, 1)]),
            to(key, &[(1, 3, 9)]),
            Arc::new(to_key),
        ];
        let got = vjoy_feeds(&rows, &nobody());
        assert_eq!(got["outputs"].as_array().unwrap().len(), 1, "{got}");
        assert_eq!(output(&got, 1, "hat", 1)["feeds"][0]["kind"], "hat");
    }
}
