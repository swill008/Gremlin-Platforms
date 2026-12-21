// SPDX-License-Identifier: GPL-3.0-only

//! A step model's property values as QML reads them.

use super::*;
use crate::action_editors::SlotError;

/// A step model's property value as Qt hands it to QML (the property's type applied).
#[derive(Clone, Debug, PartialEq)]
pub enum Sv {
    B(bool),
    F(f64),
    I(i64),
    S(String),
    /// `logicalInputIdentifier`: the Logical Device's control, type and number.
    Ident(It, Option<i64>),
    /// `inputChoices`: the OSC button and axis inputs.
    Choices(Vec<OscRow>),
}

/// The step model's property `name` for the step `s` (as the step model of its kind gives
/// it); None: its kind has no such property. An error is what the Python getter raised.
pub fn step_value(s: &Step, name: &str, world: &dyn World) -> Option<Result<Sv, SlotError>> {
    let pressed = |s: &Step| Sv::B(s.input_type == It::Button && s.value.truthy());
    let axis = |s: &Step| {
        Sv::F(if s.input_type == It::Axis {
            s.value.float()
        } else {
            0.0
        })
    };
    let hat = |s: &Step, other: &str| {
        if s.input_type == It::Hat {
            s.value.hat_text().map(|t| Sv::S(t.to_owned()))
        } else {
            Ok(Sv::S(other.to_owned()))
        }
    };
    let text = |t: &str| Sv::S(t.to_owned());
    if name == "actionType" {
        return Some(Ok(text(s.kind.tag())));
    }
    let v = match (s.kind, name) {
        (Kind::Joystick, "inputType") => text(s.input_type.short()),
        (Kind::Joystick, "label") => Sv::S(if s.device_guid == UUID_INVALID {
            String::new()
        } else {
            world.joystick_label(&s.device_guid, s.input_type, s.input_id.unwrap_or(0))
        }),
        (Kind::Joystick, "isPressed") => pressed(s),
        (Kind::Joystick, "axisValue") => axis(s),
        (Kind::Joystick, "hatDirection") => return Some(hat(s, "center")),
        (Kind::Key | Kind::MouseButton, "isPressed") => Sv::B(s.pressed),
        (Kind::Key, "key") => text(s.key.as_ref().map_or("", |k| k.name.as_str())),
        (Kind::Logical, "logicalInputIdentifier") => {
            let (t, id) = shown_logical(s, world);
            Sv::Ident(t, id)
        }
        (Kind::Logical | Kind::VJoy, "inputType") => text(s.input_type.short()),
        (Kind::Logical, "needsControl") => Sv::B(s.input_id.is_none()),
        (Kind::Logical | Kind::VJoy, "isPressed") => pressed(s),
        (Kind::Logical | Kind::VJoy, "axisValue") => axis(s),
        (Kind::Logical | Kind::VJoy, "axisMode") => text(s.axis_mode.short()),
        (Kind::Logical | Kind::VJoy, "hatDirection") => return Some(hat(s, "")),
        (Kind::Osc, _) => {
            let rows = world.osc_rows();
            let row_type = osc_type(s, &rows);
            match name {
                "inputChoices" => Sv::Choices(
                    rows.into_iter()
                        .filter(|r| matches!(r.input_type, It::Button | It::Axis))
                        .collect(),
                ),
                "inputUid" => text(s.uid.as_deref().unwrap_or("")),
                "inputType" => text(row_type.short()),
                "needsInput" => Sv::B(s.uid.is_none()),
                "isMissing" => Sv::B(s.uid.is_some() && osc_row(s, &rows).is_none()),
                "isPressed" => Sv::B(row_type == It::Button && s.value.truthy()),
                "axisValue" => Sv::F(if row_type == It::Axis {
                    s.value.float()
                } else {
                    0.0
                }),
                _ => return None,
            }
        }
        (Kind::MouseButton, "button") => text(s.button.short()),
        (Kind::MouseMotion, "dx") => Sv::I(s.dx),
        (Kind::MouseMotion, "dy") => Sv::I(s.dy),
        (Kind::Pause, "duration") => Sv::F(s.duration),
        (Kind::VJoy, "inputId") => Sv::I(s.input_id.unwrap_or(0)),
        (Kind::VJoy, "vjoyId") => Sv::I(s.vjoy_id),
        (Kind::Raw, "problem") => text(&s.problem),
        _ => return None,
    };
    Some(Ok(v))
}

/// `_shown_logical`: the current type and number of the control the stored id names; the
/// saved ones when it is missing or unset.
pub(super) fn shown_logical(s: &Step, world: &dyn World) -> (It, Option<i64>) {
    if let (Some(uid), Some(_)) = (s.uid.as_deref().filter(|u| !u.is_empty()), s.input_id) {
        if let Some((t, id)) = world.logical_ident(uid) {
            return (t, Some(id));
        }
    }
    (s.input_type, s.input_id)
}

/// `OscAction.row()`.
pub(super) fn osc_row<'a>(s: &Step, rows: &'a [OscRow]) -> Option<&'a OscRow> {
    let uid = s.uid.as_deref()?;
    rows.iter().find(|r| r.uid == uid)
}

/// `OscActionModel._get_input_type`: the row's type, else the step's.
pub(super) fn osc_type(s: &Step, rows: &[OscRow]) -> It {
    osc_row(s, rows).map_or(s.input_type, |r| r.input_type)
}
