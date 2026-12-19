// SPDX-License-Identifier: GPL-3.0-only

//! `controlFacts` (15 S24): neutral facts about one stick's controls for a plugin's
//! recommendations, read from the Search index (profiles, the open profile, Device Library
//! configurations). The host never reads a game's meaning: the plugin interprets the facts.
//! The reduction is `gremlin_core::search_index::control_facts`; this is the host's call.

use std::sync::Arc;

use gremlin_core::search_index::control_facts::{control_facts as reduce, parse_vid_pid};
use gremlin_core::search_index::{current_index, SearchRow};
use serde_json::{json, Value};

use super::PluginHost;

/// The facts for the stick `vid_pid` ("VVVVPPPP", vendor first) as JSON text:
/// `{"ok", "building", "vidPid", "rows", "controls": [...]}` (see
/// `control_facts::control_facts` for a control's shape); `{"ok": false, "error"}` for ids
/// that are not eight hex digits. While the index is still being built, or has not been
/// made, `building` is true and the lists are what is known so far.
pub(crate) fn control_facts(host: &Arc<PluginHost>, vid_pid: &str) -> String {
    let world = Arc::clone(host.world());
    facts_from(
        current_index().map(|index| {
            let building = index.status().state == "building";
            (index.rows(), building)
        }),
        vid_pid,
        &move |guid| world.device_ids(guid),
    )
    .to_string()
}

/// [`control_facts`] over rows already taken (None: the program has no index yet).
fn facts_from(
    rows: Option<(Arc<Vec<Arc<SearchRow>>>, bool)>,
    vid_pid: &str,
    plugged: &dyn Fn(&str) -> Option<(u16, u16)>,
) -> Value {
    let Some(ids) = parse_vid_pid(vid_pid) else {
        return json!({
            "ok": false,
            "error": "bad_vid_pid",
            "text": "A stick's ids are eight hexadecimal digits: vendor then product.",
        });
    };
    let (rows, building) = match rows {
        Some((rows, building)) => (rows, building),
        None => (Arc::new(Vec::new()), true),
    };
    let mut facts = reduce(&rows, ids, plugged, &[]);
    facts["building"] = json!(building);
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_that_are_not_eight_hex_digits_are_refused() {
        for bad in ["", "231D", "231D020", "231D02000", "ZZZZ0200"] {
            let got = facts_from(None, bad, &|_| None);
            assert_eq!(got["ok"], false, "{bad:?}");
            assert_eq!(got["error"], "bad_vid_pid");
        }
    }

    #[test]
    fn no_index_yet_is_an_empty_answer_that_says_it_is_building() {
        let got = facts_from(None, "231D0200", &|_| None);
        assert_eq!(got["ok"], true);
        assert_eq!(got["building"], true);
        assert_eq!(got["vidPid"], "231D0200");
        assert_eq!(got["controls"], json!([]));
    }

    #[test]
    fn a_finished_index_with_no_rows_is_not_building() {
        let got = facts_from(Some((Arc::new(Vec::new()), false)), "231D:0200", &|_| None);
        assert_eq!(got["building"], false);
        assert_eq!(got["vidPid"], "231D0200");
    }
}
