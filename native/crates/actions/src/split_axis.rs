// SPDX-License-Identifier: GPL-3.0-only

//! Split Axis: one axis split at a value into a lower and an upper half, each stretched
//! to a full axis along the connections of its own point (`lower`, `upper`). The math is
//! `math.rs`.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, BuildContext};

use crate::axis_common::float_property;
use crate::math::{split_axis, split_axis_left_side, SplitSide};

/// The point of a half (16 S48).
fn point(side: SplitSide) -> &'static str {
    match side {
        SplitSide::Lower => "lower",
        SplitSide::Upper => "upper",
    }
}

/// The action's functor.
struct SplitAxis {
    split_value: f64,
    /// The half the input was in last time.
    side: Option<SplitSide>,
}

impl Action for SplitAxis {
    /// Runs the action for one event.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.mode_type() == ModeType::Foreign {
            // Axis values never go to the old mode (06 S38a).
            return false;
        }
        let InputValue::Axis(current) = value.current else {
            return false;
        };
        let (side, half) = split_axis(current, self.split_value);
        if let Some(left) = split_axis_left_side(self.side, side) {
            // Crossing the split: the half being left goes to rest (-1).
            let mut rest = *value;
            rest.current = InputValue::Axis(-1.0);
            ctx.emit(point(left), event, &rest);
        }
        self.side = Some(side);
        // The half-axis value goes along its own point only: boxes beside the Split Axis
        // see the input's value (05 Q10).
        let mut half_value = *value;
        half_value.current = InputValue::Axis(half);
        ctx.emit(point(side), event, &half_value);
        true
    }
}

/// The data read from XML, with the base activation mode (unused).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    gremlin_core::wiring::Activation::from_element(element)?;
    Ok(Some(Box::new(SplitAxis {
        split_value: float_property(element, "split-value")?,
        side: None,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("split-axis", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "split-axis",
        name: "Split Axis",
        short_name: "Split",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickAxis],
        points: Points::Named(&["lower", "upper"]),
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Sends the lower and the upper half of an axis down separate paths.",
        form: "action_plugins/split_axis/SplitAxisAction.qml",
        icon: "\u{f859}",
        modes: None,
        box_values: &[BoxValue {
            key: "split_value",
            label: "Split axis at",
            line: 1,
            editor: ValueEditor::Number {
                step: 0.05,
                min: -1.0,
                max: 1.0,
                decimals: 4,
                scale: 1.0,
                unit: "",
            },
            shared: None,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{action, connects, move_axis, out, prop, root, wiring};
    use std::collections::HashMap;

    fn reg(factory: &mut ActionFactory) {
        register(factory);
        crate::response_curve::register(factory);
    }

    /// A Response Curve that maps x to -x (the behaviour profile's inverted curve).
    fn invert(id: &str) -> String {
        let body = format!(
            "<deadzone>{}{}{}{}</deadzone><control-points>{}{}</control-points>{}",
            prop("float", "low", "-1.0"),
            prop("float", "center-low", "0.0"),
            prop("float", "center-high", "0.0"),
            prop("float", "high", "1.0"),
            prop("point2d", "point", "-1.0,1.0"),
            prop("point2d", "point", "1.0,-1.0"),
            prop("string", "curve-type", "PiecewiseLinear"),
        );
        action(
            id,
            "response-curve",
            &(body + &connects(id, "out", &[out_of(id)])),
        )
    }

    /// The box an inverting curve's out point leads to.
    fn out_of(id: &str) -> &'static str {
        match id {
            "i1" => "o1",
            _ => "o2",
        }
    }

    fn lists(split: &str, lower: &[&str], upper: &[&str]) -> String {
        action(
            "s",
            "split-axis",
            &format!(
                "{}{}{}",
                prop("float", "split-value", split),
                connects("s", "lower", lower),
                connects("s", "upper", upper)
            ),
        )
    }

    /// Split at 0.5, lower half (inverted) to vJoy
    /// axis 1, upper half (inverted) to axis 2.
    #[test]
    fn split() {
        let (mut w, rec) = wiring(
            reg,
            &["r"],
            &[
                root("r", &["s"]),
                lists("0.5", &["i1"], &["i2"]),
                invert("i1"),
                out("o1", "axis", 1),
                invert("i2"),
                out("o2", "axis", 2),
            ],
        );
        let mut axes: HashMap<u32, f64> = HashMap::new();
        let mut at = |v: f64| {
            for (n, x) in move_axis(&mut w, &rec, 1, v) {
                axes.insert(n, x);
            }
            (
                axes.get(&1).copied().unwrap_or(0.0),
                axes.get(&2).copied().unwrap_or(0.0),
            )
        };
        let near = |got: (f64, f64), want: (f64, f64)| {
            assert!(
                (got.0 - want.0).abs() < 0.01 && (got.1 - want.1).abs() < 0.01,
                "{got:?} vs {want:?}"
            );
        };
        near(at(0.0), (0.3333, 0.0));
        near(at(0.499), (1.0, 0.0));
        near(at(0.5), (1.0, 1.0));
        near(at(0.75), (1.0, 0.0));
        near(at(1.0), (1.0, -1.0));
    }

    /// Crossing the split sends the half being left to rest (-1) once, and a Foreign
    /// axis value goes to neither list (06 S38a).
    #[test]
    fn crossing_rests_the_half_being_left() {
        let (mut w, rec) = wiring(
            reg,
            &["r"],
            &[
                root("r", &["s"]),
                lists("0.0", &["i1", "o1"], &["i2", "o2"]),
                out("i1", "axis", 1),
                out("o1", "axis", 3),
                out("i2", "axis", 2),
                out("o2", "axis", 4),
            ],
        );
        assert_eq!(move_axis(&mut w, &rec, 1, -0.5), [(1, 0.0), (3, 0.0)]);
        // Into the upper half: the lower list gets -1, then the upper its own value.
        let got = move_axis(&mut w, &rec, 1, 0.5);
        assert_eq!(got, [(1, -1.0), (3, -1.0), (2, 0.0), (4, 0.0)]);
        assert_eq!(move_axis(&mut w, &rec, 1, 1.0), [(2, 1.0), (4, 1.0)]);
    }

    /// 16 S48: a half goes only along the connections of its own point, and a box beside the
    /// Split Axis gets the value as it arrived (05 Q10).
    #[test]
    fn a_half_leaves_by_its_own_point_only() {
        let (mut w, rec) = wiring(
            reg,
            &["r"],
            &[
                root("r", &["s", "beside"]),
                lists("0.0", &["lo"], &["up"]),
                out("lo", "axis", 1),
                out("up", "axis", 2),
                out("beside", "axis", 3),
            ],
        );
        // The end of the axis is the upper half's end.
        assert_eq!(move_axis(&mut w, &rec, 1, 1.0), [(2, 1.0), (3, 1.0)]);
        // Back to the lower half: the upper is rested, the lower gets its half, the box beside the raw value.
        let got = move_axis(&mut w, &rec, 1, -0.5);
        assert_eq!(got, [(2, -1.0), (1, 0.0), (3, -0.5)]);
    }
}
