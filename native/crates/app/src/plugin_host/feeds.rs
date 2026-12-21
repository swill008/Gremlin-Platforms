// SPDX-License-Identifier: GPL-3.0-only

//! `vjoyFeeds` (15 S47): what feeds each vJoy output of the open profile, and whether each
//! feeding stick is plugged in now, read from the Search index's open rows. The reduction is
//! `gremlin_core::search_index::vjoy_feeds`; this is the host's call.

use std::sync::Arc;

use gremlin_core::search_index::vjoy_feeds::{vjoy_feeds as reduce, Plugged};
use gremlin_core::search_index::{current_index, SearchRow};
use serde_json::{json, Value};

use super::PluginHost;

/// `{"ok", "building", "outputs": [...]}` as JSON text (see `vjoy_feeds::vjoy_feeds` for an
/// output's shape). While the index is still being built, or has not been made, `building` is
/// true and the list is what is known so far.
pub(crate) fn vjoy_feeds(host: &Arc<PluginHost>) -> String {
    let world = Arc::clone(host.world());
    let models = plugged_models(&world.devices());
    feeds_from(
        current_index().map(|index| {
            let building = index.status().state == "building";
            (index.rows(), building)
        }),
        &move |guid| world.device_ids(guid),
        &models,
    )
    .to_string()
}

/// The vendor and product ids of the physical devices in `HostWorld::devices` (vJoy devices
/// are left out: they are what is fed, not a feeding stick).
fn plugged_models(devices: &Value) -> Vec<(u16, u16)> {
    devices
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["plugged"].as_bool().unwrap_or(true))
        .filter(|d| !d["isVjoy"].as_bool().unwrap_or(false))
        .filter_map(|d| {
            Some((
                u16::try_from(d["vid"].as_u64()?).ok()?,
                u16::try_from(d["pid"].as_u64()?).ok()?,
            ))
        })
        .collect()
}

/// [`vjoy_feeds`] over rows already taken (None: the program has no index yet).
fn feeds_from(
    rows: Option<(Arc<Vec<Arc<SearchRow>>>, bool)>,
    by_guid: &dyn Fn(&str) -> Option<(u16, u16)>,
    models: &[(u16, u16)],
) -> Value {
    let (rows, building) = match rows {
        Some((rows, building)) => (rows, building),
        None => (Arc::new(Vec::new()), true),
    };
    let mut feeds = reduce(&rows, &Plugged { by_guid, models });
    feeds["building"] = json!(building);
    feeds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_index_yet_is_an_empty_answer_that_says_it_is_building() {
        let got = feeds_from(None, &|_| None, &[]);
        assert_eq!(got["ok"], true);
        assert_eq!(got["building"], true);
        assert_eq!(got["outputs"], json!([]));
    }

    #[test]
    fn a_finished_index_with_no_rows_is_not_building() {
        let got = feeds_from(Some((Arc::new(Vec::new()), false)), &|_| None, &[]);
        assert_eq!(got["building"], false);
        assert_eq!(got["outputs"], json!([]));
    }

    #[test]
    fn plugged_models_are_the_physical_devices_of_the_device_list() {
        let devices = json!([
            {"guid": "a", "vid": 0x231D, "pid": 0x0200, "plugged": true, "isVjoy": false},
            {"guid": "b", "vid": 0x1234, "pid": 0xBEAD, "plugged": true, "isVjoy": true},
            {"guid": "c", "vid": 0x044F, "pid": 0x0402, "plugged": false},
            {"guid": "d", "name": "no ids"},
        ]);
        assert_eq!(plugged_models(&devices), vec![(0x231D, 0x0200)]);
        assert_eq!(plugged_models(&json!(null)), Vec::<(u16, u16)>::new());
    }
}
