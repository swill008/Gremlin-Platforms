// SPDX-License-Identifier: GPL-3.0-only

//! The action types the program offers, in the plugin order, with the input types each
//! works on (Python `PluginManager`: the plugins' `tag`, `name` and `input_types`, the
//! folders of `action_plugins/` in name order). `EditorWorld::actions_for` answers
//! "Add Action" from it (`type_action_map`, minus what `can_create` refuses: Map to vJoy
//! with no vJoy output). Equal to `test/golden_files/plugin_table_expected.json`, made by
//! `make_plugin_table_expected.py` from Python's own registry.

use gremlin_core::event::InputType;

/// (tag, shown name, input types).
pub const PLUGINS: &[(&str, &str, &[InputType])] = &[
    ("axis-delta", "Axis Delta", &[InputType::JoystickAxis]),
    (
        "axis-sensitivity",
        "Axis Sensitivity",
        &[InputType::JoystickAxis],
    ),
    (
        "chain",
        "Chain",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "change-mode",
        "Change Mode",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "condition",
        "Condition",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "description",
        "Description",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "double-tap",
        "Double Tap",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "dual-axis-deadzone",
        "Dual Axis Deadzone",
        &[InputType::JoystickAxis],
    ),
    ("hat-buttons", "Hat as Buttons", &[InputType::JoystickHat]),
    (
        "load-profile",
        "Load Profile",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "macro",
        "Macro",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "map-to-keyboard",
        "Map to Keyboard",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "map-to-logical-device",
        "Map to Logical Device",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "map-to-mouse",
        "Map to Mouse",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "map-to-vjoy",
        "Map to vJoy",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "map-to-xbox",
        "Map to Xbox",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    ("merge-axis", "Merge Axis", &[InputType::JoystickAxis]),
    (
        "pause-resume",
        "Pause and Resume",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "play-sound",
        "Play Sound",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "reference",
        "Reference",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "response-curve",
        "Response Curve",
        &[InputType::JoystickAxis],
    ),
    (
        "root",
        "Root",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
    ),
    (
        "run-command",
        "Run Command",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "send-osc",
        "Send OSC",
        &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::Keyboard,
        ],
    ),
    (
        "smart-toggle",
        "Smart Toggle",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    ("split-axis", "Split Axis", &[InputType::JoystickAxis]),
    (
        "tempo",
        "Tempo",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
    (
        "text-to-speech",
        "Text to Speech",
        &[InputType::JoystickButton, InputType::Keyboard],
    ),
];

/// `type_action_map[behavior]`: (name, tag) of every type that works on the input type, in
/// the plugin order; `vjoy_output`: whether `MapToVjoyData.can_create` holds.
pub fn actions_for(behavior: InputType, vjoy_output: bool) -> Vec<(String, String)> {
    PLUGINS
        .iter()
        .filter(|(tag, _, kinds)| {
            kinds.contains(&behavior) && (vjoy_output || *tag != "map-to-vjoy")
        })
        .map(|(tag, name, _)| ((*name).to_owned(), (*tag).to_owned()))
        .collect()
}

/// The names the Add Action menu's order starts with (`update_action_priorities`).
pub const OFFERED_FIRST: [&str; 3] = ["Map to vJoy", "Macro", "Response Curve"];

/// Every action type's shown name in the order a new install offers them
/// (`update_action_priorities`: Map to vJoy, Macro and Response Curve first, the rest by name).
pub fn plugin_names() -> Vec<String> {
    let all: Vec<&str> = PLUGINS.iter().map(|(_, name, _)| *name).collect();
    let mut rest: Vec<&str> = all
        .iter()
        .copied()
        .filter(|n| !OFFERED_FIRST.contains(n))
        .collect();
    rest.sort_unstable();
    OFFERED_FIRST
        .iter()
        .copied()
        .filter(|n| all.contains(n))
        .chain(rest)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_names_put_the_first_three_first_then_the_rest_by_name() {
        let names = plugin_names();
        assert_eq!(names.len(), PLUGINS.len());
        assert_eq!(names[..3], OFFERED_FIRST);
        let rest = &names[3..];
        assert!(rest.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(rest[0], "Axis Delta");
    }

    /// `InputType.<member>.name`.
    fn member(kind: InputType) -> &'static str {
        match kind {
            InputType::JoystickAxis => "JoystickAxis",
            InputType::JoystickButton => "JoystickButton",
            InputType::JoystickHat => "JoystickHat",
            InputType::Keyboard => "Keyboard",
            InputType::Mouse => "Mouse",
            InputType::VirtualButton => "VirtualButton",
            InputType::Invalid => "Invalid",
        }
    }

    #[test]
    fn the_table_equals_pythons_registry() {
        let text = include_str!("../../../../test/golden_files/plugin_table_expected.json");
        let want: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
        assert_eq!(want.len(), PLUGINS.len());
        for (row, (tag, name, kinds)) in want.iter().zip(PLUGINS) {
            assert_eq!(row["tag"], *tag);
            assert_eq!(row["name"], *name);
            let names: Vec<&str> = kinds.iter().map(|k| member(*k)).collect();
            let wanted: Vec<&str> = row["input_types"]
                .as_array()
                .map(|l| l.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            assert_eq!(names, wanted, "{tag}");
        }
    }

    #[test]
    fn map_to_vjoy_is_offered_only_with_a_vjoy_output() {
        let tags = |vjoy| -> Vec<String> {
            actions_for(InputType::JoystickAxis, vjoy)
                .into_iter()
                .map(|(_, t)| t)
                .collect()
        };
        assert!(tags(true).contains(&"map-to-vjoy".to_owned()));
        assert!(!tags(false).contains(&"map-to-vjoy".to_owned()));
    }
}
