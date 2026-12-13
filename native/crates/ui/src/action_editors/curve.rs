// SPDX-License-Identifier: GPL-3.0-only

//! The editable curve of the Response Curve editor: `gremlin/spline.py`'s three curve classes
//! as the editor changes them in place (add, remove, move, mirror, invert, fit). The
//! evaluation is `gremlin_actions::math`'s. Python's exceptions come back as
//! [`SlotError`]s; state changed before an error stays changed, as in Python.

use gremlin_actions::math::{
    self, BezierEvalError, BezierPoint, CubicBezierSpline, CubicSpline, PiecewiseLinear,
};
use gremlin_actions::py_sort;

use super::{Num, SlotError};

/// `Point2D`.
#[derive(Clone, Copy, Debug)]
pub struct P {
    pub x: Num,
    pub y: Num,
}

impl P {
    pub const fn new(x: f64, y: f64) -> Self {
        P {
            x: Num::f(x),
            y: Num::f(y),
        }
    }

    /// `Point2D(0, 0)`: ints.
    pub const fn int_zero() -> Self {
        P {
            x: Num::zero_int(),
            y: Num::zero_int(),
        }
    }

    pub fn xy(self) -> (f64, f64) {
        (self.x.v, self.y.v)
    }

    /// `self - other`.
    fn minus(self, other: P) -> P {
        P {
            x: self.x.minus(other.x),
            y: self.y.minus(other.y),
        }
    }

    /// `-self` per coordinate (`Point2D(-x, -y)`).
    fn mirrored(self) -> P {
        P {
            x: self.x.negated(),
            y: self.y.negated(),
        }
    }
}

/// `CubicBezierSpline.ControlPoint`.
#[derive(Clone, Copy, Debug)]
pub struct Knot {
    pub center: P,
    pub left: Option<P>,
    pub right: Option<P>,
}

/// The curve classes, by `type(curve)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    PiecewiseLinear,
    CubicSpline,
    CubicBezierSpline,
}

impl Kind {
    /// `_CURVE_NAMES`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::PiecewiseLinear => "Piecewise Linear",
            Kind::CubicSpline => "Cubic Spline",
            Kind::CubicBezierSpline => "Cubic Bezier Spline",
        }
    }

    pub fn from_name(name: &str) -> Option<Kind> {
        match name {
            "Piecewise Linear" => Some(Kind::PiecewiseLinear),
            "Cubic Spline" => Some(Kind::CubicSpline),
            "Cubic Bezier Spline" => Some(Kind::CubicBezierSpline),
            _ => None,
        }
    }
}

const GAP_ERROR: &str = "Cubic Bezier Spline: an end point is inside the curve";

/// One curve: its control points (`points` for the two point curves, `knots` for the
/// Bezier one) and the Symmetric flag.
#[derive(Clone, Debug)]
pub struct Curve {
    pub kind: Kind,
    symmetric: bool,
    pub points: Vec<P>,
    pub knots: Vec<Knot>,
    /// The Bezier lookup as the last successful `fit` built it.
    fitted: Option<CubicBezierSpline>,
}

/// Python list indexing: negative counts from the end.
pub fn py_index(len: usize, index: i64) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let i = if index < 0 { index + len } else { index };
    (0..len).contains(&i).then_some(i as usize)
}

fn clamp_axis(v: f64) -> f64 {
    math::clamp(v, -1.0, 1.0)
}

impl Curve {
    /// `Curve(points)` (`AbstractCurve.__init__`): process the points, then fit.
    pub fn new(kind: Kind, coords: &[(f64, f64)]) -> Result<Curve, SlotError> {
        let mut curve = Curve {
            kind,
            symmetric: false,
            points: Vec::new(),
            knots: Vec::new(),
            fitted: None,
        };
        match kind {
            Kind::PiecewiseLinear | Kind::CubicSpline => {
                let mut sorted: Vec<(f64, f64)> = coords.to_vec();
                py_sort(&mut sorted, |p| p.0);
                curve.points = sorted.into_iter().map(|p| P::new(p.0, p.1)).collect();
            }
            Kind::CubicBezierSpline => {
                let pts: Vec<P> = coords.iter().map(|c| P::new(c.0, c.1)).collect();
                if pts.len() < 2 {
                    return Err(SlotError::index());
                }
                curve.knots.push(Knot {
                    center: pts[0],
                    left: None,
                    right: Some(pts[1]),
                });
                let mut i = 3;
                while i + 2 < pts.len() {
                    curve.knots.push(Knot {
                        center: pts[i],
                        left: Some(pts[i - 1]),
                        right: Some(pts[i + 1]),
                    });
                    i += 3;
                }
                curve.knots.push(Knot {
                    center: pts[pts.len() - 1],
                    left: Some(pts[pts.len() - 2]),
                    right: None,
                });
            }
        }
        curve.fit()?;
        if kind == Kind::PiecewiseLinear {
            curve.fit()?;
        }
        Ok(curve)
    }

    /// A curve exactly as Python holds it: the points in their order, untouched, and the
    /// Symmetric flag. A Bezier curve's lookup is built from its points (none when that
    /// fails: Python's data then holds no usable lookup either).
    pub fn from_parts(kind: Kind, symmetric: bool, points: Vec<P>, knots: Vec<Knot>) -> Curve {
        let fitted = if kind == Kind::CubicBezierSpline {
            to_math(&knots).and_then(|c| CubicBezierSpline::from_controls(&c).ok())
        } else {
            None
        };
        Curve {
            kind,
            symmetric,
            points,
            knots,
            fitted,
        }
    }

    /// [`Curve::from_parts`] with the lookup the Python curve object holds (`_lookup`, each
    /// segment's `(x, y)` points), which a failed fit left as it was: evaluation reads it, as
    /// Python's `__call__` did.
    pub fn from_parts_with_lookup(
        kind: Kind,
        symmetric: bool,
        knots: Vec<Knot>,
        lookup: Vec<Vec<(f64, f64)>>,
    ) -> Curve {
        Curve {
            kind,
            symmetric,
            points: Vec::new(),
            knots,
            fitted: Some(CubicBezierSpline::from_lookup(lookup)),
        }
    }

    /// A Bezier curve's lookup as it is held now (None for the point curves, and before a
    /// first fit).
    pub fn lookup(&self) -> Option<&[Vec<(f64, f64)>]> {
        self.fitted.as_ref().map(CubicBezierSpline::lookup)
    }

    /// `curve._is_symmetric = value`: the flag alone, no mirroring and no fit.
    pub fn set_symmetric_flag(&mut self, value: bool) {
        self.symmetric = value;
    }

    /// `_fill(curve, state)` (`action_plugins/response_curve/model.py`): the editor's
    /// points into this curve object as its own edits left it: the Symmetric flag set
    /// directly (no mirroring), the controls put in the given order, then `fit()` when the
    /// state says the lookup can be built (an error from it leaves what was set, as Python).
    pub fn fill(
        &mut self,
        symmetric: bool,
        points: Vec<P>,
        knots: Vec<Knot>,
        fit: bool,
    ) -> Result<(), SlotError> {
        self.symmetric = symmetric;
        if self.kind == Kind::CubicBezierSpline {
            self.knots = knots;
            if fit {
                self.fit()?;
            }
        } else {
            self.points = points;
            self.fit()?;
        }
        Ok(())
    }

    /// Whether `fit()` builds the lookup from the points now (the point curves always do).
    pub fn fits(&self) -> bool {
        if self.kind != Kind::CubicBezierSpline {
            return true;
        }
        let mut ordered = self.knots.clone();
        py_sort(&mut ordered, |k| k.center.x.v);
        to_math(&ordered).is_some_and(|c| CubicBezierSpline::from_controls(&c).is_ok())
    }

    pub fn is_symmetric(&self) -> bool {
        self.symmetric
    }

    /// The `is_symmetric` setter: mirrors then fits when turned on.
    pub fn set_symmetric(&mut self, value: bool) -> Result<(), SlotError> {
        if value != self.symmetric {
            self.symmetric = value;
            if value {
                self.enforce_symmetry()?;
            }
            self.fit()?;
        }
        Ok(())
    }

    /// `len(control_points())`.
    pub fn len(&self) -> usize {
        match self.kind {
            Kind::CubicBezierSpline => self.knots.len(),
            _ => self.points.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `fit()`.
    pub fn fit(&mut self) -> Result<(), SlotError> {
        match self.kind {
            Kind::PiecewiseLinear | Kind::CubicSpline => {
                py_sort(&mut self.points, |p| p.x.v);
                Ok(())
            }
            Kind::CubicBezierSpline => {
                // All or nothing: a failed build leaves the order and lookup as they were.
                let mut ordered = self.knots.clone();
                py_sort(&mut ordered, |k| k.center.x.v);
                let controls = to_math(&ordered).ok_or_else(|| SlotError::gremlin(GAP_ERROR))?;
                let fitted =
                    CubicBezierSpline::from_controls(&controls).map_err(SlotError::gremlin)?;
                self.knots = ordered;
                self.fitted = Some(fitted);
                Ok(())
            }
        }
    }

    /// `add_control_point(x, y)`.
    pub fn add_control_point(&mut self, x: f64, y: f64) -> Result<(), SlotError> {
        let (x, y) = (clamp_axis(x), clamp_axis(y));
        match self.kind {
            Kind::PiecewiseLinear => {
                self.points.push(P::new(x, y));
                if self.symmetric {
                    self.points.push(P::new(-x, -y));
                }
                py_sort(&mut self.points, |p| p.x.v);
                Ok(())
            }
            Kind::CubicSpline => {
                self.points.push(P::new(x, y));
                if self.symmetric {
                    self.points.push(P::new(-x, -y));
                }
                self.fit()
            }
            Kind::CubicBezierSpline => {
                self.knots.push(Knot {
                    center: P::new(x, y),
                    left: Some(P::new(x - 0.05, y)),
                    right: Some(P::new(x + 0.05, y)),
                });
                if self.symmetric {
                    self.knots.push(Knot {
                        center: P::new(-x, -y),
                        left: Some(P::new(-x - 0.05, -y)),
                        right: Some(P::new(-x + 0.05, -y)),
                    });
                }
                self.fit()
            }
        }
    }

    /// `remove_control_point(index)`.
    pub fn remove_control_point(&mut self, index: i64) -> Result<(), SlotError> {
        let len = self.len() as i64;
        if !(0 < index && index < len - 1) {
            return Ok(());
        }
        if self.symmetric {
            if len / 2 == index {
                return Ok(());
            }
            let (mut a, mut b) = (index, len - index - 1);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            self.delete(a as usize);
            self.delete((b - 1) as usize);
        } else {
            self.delete(index as usize);
        }
        self.fit()
    }

    fn delete(&mut self, i: usize) {
        match self.kind {
            Kind::CubicBezierSpline => {
                self.knots.remove(i);
            }
            _ => {
                self.points.remove(i);
            }
        }
    }

    /// `set_control_point(x, y, idx)` of the two point curves (`idx` valid).
    pub fn set_control_point(&mut self, x: f64, y: f64, idx: usize) -> Result<(), SlotError> {
        let (x, y) = (clamp_axis(x), clamp_axis(y));
        self.points[idx].x = Num::f(x);
        self.points[idx].y = Num::f(y);
        if self.symmetric {
            let len = self.points.len();
            if len.is_multiple_of(2) {
                return Err(SlotError::new(
                    "AssertionError",
                    "Symmetric curves must have odd number of points",
                ));
            }
            self.points[len - idx - 1].x = Num::f(-x);
            self.points[len - idx - 1].y = Num::f(-y);
        }
        self.fit()
    }

    /// `invert()`.
    pub fn invert(&mut self) -> Result<(), SlotError> {
        match self.kind {
            Kind::PiecewiseLinear => {
                for p in &mut self.points {
                    p.y = p.y.negated();
                }
                Ok(())
            }
            Kind::CubicSpline => {
                for p in &mut self.points {
                    p.y = p.y.negated();
                }
                self.fit()
            }
            Kind::CubicBezierSpline => {
                for k in &mut self.knots {
                    k.center.y = k.center.y.negated();
                    if let Some(l) = &mut k.left {
                        l.y = l.y.negated();
                    }
                    if let Some(r) = &mut k.right {
                        r.y = r.y.negated();
                    }
                }
                self.fit()
            }
        }
    }

    /// `_enforce_symmetry()`.
    fn enforce_symmetry(&mut self) -> Result<(), SlotError> {
        match self.kind {
            Kind::PiecewiseLinear | Kind::CubicSpline => {
                let count = self.points.len();
                for i in 0..count / 2 {
                    let p1 = self.points[i];
                    let p2 = &mut self.points[count - i - 1];
                    p2.x = p1.x.negated();
                    p2.y = p1.y.negated();
                }
                if count % 2 == 1 {
                    self.points[count / 2] = P::new(0.0, 0.0);
                } else {
                    self.points.insert(count / 2, P::new(0.0, 0.0));
                }
                Ok(())
            }
            Kind::CubicBezierSpline => {
                let count = self.knots.len();
                for i in 0..count / 2 {
                    let cp1 = self.knots[i];
                    let center = cp1.center.mirrored();
                    let cp2 = &mut self.knots[count - i - 1];
                    cp2.center = center;
                    if let Some(l) = cp1.left {
                        cp2.right = Some(center.minus(l.minus(cp1.center)));
                    }
                    if let Some(r) = cp1.right {
                        cp2.left = Some(center.minus(r.minus(cp1.center)));
                    }
                }
                if count % 2 == 1 {
                    let mid = &mut self.knots[count / 2];
                    mid.center = P::new(0.0, 0.0);
                    let none = || {
                        SlotError::new("AttributeError", "'NoneType' object has no attribute 'x'")
                    };
                    let right = mid.right.ok_or_else(none)?;
                    let left = mid.left.as_mut().ok_or_else(none)?;
                    left.x = right.x.negated();
                    left.y = right.y.negated();
                } else {
                    self.knots.insert(
                        count / 2,
                        Knot {
                            center: P::int_zero(),
                            left: Some(P {
                                x: Num::f(-0.05),
                                y: Num::zero_int(),
                            }),
                            right: Some(P {
                                x: Num::f(0.05),
                                y: Num::zero_int(),
                            }),
                        },
                    );
                }
                Ok(())
            }
        }
    }

    /// `curve(x)`.
    pub fn eval(&self, x: f64) -> Result<f64, SlotError> {
        match self.kind {
            Kind::PiecewiseLinear => {
                if self.points.is_empty() {
                    return Err(SlotError::index());
                }
                Ok(PiecewiseLinear::from_sorted(&self.xy()).eval(x))
            }
            Kind::CubicSpline => {
                if self.points.len() < 2 {
                    return Err(SlotError::index());
                }
                Ok(CubicSpline::from_sorted(&self.xy()).eval(x))
            }
            Kind::CubicBezierSpline => {
                let fitted = self.fitted.as_ref().ok_or_else(SlotError::index)?;
                let centers: Vec<f64> = self.knots.iter().map(|k| k.center.x.v).collect();
                fitted.eval_with_centers(&centers, x).map_err(|e| match e {
                    BezierEvalError::IndexOutOfRange => SlotError::index(),
                    BezierEvalError::ZeroDivision => SlotError::zero_division(),
                })
            }
        }
    }

    fn xy(&self) -> Vec<(f64, f64)> {
        self.points.iter().map(|p| p.xy()).collect()
    }

    /// `_curve_points`: every point's place (a Bezier knot's centre), sorted by x.
    pub fn centers_sorted(&self) -> Vec<(f64, f64)> {
        let mut found: Vec<(f64, f64)> = match self.kind {
            Kind::CubicBezierSpline => self.knots.iter().map(|k| k.center.xy()).collect(),
            _ => self.xy(),
        };
        // Python sorts the (x, y) tuples; only the x order matters to the callers, and NaN
        // lands where CPython's sort puts it (`<` is false both ways).
        py_sort(&mut found, |p| p.0);
        found
    }

    /// `_curve_ys`: every point with a y to scale, in the fixed order.
    pub fn ys_mut(&mut self) -> Vec<&mut Num> {
        let mut found = Vec::new();
        match self.kind {
            Kind::CubicBezierSpline => {
                for k in &mut self.knots {
                    found.push(&mut k.center.y);
                    if let Some(l) = &mut k.left {
                        found.push(&mut l.y);
                    }
                    if let Some(r) = &mut k.right {
                        found.push(&mut r.y);
                    }
                }
            }
            _ => {
                for p in &mut self.points {
                    found.push(&mut p.y);
                }
            }
        }
        found
    }
}

fn to_math(knots: &[Knot]) -> Option<Vec<BezierPoint>> {
    // The Bezier maths needs a right handle on every knot but the last and a left handle
    // on every knot but the first; `from_controls` checks that, so no check here.
    Some(
        knots
            .iter()
            .map(|k| BezierPoint {
                center: k.center.xy(),
                handle_left: k.left.map(P::xy),
                handle_right: k.right.map(P::xy),
            })
            .collect(),
    )
}

/// `bezier_through(points, slopes)`: a smooth Bezier through `points` (sorted by x, at
/// least two). `slopes` None: estimated.
pub fn bezier_through(points: &[(f64, f64)], slopes: Option<&[f64]>) -> Result<Curve, SlotError> {
    let mut pts = points.to_vec();
    py_sort(&mut pts, |p| p.0);
    if pts.len() < 2 {
        return Err(SlotError::new(
            "ValueError",
            "bezier_through needs at least 2 points",
        ));
    }
    let slopes: Vec<f64> = match slopes {
        None => estimated_slopes(&pts),
        Some(s) if s.len() != pts.len() => {
            return Err(SlotError::new(
                "ValueError",
                "bezier_through needs one slope per point",
            ))
        }
        Some(s) => s.to_vec(),
    };
    let mut flat: Vec<(f64, f64)> = Vec::new();
    let last = pts.len() - 1;
    for (i, &(x, y)) in pts.iter().enumerate() {
        let m = slopes[i];
        if i > 0 {
            let gap = (x - pts[i - 1].0) / 3.0;
            flat.push((x - gap, y - m * gap));
        }
        flat.push((x, y));
        if i < last {
            let gap = (pts[i + 1].0 - x) / 3.0;
            flat.push((x + gap, y + m * gap));
        }
    }
    Curve::new(Kind::CubicBezierSpline, &flat)
}

fn estimated_slopes(pts: &[(f64, f64)]) -> Vec<f64> {
    let n = pts.len();
    let mut secants = Vec::new();
    for w in pts.windows(2) {
        let dx = w[1].0 - w[0].0;
        secants.push(if dx > 0.0 {
            (w[1].1 - w[0].1) / dx
        } else {
            0.0
        });
    }
    let mut slopes = vec![0.0; n];
    slopes[0] = secants[0];
    slopes[n - 1] = secants[secants.len() - 1];
    for i in 1..n - 1 {
        let dx = pts[i + 1].0 - pts[i - 1].0;
        slopes[i] = if dx > 0.0 {
            (pts[i + 1].1 - pts[i - 1].1) / dx
        } else {
            0.0
        };
        if secants[i - 1] * secants[i] <= 0.0 {
            slopes[i] = 0.0;
        }
    }
    for (i, &d) in secants.iter().enumerate() {
        if d == 0.0 {
            slopes[i] = 0.0;
            slopes[i + 1] = 0.0;
            continue;
        }
        let a = slopes[i] / d;
        let b = slopes[i + 1] / d;
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            slopes[i] = t * a * d;
            slopes[i + 1] = t * b * d;
        }
    }
    slopes
}

/// The gentle S of `_DEFAULT_S_POINTS`.
const DEFAULT_S: [(f64, f64); 5] = [
    (-1.0, -1.0),
    (-0.5, -0.3125),
    (0.0, 0.0),
    (0.5, 0.3125),
    (1.0, 1.0),
];

/// `default_curve(type)`: the type's default shape (the caller keeps Symmetric).
pub fn default_curve(kind: Kind) -> Result<Curve, SlotError> {
    match kind {
        Kind::CubicBezierSpline => bezier_through(
            &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
            Some(&[2.0, 0.5, 2.0]),
        ),
        _ => Curve::new(kind, &DEFAULT_S),
    }
}
