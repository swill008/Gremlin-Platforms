// SPDX-License-Identifier: GPL-3.0-only

//! `wait`: what writing this action to a `.gmap` file makes of it (16 S29-S32). The Wait box is
//! new, so its golden cases (`testdata/gmap_in/wait.xml`, `gmap_out/wait.json`) are written by
//! hand: the settings as read, in the order a new box has them.

use gremlin_core::action_registry::WAIT;
use gremlin_core::action_write::{
    action_node, int_prop, push_all, read_action_id, read_int, read_string, string_prop,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::Element;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

/// The node written (no `action-label` / `activation-mode`: the core adds them);
/// None: this action cannot be loaded or written (an unfinished box, `wait::rule::read`).
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    crate::wait::rule::read(action).ok()?;
    let id = read_action_id(action)?;
    let wait_ms = read_int(action, "wait-ms")?;
    let repeat = read_string(action, "repeat-mode")?;
    let count = read_int(action, "repeat-count")?;
    let mut node = action_node(WAIT, &id);
    push_all(
        &mut node,
        [
            int_prop("wait-ms", &wait_ms),
            string_prop("repeat-mode", &repeat),
            int_prop("repeat-count", &count),
        ],
    );
    Some(node)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::profile_model::{actions::et_tostring, NoWriteEnv};
    use gremlin_core::profile_xml::parse_element;

    fn written(body: &str) -> Option<String> {
        let action = parse_element(&format!(
            "<action id=\"AAAAAAAA-0000-4000-8000-000000000001\" type=\"wait\">{body}</action>"
        ))
        .unwrap();
        let env = NoWriteEnv;
        let no_action = |_: &str| false;
        let ctx = WriteCtx {
            has_action: &no_action,
            env: &env,
        };
        write(&action, &ctx).map(|node| et_tostring(&node))
    }

    fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    /// The settings are written as read, in a new box's order, with the id in its plain form;
    /// connections and places are not settings (3.1).
    #[test]
    fn a_wait_box_writes_its_three_settings() {
        let body = [
            prop("string", "repeat-mode", "count"),
            prop("int", "repeat-count", "3"),
            prop("int", "wait-ms", "250"),
        ]
        .concat();
        assert_eq!(
            written(&body).as_deref(),
            Some(
                "<action id=\"aaaaaaaa-0000-4000-8000-000000000001\" type=\"wait\">\
                 <property type=\"int\"><name>wait-ms</name><value>250</value></property>\
                 <property type=\"string\"><name>repeat-mode</name><value>count</value></property>\
                 <property type=\"int\"><name>repeat-count</name><value>3</value></property>\
                 </action>"
            )
        );
    }

    /// An unfinished box can't be written: a repeat word that is not Hold, Count or Toggle, a
    /// wait under 10 ms (16 S29), a missing setting.
    #[test]
    fn a_wait_box_with_a_bad_setting_is_not_written() {
        let ok = |mode: &str, ms: &str| {
            [
                prop("int", "wait-ms", ms),
                prop("string", "repeat-mode", mode),
                prop("int", "repeat-count", "2"),
            ]
            .concat()
        };
        assert!(written(&ok("hold", "200")).is_some());
        assert_eq!(written(&ok("single", "200")), None);
        assert_eq!(written(&ok("Hold", "200")), None);
        assert_eq!(written(&ok("hold", "soon")), None);
        assert_eq!(written(&ok("hold", "9")), None);
        assert!(written(&ok("toggle", "10")).is_some());
        assert_eq!(written(&prop("int", "wait-ms", "200")), None);
    }
}
