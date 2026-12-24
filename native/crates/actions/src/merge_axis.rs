// SPDX-License-Identifier: GPL-3.0-only

//! Merge Axis: two axes (read through the input state) merged into one value that goes to
//! the actions inside. The operations are `math.rs`.

use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{Event, InputValue, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    action_ids, Action, ActionContext, ActionFactory, ActionSequence, Activation, BuildContext,
};

use crate::axis_common::{axis_ref, axis_value, required, AxisRef};
use crate::math::MergeOperation;

/// The action's functor.
struct MergeAxis {
    axis1: AxisRef,
    axis2: AxisRef,
    operation: MergeOperation,
    children: ActionSequence,
}

impl Action for MergeAxis {
    /// Per event: both axes now (an unclaimed axis reads centred), merged, then
    /// every child gets the merged value.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let a1 = axis_value(ctx, &self.axis1);
        let a2 = axis_value(ctx, &self.axis2);
        value.current = InputValue::Axis(self.operation.apply(a1, a2));
        self.children.process(event, value, ctx);
        true
    }

    fn waits_for_end(&self) -> bool {
        self.children.waits_for_end()
    }

    fn reset(&mut self) {
        self.children.reset();
    }

    fn reads_axes_of(&self, device_guid: &str) -> bool {
        [&self.axis1, &self.axis2]
            .iter()
            .any(|axis| axis.device_guid == device_guid)
            || self.children.reads_axes_of(device_guid)
    }

    /// Works the merge out again; a reader inside it (one of its children) is worked out by
    /// it, as every child gets the merged value.
    fn work_out_centred(
        &mut self,
        device_guid: &str,
        event: &Event,
        value: &mut Value,
        ctx: &mut ActionContext<'_>,
    ) {
        if [&self.axis1, &self.axis2]
            .iter()
            .any(|axis| axis.device_guid == device_guid)
        {
            self.process(event, value, ctx);
        } else {
            self.children
                .work_out_centred(device_guid, event, value, ctx);
        }
    }
}

/// The data read from XML, with the base activation mode (unused).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    // An axis not chosen leaves it out of the Run (05 Q3).
    if !crate::validity::merge_axis(element).is_empty() {
        return Ok(None);
    }
    required(element, "label")?;
    let axis1 = axis_ref(element, "axis1")?;
    let axis2 = axis_ref(element, "axis2")?;
    let name = required(element, "operation")?;
    let operation = MergeOperation::from_stored(&name).ok_or_else(|| {
        GremlinError::gremlin(format!(
            "MergeOperation: invalid value in lookup '{}'",
            name.to_lowercase()
        ))
    })?;
    let actions = element.child("actions").ok_or_else(|| {
        // A missing "actions" node is a plain error.
        // UNLOGGED: not a GremlinError.
        GremlinError::Profile(ErrorText::unlogged("Missing 'actions' node".to_owned()))
    })?;
    let children = ctx.build_ids(&action_ids(actions))?;
    Ok(Some(Box::new(MergeAxis {
        axis1,
        axis2,
        operation,
        children: ActionSequence::new(children),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("merge-axis", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "merge-axis",
        name: "Merge Axis",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickAxis],
        points: Points::Out,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Combines two axes into one.",
        form: "action_plugins/merge_axis/MergeAxisAction.qml",
        icon: "\u{f85c}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{
        action, axis, move_axis, out, prop, root, try_wiring, try_wiring_ld, STICK,
    };
    use gremlin_core::output::Recorder;
    use gremlin_core::wiring::{InputStateTable, Wiring};

    fn reg(factory: &mut ActionFactory) {
        register(factory);
        crate::response_curve::register(factory);
    }

    /// Axes 1 and 2 merged, through a Response Curve that maps x to -x/2, to vJoy axis 1.
    fn rig(operation: &str) -> gremlin_core::error::Result<(Wiring, Recorder, InputStateTable)> {
        let halve = action(
            "h",
            "response-curve",
            &format!(
                "<deadzone>{}{}{}{}</deadzone><control-points>{}{}</control-points>{}",
                prop("float", "low", "-1.0"),
                prop("float", "center-low", "0.0"),
                prop("float", "center-high", "0.0"),
                prop("float", "high", "1.0"),
                prop("point2d", "point", "-1.0,0.5"),
                prop("point2d", "point", "1.0,-0.5"),
                prop("string", "curve-type", "PiecewiseLinear"),
            ),
        );
        let merge = action(
            "m",
            "merge-axis",
            &format!(
                "{}{}{}{}{}{}<actions><action-id>h</action-id><action-id>o</action-id></actions>",
                prop("string", "label", "Merge"),
                prop("uuid", "axis1-guid", STICK),
                prop("int", "axis1-axis", "1"),
                prop("uuid", "axis2-guid", STICK),
                prop("int", "axis2-axis", "2"),
                prop("string", "operation", operation),
            ),
        );
        try_wiring(
            reg,
            &["r"],
            &[root("r", &["m"]), merge, halve, out("o", "axis", 1)],
        )
    }

    /// The cases: (axis 1, axis 2, vJoy axis 1 after the curve) in order.
    type Steps = &'static [(f64, f64, f64)];

    const CASES: [(&str, Steps); 6] = [
        (
            "average",
            &[
                (0.0, 0.0, 0.0),
                (1.0, -1.0, 0.0),
                (-1.0, -1.0, 0.5),
                (1.0, 1.0, -0.5),
                (1.0, 0.0, -0.25),
            ],
        ),
        (
            "maximum",
            &[
                (0.0, 0.0, 0.0),
                (1.0, -1.0, -0.5),
                (-1.0, -1.0, 0.5),
                (1.0, 1.0, -0.5),
                (1.0, 0.0, -0.5),
            ],
        ),
        (
            "minimum",
            &[
                (0.0, 0.0, 0.0),
                (1.0, -1.0, 0.5),
                (-1.0, -1.0, 0.5),
                (1.0, 1.0, -0.5),
                (1.0, 0.0, 0.0),
            ],
        ),
        (
            "sum",
            &[
                (0.0, 0.0, 0.0),
                (1.0, -1.0, 0.0),
                (-1.0, -1.0, 0.5),
                (1.0, 1.0, -0.5),
                (1.0, 0.0, -0.5),
                (-0.25, 0.75, -0.25),
            ],
        ),
        (
            "bidirectional",
            &[
                (0.0, 0.0, 0.0),
                (1.0, -1.0, 0.5),
                (-1.0, 1.0, -0.5),
                (1.0, 1.0, 0.0),
                (-1.0, -1.0, 0.0),
                (1.0, 0.0, 0.25),
                (-0.25, 0.75, -0.25),
            ],
        ),
        (
            "maximum-deflection",
            &[
                (0.0, 0.0, 0.0),
                (1.0, -1.0, 0.5),
                (-0.5, 0.5, -0.25),
                (-0.25, 0.75, -0.375),
                (-0.75, 0.25, 0.375),
                (1.0, 0.0, -0.5),
            ],
        ),
    ];

    /// `test_merge`, for each operation: axis 1 moves first (axis 2 still at its last
    /// value), then axis 2; the merged value is what the second move gives vJoy axis 1.
    #[test]
    fn merge() {
        for (operation, cases) in CASES {
            let (mut w, rec, sticks) = rig(operation).unwrap();
            for &(first, second, expected) in cases {
                sticks.set(&axis(1, first));
                sticks.set(&axis(2, second));
                let got = move_axis(&mut w, &rec, 1, first);
                assert!(
                    (got[0].1 - expected).abs() < 0.001,
                    "{operation} {first} {second}: got {got:?}, want {expected}"
                );
            }
        }
    }

    /// List 5 (05 S105): at the moment a stick is unplugged its axes read centred and the
    /// merged output is worked out again then, not at the next movement; another stick's
    /// unplugging leaves it alone.
    #[test]
    fn an_unplugged_stick_works_the_merge_out_again_centred() {
        use gremlin_core::output::{VJoyWrite, Write};
        let (mut w, rec, sticks) = rig("sum").unwrap();
        sticks.set(&axis(1, 0.5));
        sticks.set(&axis(2, 0.25));
        assert!((move_axis(&mut w, &rec, 1, 0.5)[0].1 + 0.375).abs() < 0.001);
        rec.take();
        w.centre_readers("7e570001-0001-7e57-7e57-0000000000ff");
        assert!(
            rec.take().is_empty(),
            "another stick: nothing is worked out"
        );
        sticks.centre_axes(STICK);
        w.centre_readers(STICK);
        let axes: Vec<f64> = rec
            .take()
            .into_iter()
            .filter_map(|write| match write {
                Write::VJoy(1, VJoyWrite::Axis(1, v)) => Some(v),
                _ => None,
            })
            .collect();
        assert_eq!(axes.len(), 1, "once, on the unplug");
        assert!(axes[0].abs() < 0.001, "both axes centred: {axes:?}");
    }

    #[test]
    fn closest_to_center_and_a_bad_operation() {
        let (mut w, rec, sticks) = rig("closest-to-center").unwrap();
        sticks.set(&axis(1, 0.75));
        sticks.set(&axis(2, -0.25));
        assert_eq!(move_axis(&mut w, &rec, 1, 0.75)[0].1, 0.125);
        // An unknown operation fails the build (a GremlinError).
        assert!(rig("nope").is_err());
    }

    /// An axis of the Logical Device named by its uid reads the control's value (it read
    /// centred before: gap RUST-AXIS-VALUE-U32).
    #[test]
    fn a_logical_device_axis_is_read_by_its_uid() {
        use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
        use gremlin_core::wiring::{LogicalControl, LogicalDevice};
        const UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";
        let ld = LogicalDevice::new(vec![LogicalControl {
            input_type: InputType::JoystickAxis,
            id: 1,
            uid: UID.into(),
        }]);
        let merge = action(
            "m",
            "merge-axis",
            &format!(
                "{}{}{}{}{}{}<actions><action-id>o</action-id></actions>",
                prop("string", "label", "Merge"),
                prop("uuid", "axis1-guid", STICK),
                prop("int", "axis1-axis", "1"),
                prop("uuid", "axis2-guid", UUID_LOGICAL_DEVICE),
                prop("uuid", "axis2-axis", UID),
                prop("string", "operation", "sum"),
            ),
        );
        let (mut w, rec, sticks) = try_wiring_ld(
            reg,
            &["r"],
            &[root("r", &["m"]), merge, out("o", "axis", 1)],
            ld.clone(),
        )
        .unwrap();
        ld.update(InputType::JoystickAxis, 1, InputValue::Axis(0.5));
        sticks.set(&axis(1, 0.25));
        assert_eq!(move_axis(&mut w, &rec, 1, 0.25), [(1, 0.75)]);
    }
}
