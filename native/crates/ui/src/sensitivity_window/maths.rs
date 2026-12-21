// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the sampled curve, percent, Stick at and the Basic to
//! Bezier maths.

use super::*;

/// `_samples`: the curve at 101 points, x from -1 to 1.
pub fn samples(value: &dyn Fn(f64) -> Result<f64, PyError>) -> Result<Vec<f64>, PyError> {
    let last = (GRAPH_SAMPLES - 1) as f64;
    (0..GRAPH_SAMPLES)
        .map(|i| value(-1.0 + 2.0 * (i as f64) / last))
        .collect()
}

/// `_percent`: rounded half away from zero (12.5 -> 13). `int(nan)` is Python's
/// `ValueError`, `int(inf)` its `OverflowError`.
pub fn percent(value: f64) -> Result<i64, PyError> {
    let scaled = (value.abs() * 100.0 + 0.5).floor();
    if scaled.is_nan() {
        return Err(PyError::Value);
    }
    if scaled.is_infinite() {
        return Err(PyError::Overflow);
    }
    Ok(scaled.copysign(value) as i64)
}

/// `_stick_at`: output % at 25/50/75/100 % of the travel, signed from the center
/// (Center) or 0..100 from the rest end (One end).
pub fn stick_at(
    value: &dyn Fn(f64) -> Result<f64, PyError>,
    shape: SensitivityShape,
) -> Result<Vec<i64>, PyError> {
    let one_end = shape == SensitivityShape::OneEnd;
    STICK_AT
        .iter()
        .map(|part| {
            let x = if one_end { -1.0 + 2.0 * part } else { *part };
            let y = value(x)?;
            percent(if one_end { (y + 1.0) / 2.0 } else { y })
        })
        .collect()
}

/// `_pick_name`: the Quick pick with these values ("Very gentle"), else "".
pub fn pick_name(values: (i64, i64)) -> String {
    for (name, curvature, output) in QUICK_PICKS {
        if (curvature, output) == values {
            // Python `str.capitalize`: the first character upper-cased, the rest lower-cased.
            let mut chars = name.chars();
            return match chars.next() {
                Some(first) => {
                    pytext::upper(first.encode_utf8(&mut [0; 4])) + &pytext::lower(chars.as_str())
                }
                None => String::new(),
            };
        }
    }
    String::new()
}

/// `gremlin.axis_shaping.basic_to_bezier`: points on the Basic curve and its exact slope at
/// each, for the Cubic Bezier Spline a curve gets when it turns Advanced.
pub fn basic_to_bezier(
    shape: SensitivityShape,
    gentle_end: GentleEnd,
    curvature: i64,
    output_range: i64,
) -> (Vec<(f64, f64)>, Vec<f64>) {
    let xs: &[f64] = if curvature < 0 {
        &[-1.0, -0.5, 0.0, 0.5, 1.0]
    } else {
        &[-1.0, 0.0, 1.0]
    };
    let y_at = |x: f64| sensitivity(x, curvature as f64, output_range as f64, shape, gentle_end);
    let step = 1e-4;
    let mut points = Vec::new();
    let mut slopes = Vec::new();
    for &x in xs {
        let lo = py_max(-1.0, x - step);
        let hi = py_min(1.0, x + step);
        let slope = (y_at(hi) - y_at(lo)) / (hi - lo);
        slopes.push(py_min(BEZIER_SLOPE_MAX, py_max(-BEZIER_SLOPE_MAX, slope)));
        points.push((x, y_at(x)));
    }
    (points, slopes)
}

/// `gremlin.spline.bezier_through` with the slopes given: the flat point list (handle, knot,
/// handle for each knot) of a smooth Cubic Bezier Spline through `points`. `None` for fewer
/// than two points or a slope count that does not match (Python raises ValueError).
pub fn bezier_through(points: &[(f64, f64)], slopes: &[f64]) -> Option<Vec<(f64, f64)>> {
    let mut pts = points.to_vec();
    // Python's sort is stable and by x only.
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if pts.len() < 2 || slopes.len() != pts.len() {
        return None;
    }
    let mut flat = Vec::new();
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
    Some(flat)
}
