// SPDX-License-Identifier: GPL-3.0-only

//! The mode-change record (04 S101) and the words every mode display shows from it (04 S102,
//! D-04-MODE-NOTICE): the header "Mode: <name>" ("(held)" while a temporary change holds it,
//! "Not running" with no Run) and the pill "Run → Extra · Boost (EVO R Button 5)". Made once
//! here so the windows only show them and cannot disagree.

use crate::clock::Clock;
use crate::event::{InputId, InputType};

/// One mode change of a Run, made by the wiring on the input thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeChange {
    /// The mode now.
    pub mode: String,
    /// The mode before; empty at Run start.
    pub previous: String,
    /// The mode is a temporary one, held by its Temporary change (the top of the mode stack).
    pub held: bool,
    /// What made the change; None at Run start, at Stop and for the Mode box while stopped
    /// (no pill then).
    pub cause: Option<ModeCause>,
    /// `gremlin.clock` monotonic time of the change, in milliseconds.
    pub at_ms: u64,
}

/// What made a mode change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModeCause {
    /// A Change Mode action: the device and input pressed (or released, for the end of a
    /// temporary change), and the action's label only when the user renamed it.
    Input {
        device: String,
        input: String,
        action_label: Option<String>,
    },
    /// A script's `switch_mode` / `previous_mode` / `cycle_modes`.
    Script,
    /// The main window's Mode box during a Run (04 S54).
    ModeList,
}

/// `gremlin.clock` monotonic time now, in milliseconds: a record's `at_ms`.
pub fn now_ms() -> u64 {
    u64::try_from(crate::clock::program().monotonic().as_millis()).unwrap_or(u64::MAX)
}

/// The header text (S102): "Mode: <name>", "Mode: <name> (held)", or "Not running" when no
/// profile runs (`mode` None).
pub fn header_text(mode: Option<&str>, held: bool) -> String {
    match mode {
        None => "Not running".to_owned(),
        Some(name) if held => format!("Mode: {name} (held)"),
        Some(name) => format!("Mode: {name}"),
    }
}

/// The cause after the pill's "·": "Boost (EVO R Button 5)", "EVO R Button 5", "script",
/// "Mode list".
pub fn cause_text(cause: &ModeCause) -> String {
    match cause {
        ModeCause::Input {
            device,
            input,
            action_label,
        } => {
            let place = if device.is_empty() {
                input.clone()
            } else {
                format!("{device} {input}")
            };
            match action_label {
                Some(label) => format!("{label} ({place})"),
                None => place,
            }
        }
        ModeCause::Script => "script".to_owned(),
        ModeCause::ModeList => "Mode list".to_owned(),
    }
}

/// The pill (S102): "Run → Extra · Boost (EVO R Button 5)". None when no pill shows: no
/// cause (Run start, Stop) or no previous mode.
pub fn pill_text(change: &ModeChange) -> Option<String> {
    let cause = change.cause.as_ref()?;
    if change.previous.is_empty() {
        return None;
    }
    Some(format!(
        "{} → {} · {}",
        change.previous,
        change.mode,
        cause_text(cause)
    ))
}

/// The label a Change Mode action carries in its cause: the user's own name, or None when
/// it is empty or still the type's default "Change Mode".
pub fn renamed_label(label: Option<&str>) -> Option<String> {
    let label = label?.trim();
    (!label.is_empty() && label != crate::health::action_name("change-mode"))
        .then(|| label.to_owned())
}

/// An input as the pill names it: "Button 5", "Axis 2", "Hat 1".
pub fn input_word(input_type: InputType, identifier: InputId) -> String {
    let word = match input_type {
        InputType::JoystickAxis => "Axis",
        InputType::JoystickButton => "Button",
        InputType::JoystickHat => "Hat",
        InputType::Keyboard => "Key",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "Virtual button",
        InputType::Invalid => "Input",
    };
    format!("{word} {identifier}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(label: Option<&str>) -> ModeCause {
        ModeCause::Input {
            device: "EVO R".into(),
            input: "Button 5".into(),
            action_label: label.map(str::to_owned),
        }
    }

    fn change(previous: &str, mode: &str, cause: Option<ModeCause>) -> ModeChange {
        ModeChange {
            mode: mode.into(),
            previous: previous.into(),
            held: false,
            cause,
            at_ms: 0,
        }
    }

    #[test]
    fn header_reads_mode_held_and_not_running() {
        assert_eq!(header_text(Some("Extra"), false), "Mode: Extra");
        assert_eq!(header_text(Some("Extra"), true), "Mode: Extra (held)");
        assert_eq!(header_text(None, true), "Not running");
    }

    #[test]
    fn pill_names_the_cause() {
        let renamed = change("Run", "Extra", Some(input(Some("Boost"))));
        assert_eq!(
            pill_text(&renamed).as_deref(),
            Some("Run → Extra · Boost (EVO R Button 5)")
        );
        let plain = change("Run", "Extra", Some(input(None)));
        assert_eq!(
            pill_text(&plain).as_deref(),
            Some("Run → Extra · EVO R Button 5")
        );
        let script = change("Run", "Extra", Some(ModeCause::Script));
        assert_eq!(pill_text(&script).as_deref(), Some("Run → Extra · script"));
        let list = change("Run", "Extra", Some(ModeCause::ModeList));
        assert_eq!(pill_text(&list).as_deref(), Some("Run → Extra · Mode list"));
        let release = change("Extra", "Run", Some(input(None)));
        assert_eq!(
            pill_text(&release).as_deref(),
            Some("Extra → Run · EVO R Button 5")
        );
    }

    #[test]
    fn no_pill_at_run_start_or_without_a_cause() {
        assert_eq!(pill_text(&change("", "Run", None)), None);
        assert_eq!(pill_text(&change("", "Run", Some(ModeCause::Script))), None);
        assert_eq!(pill_text(&change("Extra", "Run", None)), None);
    }

    #[test]
    fn only_a_renamed_label_is_kept() {
        assert_eq!(renamed_label(Some("Boost")).as_deref(), Some("Boost"));
        assert_eq!(renamed_label(Some("Change Mode")), None);
        assert_eq!(renamed_label(Some("  ")), None);
        assert_eq!(renamed_label(None), None);
    }

    #[test]
    fn inputs_are_named_as_on_the_device() {
        assert_eq!(
            input_word(InputType::JoystickButton, InputId::Index(5)),
            "Button 5"
        );
        assert_eq!(
            input_word(InputType::JoystickHat, InputId::Index(1)),
            "Hat 1"
        );
    }
}
