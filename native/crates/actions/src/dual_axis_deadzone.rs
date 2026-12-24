// SPDX-License-Identifier: GPL-3.0-only

//! Dual Axis Deadzone: two axes (read through the input state) get a round inner and a
//! square outer deadzone; X goes to the first list, Y to the second. The math is
//! `math.rs`.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputValue, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, ActionSequence, Activation, BuildContext,
};

use crate::axis_common::{axis_ref, axis_value, float_property, required, AxisRef};
use crate::math::dual_axis_deadzone;
use crate::split_axis::list_ids;

/// The action's functor.
struct DualAxisDeadzone {
    label: String,
    inner: f64,
    outer: f64,
    axis1: AxisRef,
    axis2: AxisRef,
    first: ActionSequence,
    second: ActionSequence,
}

impl Action for DualAxisDeadzone {
    /// Per event: both axes now through the input state, the deadzones applied,
    /// each result on its own copy of the value for its own list. The event is not
    /// necessarily the one of the axis that is passed on.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let x = axis_value(ctx, &self.axis1);
        let y = axis_value(ctx, &self.axis2);
        let Some((px, py)) = dual_axis_deadzone(x, y, self.inner, self.outer) else {
            log::error!(
                target: "system",
                "DualAxisDeadzone: ({}) deadzone limits too close to each other",
                self.label
            );
            return false;
        };
        let mut value_x = *value;
        value_x.current = InputValue::Axis(px);
        self.first.process(event, &mut value_x, ctx);
        let mut value_y = *value;
        value_y.current = InputValue::Axis(py);
        self.second.process(event, &mut value_y, ctx);
        true
    }

    fn waits_for_end(&self) -> bool {
        self.first.waits_for_end() || self.second.waits_for_end()
    }

    fn reset(&mut self) {
        self.first.reset();
        self.second.reset();
    }

    fn reads_axes_of(&self, device_guid: &str) -> bool {
        [&self.axis1, &self.axis2]
            .iter()
            .any(|axis| axis.device_guid == device_guid)
            || self.first.reads_axes_of(device_guid)
            || self.second.reads_axes_of(device_guid)
    }

    /// Works both lists out again; when the stick isn't one of its own axes, only the
    /// readers inside each list, each on its own half of the value.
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
            let mut own = *value;
            self.first
                .work_out_centred(device_guid, event, &mut own, ctx);
            let mut own = *value;
            self.second
                .work_out_centred(device_guid, event, &mut own, ctx);
        }
    }
}

/// The data read from XML, with the base activation mode
/// (unused). `is_valid`: inner and outer closer than 0.01 leave the action out of
/// the Run (05 Q3).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    // `is_valid`: both axes chosen and the limits apart (05 Q3).
    if !crate::validity::dual_axis_deadzone(element).is_empty() {
        return Ok(None);
    }
    let label = required(element, "label")?;
    let inner = float_property(element, "inner-deadzone")?;
    let outer = float_property(element, "outer-deadzone")?;
    let axis1 = axis_ref(element, "axis1")?;
    let axis2 = axis_ref(element, "axis2")?;
    let first = ctx.build_ids(&list_ids(element, "output1-actions")?)?;
    let second = ctx.build_ids(&list_ids(element, "output2-actions")?)?;
    if (outer - inner).abs() < 0.01 {
        return Ok(None);
    }
    Ok(Some(Box::new(DualAxisDeadzone {
        label,
        inner,
        outer,
        axis1,
        axis2,
        first: ActionSequence::new(first),
        second: ActionSequence::new(second),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("dual-axis-deadzone", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "dual-axis-deadzone",
        name: "Dual Axis Deadzone",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickAxis],
        points: Points::Named(&["first", "second"]),
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Gives two axes a shared round dead zone.",
        form: "action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml",
        icon: "\u{f1de}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{
        action, axis, move_axis, out, prop, root, wiring_with, STICK,
    };
    use gremlin_core::output::Recorder;
    use gremlin_core::wiring::{InputStateTable, Wiring};

    const INNER: f64 = 0.2;
    const OUTER: f64 = 0.9;

    /// Axes 1 (X) and 2 (Y) to vJoy axes 1 and 2; the binding is on axis 1.
    fn rig(inner: f64, outer: f64) -> (Wiring, Recorder, InputStateTable) {
        let body = format!(
            "{}{}{}{}{}{}{}<output1-actions><action-id>o1</action-id></output1-actions>\
             <output2-actions><action-id>o2</action-id></output2-actions>",
            prop("string", "label", "Dual"),
            prop("float", "inner-deadzone", &inner.to_string()),
            prop("float", "outer-deadzone", &outer.to_string()),
            prop("uuid", "axis1-guid", STICK),
            prop("int", "axis1-axis", "1"),
            prop("uuid", "axis2-guid", STICK),
            prop("int", "axis2-axis", "2"),
        );
        wiring_with(
            register,
            &["r"],
            &[
                root("r", &["d"]),
                action("d", "dual-axis-deadzone", &body),
                out("o1", "axis", 1),
                out("o2", "axis", 2),
            ],
        )
    }

    /// List 5 (05 S105): an unplugged stick's axes read centred and both lists work out again
    /// at that moment.
    #[test]
    fn an_unplugged_stick_works_the_deadzone_out_again_centred() {
        use gremlin_core::output::{VJoyWrite, Write};
        let (mut w, rec, sticks) = rig(INNER, OUTER);
        sticks.set(&axis(1, 0.8));
        sticks.set(&axis(2, 0.6));
        assert!(move_axis(&mut w, &rec, 1, 0.8)
            .iter()
            .any(|(_, v)| *v != 0.0));
        rec.take();
        sticks.centre_axes(STICK);
        w.centre_readers(STICK);
        let got: Vec<(u32, f64)> = rec
            .take()
            .into_iter()
            .filter_map(|write| match write {
                Write::VJoy(1, VJoyWrite::Axis(n, v)) => Some((n, v)),
                _ => None,
            })
            .collect();
        assert_eq!(got.len(), 2, "both lists: {got:?}");
        assert!(got.iter().all(|(_, v)| v.abs() < 0.001), "{got:?}");
    }

    /// The expected output.
    fn expected(x: f64, y: f64) -> (f64, f64) {
        let a = y.atan2(x);
        let (lx, ly) = ((a.cos() * INNER).abs(), (a.sin() * INNER).abs());
        let part = |v: f64, lo: f64| ((v.abs() - lo) / (OUTER - lo)).clamp(0.0, 1.0).copysign(v);
        (part(x, lx), part(y, ly))
    }

    /// Y first, then X, which runs the action; the last write to each vJoy axis.
    fn moved(
        w: &mut Wiring,
        rec: &Recorder,
        sticks: &InputStateTable,
        x: f64,
        y: f64,
    ) -> (f64, f64) {
        sticks.set(&axis(2, y));
        sticks.set(&axis(1, x));
        let writes = move_axis(w, rec, 1, x);
        let pick = |n: u32| {
            writes
                .iter()
                .rev()
                .find(|(a, _)| *a == n)
                .map_or(0.0, |(_, v)| *v)
        };
        (pick(1), pick(2))
    }

    fn near(got: (f64, f64), want: (f64, f64)) {
        assert!(
            (got.0 - want.0).abs() < 0.01 && (got.1 - want.1).abs() < 0.01,
            "got {got:?}, want {want:?}"
        );
    }

    #[test]
    fn inside_the_inner_circle_gives_zero() {
        let (mut w, rec, s) = rig(INNER, OUTER);
        near(moved(&mut w, &rec, &s, 0.1, 0.1), (0.0, 0.0));
    }

    #[test]
    fn values_between_the_deadzones_are_stretched() {
        let (mut w, rec, s) = rig(INNER, OUTER);
        for (x, y) in [(0.5, 0.0), (0.5, 0.5), (-0.5, 0.3), (0.3, -0.7)] {
            near(moved(&mut w, &rec, &s, x, y), expected(x, y));
        }
    }

    #[test]
    fn the_outer_deadzone_is_square() {
        let (mut w, rec, s) = rig(INNER, OUTER);
        let out = moved(&mut w, &rec, &s, 0.95, 0.3);
        assert!((out.0 - 1.0).abs() < 0.01);
        assert!((out.1 - expected(0.95, 0.3).1).abs() < 0.01);
        near(moved(&mut w, &rec, &s, -1.0, -1.0), (-1.0, -1.0));
    }

    /// `user_feedback`: limits closer than 0.01 are an error, so Run leaves the
    /// action out (the binding still builds and writes nothing).
    #[test]
    fn limits_too_close_leave_the_action_out() {
        let (mut w, rec, s) = rig(0.5, 0.505);
        assert_eq!(moved(&mut w, &rec, &s, 0.8, 0.8), (0.0, 0.0));
        assert!(rec.take().is_empty());
    }

    /// An unclaimed axis reads centred: Y at rest gives 0 on the second list.
    #[test]
    fn an_unread_axis_reads_centred() {
        let (mut w, rec, _s) = rig(INNER, OUTER);
        let writes = move_axis(&mut w, &rec, 1, 0.6);
        assert_eq!(writes.iter().find(|(n, _)| *n == 2).map(|w| w.1), Some(0.0));
    }
}
