// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve's own backend calls (`action_plugins/response_curve/model.py`), typed: the
//! action's curve and deadzone for the editor ([`ResponseCurveCalls::state`], Python
//! `rc_state`), the editor's changes back into the action (`write`, `rc_write`), and the
//! live dot's input feed (`connect_feed`, `dispose`). The editor model reaches them through
//! [`RustEditorBackend::curve_editor_state`], `curve_editor_write` and
//! `curve_editor_connect_feed`, which answer a detached editor's handle from `detached.rs`.
//!
//! The data is the action's XML (`deadzone`, `control-points`, `curve-type`, `symmetric`),
//! read as `_from_xml` reads it (the curve built and fitted by `action_editors::curve`, the
//! same rules as `spline.py`) and written as `_to_xml` writes it. What Python knew from
//! object identity is kept here per action and editor:
//! - `state` answers None while the editor has seen what the data holds now; a curve
//!   object replaced by `rc_write(replace)` counts as another object (`new_object`), a
//!   Bezier fit as a new lookup (Python's `is` tests);
//! - the editors' snapshots live in the calls, by handle, and go with `dispose`.
//!
//! Not here: the input feed itself (`CurveWorld`). The detached editor (the Sensitivity
//! window's private copy of the data) is `detached.rs`, over the same `fill` and `curve_state`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use gremlin_core::action_write::{
    all_properties, raw_value, read_bool_or, read_float, read_string,
};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::{Element, Node};
use gremlin_core::py_repr::float_repr;
use gremlin_core::pyfloat::python_float;

use crate::action_editor_host::Handle;
use crate::action_editors::curve::{Curve, Kind, Knot, P};
use crate::action_editors::curve_json::{rc_num, rc_point, rc_point_json};
use crate::action_editors::{Num, SlotError};
use crate::editor_error::EditorError;

use super::fields::set_property;
use super::rest_world::action_of;
use super::{CallCx, Record, RustEditorBackend};

/// What Response Curve needs from outside the profile.
pub trait CurveWorld: Send + Sync {
    /// `connect_feed`: this attached editor's input's axis values from the claimed input
    /// module feed go to the editor's live dot (`rc_live_event`), from the first read until
    /// `disconnect_feed`.
    fn connect_feed(&self, record: &Record);
    /// The editor is let go (`dispose`): its feed ends.
    fn disconnect_feed(&self, handle: Handle);
}

/// The curve and deadzone for the editor (`rc_state`), when they are not what it last saw.
#[derive(Debug, Clone, PartialEq)]
pub struct RcState {
    /// The curve as the editor reads it ([`curve_state`] with the lookup).
    pub curve: Value,
    pub deadzone: [f64; 4],
    /// Another curve object than the one the editor last saw (Python's `is` test).
    pub new_object: bool,
    /// The editor is a detached one (the Sensitivity window's private data).
    pub detached: bool,
}

/// What the editor last saw of one action's curve.
struct Snap {
    curve: Value,
    deadzone: [f64; 4],
    object: u64,
    lookup: u64,
}

#[derive(Default)]
struct Seen {
    snaps: HashMap<Handle, Snap>,
    /// Per action: how many times a new curve object and a new lookup were put in.
    objects: HashMap<String, (u64, u64)>,
    /// The editors whose input feed is connected.
    feeds: std::collections::HashSet<Handle>,
    /// Per action object (profile, action id, object generation): the curve the last write
    /// put in, which keeps the int `0`s Python's data kept (a file holds them as text only).
    written: HashMap<(u64, String, u64), Curve>,
}

/// Response Curve's calls.
pub struct ResponseCurveCalls {
    world: Arc<dyn CurveWorld>,
    seen: Mutex<Seen>,
}

/// Registers Response Curve's calls (Python `register_tag`).
pub fn register(backend: &RustEditorBackend, world: Arc<dyn CurveWorld>) {
    backend.set_family(Arc::new(ResponseCurveCalls {
        world,
        seen: Mutex::new(Seen::default()),
    }));
}

impl RustEditorBackend {
    /// Response Curve's calls ([`register`]).
    pub fn response_curve(&self) -> Result<Arc<ResponseCurveCalls>, EditorError> {
        self.family()
    }

    /// `rc_state` of the editor `handle`, attached or detached: None while the editor has
    /// seen what the data holds now, and for an editor whose binding is gone.
    pub fn curve_editor_state(&self, handle: Handle) -> Result<Option<RcState>, EditorError> {
        if let Some(state) = self.detached_rc_state(handle) {
            return Ok(state);
        }
        Ok(self
            .on_editor(handle, |cx| self.response_curve()?.state(cx))?
            .flatten())
    }

    /// `rc_write` of the editor `handle`, attached or detached: `state` (`curve`,
    /// `deadzone`) into the data, the curve a new object when `replace`.
    pub fn curve_editor_write(
        &self,
        handle: Handle,
        state: &Value,
        replace: bool,
    ) -> Result<(), EditorError> {
        if let Some(done) = self.detached_rc_write(handle, state, replace) {
            return done;
        }
        self.on_editor(handle, |cx| {
            self.response_curve()?.write(cx, state, replace)
        })
        .map(|_| ())
    }

    /// `rc_connect_feed` of the editor `handle`. The live dot's feed is the attached
    /// editor's: a detached one has none.
    pub fn curve_editor_connect_feed(&self, handle: Handle) -> Result<(), EditorError> {
        if self.is_detached(handle) {
            return Ok(());
        }
        self.on_editor(handle, |cx| self.response_curve()?.connect_feed(cx))
            .map(|_| ())
    }
}

fn slot(e: SlotError) -> EditorError {
    EditorError::from(e)
}

fn unreadable(what: &str) -> EditorError {
    EditorError::ProfileData(what.into())
}

/// The curve classes by their stored name.
fn kind_of_stored(name: &str) -> Option<Kind> {
    match name {
        "PiecewiseLinear" => Some(Kind::PiecewiseLinear),
        "CubicSpline" => Some(Kind::CubicSpline),
        "CubicBezierSpline" => Some(Kind::CubicBezierSpline),
        _ => None,
    }
}

fn stored_name(kind: Kind) -> &'static str {
    match kind {
        Kind::PiecewiseLinear => "PiecewiseLinear",
        Kind::CubicSpline => "CubicSpline",
        Kind::CubicBezierSpline => "CubicBezierSpline",
    }
}

/// `Point2D.from_string`.
fn read_point(property: &Element) -> Option<(f64, f64)> {
    let text = raw_value(Some(property), &["point2d"])??;
    let mut parts = text.split(',');
    let (x, y) = (parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some((python_float(x)?, python_float(y)?))
}

/// `_from_xml`: the curve and the deadzone of the action.
pub(crate) fn read_data(action: &Element) -> Result<(Curve, [f64; 4]), EditorError> {
    read_data_with(action, true)
}

/// The curve and deadzone as the action stores them: the Symmetric flag is taken as it is
/// and the points are not made symmetric (a copy of what is in the profile; the Sensitivity
/// window's Advanced curves).
pub(crate) fn read_data_as_stored(action: &Element) -> Result<(Curve, [f64; 4]), EditorError> {
    read_data_with(action, false)
}

fn read_data_with(action: &Element, mirror: bool) -> Result<(Curve, [f64; 4]), EditorError> {
    let dz = action
        .child("deadzone")
        .ok_or_else(|| unreadable("Missing deadzone node"))?;
    let mut deadzone = [0.0; 4];
    for (slot, name) in deadzone
        .iter_mut()
        .zip(["low", "center-low", "center-high", "high"])
    {
        *slot = read_float(dz, name)
            .ok_or_else(|| unreadable(&format!("Property '{name}' can't be read")))?;
    }
    let holder = action
        .child("control-points")
        .ok_or_else(|| unreadable("Missing control-points node"))?;
    let coords: Vec<(f64, f64)> = all_properties(holder, "point")
        .into_iter()
        .map(|p| read_point(p).ok_or_else(|| unreadable("Property 'point' can't be read")))
        .collect::<Result<_, _>>()?;
    let name = read_string(action, "curve-type")
        .ok_or_else(|| unreadable("Property 'curve-type' can't be read"))?;
    let kind = kind_of_stored(&name).ok_or_else(|| EditorError::NotFound(format!("'{name}'")))?;
    let mut curve = Curve::new(kind, &coords).map_err(slot)?;
    let symmetric = read_bool_or(action, "symmetric", false)
        .ok_or_else(|| unreadable("Property 'symmetric' can't be read"))?;
    if mirror {
        curve.set_symmetric(symmetric).map_err(slot)?;
    } else {
        curve.set_symmetric_flag(symmetric);
    }
    Ok((curve, deadzone))
}

/// `_curve_state`: the curve as the editor reads it.
pub(super) fn curve_state(curve: &Curve, with_lookup: bool) -> Value {
    let mut out = Map::new();
    out.insert("kind".into(), json!(curve.kind.name()));
    out.insert("symmetric".into(), json!(curve.is_symmetric()));
    if curve.kind == Kind::CubicBezierSpline {
        let knots: Vec<Value> = curve
            .knots
            .iter()
            .map(|k| {
                json!([
                    rc_point_json(&k.center),
                    k.left.as_ref().map_or(Value::Null, rc_point_json),
                    k.right.as_ref().map_or(Value::Null, rc_point_json),
                ])
            })
            .collect();
        out.insert("knots".into(), Value::Array(knots));
        if with_lookup {
            if let Some(lookup) = curve.lookup() {
                let segments: Vec<Value> = lookup
                    .iter()
                    .map(|seg| Value::Array(seg.iter().map(|(x, y)| json!([x, y])).collect()))
                    .collect();
                out.insert("lookup".into(), Value::Array(segments));
            }
        }
    } else {
        let points: Vec<Value> = curve.points.iter().map(rc_point_json).collect();
        out.insert("points".into(), Value::Array(points));
    }
    Value::Object(out)
}

/// Every coordinate of the curve in the order `_to_xml` writes them.
fn each_num(curve: &mut Curve, f: &mut impl FnMut(&mut Num)) {
    let mut point = |p: &mut P| {
        f(&mut p.x);
        f(&mut p.y);
    };
    if curve.kind == Kind::CubicBezierSpline {
        for k in &mut curve.knots {
            if let Some(left) = &mut k.left {
                point(left);
            }
            point(&mut k.center);
            if let Some(right) = &mut k.right {
                point(right);
            }
        }
    } else {
        for p in &mut curve.points {
            point(p);
        }
    }
}

fn nums_of(curve: &Curve) -> Vec<Num> {
    let mut copy = curve.clone();
    let mut out = Vec::new();
    each_num(&mut copy, &mut |n| out.push(*n));
    out
}

/// A curve read from the file, given the int `0`s of the curve object Python still held
/// since the last write (`written`), when the file holds the same numbers. Another
/// object (the profile loaded again, the action replaced) or other numbers keep the floats
/// `_from_xml` reads.
fn with_kept_ints(read: &mut Curve, written: Option<&Curve>) {
    let Some(written) = written else { return };
    let (a, b) = (nums_of(read), nums_of(written));
    if read.kind != written.kind || a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| x.v != y.v)
    {
        return;
    }
    let mut ints = b.into_iter().map(|n| n.int);
    each_num(read, &mut |n| n.int = ints.next().unwrap_or(false));
}

/// What `_fill` made: the curve (also when the fit raised), whether the lookup was rebuilt,
/// and the error.
pub(crate) struct Filled {
    pub curve: Curve,
    pub fits: bool,
    pub error: Option<EditorError>,
}

/// `_fill`: the editor's points into a curve of `kind`, as Python's own edits of it left it
/// (the lookup rebuilt only when it can be).
pub(crate) fn fill(kind: Kind, state: &Value) -> Filled {
    let symmetric = state
        .get("symmetric")
        .is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)));
    let list = |key: &str| {
        state
            .get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| EditorError::NotFound(format!("'{key}'")))
    };
    if kind == Kind::CubicBezierSpline {
        let knots = match list("knots") {
            Ok(l) => l,
            Err(error) => {
                return Filled {
                    curve: Curve::from_parts(kind, symmetric, Vec::new(), Vec::new()),
                    fits: false,
                    error: Some(error),
                }
            }
        };
        let knots: Vec<Knot> = knots
            .iter()
            .filter_map(|k| {
                Some(Knot {
                    center: rc_point(k.get(0)?)?,
                    left: k.get(1).and_then(rc_point),
                    right: k.get(2).and_then(rc_point),
                })
            })
            .collect();
        let fits = state.get("fits").and_then(Value::as_bool).unwrap_or(true);
        let mut curve = Curve::from_parts(kind, symmetric, Vec::new(), knots);
        let error = if fits {
            curve.fit().err().map(slot)
        } else {
            None
        };
        Filled { curve, fits, error }
    } else {
        let points = match list("points") {
            Ok(l) => l,
            Err(error) => {
                return Filled {
                    curve: Curve::from_parts(kind, symmetric, Vec::new(), Vec::new()),
                    fits: false,
                    error: Some(error),
                }
            }
        };
        let points: Vec<P> = points.iter().filter_map(rc_point).collect();
        let mut curve = Curve::from_parts(kind, symmetric, points, Vec::new());
        let error = curve.fit().err().map(slot);
        Filled {
            curve,
            fits: true,
            error,
        }
    }
}

fn point_property(p: &P) -> Node {
    Node::Element(gremlin_core::action_write::property_node(
        "point2d",
        "point",
        &format!("{},{}", p.x.repr(), p.y.repr()),
    ))
}

/// `_to_xml`: the curve and the deadzone into the action.
pub(crate) fn write_data(action: &mut Element, curve: Option<&Curve>, deadzone: &[f64; 4]) {
    for node in &mut action.children {
        if let Node::Element(e) = node {
            if e.tag == "deadzone" {
                for (name, v) in ["low", "center-low", "center-high", "high"]
                    .into_iter()
                    .zip(deadzone)
                {
                    set_property(e, name, "float", &float_repr(*v));
                }
            }
        }
    }
    let Some(curve) = curve else { return };
    let mut points: Vec<Node> = Vec::new();
    if curve.kind == Kind::CubicBezierSpline {
        for k in &curve.knots {
            if let Some(left) = &k.left {
                points.push(point_property(left));
            }
            points.push(point_property(&k.center));
            if let Some(right) = &k.right {
                points.push(point_property(right));
            }
        }
    } else {
        points.extend(curve.points.iter().map(point_property));
    }
    let mut placed = false;
    for node in &mut action.children {
        if let Node::Element(e) = node {
            if e.tag == "control-points" {
                e.children = std::mem::take(&mut points);
                placed = true;
            }
        }
    }
    if !placed {
        let mut holder = Element::new("control-points");
        holder.children = points;
        action.children.push(Node::Element(holder));
    }
    set_property(action, "curve-type", "string", stored_name(curve.kind));
    set_property(
        action,
        "symmetric",
        "bool",
        if curve.is_symmetric() {
            "True"
        } else {
            "False"
        },
    );
}

/// `a == b` as Python compares the lists of numbers (an int equals the float of its value).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

impl ResponseCurveCalls {
    fn seen(&self) -> std::sync::MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `rc_state`: the action's curve and deadzone, None while the editor has seen them.
    pub fn state(&self, cx: &CallCx<'_>) -> Result<Option<RcState>, EditorError> {
        let (mut curve, deadzone, key) = cx.with_action(|m, id| {
            let (curve, deadzone) = read_data(action_of(m, id)?)?;
            let key = (m.id(), id.to_owned(), m.object_generation(id));
            Ok((curve, deadzone, key))
        })?;
        let mut seen = self.seen();
        with_kept_ints(&mut curve, seen.written.get(&key));
        let now = curve_state(&curve, false);
        let (object, lookup) = seen
            .objects
            .get(&cx.record.action)
            .copied()
            .unwrap_or((0, 0));
        let handle = cx.record.handle;
        let known = seen.snaps.get(&handle);
        if let Some(snap) = known {
            let lookup_same = curve.kind != Kind::CubicBezierSpline || snap.lookup == lookup;
            if snap.object == object
                && same(&snap.curve, &now)
                && snap.deadzone == deadzone
                && lookup_same
            {
                return Ok(None);
            }
        }
        let new_object = known.is_none_or(|s| s.object != object);
        seen.snaps.insert(
            handle,
            Snap {
                curve: now,
                deadzone,
                object,
                lookup,
            },
        );
        Ok(Some(RcState {
            curve: curve_state(&curve, true),
            deadzone,
            new_object,
            detached: false,
        }))
    }

    /// The curve a write put into the action: the object Python's data went on holding.
    fn remember(&self, m: &ProfileModel, id: &str, curve: &Curve) {
        let key = (m.id(), id.to_owned(), m.object_generation(id));
        self.seen().written.insert(key, curve.clone());
    }

    /// `rc_write`: the editor's `state` (`curve`, `deadzone`) into the action, the curve a
    /// new object when `replace`.
    pub fn write(&self, cx: &CallCx<'_>, state: &Value, replace: bool) -> Result<(), EditorError> {
        let (curve, deadzone, fitted) = cx.with_action(|m, id| {
            let (current, mut deadzone) = read_data(action_of(m, id)?)?;
            if let Some(list) = state.get("deadzone").and_then(Value::as_array) {
                if list.len() > 4 {
                    return Err(EditorError::OutOfRange(
                        "list assignment index out of range".into(),
                    ));
                }
                for (slot, v) in deadzone.iter_mut().zip(list) {
                    *slot = rc_num(v).v;
                }
            }
            // What the deadzone assignments did stays when the curve's step raises.
            let curve_state = state.get("curve").unwrap_or(&Value::Null);
            let kind = if replace {
                let name = curve_state
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match Kind::from_name(name) {
                    Some(kind) => kind,
                    None => {
                        m.edit_action(id, |a| write_data(a, None, &deadzone));
                        return Err(EditorError::NotFound(format!("'{name}'")));
                    }
                }
            } else {
                current.kind
            };
            let filled = fill(kind, curve_state);
            match filled.error {
                None => {
                    m.edit_action(id, |a| write_data(a, Some(&filled.curve), &deadzone));
                    self.remember(m, id, &filled.curve);
                    Ok((filled.curve, deadzone, filled.fits))
                }
                Some(e) => {
                    // A raise in `fit` left the points as given in the curve that is in
                    // place; a new curve object is not put in.
                    let put = (!replace).then_some(&filled.curve);
                    m.edit_action(id, |a| write_data(a, put, &deadzone));
                    if let Some(curve) = put {
                        self.remember(m, id, curve);
                    }
                    Err(e)
                }
            }
        })?;
        let mut seen = self.seen();
        let entry = seen.objects.entry(cx.record.action.clone()).or_default();
        if replace {
            entry.0 += 1;
            entry.1 += 1;
        } else if curve.kind == Kind::CubicBezierSpline && fitted {
            entry.1 += 1;
        }
        let (object, lookup) = *entry;
        seen.snaps.insert(
            cx.record.handle,
            Snap {
                curve: curve_state(&curve, false),
                deadzone,
                object,
                lookup,
            },
        );
        Ok(())
    }

    /// `rc_connect_feed`: an editor of an axis input follows its input's values, once
    /// (Python: `rec.extra["feed"]`).
    pub fn connect_feed(&self, cx: &CallCx<'_>) -> Result<(), EditorError> {
        let item = cx.record.at.item.clone();
        let axis = cx.with_action(|m, _| {
            Ok(match &item {
                ItemRef::Input(key) => key.input_type == InputType::JoystickAxis,
                ItemRef::Draft(d) => m.draft(*d).is_some_and(|d| {
                    InputType::from_name(&d.item().input_type).ok() == Some(InputType::JoystickAxis)
                }),
            })
        })?;
        if axis && self.seen().feeds.insert(cx.record.handle) {
            self.world.connect_feed(&cx.record);
        }
        Ok(())
    }

    /// `dispose`: the editor is let go; what it saw and its feed end.
    pub fn dispose(&self, cx: &CallCx<'_>) {
        {
            let mut seen = self.seen();
            seen.snaps.remove(&cx.record.handle);
            seen.feeds.remove(&cx.record.handle);
        }
        self.world.disconnect_feed(cx.record.handle);
    }
}

/// An `rc_state` answer in the recorded JSON shape (null: unchanged).
#[cfg(test)]
pub(super) fn rc_state_json(state: Option<RcState>) -> Value {
    state.map_or(Value::Null, |s| {
        json!({
            "curve": s.curve,
            "deadzone": s.deadzone,
            "new_object": s.new_object,
            "detached": s.detached,
        })
    })
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer
/// (a detached editor's are `detached::golden`'s).
#[cfg(test)]
pub(crate) fn golden(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, EditorError>> {
    if backend.record(handle)?.tag != "response-curve" {
        return None;
    }
    let answer = match name {
        "rc_state" => backend.curve_editor_state(handle).map(rc_state_json),
        "rc_write" => {
            let state = args.first().unwrap_or(&Value::Null);
            let replace = args.get(1).and_then(Value::as_bool).unwrap_or(false);
            backend
                .curve_editor_write(handle, state, replace)
                .map(|()| Value::Null)
        }
        "rc_connect_feed" => backend
            .curve_editor_connect_feed(handle)
            .map(|()| Value::Null),
        "dispose" => backend
            .on_editor(handle, |cx| {
                backend.response_curve()?.dispose(cx);
                Ok(())
            })
            .map(|_| Value::Null),
        _ => return None,
    };
    Some(answer)
}
