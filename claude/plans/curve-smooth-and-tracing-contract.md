# Smooth Advanced curves, editor fixes and error tracing: contract (2026-12-06)

User, 2026-12-06: "the curve should default to its standard shape any change
should be done in a curved spline format change. not points and not ridges
etc" and, picking option a: "a". Go: "lets fix the curves first before we
troubleshoot the cause, lets do the fixes as discussed and Ill test it. add
the features into the program for tracing".

## Issues
1. Basic -> Advanced starts as a smooth Cubic Bezier Spline in the Basic
   curve's standard shape: points at x = -1, 0, 1 (5 points, x = -1, -0.5, 0,
   0.5, 1, when that curve's Curvature < 0), each handle along the curve's
   exact slope at that point, handle length a third of the gap to the
   neighbour. Measured: 0.0 % off for Linear, Gentle +40, Half speed, One end
   +50 with 3 points; Curvature -60: 1.1 % with 5 points. Reset to Linear
   (right-click menu) gives the smooth Linear Bezier too.
2. Curve type changes keep the shape smooth: to Cubic Bezier Spline, each
   point gets handles along the slope estimated from its neighbours
   (one-sided at the ends), a third of the gap long. A straight line stays
   exactly straight. Today: flat +-0.05 handles -> waves (1.4 % on a straight
   line, 5.9 % on Curvature -60).
3. After a type change the point dots are the right kind (HandleControl for
   Bezier, PointControl otherwise), so a drag moves the curve. Today the
   Repeater keeps old PointControl dots (same ControlPoint objects, chosen
   once in Component.onCompleted); a drag writes .x/.y the Bezier ignores.
4. A Bezier end point can't break the curve: end points keep x = -1 / +1
   (drag or Chosen Point), a point can't pass its neighbour, and
   setControlPoint on a Bezier curve moves the point's center (as
   updateSelectedPoint does). Today updateSelectedPoint(0.1, 0.2) on point 0
   raises AttributeError at gremlin/spline.py:500 and leaves the curve
   half-updated.
5. Tracing: (a) an error in Python code run by the windows (slots, property
   getters called from QML) and QML warnings reach system.log / qt.log in the
   installed (windowed) program - prove it, fix any gap (qt.log not written
   since 2026-10-22); (b) trace lines under the Window row: the Sensitivity
   window (opened, Curve Basic/Advanced, Normal/Precision, Precision mode,
   curve type, Save/Cancel/Remove, Undo/Redo/menu actions) and the Response
   Curve editor (curve type, point added/deleted/moved end, Invert,
   Symmetric).

## Shared names
- `gremlin.spline.bezier_through(points: list[tuple[float, float]],
  slopes: list[float] | None = None) -> CubicBezierSpline` (RCEDIT owns).
  points sorted by x, at least 2. slopes None: estimated from neighbours
  (one-sided at the ends, central difference inside). Handles at
  x -+ gap/3 along the slope; ends have one handle. Flat list layout as
  CubicBezierSpline expects: [p0, h0r, h1l, p1, h1r, ..., hnl, pn].
- `gremlin.axis_shaping.basic_to_bezier(*, shape, gentle_end, curvature,
  output_range) -> tuple[list[tuple[float, float]], list[float]]` =
  (points, exact slopes at those points); the caller builds
  `spline.bezier_through(points, slopes)` (MODEL owns).
- `action_plugins.response_curve.converted_curve(curve, curve_type)` keeps
  its name; Bezier target uses `spline.bezier_through(points)`.
- Trace: `gremlin.trace.window(control, text)`; control "Sensitivity" or
  "Response Curve". Only when `gremlin.trace.window_on()`.

## Round 2 (user 2026-12-06 ~13:56): default shape per Curve type

User: "when i select a curve a default curve should be placed into the box
that I can then edit. it needs to show a default shape respective of the
curve style"; then "approved" to the lead's 1a, 2a, 3a:
1a. Picking a Curve type loads that type's default: the same gentle S
    (y = 0.5x + 0.5x^3) drawn in the type's own style - Piecewise Linear
    and Cubic Spline: 5 points (-1,-1), (-0.5,-0.3125), (0,0),
    (0.5,0.3125), (1,1); Cubic Bezier Spline: 3 points (-1,-1), (0,0),
    (1,1), handles along the S's own slope (0.5 at the middle, 2.0 at the
    ends; `spline.bezier_through(points, [2.0, 0.5, 2.0])`), so it is the
    same S exactly; handles visible. (The lead told the user "the middle
    handles lie flat"; they lie at slope 0.5 - nearly flat - so the Bezier
    S matches the other two; report this to the user.)
2a. The shaped curve is replaced by the new type's default; Undo brings it
    back (one step, like any change).
3a. Basic -> Advanced still copies the Basic curve (S155 unchanged); only
    picking a type in the list loads the default.
Replaces S169 ("a type change keeps the shape").

## Round 3 (user 2026-12-06 ~14:20): grab areas and Reset to Default

User: "it works, but someitmes the click is not registered. thoughts?" ->
lead's 1a; user: "1a, and add another gripe, we need to add right click
context menu to reset the spline to default for the one that is loaded, for
each one, basic, and the advanced ones."
1. Grab areas: each point and handle gets an invisible grab area about
   Style.dp(24) square centred on it; drawn size unchanged; where areas
   overlap, handles win over points and the chosen point wins over others.
   A press on the chart that hits no point/handle writes a WINDOW trace line
   (control "Response Curve"): "press missed at (x, y); nearest <kind> N at
   (x, y), d px". Both hosts.
2. Reset to Default (right-click menu):
   - Advanced (editor's own menu, both hosts): `resetToDefault()` slot ->
     `default_curve(type(current curve))`, Symmetric kept, deadzone
     unchanged; one Undo step (editFinished once). Trace "reset to default".
   - Basic (Sensitivity window's Basic chart menu): model slot
     `resetBasicToDefault(curve)` -> that curve's Curvature 0, Output range
     100, Gentle at None; Control style unchanged; one Undo step
     (commitStep). Trace "<curve> Basic reset to default".
   - "Reset to Linear" stays.
   (Lead's reading of "default"; told the user, who may correct it.)
3. Ride-along: qt.log notices "qt.qml.binding.removal ... Binding element
   ... SensitivityWindow.qml:717/723/745 was changed from elsewhere" at
   window open; fix so no notice is written.

## Round 4 (user 2026-12-06 ~14:30): end points, Shift-drag scaling

User: "In advace curve, I need to be able to bring sensitivity down to 10%
etc, so I need to move the entier curve down so I can get 10% or 1% of total
output", "I can not drag all the points. that is what Im telling you", then
"1a, 2a / I would like to do that yes, but today I can not drag the end
points they are fixed they wont drag all the way."
1. End points and right-half points drag through the full -1..1 range
   (y; end points keep x = -1/+1), with Symmetric on and off. With Symmetric
   on, dragging a point on EITHER side moves its mirror (today
   `_enforce_symmetry` rebuilds the right half from the left, so right-side
   drags snap back; trace showed right points stopping at 0.000). Verify the
   cause first; also check Symmetric off.
2. (1a) Shift + drag any point (or handle) up/down scales the whole curve
   (every point and handle y, Bezier handles too) toward the center line
   y = 0 by factor = new_y / start_y of the dragged point (clamped so
   nothing leaves -1..1; factor >= 0.01 i.e. down to 1 %, up to whatever
   keeps all points inside -1..1). Shape kept. One Undo step (editFinished
   once at release). Trace "scaled to N %". Both hosts.
3. (2a) Basic "Reset to Default" resets only the edited curve; Gentle at
   shows None once both curves are at Curvature 0 (WINRESET behaviour kept).

## Round 5 (user 2026-12-06 ~14:50): hover hints, kept edits

User: "lets add real quick control hints when hovering over items in the
spline view. also, lets keep that when I make changes to any spline its
persistant until I chose to save. or until I reset it to defaults." then,
after the lead's plan (1a, 2a, 3a): "ok build that. approved".
1. Hover hints (both hosts, usual hover delay, hidden during a drag):
   point "Drag to move · Shift+drag to scale the whole curve · Delete
   removes the chosen point"; end point "Drag up or down · Shift+drag to
   scale the whole curve"; Bezier handle "Drag to bend the curve here ·
   Shift+drag to scale the whole curve"; empty chart "Double-click to add a
   point · Right-click for more"; live dot "Where the stick is now".
2. Kept edits, Sensitivity window, while it is open: each Curve type keeps
   its own curve (an unedited type opens with its default S); Basic <->
   Advanced keeps both sides (no "replace your custom curve?" question);
   Normal and Precision each keep their own set; Save writes only what is
   selected (kind + type) per curve; Reset to Default clears only the shown
   curve (and its kept copy); Cancel/close drops all unsaved edits. Undo
   snapshots include the kept curves.
3. Action editor (Device Bindings): each Curve type keeps its own curve
   while that editor is open; the selected one is what is in the binding.
Contract between KEEPRC and KEEPWIN:
- ResponseCurveModel keeps `self._kept: dict[type, AbstractCurve]` (deep
  copies). `_set_curve_type(value)`: store a copy of the current curve under
  its type, then load `_kept[new]` (copy) if present else
  `default_curve(new)`; emit as today. `resetToDefault()` loads the default
  and drops `_kept[type]`. New slot/methods: `keptCurves() -> dict[str,
  AbstractCurve]` (type name -> copy, current included) and
  `restoreKept(dict)` for the window's Undo snapshot/restore.
- SensitivityWindowModel keeps, per curve ("normal"/"precision"), the
  Advanced data even while that curve is Basic (no drop on Advanced ->
  Basic; QML no longer asks). The editor object per curve stays alive while
  the window is open (hidden when Basic). Save writes the selected kind.
  Snapshots (`_snapshot`/`_restore`) include kind, Basic values, Advanced
  data and the editor's keptCurves().

## Round 6 (user 2026-12-06 ~15:25): Curvature always lit in Basic

User: "if im on the basic and right click reset to defaults I loose the
curvature seetting. take a look", then "I see so that is defaults, we need
curviature to be enabled when we begin, so a user knows they can move that
function, that would then begin drawing a curve. it should not be greyed
out. this would fix both conerns, yeah?", then "a" to:
Curvature is always lit in Basic (also with Gentle at None); moving it away
from 0 while Gentle at is None turns Gentle at on (Center for sticks, Start
for throttles - the window's existing fallback in `_edit`); greyed only in
Advanced. Reset to Default unchanged (Curvature 0, Output range 100 %,
Gentle at None). Choosing Gentle at None still sets Curvature 0.
Replaces the round 7 rule "None greys Curvature" (D-05-SENSITIVITY-GRIPES-3).
