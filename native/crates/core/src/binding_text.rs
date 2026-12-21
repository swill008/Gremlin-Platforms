// SPDX-License-Identifier: GPL-3.0-only

//! A binding's short text: what one action does, in a few words (07 G12, one owner for the
//! Device Mapping Editor's chip labels and its pool's search text). The caller hands each action
//! over as [`BindingAction`], with the vJoy / Xbox destination already made by
//! [`crate::dest_text`] (`dest_label`).

use crate::health::action_name;
use crate::pytext;

/// One action as the binding text reads it.
#[derive(Debug, Clone, Default)]
pub struct BindingAction {
    pub tag: String,
    /// A Description action's text.
    pub description: String,
    /// Map to Keyboard: the keys' names.
    pub keys: Vec<String>,
    /// Map to vJoy / Map to Xbox: where it sends, short (`dest_text::vjoy_dest_short` /
    /// `xbox_dest_short`).
    pub dest_label: String,
    /// Change Mode: the change type's name ("Cycle", "Previous", "Unwind", ...).
    pub change_type: String,
    pub target_modes: Vec<String>,
    /// Text to Speech: the text.
    pub text: String,
}

/// Short fixed texts for actions whose settings say little at a glance.
fn fixed(tag: &str) -> &'static str {
    match tag {
        "map-to-mouse" => "Mouse",
        "macro" => "Macro",
        "load-profile" => "Load profile",
        "run-command" => "Run command",
        "play-sound" => "Sound",
        "pause-resume" => "Pause / resume",
        "map-to-logical-device" => "Logical Device",
        "send-osc" => "Send OSC",
        _ => "",
    }
}

/// Short text for one action; "" when it says nothing on its own (a Response Curve, a
/// Deadzone, an empty Description...).
pub fn binding_text(action: &BindingAction) -> String {
    match action.tag.as_str() {
        "description" => pytext::strip(&action.description).to_owned(),
        "map-to-keyboard" => action
            .keys
            .iter()
            .filter(|k| !k.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("+"),
        "map-to-vjoy" | "map-to-xbox" => action.dest_label.clone(),
        "change-mode" => {
            let targets = action.target_modes.join("/");
            let any = !action.target_modes.is_empty();
            match action.change_type.as_str() {
                "Cycle" if any => format!("Cycle {targets}"),
                "Cycle" => "Cycle modes".to_owned(),
                "Previous" => "Previous mode".to_owned(),
                "Unwind" => "Unwind mode".to_owned(),
                _ if any => format!("\u{2192} {targets}"),
                _ => "Change mode".to_owned(),
            }
        }
        "text-to-speech" => {
            let said = pytext::strip(&action.text);
            if said.is_empty() {
                "Speak".to_owned()
            } else {
                format!("Say \u{201c}{said}\u{201d}")
            }
        }
        other => fixed(other).to_owned(),
    }
}

/// What a search finds an action by: its [`binding_text`], or its type's name when that is
/// empty (so a Response Curve or a Deadzone can still be found). "" for the hidden root and
/// for an action with no type.
pub fn search_text(action: &BindingAction) -> String {
    if matches!(action.tag.as_str(), "" | "root") {
        return String::new();
    }
    let text = binding_text(action);
    if text.is_empty() {
        action_name(&action.tag)
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(tag: &str) -> BindingAction {
        BindingAction {
            tag: tag.to_owned(),
            ..BindingAction::default()
        }
    }

    /// The search text falls back to the type's name only where the short text is empty.
    #[test]
    fn the_search_text_is_the_short_text_or_the_type_name() {
        assert_eq!(search_text(&action("response-curve")), "Response Curve");
        assert_eq!(
            search_text(&action("dual-axis-deadzone")),
            "Dual Axis Deadzone"
        );
        assert_eq!(search_text(&action("description")), "Description");
        assert_eq!(search_text(&action("macro")), "Macro");
        assert_eq!(search_text(&action("root")), "");
        assert_eq!(search_text(&action("")), "");
        let vjoy = BindingAction {
            dest_label: "vJoy 1 B5".to_owned(),
            ..action("map-to-vjoy")
        };
        assert_eq!(search_text(&vjoy), "vJoy 1 B5");
    }
}
