// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve: the axis value through a deadzone, then a curve (Piecewise Linear,
//! Cubic Spline or Cubic Bezier Spline). The math is `math.rs`.

use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::event::{Event, InputValue, Value};
use gremlin_core::flow::OUT;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::axis_common::{bool_property, float_property, required};
use crate::math::{try_response_value, Curve};
use crate::props::bad_value;

/// What a Response Curve's curve is. A Piecewise Linear or Cubic Spline of
/// any number of points builds without complaint and only fails when a value goes
/// through it, so a curve too short to evaluate is kept and fails then.
enum Shape {
    Curve(Curve),
    /// A Piecewise Linear curve of one point: that point's y for every x.
    Constant(f64),
    /// No point (Piecewise Linear), fewer than two (Cubic Spline): an index error at the
    /// first value.
    TooShort,
}

/// The action's functor.
struct ResponseCurve {
    /// The deadzone: low, center-low, center-high, high.
    deadzone: [f64; 4],
    shape: Shape,
}

impl Action for ResponseCurve {
    /// Per event: the value goes through the deadzone, then the curve, and the result goes along
    /// the connections of the `out` point only (16 S17); the boxes beside this one get the
    /// value as it arrived.
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Axis(current) = value.current else {
            // Not an axis: the value goes on as it is.
            ctx.emit(OUT, event, value);
            return false;
        };
        let shaped = match &self.shape {
            Shape::Curve(curve) => match evaluate(&self.deadzone, curve, current) {
                Ok(shaped) => shaped,
                // The evaluation fails: the call ends, nothing goes on, and the binding
                // logs `An action for ... failed`.
                Err(text) => panic!("{text}"),
            },
            Shape::Constant(y) => *y,
            // The evaluation fails: the call ends and nothing goes on.
            Shape::TooShort => panic!("index out of range"),
        };
        let mut changed = *value;
        changed.current = InputValue::Axis(shaped);
        ctx.emit(OUT, event, &changed);
        true
    }
}

/// The deadzone, then the curve; the error is the text of
/// the failure there.
fn evaluate(
    deadzone: &[f64; 4],
    curve: &Curve,
    value: f64,
) -> std::result::Result<f64, &'static str> {
    // A division by zero in the Bezier lookup; a log text (decision 13 a).
    try_response_value(deadzone, curve, value).ok_or("the curve can't be worked out at this value")
}

/// A `point` property value.
fn point(name: &str, text: &str) -> Result<(f64, f64)> {
    let parts: Vec<&str> = text.split(',').collect();
    let bad = || bad_value(name, Some(text), "point2d");
    if parts.len() != 2 {
        return Err(bad());
    }
    let x = parts[0].trim().parse().map_err(|_| bad())?;
    let y = parts[1].trim().parse().map_err(|_| bad())?;
    Ok((x, y))
}

/// The data read from XML with the base activation mode (the
/// functor does not use it).
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let dz = element
        .child("deadzone")
        .ok_or_else(|| GremlinError::profile("Missing deadzone node".to_owned()))?;
    let deadzone = [
        float_property(dz, "low")?,
        float_property(dz, "center-low")?,
        float_property(dz, "center-high")?,
        float_property(dz, "high")?,
    ];
    let cp = element
        .child("control-points")
        .ok_or_else(|| GremlinError::profile("Missing control-points node".to_owned()))?;
    let mut points = Vec::new();
    for property in cp.elements().filter(|e| e.tag == "property") {
        if property.child("name").and_then(Element::text).as_deref() == Some("point") {
            let text = property
                .child("value")
                .and_then(Element::text)
                .unwrap_or_default();
            points.push(point("point", &text)?);
        }
    }
    let kind = required(element, "curve-type")?;
    // The curve is built first, then `symmetric` is read and applied: what the plain curve raises comes before a malformed `symmetric`.
    let plain = shape_of(&kind, &points, false)?;
    let shape = if bool_property(element, "symmetric", false)? {
        shape_of(&kind, &points, true)?
    } else {
        plain
    };
    Ok(Some(Box::new(ResponseCurve { deadzone, shape })))
}

/// The curve as loading builds it: it fails here only where the old program's load did;
/// a curve that builds but cannot be evaluated is kept ([`Shape`]).
fn shape_of(kind: &str, points: &[(f64, f64)], symmetric: bool) -> Result<Shape> {
    // The texts passed are the old index, key and attribute errors at load.
    // UNLOGGED: not GremlinErrors.
    let fail = |text: &str| GremlinError::Profile(ErrorText::unlogged(text.to_owned()));
    match kind {
        "PiecewiseLinear" | "CubicSpline" => {
            // Symmetric makes at most one point out of none or one: (0, 0), the middle
            // (an odd count sets it, an even count inserts it).
            let count = if symmetric && points.len() < 2 {
                1
            } else {
                points.len()
            };
            if count >= 2 {
                return Curve::from_profile(kind, points, symmetric)
                    .map(Shape::Curve)
                    // Only "needs at least two points", which the `count >= 2` test above already excludes.
                    // UNLOGGED: Rust-only guard.
                    .map_err(|text| GremlinError::Profile(ErrorText::unlogged(text)));
            }
            Ok(if kind == "PiecewiseLinear" && count == 1 {
                Shape::Constant(if symmetric { 0.0 } else { points[0].1 })
            } else {
                Shape::TooShort
            })
        }
        // Loading reads `points[0]` and `points[1]`: an index error at load.
        "CubicBezierSpline" if points.len() < 2 => Err(fail("index out of range")),
        "CubicBezierSpline" => Curve::from_profile(kind, points, symmetric)
            .map(Shape::Curve)
            .map_err(|text| {
                // Symmetry of a middle knot without a handle.
                if text == "Cubic Bezier Spline: the middle point has no handles" {
                    fail("the middle point has no handles")
                } else {
                    GremlinError::profile(text)
                }
            }),
        // A damaged setting (decision 26 a).
        other => Err(bad_value("curve-type", Some(other), "curve_type")),
    }
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("response-curve", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "response-curve",
        name: "Response Curve",
        short_name: "Curve",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickAxis],
        points: Points::Out,
        point_type: None,
        changes_value: true,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Reshapes how the axis responds.",
        form: "action_plugins/response_curve/ResponseCurveAction.qml",
        icon: "\u{f18c}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "curve_type",
                label: "Curve type",
                line: 1,
                editor: ValueEditor::Card,
                shared: None,
            },
            BoxValue {
                key: "points",
                label: "Points",
                line: 2,
                editor: ValueEditor::Card,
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
        ) + &connects("c", "out", &["o"]);
        action("c", "response-curve", &body)
    }

    /// Stick axis 1 through the curve to vJoy axis 1 (the behaviour tests' profiles).
    fn rig(curve: String) -> (Wiring, Recorder) {
        wiring(
            register,
            &["r"],
            &[root("r", &["c"]), curve, out("o", "axis", 1)],
        )
    }

    fn through(w: &mut Wiring, rec: &Recorder, v: f64) -> f64 {
        move_axis(w, rec, 1, v)[0].1
    }

    fn near(got: f64, want: f64) {
        assert!((got - want).abs() < 0.01, "got {got}, want {want}");
    }

    /// Piecewise linear points on the curve.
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

    /// A Piecewise Linear or Cubic Spline of too few points builds
    /// and raises only when a value goes through it; a one-point Piecewise Linear is that
    /// point's y everywhere; symmetric makes the one point (0, 0).
    #[test]
    fn a_short_curve_builds_and_raises_at_the_first_value() {
        let one = [(0.25, 0.5)];
        let (mut w, rec) = rig(curve_xml("PiecewiseLinear", &one, DEFAULT_DZ, false));
        near(through(&mut w, &rec, -0.8), 0.5);
        near(through(&mut w, &rec, 0.9), 0.5);
        let (mut w, rec) = rig(curve_xml("PiecewiseLinear", &one, DEFAULT_DZ, true));
        near(through(&mut w, &rec, 0.9), 0.0);
        let (mut w, rec) = rig(curve_xml("PiecewiseLinear", &[], DEFAULT_DZ, true));
        near(through(&mut w, &rec, 0.9), 0.0);
        // No point at all (Piecewise Linear), fewer than two (Cubic Spline): the call raises,
        // nothing reaches the output; the binding still answers the next value.
        for (kind, points, symmetric) in [
            ("PiecewiseLinear", &[][..], false),
            ("CubicSpline", &[][..], false),
            ("CubicSpline", &one[..], false),
            ("CubicSpline", &one[..], true),
        ] {
            let (mut w, rec) = rig(curve_xml(kind, points, DEFAULT_DZ, symmetric));
            assert!(move_axis(&mut w, &rec, 1, 0.5).is_empty(), "{kind}");
            assert!(move_axis(&mut w, &rec, 1, -0.5).is_empty(), "{kind}");
        }
    }

    /// A Bezier segment whose lookup has no width fails with a division by zero
    /// (`the curve can't be worked out at this value`) at the value, which ends the call as a failure of the whole
    /// action (`An action for ... failed`), like every other exception of the functor: no
    /// output, and the binding answers the next value (which here raises again).
    #[test]
    fn a_curve_with_no_width_raises_like_python() {
        let upright = [(0.0, -1.0), (0.0, -0.5), (0.0, 0.5), (0.0, 1.0)];
        let (mut w, rec) = rig(curve_xml("CubicBezierSpline", &upright, DEFAULT_DZ, false));
        let got = move_axis(&mut w, &rec, 1, 0.3);
        assert!(got.is_empty(), "{got:?}");
        let got = move_axis(&mut w, &rec, 1, -0.3);
        assert!(got.is_empty(), "{got:?}");
        let curve = Curve::from_profile("CubicBezierSpline", &upright, false).unwrap();
        let error = evaluate(&[-1.0, 0.0, 0.0, 1.0], &curve, 0.3).expect_err("raises");
        assert_eq!(error, "the curve can't be worked out at this value");
    }

    /// Loading builds the curve before it reads `symmetric`: a too-short Bezier with a
    /// malformed `symmetric` fails with the IndexError, not the bool text.
    #[test]
    fn the_curve_is_built_before_symmetric_is_read() {
        let body = format!(
            "<deadzone>{}{}{}{}</deadzone><control-points>{}</control-points>{}{}",
            prop("float", "low", "-1"),
            prop("float", "center-low", "0"),
            prop("float", "center-high", "0"),
            prop("float", "high", "1"),
            prop("point2d", "point", "0,0"),
            prop("string", "curve-type", "CubicBezierSpline"),
            prop("bool", "symmetric", "maybe"),
        );
        let library = [
            root("r", &["c"]),
            action("c", "response-curve", &body),
            out("o", "axis", 1),
        ];
        let error = crate::axis_common::harness::try_wiring(register, &["r"], &library)
            .err()
            .expect("the build fails");
        assert!(error.to_string().contains("index out of range"), "{error}");
        // With a good curve the malformed value is still the failure.
        let body = body.replace("CubicBezierSpline", "PiecewiseLinear");
        let library = [
            root("r", &["c"]),
            action("c", "response-curve", &body),
            out("o", "axis", 1),
        ];
        let error = crate::axis_common::harness::try_wiring(register, &["r"], &library)
            .err()
            .expect("the build fails");
        assert!(
            error
                .to_string()
                .contains("Invalid bool type/value used: maybe"),
            "{error}"
        );
    }

    /// Where the old load failed, the build does with the old text: an unknown curve type
    /// is a damaged-setting error, a Bezier of fewer than two points an out-of-range error.
    #[test]
    fn what_fails_at_load_fails_with_pythons_text() {
        for (kind, points, text) in [
            (
                "Foo",
                &[(-1.0, -1.0), (1.0, 1.0)][..],
                "The saved value 'Foo' of 'curve-type' isn't a known curve type.",
            ),
            ("CubicBezierSpline", &[(0.0, 0.0)][..], "index out of range"),
            ("CubicBezierSpline", &[][..], "index out of range"),
        ] {
            let library = [
                root("r", &["c"]),
                curve_xml(kind, points, DEFAULT_DZ, false),
                out("o", "axis", 1),
            ];
            let error = crate::axis_common::harness::try_wiring(register, &["r"], &library)
                .err()
                .expect("the build fails");
            assert!(error.to_string().contains(text), "{kind}: {error}");
        }
    }

    /// A missing deadzone node fails the build (a ProfileError).
    #[test]
    fn missing_pieces_fail_the_build() {
        let no_dz = action(
            "c",
            "response-curve",
            &prop("string", "curve-type", "PiecewiseLinear"),
        );
        let library = [root("r", &["c"]), no_dz];
        assert!(crate::axis_common::harness::try_wiring(register, &["r"], &library).is_err());
    }

    /// 16 S17: the curve's changed value goes only along the connection from its out point; a
    /// box beside it (a second connection from the start) gets the value as it arrived.
    #[test]
    fn the_changed_value_goes_along_out_only() {
        let invert = [(-1.0, 1.0), (1.0, -1.0)];
        let library = [
            root("r", &["c", "beside"]),
            curve_xml("PiecewiseLinear", &invert, DEFAULT_DZ, false),
            out("o", "axis", 1),
            out("beside", "axis", 2),
        ];
        let (mut w, rec) = wiring(register, &["r"], &library);
        let got = move_axis(&mut w, &rec, 1, 0.5);
        assert_eq!(got.len(), 2, "{got:?}");
        let value_of = |n: u32| got.iter().find(|(a, _)| *a == n).map(|(_, v)| *v).unwrap();
        near(value_of(1), -0.5);
        near(value_of(2), 0.5);
    }

    /// A curve with nothing on its out point changes nothing downstream and writes nothing.
    #[test]
    fn a_curve_with_no_out_connection_writes_nothing() {
        let pts = [(-1.0, -1.0), (1.0, 1.0)];
        let bare = curve_xml("PiecewiseLinear", &pts, DEFAULT_DZ, false)
            .replace(&connects("c", "out", &["o"]), "");
        let library = [root("r", &["c"]), bare, out("o", "axis", 1)];
        let (mut w, rec) = wiring(register, &["r"], &library);
        assert!(move_axis(&mut w, &rec, 1, 0.5).is_empty());
    }

    // ---- 06 S203, 16 S110, S112: the live layer's last record after a fast move -----------

    mod live_rate {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, SystemTime};

        use gremlin_core::clock::{Clock, TimerFn, VirtualClock};
        use gremlin_core::output::Outputs;
        use gremlin_core::run_scope::{HostTimer, TimerHost};
        use gremlin_core::sync::lock;
        use gremlin_core::threads::TimerHandle;
        use gremlin_core::wiring::{
            ActionFactory, LogicalDevice, ObserverSet, Observers, PathRecord, RunObserver, Wiring,
        };

        use super::super::register;
        use super::{curve_xml, near, DEFAULT_DZ};
        use crate::axis_common::harness::{axis, out, register_out, root, STICK};

        /// A virtual clock that moves on 1 microsecond each time it is read, so every run takes time.
        struct Ticking {
            base: VirtualClock,
            reads: AtomicU64,
        }

        impl Clock for Ticking {
            fn now(&self) -> SystemTime {
                self.base.now()
            }

            fn monotonic(&self) -> Duration {
                let reads = self.reads.fetch_add(1, Ordering::Relaxed);
                self.base.monotonic() + Duration::from_micros(reads)
            }

            fn sleep(&self, duration: Duration) {
                self.base.sleep(duration);
            }

            fn wait_timeout(&self, event: &gremlin_core::sync::Event, duration: Duration) -> bool {
                self.base.wait_timeout(event, duration)
            }

            fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
                self.base.call_after(name, delay, f)
            }
        }

        /// What a host timer calls when it is due.
        type Due = Box<dyn FnOnce() + Send>;

        /// Run timers the test fires by hand, on the ticking clock.
        struct HandTimers {
            clock: Arc<Ticking>,
            set: Mutex<Vec<(Duration, Due)>>,
        }

        struct HandTimer;

        impl HostTimer for HandTimer {
            // A cancelled Run timer is gone from its scope: when it is fired it does nothing.
            fn cancel(&self) {}
        }

        impl TimerHost for HandTimers {
            fn schedule(&self, _: &str, delay: Duration, due: Due) -> Box<dyn HostTimer> {
                lock(&self.set).push((self.clock.monotonic() + delay, due));
                Box::new(HandTimer)
            }

            fn clock(&self) -> Arc<dyn Clock> {
                Arc::clone(&self.clock) as Arc<dyn Clock>
            }
        }

        impl HandTimers {
            /// Fires each timer due by now, then runs the Run timers that fell due.
            fn fire_due(&self, w: &mut Wiring) {
                let now = self.clock.monotonic();
                let due: Vec<(Duration, Due)> = {
                    let mut set = lock(&self.set);
                    let (due, later) = std::mem::take(&mut *set)
                        .into_iter()
                        .partition(|(at, _)| *at <= now);
                    *set = later;
                    due
                };
                for (_, f) in due {
                    f();
                }
                w.run_due_timers();
            }
        }

        /// The Binding Flow Editor's live layer as the wiring sees it: every record, at Trace's
        /// default axis rate of 10 a second (a window of 0.1 s).
        #[derive(Default)]
        struct Live(Mutex<Vec<PathRecord>>);

        impl RunObserver for Live {
            fn path(&self, record: &PathRecord) {
                lock(&self.0).push(record.clone());
            }

            fn wants_path(&self) -> bool {
                true
            }

            fn axis_rate(&self) -> Option<f64> {
                Some(10.0)
            }
        }

        /// A Run of the stick through a Response Curve (0.25 for 0.5) to Map to vJoy, with the
        /// editor's live layer listening and Run timers fired by hand.
        fn live_curve() -> (Wiring, Arc<Live>, Arc<HandTimers>) {
            let points = [(-1.0, -1.0), (0.0, 0.0), (0.5, 0.25), (1.0, 1.0)];
            let library = [
                root("r", &["c"]),
                curve_xml("PiecewiseLinear", &points, DEFAULT_DZ, false),
                out("o", "axis", 1),
            ];
            let profile = crate::testkit::profile(&[(STICK, "axis", "1", "r")], &library);
            let mut factory = ActionFactory::new();
            register(&mut factory);
            register_out(&mut factory);
            let own = Arc::new(Observers::new());
            let live = Arc::new(Live::default());
            own.add(Arc::clone(&live) as Arc<dyn RunObserver>);
            let mut w = Wiring::build_with_observers(
                &profile,
                &factory,
                LogicalDevice::default(),
                ObserverSet::Own(own),
            )
            .unwrap();
            w.set_outputs(Outputs::recording().0);
            w.start("Default");
            let host = Arc::new(HandTimers {
                clock: Arc::new(Ticking {
                    base: VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100)),
                    reads: AtomicU64::new(0),
                }),
                set: Mutex::default(),
            });
            w.run_scope()
                .set_host(Arc::clone(&host) as Arc<dyn TimerHost>);
            (w, live, host)
        }

        /// 16 S110: a Response Curve's step in a real Run's record has, as its value out, the
        /// changed copy it sent on (0.25 for 0.5 in), so its box note reads "0.50 → 0.25".
        /// Fails on 69f6115b1: the run noted the value the curve was given, as it stood after
        /// the curve returned (0.5).
        #[test]
        fn a_curves_step_has_the_value_it_sent_as_its_value_out() {
            let (mut w, live, _host) = live_curve();
            w.process_event(axis(1, 0.5));
            let records = lock(&live.0).clone();
            assert_eq!(records.len(), 1, "{records:?}");
            let curve = records[0]
                .steps
                .iter()
                .find(|s| s.box_id == "c")
                .unwrap_or_else(|| panic!("no curve step: {:?}", records[0].steps));
            near(curve.value_in.unwrap(), 0.5);
            near(curve.value_out.expect("the curve's value out"), 0.25);
        }

        /// 06 S203, 16 S110, S112: with the editor's live layer listening, a fast move of the
        /// stick through a Response Curve ends on the record of the newest move's own run, sent
        /// when the rate window ends: the curve's own value out (0.25 for 0.5), the value on
        /// its out connection, not the stick's, and the run's measured times. Fails on
        /// 57bf3de75: the window's end sent `binding.explain`'s record, which runs nothing, so
        /// every box had the stick's value and no time; and on 69f6115b1's run, whose curve
        /// step had the value it was given (0.5) as its value out.
        #[test]
        fn a_fast_move_ends_on_the_curves_own_value_out_and_its_time() {
            let (mut w, live, host) = live_curve();
            // The first move opens a window and is sent at once; 19 more, 4 ms apart, are
            // inside it, the newest at 0.5.
            w.process_event(axis(1, 0.0));
            for i in 1..=19 {
                let _ = host.clock.base.step(Duration::from_millis(4));
                w.process_event(axis(1, 0.5 * f64::from(i) / 19.0));
            }
            assert_eq!(lock(&live.0).len(), 1, "a move inside the window was sent");
            // The window ends with no newer move.
            let _ = host.clock.base.step(Duration::from_millis(50));
            host.fire_due(&mut w);
            let records = lock(&live.0).clone();
            assert_eq!(records.len(), 2, "{records:?}");
            let newest = &records[1];
            near(newest.raw, 0.5);
            let step = |id: &str| {
                newest
                    .steps
                    .iter()
                    .find(|s| s.box_id == id)
                    .unwrap_or_else(|| panic!("no step {id}: {:?}", newest.steps))
            };
            near(step("c").value_in.unwrap(), 0.5);
            // The curve's own value out, and on its out connection the value the next box got.
            near(step("c").value_out.expect("the curve's value out"), 0.25);
            near(step("o").value_in.unwrap(), 0.25);
            assert!(step("c").us > 0, "the curve has no time: {:?}", step("c"));
            let total = newest
                .steps_us
                .iter()
                .find(|(name, _)| name == "total")
                .map(|(_, us)| *us);
            assert!(total.is_some_and(|us| us > 0), "{:?}", newest.steps_us);
        }
    }
}
