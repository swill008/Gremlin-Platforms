// SPDX-License-Identifier: GPL-3.0-only

//! `response-curve`: what Python's `_from_xml` then `_to_xml` make of this action
//! (action_plugins/response_curve/__init__.py and `gremlin/spline.py`: the curve classes
//! sort, mirror and check their points as they load), for the `.gmap` wires
//! (RUST-GMAP-DIFFS).

use super::py_sort::py_sort;
use gremlin_core::action_write::{
    action_node, all_properties, bool_prop, float_prop, property_node, push_all, raw_value,
    read_action_id, read_bool_or, read_float, read_string, string_prop,
};
use gremlin_core::profile_model::WriteCtx;
use gremlin_core::profile_xml::{Element, Node};
use gremlin_core::py_repr::float_repr;
use gremlin_core::pyfloat::python_float;

/// Flip to true when `write` is done and its golden cases pass.
pub(super) const DONE: bool = true;

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    /// The coordinate is a Python int (`Point2D(0, 0)` of the even-count mirror), which
    /// `f"{x}"` writes as `0`.
    x_int: bool,
    y_int: bool,
}

const fn pt(x: f64, y: f64) -> Pt {
    Pt {
        x,
        y,
        x_int: false,
        y_int: false,
    }
}

#[derive(Clone)]
struct Knot {
    center: Pt,
    left: Option<Pt>,
    right: Option<Pt>,
}

/// Python `max(value, 1e-9)` as the spline writes it.
fn at_least_min(value: f64) -> f64 {
    // The minimum wins only when it compares greater (never against NaN).
    if 1e-9 > value {
        1e-9
    } else {
        value
    }
}

/// `Point2D.from_string`: two floats split at a comma.
fn read_point(property: &Element) -> Option<Pt> {
    let text = raw_value(Some(property), &["point2d"])??;
    let mut parts = text.split(',');
    let (x, y) = (parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some(pt(python_float(x)?, python_float(y)?))
}

fn point_prop(p: Pt) -> Element {
    let show = |v: f64, int: bool| {
        if int {
            format!("{}", v as i64)
        } else {
            float_repr(v)
        }
    };
    property_node(
        "point2d",
        "point",
        &format!("{},{}", show(p.x, p.x_int), show(p.y, p.y_int)),
    )
}

/// A Bezier curve's lookup fails when a knot a segment needs has no handle.
fn bezier_fits(knots: &[Knot]) -> bool {
    knots
        .windows(2)
        .all(|w| w[0].right.is_some() && w[1].left.is_some())
}

/// `CubicSpline.fit` raises only where `h ** 2` overflows (floats raise OverflowError).
fn spline_fits(points: &[Pt]) -> bool {
    let n = points.len().saturating_sub(1);
    if n < 3 {
        return true;
    }
    (1..n - 1).all(|j| {
        let h = at_least_min(points[j + 1].x - points[j].x);
        !(h.is_finite() && (h * h).is_infinite())
    })
}

fn read_deadzone(action: &Element) -> Option<[f64; 4]> {
    let dz = action.child("deadzone")?;
    Some([
        read_float(dz, "low")?,
        read_float(dz, "center-low")?,
        read_float(dz, "center-high")?,
        read_float(dz, "high")?,
    ])
}

/// The node `_to_xml` returns (no `action-label` / `activation-mode`: the core adds them);
/// None: Python could not load or write this action.
pub(super) fn write(action: &Element, _ctx: &WriteCtx<'_>) -> Option<Element> {
    let id = read_action_id(action)?;
    let dz = read_deadzone(action)?;
    let holder = action.child("control-points")?;
    let mut coords = Vec::new();
    for property in all_properties(holder, "point") {
        coords.push(read_point(property)?);
    }
    let kind = read_string(action, "curve-type")?;
    let symmetric = read_bool_or(action, "symmetric", false)?;
    let mut points: Vec<Pt> = Vec::new();
    match kind.as_str() {
        "PiecewiseLinear" | "CubicSpline" => {
            // `_process_points` sorts, the base class `fit` sorts again, and Piecewise
            // Linear's own constructor fits once more.
            points = coords;
            py_sort(&mut points, |p| p.x);
            py_sort(&mut points, |p| p.x);
            if kind == "PiecewiseLinear" {
                py_sort(&mut points, |p| p.x);
            }
            if kind == "CubicSpline" && !spline_fits(&points) {
                return None;
            }
            if symmetric {
                let count = points.len();
                for i in 0..count / 2 {
                    let p1 = points[i];
                    points[count - i - 1] = pt(-p1.x, -p1.y);
                }
                let zero = pt(0.0, 0.0);
                if count % 2 == 1 {
                    points[count / 2] = zero;
                } else {
                    points.insert(count / 2, zero);
                }
                py_sort(&mut points, |p| p.x);
                if kind == "CubicSpline" && !spline_fits(&points) {
                    return None;
                }
            }
        }
        "CubicBezierSpline" => {
            if coords.len() < 2 {
                return None;
            }
            let mut knots = vec![Knot {
                center: coords[0],
                left: None,
                right: Some(coords[1]),
            }];
            let mut i = 3;
            while i + 2 < coords.len() {
                knots.push(Knot {
                    center: coords[i],
                    left: Some(coords[i - 1]),
                    right: Some(coords[i + 1]),
                });
                i += 3;
            }
            knots.push(Knot {
                center: coords[coords.len() - 1],
                left: Some(coords[coords.len() - 2]),
                right: None,
            });
            py_sort(&mut knots, |k| k.center.x);
            if !bezier_fits(&knots) {
                return None;
            }
            if symmetric {
                let count = knots.len();
                for i in 0..count / 2 {
                    let cp1 = knots[i].clone();
                    let center = pt(-cp1.center.x, -cp1.center.y);
                    let cp2 = &mut knots[count - i - 1];
                    cp2.center = center;
                    // handle_right = center - (left1 - center1)
                    if let Some(l) = cp1.left {
                        cp2.right = Some(pt(
                            center.x - (l.x - cp1.center.x),
                            center.y - (l.y - cp1.center.y),
                        ));
                    }
                    if let Some(r) = cp1.right {
                        cp2.left = Some(pt(
                            center.x - (r.x - cp1.center.x),
                            center.y - (r.y - cp1.center.y),
                        ));
                    }
                }
                if count % 2 == 1 {
                    let mid = &mut knots[count / 2];
                    mid.center = pt(0.0, 0.0);
                    let right = mid.right?;
                    let left = mid.left.as_mut()?;
                    left.x = -right.x;
                    left.y = -right.y;
                } else {
                    knots.insert(
                        count / 2,
                        Knot {
                            // `Point2D(0, 0)`, `(-0.05, 0)`, `(+0.05, 0)`: the zeros are ints.
                            center: Pt {
                                x_int: true,
                                y_int: true,
                                ..pt(0.0, 0.0)
                            },
                            left: Some(Pt {
                                y_int: true,
                                ..pt(-0.05, 0.0)
                            }),
                            right: Some(Pt {
                                y_int: true,
                                ..pt(0.05, 0.0)
                            }),
                        },
                    );
                }
                py_sort(&mut knots, |k| k.center.x);
                if !bezier_fits(&knots) {
                    return None;
                }
            }
            for knot in &knots {
                points.extend(knot.left);
                points.push(knot.center);
                points.extend(knot.right);
            }
        }
        _ => return None,
    }
    let mut node = action_node("response-curve", &id);
    let mut deadzone = Element::new("deadzone");
    push_all(
        &mut deadzone,
        [
            float_prop("low", dz[0]),
            float_prop("center-low", dz[1]),
            float_prop("center-high", dz[2]),
            float_prop("high", dz[3]),
        ],
    );
    node.children.push(Node::Element(deadzone));
    let mut control = Element::new("control-points");
    push_all(&mut control, points.into_iter().map(point_prop));
    node.children.push(Node::Element(control));
    push_all(
        &mut node,
        [
            string_prop("curve-type", &kind),
            bool_prop("symmetric", symmetric),
        ],
    );
    Some(node)
}
