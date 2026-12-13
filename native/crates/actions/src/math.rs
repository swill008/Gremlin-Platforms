// SPDX-License-Identifier: GPL-3.0-only

//! The pure axis math of the actions: Response Curve (deadzone, Piecewise Linear, Cubic
//! Spline and Cubic Bezier Spline), Axis Sensitivity, Dual Axis Deadzone, Merge Axis and Split Axis.
//! Python's `min`/`max`/`clamp` NaN behaviour is kept, so results match the Python code.

/// Python's `min(a, b)`: `b` only when `b < a` (the one owner).
pub fn py_min(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}

/// Python's `max(a, b)`: `b` only when `b > a` (the one owner).
pub fn py_max(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// `gremlin.util.clamp`: swaps the limits if reversed; NaN passes through.
pub fn clamp(value: f64, min_val: f64, max_val: f64) -> f64 {
    let (lo, hi) = if min_val > max_val {
        (max_val, min_val)
    } else {
        (min_val, max_val)
    };
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

/// `gremlin.axis_shaping.deadzone`: low, low-center, high-center and high limits.
pub fn deadzone(value: f64, low: f64, low_center: f64, high_center: f64, high: f64) -> f64 {
    if value >= 0.0 {
        py_min(
            1.0,
            py_max(
                0.0,
                (value - high_center) / py_max(0.01, (high - high_center).abs()),
            ),
        )
    } else {
        py_max(
            -1.0,
            py_min(
                0.0,
                (value - low_center) / py_max(0.01, (low - low_center).abs()),
            ),
        )
    }
}

/// A Response Curve's curve (`gremlin/spline.py`).
#[derive(Debug, Clone)]
pub enum Curve {
    PiecewiseLinear(PiecewiseLinear),
    CubicSpline(CubicSpline),
    CubicBezierSpline(CubicBezierSpline),
}

impl Curve {
    /// The curve of the profile's `curve-type` through `points` (the profile's point list
    /// in file order), made symmetric when `symmetric` (`AbstractCurve.is_symmetric`
    /// setter). Errors where Python's load raises, and for a curve with too few points
    /// to ever evaluate (Python raises at the first value).
    pub fn from_profile(
        kind: &str,
        points: &[(f64, f64)],
        symmetric: bool,
    ) -> Result<Self, String> {
        match kind {
            "PiecewiseLinear" | "CubicSpline" => {
                let mut pts = sorted_points(points);
                if pts.len() < 2 {
                    return Err(format!("{kind}: needs at least two points"));
                }
                if symmetric {
                    enforce_symmetry(&mut pts);
                }
                Ok(if kind == "CubicSpline" {
                    Curve::CubicSpline(CubicSpline::new(&pts))
                } else {
                    Curve::PiecewiseLinear(PiecewiseLinear::new(&pts))
                })
            }
            "CubicBezierSpline" => {
                CubicBezierSpline::new(points, symmetric).map(Curve::CubicBezierSpline)
            }
            other => Err(format!("unknown curve type '{other}'")),
        }
    }

    /// The curve's value at `x`; NaN where Python raises (Bezier division by zero).
    pub fn eval(&self, x: f64) -> f64 {
        self.try_eval(x).unwrap_or(f64::NAN)
    }

    /// The curve's value at `x`; `None` where Python raises ZeroDivisionError.
    pub fn try_eval(&self, x: f64) -> Option<f64> {
        match self {
            Curve::PiecewiseLinear(c) => Some(c.eval(x)),
            Curve::CubicSpline(c) => Some(c.eval(x)),
            Curve::CubicBezierSpline(c) => c.eval(x),
        }
    }
}

/// `_enforce_symmetry` of Piecewise Linear and Cubic Spline: the points are mirrored
/// around the centre and a (0, 0) point is the middle one.
fn enforce_symmetry(points: &mut Vec<(f64, f64)>) {
    let count = points.len();
    for i in 0..count / 2 {
        let p1 = points[i];
        points[count - 1 - i] = (-p1.0, -p1.1);
    }
    if count % 2 == 1 {
        points[count / 2] = (0.0, 0.0);
    } else {
        points.insert(count / 2, (0.0, 0.0));
    }
}

fn sorted_points(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    sorted
}

fn curve_x(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        clamp(x, -1.0, 1.0)
    }
}

/// The straight-line curve through its control points.
#[derive(Debug, Clone)]
pub struct PiecewiseLinear {
    points: Vec<(f64, f64)>,
}

impl PiecewiseLinear {
    /// A curve through `points` (sorted by x); at least two are needed.
    pub fn new(points: &[(f64, f64)]) -> Self {
        Self {
            points: sorted_points(points),
        }
    }

    /// A curve through `points` kept in the order given (an editor's list, which Python
    /// sorts with its own stable sort: -0.0 and NaN would sort differently here).
    pub fn from_sorted(points: &[(f64, f64)]) -> Self {
        Self {
            points: points.to_vec(),
        }
    }

    /// The interpolated value at `x`.
    pub fn eval(&self, x: f64) -> f64 {
        let x = curve_x(x);
        let first = self.points[0];
        let last = self.points[self.points.len() - 1];
        if x <= first.0 {
            return first.1;
        }
        if x >= last.0 {
            return last.1;
        }
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.0 <= x && x < b.0 {
                return a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
            }
        }
        last.1
    }
}

const MIN_SEGMENT_WIDTH: f64 = 1e-9;

/// The natural cubic spline through its control points.
#[derive(Debug, Clone)]
pub struct CubicSpline {
    points: Vec<(f64, f64)>,
    z: Vec<f64>,
}

impl CubicSpline {
    /// A spline through `points` (sorted by x); at least two are needed.
    pub fn new(points: &[(f64, f64)]) -> Self {
        Self::from_sorted(&sorted_points(points))
    }

    /// A spline through `points` kept in the order given (see `PiecewiseLinear::from_sorted`).
    pub fn from_sorted(points: &[(f64, f64)]) -> Self {
        let points = points.to_vec();
        let mut z = vec![0.0; points.len()];
        let n = points.len() - 1;
        if n >= 2 {
            let mut h = vec![0.0; n];
            let mut b = vec![0.0; n];
            let mut u = vec![0.0; n];
            let mut v = vec![0.0; n];
            for i in 0..n {
                h[i] = py_max(points[i + 1].0 - points[i].0, MIN_SEGMENT_WIDTH);
                b[i] = (points[i + 1].1 - points[i].1) / h[i];
            }
            u[1] = 2.0 * (h[0] + h[1]);
            v[1] = 6.0 * (b[1] - b[0]);
            for i in 2..n {
                let prev = py_max(u[i - 1], MIN_SEGMENT_WIDTH);
                u[i] = 2.0 * (h[i] + h[i - 1]) - (h[i - 1] * h[i - 1]) / prev;
                v[i] = 6.0 * (b[i] - b[i - 1]) - (h[i - 1] * v[i - 1]) / prev;
            }
            z[n] = 0.0;
            for i in (1..n).rev() {
                z[i] = (v[i] - h[i] * z[i + 1]) / py_max(u[i], MIN_SEGMENT_WIDTH);
            }
            z[0] = 0.0;
        }
        Self { points, z }
    }

    /// The spline's value at `x`, clamped to -1..1.
    pub fn eval(&self, x: f64) -> f64 {
        let x = curve_x(x);
        let n = self.points.len();
        let mut i = 0;
        for k in 0..n - 1 {
            i = k;
            if self.points[k].0 <= x && x <= self.points[k + 1].0 {
                break;
            }
        }
        let (p0, p1) = (self.points[i], self.points[i + 1]);
        let h = py_max(p1.0 - p0.0, MIN_SEGMENT_WIDTH);
        let tmp = (self.z[i] / 2.0) + (x - p0.0) * (self.z[i + 1] - self.z[i]) / (6.0 * h);
        let tmp =
            -(h / 6.0) * (self.z[i + 1] + 2.0 * self.z[i]) + (p1.1 - p0.1) / h + (x - p0.0) * tmp;
        clamp(p0.1 + (x - p0.0) * tmp, -1.0, 1.0)
    }
}

/// Why a stale Bezier lookup could not be read (`CubicBezierSpline::eval_with_centers`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BezierEvalError {
    /// A list index out of range.
    IndexOutOfRange,
    /// ZeroDivisionError.
    ZeroDivision,
}

/// One Cubic Bezier Spline knot with its handles (`CubicBezierSpline.ControlPoint`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierPoint {
    pub center: (f64, f64),
    pub handle_left: Option<(f64, f64)>,
    pub handle_right: Option<(f64, f64)>,
}

/// The cubic Bezier spline through its knots (`gremlin/spline.py` `CubicBezierSpline`),
/// read as the profile stores it: left handle, knot, right handle for each knot.
#[derive(Debug, Clone)]
pub struct CubicBezierSpline {
    controls: Vec<BezierPoint>,
    /// Per segment, 101 points of the curve (t = 0, 0.01 .. 1).
    lookup: Vec<Vec<(f64, f64)>>,
}

fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

fn bezier_at(p: &[(f64, f64); 4], t: f64) -> (f64, f64) {
    let t2 = t.powf(2.0);
    let t3 = t.powf(3.0);
    let mt = 1.0 - t;
    let mt2 = mt.powf(2.0);
    let mt3 = mt.powf(3.0);
    (
        p[0].0 * mt3 + 3.0 * p[1].0 * mt2 * t + 3.0 * p[2].0 * mt * t2 + p[3].0 * t3,
        p[0].1 * mt3 + 3.0 * p[1].1 * mt2 * t + 3.0 * p[2].1 * mt * t2 + p[3].1 * t3,
    )
}

impl CubicBezierSpline {
    /// From the flat point list (`_process_points`), fitted, then made symmetric when asked.
    pub fn new(flat: &[(f64, f64)], symmetric: bool) -> Result<Self, String> {
        if flat.len() < 2 {
            return Err("Cubic Bezier Spline: needs at least two points".to_owned());
        }
        let mut controls = vec![BezierPoint {
            center: flat[0],
            handle_left: None,
            handle_right: Some(flat[1]),
        }];
        let mut i = 3;
        while i + 2 < flat.len() {
            controls.push(BezierPoint {
                center: flat[i],
                handle_left: Some(flat[i - 1]),
                handle_right: Some(flat[i + 1]),
            });
            i += 3;
        }
        controls.push(BezierPoint {
            center: flat[flat.len() - 1],
            handle_left: Some(flat[flat.len() - 2]),
            handle_right: None,
        });
        let mut spline = Self {
            controls,
            lookup: Vec::new(),
        };
        spline.fit()?;
        if symmetric {
            spline.enforce_symmetry()?;
            spline.fit()?;
        }
        Ok(spline)
    }

    /// The spline of `controls` already sorted by x (an editor's curve): the lookup built
    /// as `fit` does; an end point inside the curve is the error.
    pub fn from_controls(controls: &[BezierPoint]) -> Result<Self, String> {
        let mut spline = Self {
            controls: Vec::new(),
            lookup: Vec::new(),
        };
        spline.fit_ordered(controls.to_vec())?;
        Ok(spline)
    }

    /// The lookup now held: per segment, its 101 `(x, y)` points (Python `_lookup` without
    /// the `t`).
    pub fn lookup(&self) -> &[Vec<(f64, f64)>] {
        &self.lookup
    }

    /// A lookup Python already built (each segment's 101 `(x, y)` points), as a Python
    /// curve object holds it after a failed `fit` left it behind: for
    /// [`Self::eval_with_centers`] only.
    pub fn from_lookup(lookup: Vec<Vec<(f64, f64)>>) -> Self {
        Self {
            controls: Vec::new(),
            lookup,
        }
    }

    /// `fit`: sorted by x, the lookup built; nothing changes when it fails.
    fn fit(&mut self) -> Result<(), String> {
        let mut ordered = self.controls.clone();
        ordered.sort_by(|a, b| a.center.0.total_cmp(&b.center.0));
        self.fit_ordered(ordered)
    }

    /// The lookup of `ordered` (kept in the order given); nothing changes when it fails.
    fn fit_ordered(&mut self, ordered: Vec<BezierPoint>) -> Result<(), String> {
        let mut lookup = Vec::new();
        for pair in ordered.windows(2) {
            let (Some(right), Some(left)) = (pair[0].handle_right, pair[1].handle_left) else {
                return Err("Cubic Bezier Spline: an end point is inside the curve".to_owned());
            };
            let points = [pair[0].center, right, left, pair[1].center];
            lookup.push(
                (0..=100)
                    .map(|i| bezier_at(&points, f64::from(i) * 0.01))
                    .collect(),
            );
        }
        self.controls = ordered;
        self.lookup = lookup;
        Ok(())
    }

    fn enforce_symmetry(&mut self) -> Result<(), String> {
        let count = self.controls.len();
        for i in 0..count / 2 {
            let cp1 = self.controls[i];
            let center = (-cp1.center.0, -cp1.center.1);
            let cp2 = &mut self.controls[count - 1 - i];
            cp2.center = center;
            if let Some(left) = cp1.handle_left {
                cp2.handle_right = Some(sub(center, sub(left, cp1.center)));
            }
            if let Some(right) = cp1.handle_right {
                cp2.handle_left = Some(sub(center, sub(right, cp1.center)));
            }
        }
        if count % 2 == 1 {
            let mid = &mut self.controls[count / 2];
            let (Some(_), Some(right)) = (mid.handle_left, mid.handle_right) else {
                return Err("Cubic Bezier Spline: the middle point has no handles".to_owned());
            };
            mid.center = (0.0, 0.0);
            mid.handle_left = Some((-right.0, -right.1));
        } else {
            self.controls.insert(
                count / 2,
                BezierPoint {
                    center: (0.0, 0.0),
                    handle_left: Some((-0.05, 0.0)),
                    handle_right: Some((0.05, 0.0)),
                },
            );
        }
        Ok(())
    }

    /// `__call__` as Python runs it when the control points are not the ones the lookup was
    /// built from (a failed `fit` leaves the lookup behind): the segment is found among
    /// `centers` (the current control points' x, in list order) and read from this lookup.
    /// Python's list indexing: a segment past the lookup is an IndexError.
    pub fn eval_with_centers(&self, centers: &[f64], x: f64) -> Result<f64, BezierEvalError> {
        let x = curve_x(x);
        let (Some(first), Some(last)) = (centers.first(), centers.last()) else {
            return Err(BezierEvalError::IndexOutOfRange);
        };
        let lookup_len = self.lookup.len() as i64;
        let index: i64 = if *first > x {
            0
        } else if *last < x {
            lookup_len - 1
        } else {
            let mut index = 0;
            for pair in centers.windows(2) {
                if pair[0] <= x && x <= pair[1] {
                    break;
                }
                index += 1;
            }
            index
        };
        let index = if index < 0 { index + lookup_len } else { index };
        let Some(segment) = usize::try_from(index).ok().and_then(|i| self.lookup.get(i)) else {
            return Err(BezierEvalError::IndexOutOfRange);
        };
        let (mut lo, mut hi) = (0, segment.len() - 1);
        while hi - lo != 1 {
            let center = lo + (hi - lo) / 2;
            if segment[center].0 < x {
                lo = center;
            } else {
                hi = center;
            }
        }
        let (low, high) = (segment[lo], segment[hi]);
        let dx = high.0 - low.0;
        if dx == 0.0 {
            return Err(BezierEvalError::ZeroDivision);
        }
        Ok(clamp(
            low.1 + (x - low.0) * ((high.1 - low.1) / dx),
            -1.0,
            1.0,
        ))
    }

    /// The value at `x`; `None` where Python raises ZeroDivisionError.
    pub fn eval(&self, x: f64) -> Option<f64> {
        let x = curve_x(x);
        let last = self.lookup.len() - 1;
        let index = if self.controls[0].center.0 > x {
            0
        } else if self.controls[self.controls.len() - 1].center.0 < x {
            last
        } else {
            let mut index = 0;
            for pair in self.controls.windows(2) {
                if pair[0].center.0 <= x && x <= pair[1].center.0 {
                    break;
                }
                index += 1;
            }
            index.min(last)
        };
        let segment = &self.lookup[index];
        let (mut lo, mut hi) = (0, segment.len() - 1);
        while hi - lo != 1 {
            let center = lo + (hi - lo) / 2;
            if segment[center].0 < x {
                lo = center;
            } else {
                hi = center;
            }
        }
        let (low, high) = (segment[lo], segment[hi]);
        let dx = high.0 - low.0;
        if dx == 0.0 {
            return None;
        }
        Some(clamp(
            low.1 + (x - low.0) * ((high.1 - low.1) / dx),
            -1.0,
            1.0,
        ))
    }
}

/// Response Curve with Python's ZeroDivisionError as `None`.
pub fn try_response_value(deadzone_limits: &[f64; 4], curve: &Curve, value: f64) -> Option<f64> {
    let dz = deadzone(
        value,
        deadzone_limits[0],
        deadzone_limits[1],
        deadzone_limits[2],
        deadzone_limits[3],
    );
    curve.try_eval(dz)
}

/// Response Curve: the deadzone `[low, center-low, center-high, high]`, then the curve.
pub fn response_value(deadzone_limits: &[f64; 4], curve: &Curve, value: f64) -> f64 {
    let dz = deadzone(
        value,
        deadzone_limits[0],
        deadzone_limits[1],
        deadzone_limits[2],
        deadzone_limits[3],
    );
    curve.eval(dz)
}

/// Axis Sensitivity: the allowed curvature range.
pub const CURVATURE_MIN: f64 = -100.0;
/// Axis Sensitivity: the largest curvature.
pub const CURVATURE_MAX: f64 = 100.0;
/// Axis Sensitivity: the smallest output range (%).
pub const OUTPUT_MIN: f64 = 10.0;
/// Axis Sensitivity: the largest output range (%).
pub const OUTPUT_MAX: f64 = 100.0;

/// Curvature set to the nearest allowed whole number; NaN is 0.
pub fn clamp_curvature(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    py_min(CURVATURE_MAX, py_max(CURVATURE_MIN, value)).round_ties_even() as i64
}

/// Output range (%) set to the nearest allowed whole number; NaN is 100.
pub fn clamp_output_range(value: f64) -> i64 {
    if value.is_nan() {
        return OUTPUT_MAX as i64;
    }
    py_min(OUTPUT_MAX, py_max(OUTPUT_MIN, value)).round_ties_even() as i64
}

fn cubic(t: f64, k: f64) -> f64 {
    // `powf`, not `powi`: Python's `t**3` calls C `pow`; `powi(3)` is t*t*t, which can differ in
    // the last bit (and a slope taken from two nearby values magnifies that).
    #[allow(clippy::suboptimal_flops)] // matches Python's float order bit for bit
    {
        (1.0 - k) * t + k * t.powf(3.0)
    }
}

fn cubic_inverse(y: f64, k: f64) -> f64 {
    if k <= 0.0 || y == 0.0 {
        return y;
    }
    if k >= 1.0 {
        return y.abs().powf(1.0 / 3.0).copysign(y);
    }
    let p = (1.0 - k) / k;
    let q = -y / k;
    let r = (p / 3.0).sqrt();
    let mut t = -2.0 * r * ((1.5 * q / (p * r)).asinh() / 3.0).sinh();
    let slope = (1.0 - k) + 3.0 * k * t * t;
    if slope > 0.0 {
        t -= (cubic(t, k) - y) / slope;
    }
    py_min(1.0, py_max(-1.0, t))
}

/// Axis Sensitivity's Shape around setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityShape {
    Center,
    OneEnd,
}

/// Axis Sensitivity's Gentle at setting (One end shape only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GentleEnd {
    Start,
    End,
}

/// Axis Sensitivity: the value after Curvature and Output range (limits applied here).
pub fn sensitivity(
    value: f64,
    curvature: f64,
    output_range: f64,
    shape: SensitivityShape,
    gentle_end: GentleEnd,
) -> f64 {
    let value = if value.is_nan() { 0.0 } else { value };
    let x = py_min(1.0, py_max(-1.0, value));
    let c = clamp_curvature(curvature);
    let k = c.abs() as f64 / 100.0;
    let s = clamp_output_range(output_range) as f64 / 100.0;
    let f = |t: f64| {
        if c >= 0 {
            cubic(t, k)
        } else {
            cubic_inverse(t, k)
        }
    };
    let result = match (shape, gentle_end) {
        (SensitivityShape::OneEnd, GentleEnd::End) => 1.0 - 2.0 * s * f((1.0 - x) / 2.0),
        (SensitivityShape::OneEnd, GentleEnd::Start) => -1.0 + 2.0 * s * f((x + 1.0) / 2.0),
        (SensitivityShape::Center, _) => s * f(x),
    };
    py_min(1.0, py_max(-1.0, result))
}

/// Dual Axis Deadzone: both axes after the inner circle and the outer square.
/// `None` when the limits meet (Python's ZeroDivisionError): no output.
pub fn dual_axis_deadzone(x: f64, y: f64, inner: f64, outer: f64) -> Option<(f64, f64)> {
    let alpha = y.atan2(x);
    let lower_x = (alpha.cos() * inner).abs();
    let lower_y = (alpha.sin() * inner).abs();
    let (dx, dy) = (outer - lower_x, outer - lower_y);
    if dx == 0.0 || dy == 0.0 {
        return None;
    }
    let px = py_max(0.0, py_min(1.0, (x.abs() - lower_x) / dx));
    let py = py_max(0.0, py_min(1.0, (y.abs() - lower_y) / dy));
    Some((px.copysign(x), py.copysign(y)))
}

/// Merge Axis operations (stored names in `from_stored`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeOperation {
    Average,
    Minimum,
    Maximum,
    Sum,
    Bidirectional,
    ClosestToCenter,
    MaximumDeflection,
}

impl MergeOperation {
    /// The operation a profile's stored name (lower case) means.
    pub fn from_stored(name: &str) -> Option<Self> {
        Some(match name.to_lowercase().as_str() {
            "average" => Self::Average,
            "minimum" => Self::Minimum,
            "maximum" => Self::Maximum,
            "sum" => Self::Sum,
            "bidirectional" => Self::Bidirectional,
            "closest-to-center" => Self::ClosestToCenter,
            "maximum-deflection" => Self::MaximumDeflection,
            _ => return None,
        })
    }

    /// The merged value of the two axes.
    pub fn apply(self, v1: f64, v2: f64) -> f64 {
        match self {
            Self::Average => (v2 + v1) / 2.0,
            Self::Minimum => py_min(v1, v2),
            Self::Maximum => py_max(v1, v2),
            Self::Sum => clamp(v1 + v2, -1.0, 1.0),
            Self::Bidirectional => (v2 - v1) / 2.0,
            Self::ClosestToCenter => {
                if v1.abs() < v2.abs() {
                    v1
                } else {
                    v2
                }
            }
            Self::MaximumDeflection => {
                if v1.abs() > v2.abs() {
                    v1
                } else {
                    v2
                }
            }
        }
    }
}

/// The half of a Split Axis an input is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitSide {
    Lower,
    Upper,
}

/// `gremlin.util.linear_axis_value_interpolation`.
pub fn linear_axis_value_interpolation(value: f64, min_value: f64, max_value: f64) -> f64 {
    let value = clamp(value, min_value, max_value);
    if max_value <= min_value {
        return -1.0;
    }
    (value - min_value) / (max_value - min_value) * 2.0 - 1.0
}

/// Split Axis: the half the input is in and that half's value (stretched to a full axis).
pub fn split_axis(value: f64, split_value: f64) -> (SplitSide, f64) {
    if value < split_value {
        (
            SplitSide::Lower,
            -linear_axis_value_interpolation(value, -1.0, split_value),
        )
    } else {
        (
            SplitSide::Upper,
            linear_axis_value_interpolation(value, split_value, 1.0),
        )
    }
}

/// Split Axis: the half that gets a rest value (-1) when the input crosses the split.
pub fn split_axis_left_side(previous: Option<SplitSide>, now: SplitSide) -> Option<SplitSide> {
    previous.filter(|p| *p != now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const TOL: f64 = 1e-12;

    fn golden() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../test/golden_files/axis_math.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).expect("axis_math.json"))
            .expect("valid JSON")
    }

    fn num(v: &Value) -> f64 {
        v.as_f64().expect("number")
    }

    fn close(got: f64, want: f64, what: &str) {
        assert!((got - want).abs() <= TOL, "{what}: got {got}, want {want}");
    }

    fn points(v: &Value) -> Vec<(f64, f64)> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|p| (num(&p[0]), num(&p[1])))
            .collect()
    }

    fn make_curve(kind: &str, pts: &[(f64, f64)]) -> Curve {
        match kind {
            "PiecewiseLinear" => Curve::PiecewiseLinear(PiecewiseLinear::new(pts)),
            "CubicSpline" => Curve::CubicSpline(CubicSpline::new(pts)),
            other => panic!("curve kind {other}"),
        }
    }

    fn eval_all(curve: &Curve, cases: &Value, what: &str) {
        for c in cases.as_array().unwrap() {
            close(
                curve.eval(num(&c[0])),
                num(&c[1]),
                &format!("{what} at {}", c[0]),
            );
        }
    }

    #[test]
    fn bezier_curves_match_python() {
        for set in golden()["bezier_curves"].as_array().unwrap() {
            let curve = Curve::from_profile("CubicBezierSpline", &points(&set["points"]), false)
                .expect("bezier");
            eval_all(&curve, &set["cases"], set["name"].as_str().unwrap());
        }
    }

    #[test]
    fn symmetric_curves_match_python() {
        for set in golden()["symmetric_curves"].as_array().unwrap() {
            let curve =
                Curve::from_profile(set["kind"].as_str().unwrap(), &points(&set["points"]), true)
                    .expect("curve");
            eval_all(&curve, &set["cases"], set["name"].as_str().unwrap());
        }
    }

    #[test]
    fn bezier_response_curve_matches_python() {
        let g = golden();
        let beziers = g["bezier_curves"].as_array().unwrap();
        for set in g["bezier_response_curve"].as_array().unwrap() {
            let src = beziers
                .iter()
                .find(|c| c["name"] == set["curve"])
                .expect("named curve");
            let curve = Curve::from_profile("CubicBezierSpline", &points(&src["points"]), false)
                .expect("bezier");
            let dz: Vec<f64> = set["deadzone"]
                .as_array()
                .unwrap()
                .iter()
                .map(num)
                .collect();
            let limits = [dz[0], dz[1], dz[2], dz[3]];
            for c in set["cases"].as_array().unwrap() {
                close(
                    response_value(&limits, &curve, num(&c[0])),
                    num(&c[1]),
                    &format!("{} {dz:?} at {}", set["curve"], c[0]),
                );
            }
        }
    }

    #[test]
    fn a_bezier_with_a_missing_handle_fails_to_build() {
        // Three knots whose middle one is an end point (no handles): Python raises.
        let flat = [(-1.0, -1.0), (-0.5, -1.0), (0.0, 0.0), (1.0, 1.0)];
        assert!(Curve::from_profile("CubicBezierSpline", &flat[..1], false).is_err());
        assert!(Curve::from_profile("Nope", &flat, false).is_err());
        assert!(Curve::from_profile("PiecewiseLinear", &flat[..1], false).is_err());
    }

    #[test]
    fn deadzone_matches_python() {
        for set in golden()["deadzone"].as_array().unwrap() {
            let l: Vec<f64> = set["limits"].as_array().unwrap().iter().map(num).collect();
            for c in set["cases"].as_array().unwrap() {
                let got = deadzone(num(&c[0]), l[0], l[1], l[2], l[3]);
                close(got, num(&c[1]), &format!("deadzone {l:?} at {}", c[0]));
            }
        }
    }

    #[test]
    fn curves_match_python() {
        for set in golden()["curves"].as_array().unwrap() {
            let curve = make_curve(set["kind"].as_str().unwrap(), &points(&set["points"]));
            for c in set["cases"].as_array().unwrap() {
                close(
                    curve.eval(num(&c[0])),
                    num(&c[1]),
                    &format!("{} at {}", set["name"], c[0]),
                );
            }
        }
    }

    #[test]
    fn response_curve_matches_python() {
        let g = golden();
        let curves = g["curves"].as_array().unwrap();
        for set in g["response_curve"].as_array().unwrap() {
            let src = curves
                .iter()
                .find(|c| c["name"] == set["curve"])
                .expect("named curve");
            let curve = make_curve(src["kind"].as_str().unwrap(), &points(&src["points"]));
            let dz: Vec<f64> = set["deadzone"]
                .as_array()
                .unwrap()
                .iter()
                .map(num)
                .collect();
            let limits = [dz[0], dz[1], dz[2], dz[3]];
            for c in set["cases"].as_array().unwrap() {
                close(
                    response_value(&limits, &curve, num(&c[0])),
                    num(&c[1]),
                    &format!("{} {dz:?} at {}", set["curve"], c[0]),
                );
            }
        }
    }

    #[test]
    fn sensitivity_matches_python() {
        let g = golden();
        for c in g["sensitivity"]["cases"].as_array().unwrap() {
            let shape = match c[3].as_str().unwrap() {
                "one-end" => SensitivityShape::OneEnd,
                _ => SensitivityShape::Center,
            };
            let gentle = match c[4].as_str().unwrap() {
                "end" => GentleEnd::End,
                _ => GentleEnd::Start,
            };
            let got = sensitivity(num(&c[0]), num(&c[1]), num(&c[2]), shape, gentle);
            close(got, num(&c[5]), &format!("sensitivity {c}"));
        }
        for c in g["sensitivity"]["clamp_curvature"].as_array().unwrap() {
            assert_eq!(clamp_curvature(num(&c[0])), c[1].as_i64().unwrap(), "{c}");
        }
        for c in g["sensitivity"]["clamp_output_range"].as_array().unwrap() {
            assert_eq!(
                clamp_output_range(num(&c[0])),
                c[1].as_i64().unwrap(),
                "{c}"
            );
        }
    }

    #[test]
    fn sensitivity_nan_is_the_default() {
        assert_eq!(clamp_curvature(f64::NAN), 0);
        assert_eq!(clamp_output_range(f64::NAN), 100);
        let s = sensitivity(
            f64::NAN,
            50.0,
            100.0,
            SensitivityShape::Center,
            GentleEnd::Start,
        );
        assert_eq!(s, 0.0);
    }

    #[test]
    fn dual_axis_deadzone_matches_python() {
        for c in golden()["dual_axis_deadzone"].as_array().unwrap() {
            let got = dual_axis_deadzone(num(&c[0]), num(&c[1]), num(&c[2]), num(&c[3]));
            match (&c[4], got) {
                (Value::Null, None) => {}
                (want, Some((px, py))) => {
                    close(px, num(&want[0]), &format!("dual x {c}"));
                    close(py, num(&want[1]), &format!("dual y {c}"));
                }
                (want, got) => panic!("dual {c}: got {got:?}, want {want}"),
            }
        }
    }

    #[test]
    fn merge_axis_matches_python() {
        for set in golden()["merge_axis"].as_array().unwrap() {
            let name = set["operation"].as_str().unwrap();
            let op = MergeOperation::from_stored(name).expect("operation");
            for c in set["cases"].as_array().unwrap() {
                // Exact: the operations are single IEEE operations.
                assert_eq!(op.apply(num(&c[0]), num(&c[1])), num(&c[2]), "{name} {c}");
            }
        }
        assert_eq!(MergeOperation::from_stored("nope"), None);
    }

    #[test]
    fn split_axis_matches_python() {
        for set in golden()["split_axis"].as_array().unwrap() {
            let split = num(&set["split"]);
            for c in set["cases"].as_array().unwrap() {
                let (side, half) = split_axis(num(&c[0]), split);
                let want = if c[1] == "lower" {
                    SplitSide::Lower
                } else {
                    SplitSide::Upper
                };
                assert_eq!(side, want, "split {split} {c}");
                close(half, num(&c[2]), &format!("split {split} {c}"));
            }
        }
    }

    #[test]
    fn crossing_the_split_rests_the_half_being_left() {
        use SplitSide::{Lower, Upper};
        assert_eq!(split_axis_left_side(None, Lower), None);
        assert_eq!(split_axis_left_side(Some(Lower), Lower), None);
        assert_eq!(split_axis_left_side(Some(Lower), Upper), Some(Lower));
    }
}

#[cfg(test)]
mod parity_tests;
