// SPDX-License-Identifier: GPL-3.0-only

//! The box a Feedback row's action-state source names (09 S157, S158; 16 S311, S312): one box,
//! `action: "<id>"`, or every copy the one-time converter made of a split Smart Toggle or Tempo,
//! `actions: ["<id>", "<id>", …]` (two or more ids, in place of `action`, never both). A row of
//! the list form is on when any of its boxes is on. A converted file keeps the list form, so it
//! stays after the converter goes. These are the one reader and writer of the two forms: the
//! cleaner, Device Pack's id moves, the converter and the OSC Feedback editor use them.

use serde_json::{Map, Value as Json};

use super::stripped;

const ACTION: &str = "action";
const ACTIONS: &str = "actions";

/// The ids of the boxes the source names, in order: the `actions` list when it holds an id, else
/// `action`; none when it names no box. Blank and repeated ids are left out.
pub fn action_ids(source: &Map<String, Json>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in source
        .get(ACTIONS)
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .map(|id| stripped(Some(id)))
    {
        if !id.is_empty() && !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        let id = stripped(source.get(ACTION));
        if !id.is_empty() {
            ids.push(id);
        }
    }
    ids
}

/// Makes the source name these boxes: two or more as `actions`, one as `action`, none with
/// neither key. The other key goes, so a row never holds both.
pub fn set_action_ids(source: &mut Map<String, Json>, ids: &[String]) {
    source.shift_remove(ACTION);
    source.shift_remove(ACTIONS);
    match ids {
        [] => {}
        [one] => {
            source.insert(ACTION.into(), Json::String(one.clone()));
        }
        many => {
            let list = many.iter().cloned().map(Json::String).collect();
            source.insert(ACTIONS.into(), Json::Array(list));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(value: Json) -> Map<String, Json> {
        value.as_object().unwrap().clone()
    }

    /// 16 S311, S312: a list of two ids is read as both boxes, a list of one as that box, and a
    /// row with only `action` as its one box. Old code: only `action` was read.
    #[test]
    fn both_forms_are_read() {
        let two = map(json!({"kind": "action_state", "actions": [" a ", "b", "", "a"]}));
        assert_eq!(action_ids(&two), ["a", "b"]);
        let one = map(json!({"kind": "action_state", "actions": ["a"], "action": "z"}));
        assert_eq!(action_ids(&one), ["a"]);
        let plain = map(json!({"kind": "action_state", "action": " z "}));
        assert_eq!(action_ids(&plain), ["z"]);
        let empty = map(json!({"kind": "action_state", "actions": [], "action": "z"}));
        assert_eq!(action_ids(&empty), ["z"]);
        assert!(action_ids(&map(json!({"kind": "mode"}))).is_empty());
    }

    /// 3.13: fewer than two ids are written as `action`, two or more as `actions`, never both.
    #[test]
    fn a_list_of_fewer_than_two_ids_becomes_action() {
        let mut source = map(json!({"kind": "action_state", "action": "old"}));
        set_action_ids(&mut source, &["a".into(), "b".into()]);
        assert_eq!(
            Json::Object(source.clone()),
            json!({"kind": "action_state", "actions": ["a", "b"]})
        );
        set_action_ids(&mut source, &["c".into()]);
        assert_eq!(
            Json::Object(source.clone()),
            json!({"kind": "action_state", "action": "c"})
        );
        set_action_ids(&mut source, &[]);
        assert_eq!(Json::Object(source), json!({"kind": "action_state"}));
    }
}
