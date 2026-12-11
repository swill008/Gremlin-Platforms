// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve: the axis value through a deadzone, then a curve (Piecewise Linear,
//! Cubic Spline or Cubic Bezier Spline). The math is `math.rs`.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, InputValue, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::axis_common::{bool_property, float_property, required};
use crate::math::{try_response_value, Curve};

/// `ResponseCurveFunctor` (action_plugins/response_curve/__init__.py:51).
struct ResponseCurve {
    /// `ResponseCurveData.deadzone`: low, center-low, center-high, high.
    deadzone: [f64; 4],
    curve: Curve,
}

impl Action for ResponseCurve {
    /// `__call__` (:58): `value.current` becomes the deadzone, then curve, result.
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        let InputValue::Axis(current) = value.current else {
            return false;
        };
        match try_response_value(&self.deadzone, &self.curve, current) {
            Some(shaped) => {
                value.current = InputValue::Axis(shaped);
                true
            }
            None => {
                // Python raises here (ZeroDivisionError in the Bezier lookup).
                log::error!(target: "system", "Response Curve: the curve has no width at {current}");
                false
            }
        }
    }
}

/// A `point` property value, `Point2D.from_string` (:`gremlin/types.py` 640).
fn point(text: &str) -> Result<(f64, f64)> {
    let parts: Vec<&str> = text.split(',').collect();
    let bad = || {
        GremlinError::Profile(format!(
            "Failed parsing property value '{text}' which should be of type 'point2d"
        ))
    };
    if parts.len() != 2 {
        return Err(bad());
    }
    let x = parts[0].trim().parse().map_err(|_| bad())?;
    let y = parts[1].trim().parse().map_err(|_| bad())?;
    Ok((x, y))
}

/// `ResponseCurveData._from_xml` (:175) with the base `from_xml` activation mode (the
/// functor does not use it).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let dz = element
        .child("deadzone")
        .ok_or_else(|| GremlinError::Profile("Missing deadzone node".to_owned()))?;
    let deadzone = [
        float_property(dz, "low")?,
        float_property(dz, "center-low")?,
        float_property(dz, "center-high")?,
        float_property(dz, "high")?,
    ];
    let cp = element
        .child("control-points")
        .ok_or_else(|| GremlinError::Profile("Missing control-points node".to_owned()))?;
    let mut points = Vec::new();
    for property in cp.elements().filter(|e| e.tag == "property") {
        if property.child("name").and_then(Element::text).as_deref() == Some("point") {
            let text = property
                .child("value")
                .and_then(Element::text)
                .unwrap_or_default();
            points.push(point(&text)?);
        }
    }
    let kind = required(element, "curve-type")?;
    let symmetric = bool_property(element, "symmetric", false)?;
    let curve = Curve::from_profile(&kind, &points, symmetric).map_err(GremlinError::Profile)?;
    Ok(Some(Box::new(ResponseCurve { deadzone, curve })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("response-curve", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis_common::harness::{action, move_axis, out, prop, root, wiring};
    use gremlin_core::output::Recorder;
    use gremlin_core::wiring::Wiring;

    const DEFAULT_DZ: [f64; 4] = [-1.0, 0.0, 0.0, 1.0];

    fn curve_xml(kind: &str, points: &[(f64, f64)], dz: [f64; 4], symmetric: bool) -> String {
        let pts: String = points
            .iter()
            .map(|(x, y)| prop("point2d", "point", &format!("{x},{y}")))
            .collect();
        let body = format!(
            "<deadzone>{}{}{}{}</deadzone><control-points>{pts}</control-points>{}{}",
            prop("float", "low", &dz[0].to_string()),
            prop("float", "center-low", &dz[1].to_string()),
            prop("float", "center-high", &dz[2].to_string()),
            prop("float", "high", &dz[3].to_string()),
            prop("string", "curve-type", kind),
            prop(
                "bool",
                "symmetric",
                if symmetric { "True" } else { "False" }
            ),
        );
        action("c", "response-curve", &body)
    }

    /// Stick axis 1 through the curve to vJoy axis 1 (the behaviour tests' profiles).
    fn rig(curve: String) -> (Wiring, Recorder) {
        wiring(
            register,
            &["r"],
            &[root("r", &["c", "o"]), curve, out("o", "axis", 1)],
        )
    }

    fn through(w: &mut Wiring, rec: &Recorder, v: f64) -> f64 {
        move_axis(w, rec, 1, v)[0].1
    }

    fn near(got: f64, want: f64) {
        assert!((got - want).abs() < 0.01, "got {got}, want {want}");
    }

    /// test_response_curve.py `test_piecewise_linear_points_on_the_curve`.
    #[test]
    fn piecewise_linear_points_on_the_curve() {
        let pts = [(-1.0, -1.0), (0.0, 0.0), (0.5, 0.25), (1.0, 1.0)];
        let (mut w, rec) = rig(curve_xml("PiecewiseLinear", &pts, DEFAULT_DZ, false));
        for (stick, result) in [
            (-1.0, -1.0),
            (-0.5, -0.5),
            (0.25, 0.125),
            (0.5, 0.25),
            (0.75, 0.625),
            (1.0, 1.0),
        ] {
            near(through(&mut w, &rec, stick), result);
        }
    }

    /// `test_a_cubic_spline_passes_through_its_control_points`.
    #[test]
    fn a_cubic_spline_passes_through_its_control_points() {
        let pts = [(-1.0, -1.0), (0.0, 0.0), (0.5, 0.3), (1.0, 1.0)];
        let (mut w, rec) = rig(curve_xml("CubicSpline", &pts, DEFAULT_DZ, false));
        for (stick, result) in [(-1.0, -1.0), (0.5, 0.3), (1.0, 1.0)] {
            near(through(&mut w, &rec, stick), result);
        }
        let between = through(&mut w, &rec, 0.75);
        assert!(0.3 < between && between < 1.0);
    }

    /// `test_inverted_curve`.
    #[test]
    fn inverted_curve() {
        let (mut w, rec) = rig(curve_xml(
            "PiecewiseLinear",
            &[(-1.0, 1.0), (1.0, -1.0)],
            DEFAULT_DZ,
            false,
        ));
        for stick in [-1.0, -0.4, 0.3, 0.8, 1.0] {
            near(through(&mut w, &rec, stick), -stick);
        }
    }

    /// `test_linear_curve_without_deadzone_passes_the_value_on`.
    #[test]
    fn linear_curve_without_deadzone_passes_the_value_on() {
        let (mut w, rec) = rig(curve_xml(
            "PiecewiseLinear",
            &[(-1.0, -1.0), (1.0, 1.0)],
            DEFAULT_DZ,
            false,
        ));
        for stick in [-1.0, -0.6, 0.2, 0.7, 1.0] {
            near(through(&mut w, &rec, stick), stick);
        }
    }

    /// `test_center_deadzone_and_outer_deadzone`.
    #[test]
    fn center_deadzone_and_outer_deadzone() {
        let dz = [-0.9, -0.1, 0.1, 0.9];
        let (mut w, rec) = rig(curve_xml(
            "PiecewiseLinear",
            &[(-1.0, -1.0), (1.0, 1.0)],
            dz,
            false,
        ));
        for (stick, result) in [
            (0.05, 0.0),
            (-0.05, 0.0),
            (0.55, 0.5625),
            (-0.55, -0.5625),
            (0.95, 1.0),
            (-0.95, -1.0),
        ] {
            near(through(&mut w, &rec, stick), result);
        }
    }

    /// `test_the_two_halves_of_the_deadzone_are_independent`.
    #[test]
    fn the_two_halves_of_the_deadzone_are_independent() {
        let dz = [-1.0, 0.0, 0.2, 1.0];
        let (mut w, rec) = rig(curve_xml(
            "PiecewiseLinear",
            &[(-1.0, -1.0), (1.0, 1.0)],
            dz,
            false,
        ));
        for (stick, result) in [(0.1, 0.0), (0.6, 0.5), (-0.1, -0.1)] {
            near(through(&mut w, &rec, stick), result);
        }
    }

    /// A Bezier curve through a straight line stays straight (`bezier_through`).
    #[test]
    fn a_bezier_curve_and_a_symmetric_curve_run() {
        let flat = [(-1.0, -1.0), (-0.6, -0.6), (0.6, 0.6), (1.0, 1.0)];
        let (mut w, rec) = rig(curve_xml("CubicBezierSpline", &flat, DEFAULT_DZ, false));
        for stick in [-1.0, -0.3, 0.0, 0.45, 1.0] {
            near(through(&mut w, &rec, stick), stick);
        }
        // Symmetric mirrors the lower points (0.2, 0.9 is replaced by 0.3, 0.1).
        let sym = [(-1.0, -1.0), (-0.3, -0.1), (0.2, 0.9), (1.0, 1.0)];
        let (mut w, rec) = rig(curve_xml("PiecewiseLinear", &sym, DEFAULT_DZ, true));
        near(through(&mut w, &rec, -0.3), -0.1);
        near(through(&mut w, &rec, 0.3), 0.1);
    }

    /// A missing deadzone node fails the build (Python raises ProfileError).
    #[test]
    fn missing_pieces_fail_the_build() {
        let no_dz = action(
            "c",
            "response-curve",
            &prop("string", "curve-type", "PiecewiseLinear"),
        );
        let profile = gremlin_core::profile_xml::read(&format!(
            "<profile version=\"16\"><inputs><input><device-id>{}</device-id>\
             <input-type>axis</input-type><mode>Default</mode><input-id>1</input-id>\
             <action-configuration><root-action>r</root-action><behavior>axis</behavior>\
             </action-configuration></input></inputs><library>{}{}</library>\
             <modes><mode>Default</mode></modes></profile>",
            crate::axis_common::harness::STICK,
            root("r", &["c"]),
            no_dz
        ))
        .unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        assert!(Wiring::build(&profile, &factory).is_err());
    }
}
