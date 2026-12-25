// SPDX-License-Identifier: GPL-3.0-only

//! Axis Sensitivity: one Curvature and one Output range shape an axis around its centre
//! or one end (05 S151-S154). The math is `math.rs`.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputValue, Value};
use gremlin_core::flow::OUT;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, Activation, BuildContext,
};

use crate::axis_common::int_property;
use crate::math::{clamp_curvature, clamp_output_range, sensitivity, GentleEnd, SensitivityShape};

/// The action's functor.
struct AxisSensitivity {
    shape: SensitivityShape,
    gentle_end: GentleEnd,
    curvature: i64,
    output_range: i64,
}

impl Action for AxisSensitivity {
    /// Per event: a number is reshaped and goes along the connections of the `out` point only
    /// (16 S17, S152); the boxes beside this one get the value as it arrived. A button or hat
    /// value is left alone and goes on as it is.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Axis(current) = value.current else {
            ctx.emit(OUT, event, value);
            return false;
        };
        let mut changed = *value;
        changed.current = InputValue::Axis(sensitivity(
            current,
            self.curvature as f64,
            self.output_range as f64,
            self.shape,
            self.gentle_end,
        ));
        ctx.emit(OUT, event, &changed);
        true
    }
}

/// The data read from XML: an unknown shape or gentle end reads as the
/// default; out-of-range numbers are set to the nearest end (S151).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let shape = match property_text(element, "shape").as_deref() {
        Some("one-end") => SensitivityShape::OneEnd,
        _ => SensitivityShape::Center,
    };
    let gentle_end = match property_text(element, "gentle-end").as_deref() {
        Some("end") => GentleEnd::End,
        _ => GentleEnd::Start,
    };
    Ok(Some(Box::new(AxisSensitivity {
        shape,
        gentle_end,
        curvature: clamp_curvature(int_property(element, "curvature", 0)? as f64),
        output_range: clamp_output_range(int_property(element, "output-range", 100)? as f64),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("axis-sensitivity", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "axis-sensitivity",
        name: "Axis Sensitivity",
        short_name: "Sensitivity",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickAxis],
        points: Points::Out,
        point_type: None,
        changes_value: true,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Scales how strongly the axis moves.",
        form: "action_plugins/axis_sensitivity/AxisSensitivityAction.qml",
        icon: "\u{f552}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "shape",
                label: "Control style",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "curvature",
                label: "Curvature",
                line: 1,
                editor: ValueEditor::Number {
                    step: 1.0,
                    min: -100.0,
                    max: 100.0,
                    decimals: 0,
                    scale: 1.0,
                    unit: "",
                },
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{action, connects, move_axis, out, prop, root, wiring};
    use gremlin_core::output::Recorder;
    use gremlin_core::wiring::Wiring;

    /// Stick axis 1 through Axis Sensitivity to vJoy axis 1.
    fn rig(curvature: i64, output: i64, shape: &str, gentle: &str) -> (Wiring, Recorder) {
        let body = prop("string", "shape", shape)
            + &prop("string", "gentle-end", gentle)
            + &prop("int", "curvature", &curvature.to_string())
            + &prop("int", "output-range", &output.to_string())
            + &connects("s", "out", &["o"]);
        wiring(
            register,
            &["r"],
            &[
                root("r", &["s"]),
                action("s", "axis-sensitivity", &body),
                out("o", "axis", 1),
            ],
        )
    }

    /// The curve, the inverse by bisection below 0.
    fn f(t: f64, curvature: i64) -> f64 {
        let k = curvature.abs() as f64 / 100.0;
        if curvature >= 0 {
            return (1.0 - k) * t + k * t.powi(3);
        }
        let (mut low, mut high) = (-1.0, 1.0);
        for _ in 0..60 {
            let mid = (low + high) / 2.0;
            if (1.0 - k) * mid + k * mid.powi(3) < t {
                low = mid;
            } else {
                high = mid;
            }
        }
        (low + high) / 2.0
    }

    /// The expected output.
    fn expected(x: f64, curvature: i64, output: i64, shape: &str, gentle: &str) -> f64 {
        let s = output as f64 / 100.0;
        if shape == "one-end" {
            if gentle == "end" {
                return 1.0 - 2.0 * s * f((1.0 - x) / 2.0, curvature);
            }
            return -1.0 + 2.0 * s * f((x + 1.0) / 2.0, curvature);
        }
        s * f(x, curvature)
    }

    fn check(xs: &[f64], curvature: i64, output: i64, shape: &str, gentle: &str) {
        let (mut w, rec) = rig(curvature, output, shape, gentle);
        for &x in xs {
            let got = move_axis(&mut w, &rec, 1, x)[0].1;
            let want = expected(x, curvature, output, shape, gentle);
            assert!((got - want).abs() < 0.01, "{x}: got {got}, want {want}");
        }
    }

    fn at(curvature: i64, output: i64, shape: &str, gentle: &str, x: f64) -> f64 {
        let (mut w, rec) = rig(curvature, output, shape, gentle);
        move_axis(&mut w, &rec, 1, x)[0].1
    }

    fn near(got: f64, want: f64) {
        assert!((got - want).abs() < 0.01, "got {got}, want {want}");
    }

    #[test]
    fn defaults_leave_the_axis_unchanged() {
        check(&[-1.0, -0.5, 0.3, 0.8, 1.0], 0, 100, "center", "start");
    }

    #[test]
    fn positive_curvature_is_gentler_near_the_center() {
        near(at(50, 100, "center", "start", 0.5), 0.3125);
        check(&[-1.0, -0.5, 0.0, 0.25, 1.0], 50, 100, "center", "start");
    }

    #[test]
    fn negative_curvature_is_quicker_and_odd_symmetric() {
        near(at(-50, 100, "center", "start", 0.3125), 0.5);
        near(at(-50, 100, "center", "start", -0.3125), -0.5);
        check(&[-1.0, -0.6, 0.1, 0.6, 1.0], -50, 100, "center", "start");
    }

    #[test]
    fn output_range_is_what_full_deflection_gives() {
        near(at(0, 50, "center", "start", 1.0), 0.5);
        near(at(0, 50, "center", "start", -1.0), -0.5);
        check(&[0.5, -0.25], 0, 50, "center", "start");
    }

    #[test]
    fn one_end_gentle_at_start() {
        near(at(50, 100, "one-end", "start", 0.0), -0.375);
        check(&[-1.0, -0.5, 0.5, 1.0], 50, 100, "one-end", "start");
    }

    #[test]
    fn one_end_gentle_at_end() {
        near(at(50, 100, "one-end", "end", 0.0), 0.375);
        check(&[-1.0, -0.5, 0.5, 1.0], 50, 100, "one-end", "end");
    }

    #[test]
    fn out_of_range_values_are_set_to_the_nearest_end() {
        near(at(500, 100, "center", "start", 0.5), 0.125);
        near(at(0, 5, "center", "start", 1.0), 0.1);
    }

    #[test]
    fn unknown_shape_and_missing_numbers_read_as_the_defaults() {
        let (mut w, rec) = wiring(
            register,
            &["r"],
            &[
                root("r", &["s"]),
                action(
                    "s",
                    "axis-sensitivity",
                    &(prop("string", "shape", "weird") + &connects("s", "out", &["o"])),
                ),
                out("o", "axis", 1),
            ],
        );
        near(move_axis(&mut w, &rec, 1, 0.4)[0].1, 0.4);
    }

    /// 16 S17: only the out connection gets the reshaped value; a box beside it gets the
    /// value as it came.
    #[test]
    fn only_the_out_connection_gets_the_changed_value() {
        let body = prop("string", "shape", "center")
            + &prop("int", "curvature", "0")
            + &prop("int", "output-range", "50")
            + &connects("s", "out", &["o"]);
        let (mut w, rec) = wiring(
            register,
            &["r"],
            &[
                root("r", &["s", "beside"]),
                action("s", "axis-sensitivity", &body),
                out("o", "axis", 1),
                out("beside", "axis", 2),
            ],
        );
        let got = move_axis(&mut w, &rec, 1, 1.0);
        let value_of = |n: u32| got.iter().find(|(a, _)| *a == n).map(|(_, v)| *v).unwrap();
        near(value_of(1), 0.5);
        near(value_of(2), 1.0);
    }
}
