// SPDX-License-Identifier: GPL-3.0-only

//! Split Axis: one axis split at a value into a lower and an upper half, each stretched
//! to a full axis for its own list of actions. The math is `math.rs`.

use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    action_ids, Action, ActionContext, ActionFactory, ActionSequence, BuildContext,
};

use crate::axis_common::float_property;
use crate::math::{split_axis, split_axis_left_side, SplitSide};

/// The action's functor.
struct SplitAxis {
    split_value: f64,
    lower: ActionSequence,
    upper: ActionSequence,
    /// The half the input was in last time.
    side: Option<SplitSide>,
}

impl SplitAxis {
    fn list(&mut self, side: SplitSide) -> &mut ActionSequence {
        match side {
            SplitSide::Lower => &mut self.lower,
            SplitSide::Upper => &mut self.upper,
        }
    }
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
            self.list(left).process(event, &mut rest, ctx);
        }
        self.side = Some(side);
        // The half-axis value stays inside the two lists: actions after the Split Axis
        // see the input's value (05 Q10).
        let mut half_value = *value;
        half_value.current = InputValue::Axis(half);
        self.list(side).process(event, &mut half_value, ctx);
        true
    }

    fn waits_for_end(&self) -> bool {
        self.lower.waits_for_end() || self.upper.waits_for_end()
    }

    fn reset(&mut self) {
        self.lower.reset();
        self.upper.reset();
    }

    fn reads_axes_of(&self, device_guid: &str) -> bool {
        self.lower.reads_axes_of(device_guid) || self.upper.reads_axes_of(device_guid)
    }

    /// Only the readers of the half the value is in now; the remembered side stays.
    fn work_out_centred(
        &mut self,
        device_guid: &str,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        let InputValue::Axis(current) = value.current else {
            return;
        };
        let (side, half) = split_axis(current, self.split_value);
        let mut half_value = *value;
        half_value.current = InputValue::Axis(half);
        self.list(side)
            .work_out_centred(device_guid, event, &mut half_value, ctx);
    }
}

/// The action ids below a required child element.
pub(crate) fn list_ids(element: &Element, name: &str) -> Result<Vec<String>> {
    element.child(name).map(action_ids).ok_or_else(|| {
        // A missing list node is a plain error.
        // UNLOGGED: not a GremlinError.
        GremlinError::Profile(ErrorText::unlogged(format!("Missing '{name}' node")))
    })
}

/// The data read from XML, with the base activation mode (unused).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    gremlin_core::wiring::Activation::from_element(element)?;
    let lower = ctx.build_ids(&list_ids(element, "lower-actions")?)?;
    let upper = ctx.build_ids(&list_ids(element, "upper-actions")?)?;
    Ok(Some(Box::new(SplitAxis {
        split_value: float_property(element, "split-value")?,
        lower: ActionSequence::new(lower),
        upper: ActionSequence::new(upper),
        side: None,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("split-axis", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "split-axis",
        name: "Split Axis",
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{action, move_axis, out, prop, root, wiring};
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
        action(id, "response-curve", &body)
    }

    fn lists(split: &str) -> String {
        action(
            "s",
            "split-axis",
            &format!(
                "<lower-actions><action-id>i1</action-id><action-id>o1</action-id></lower-actions>\
                 <upper-actions><action-id>i2</action-id><action-id>o2</action-id></upper-actions>{}",
                prop("float", "split-value", split)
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
                lists("0.5"),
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
                lists("0.0"),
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
}
