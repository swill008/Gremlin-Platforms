# 05 Curves, graph and the proposed maths (agent CURVES, 2026-12-05)

Read-only study for the planned **Axis Sensitivity** action
(claude/plans/axis-sensitivity-plan-2.md). Line numbers are for branch
`feature/steam-controller` at 2a0267fd. VERIFIED = read in code or computed;
UNVERIFIED = not checked against a device or the running program.

## 1. Existing curve and shaping code

**Value range.** Every axis value an action sees is a float in -1..1.
- VERIFIED: `EventHandler._joystick_event` (gremlin/event_handler.py:244-262)
  calls `_apply_calibration` (509-532) before the event is emitted, so
  calibration runs before any action. The event carries both `value`
  (calibrated) and `raw_value`.
- VERIFIED: calibration functions are in gremlin/util.py:
  `with_center_calibration` (651-672: below centre-low maps to -1..0, the
  centre band gives exactly 0, above centre-high maps to 0..1),
  `with_default_center_calibration` (675-677: DirectInput -32768..32767, no
  band), `no_center_calibration` (680-694: a slider/throttle without centre,
  linear -1..1), `create_calibration_function` (720-739: picks one by the
  `has_center` flag). So a throttle calibrated without centre still arrives
  as -1..1, not 0..1.
- VERIFIED: `util.clamp` (973-986) and `clamp_analog_axis` (989-998, -1..1).

**gremlin/axis_shaping.py (45 lines).**
- VERIFIED `deadzone(value, low, low_center, high_center, high)` (10-36):
  each half is stretched separately: positive side
  `(value - high_center) / max(0.01, high - high_center)` clamped to 0..1,
  negative side the mirror, clamped to -1..0. Requires
  -1 <= low < low_center <= 0 <= high_center < high <= 1 (docstring 16-17).
- VERIFIED `shape(value, invert, low, high)` (39-45): centre deadzone then
  negate if invert. Used by OSC axis inputs and Response Curve
  (claude/program-map/09-osc-sound-misc.md:42).
- Nothing else in this module; no exponent/curvature helper exists. The new
  formula would belong here (pure, no Qt), beside `deadzone`.

**gremlin/spline.py (562 lines).** VERIFIED:
- `AbstractCurve` (17-149) with `PiecewiseLinear` (151-224), `CubicSpline`
  (227-353), `CubicBezierSpline` (356-562). All take and return -1..1:
  input NaN becomes 0 and x is clamped to -1..1 (212, 333); CubicSpline
  clamps its output to -1..1 (353). Control points are clamped with
  `clamp_analog_axis` (95-96, 165-166, 248-249, 384-385).
- Defaults are the identity line (-1,-1)..(1,1) (194-195, 312-313, 443-444).
- `invert()` negates every point's y (172-174, 257-259, 399-405); this is
  the Response Curve **Invert** button (action_plugins/response_curve/__init__.py
  `invertCurve`, ~378).
- None of these curve types is parametric; a one-number curvature cannot be
  expressed by them without generating points. A separate pure function is
  simpler (see 3).

**Response Curve runtime.** VERIFIED `ResponseCurveFunctor.__call__`
(action_plugins/response_curve/__init__.py:77-90): `deadzone(...)` then
`value.current = self.data.curve(dz_value)`. Later actions see the new
value (spec 05 S80, claude/program-map/05-actions-editors.md:423).

## 2. Graph drawing and a live dot

**How Response Curve draws.** VERIFIED in
action_plugins/response_curve/ResponseCurveAction.qml:
- `_vis` Item (155-170): square of `size` = clamp(Style.dp(200) ..
  Style.dp(450), pane width - dp(25)); reports its size to Python with
  `action.setWidgetSize(size)` (165-166).
- Background: `Image` of `grid.svg` / `grid_dark.svg` by
  `Style.isDarkMode` (173-185) with a 1 dp `Style.foreground` border.
  grid.svg is a 500x500 Inkscape file (about 5 KB each) - a plain grid, no
  axis numbers.
- Curve: `Shape` with `preferredRendererType: Shape.CurveRenderer`, one
  `ShapePath` (stroke `Style.fgDisabled`, 2 dp) and a `PathPolyline`
  bound to `action.linePoints` (189-207).
- `linePoints` (__init__.py:425-436, property at 520) samples the curve at
  201 points x = -1..1 step 0.01 and converts to pixels in Python using
  `widget_size`. So the pixel conversion depends on the QML telling Python
  its size.
- Interaction on top: double-click adds a point (209-219), a `Repeater` of
  `PointControl`/`HandleControl` (223 on) for dragging.
- `render_helpers.js` (24 lines) has only `clamp`, `x2u`, `y2v`
  (value -> pixel) and `u2x`, `v2y` (pixel -> value, with a "-2" fudge for
  mouse offsets, 16-25).
- `import QtCharts` at line 13 is not used in this file (no Chart/Series
  element found by grep). UNVERIFIED whether removing it matters for load.

**Reuse or new?** Recommendation (analysis, not a decision): a **new small
read-only QML component** (e.g. `qml/AxisCurveGraph.qml`) is the cleaner fit.
- The Response Curve block is not a component: grid, curve and the editing
  controls are inline in ResponseCurveAction.qml and the curve points come
  from that action's Python object (`linePoints`, `setWidgetSize`). Lifting
  it would mean refactoring Response Curve too.
- The Axis Sensitivity curve is a closed formula, so the component can take
  `curvature`, `outputRange`, `oneEnd` as properties and build its
  `PathPolyline` path in JavaScript (about 50-100 samples), with no Python
  round trip and no widget-size handshake. The maths must then exist twice
  (Python runtime, JS drawing); a unit test can pin both against a table,
  or Python can supply the sampled points as Response Curve does (one source
  of truth, at the cost of the size handshake). Either is workable; the
  Python-sampled route matches the existing precedent and avoids a second
  copy of the formula.
- The grid images can be reused as-is (`Image { source: Style.isDarkMode ?
  ".../grid_dark.svg" : ".../grid.svg" }`) by relative path from the new
  file, or the grid drawn with a few `Rectangle`s; at a small size
  (~120-160 dp) the 500 px SVG's fine lines may look busy - UNVERIFIED.
- Later, Response Curve could adopt the same read-only component for its
  background and line; not needed for this action.

**Live "current value" precedents.** VERIFIED:
- Binding/control tree row bar: qml/ControlTree.qml:594-599 (`liveValue`
  from `_tree.liveState.valueAt(model.liveIndex)`) and the green bar at
  640-648, width `(liveValue + 1) * 0.5` of the row.
- `DeviceLiveState` (gremlin/ui/live_input.py:58 on): axis values are
  flushed on a 33 ms single-shot timer (90-93), fed from the input module
  feed (claimed inputs only, 98-101 comment), read by `valueAt` (463-466)
  and a `stamp` that changes on each flush.
- Input Viewer: qml/InputViewerCard.qml:69-77 (`_live.axisValue(id)`,
  `_live.vjoyAxisValue(g, id)`); pairing: gremlin/ui/pair_live.py:206
  (`axisValue`).
- There is **no** live dot on the Response Curve graph today (grep found no
  live/current-value binding in ResponseCurveAction.qml). A dot on the new
  graph would be a first; it could read the same `DeviceLiveState` value
  (input, before shaping) and place the dot at (x, f(x)). Note the live
  value is the calibrated input, not the value after earlier actions in the
  chain, so if Axis Sensitivity is not first in the binding the dot's x is
  not what the action actually receives (VERIFIED from the code path;
  impact UNVERIFIED).

## 3. The proposed maths

f(x) = s * ((1 - k) x + k x^3), k = curvature / 100, s = output range
(0.10..1.00).

Derivative f'(x) = s * ((1 - k) + 3k x^2). Checked numerically in a scratch
script (VERIFIED):

| k | slope at 0 | slope at +/-1 | f(0.5) | f(0.1) | monotonic on -1..1 |
|---|---|---|---|---|---|
| -0.60 | 1.60 | -0.20 | 0.725 | 0.159 | **no** (peaks 1.0057 at x = 0.943) |
| -0.50 | 1.50 | 0.00 | 0.6875 | 0.1495 | yes (flat at the ends) |
| -0.40 | 1.40 | 0.20 | 0.650 | 0.140 | yes |
| 0 | 1 | 1 | 0.5 | 0.1 | yes (identity) |
| +0.50 | 0.50 | 2.00 | 0.3125 | 0.0505 | yes |
| +1.00 | 0.00 | 3.00 | 0.125 | 0.0010 | yes |

**Why k >= -0.5.** The slope is smallest at |x| = 1 when k < 0:
f'(1) = s(1 + 2k). It is >= 0 only when k >= -0.5. Below that the curve
rises above s before x = 1 and falls back (peak at x = sqrt((1-k)/(-3k))),
so pushing the stick further lowers the output. Hence Curvature -50 is the
lowest valid value; the planned -50..+100 range is exactly the monotonic
range. For k > 0 the slope is positive everywhere up to k = 1; above
k = 1 the slope at 0 goes negative (non-monotonic near centre), so +100 is
also the true upper limit.

**Ends and centre.** f(0) = 0, f(+/-1) = +/-s for every k (VERIFIED), and f is
odd: f(-x) = -f(x), so Centre mode is symmetric automatically. With s = 1
the full output reach is kept.

**Behaviour to flag (VERIFIED numerically, judgement for the user):**
- At k = 1 (Curvature +100) the slope at centre is 0. With vJoy's
  resolution, the first 645 input steps either side of centre (|x| up to
  about 0.039) produce the same vJoy count as centre: Curvature +100 acts
  like a ~4 % soft centre deadzone. Lower curvatures do not (slope 1 - k > 0).
- At k = 1 the slope at the ends is 3s: one input step becomes up to three
  output steps, so a coarse stick (e.g. 10-12-bit) shows visible steps near
  full deflection. UNVERIFIED on a real device.
- k = -0.5 gives slope 0 at the ends (last few percent of travel change the
  output very little).

**One end (throttles).** u = (x + 1)/2, y = 2 f(u) - 1. VERIFIED values with
s = 0.5:
- k = 0: x = -1, -0.5, 0, 0.5, 1 gives -1, -0.75, -0.5, -0.25, 0.
- k = 1: -1, -0.984, -0.875, -0.578, 0.
So -1 stays -1 (the rest end), and Output range scales the distance from the
rest end: s = 0.5 makes full throttle reach the middle of the output (0).
Two consequences:
- The fine zone is at the -1 end. Whether -1 is idle depends on the
  device: many throttles report full power at -1 (UNVERIFIED per device).
  If idle is at +1, shaping around -1 puts the fine zone at full power.
  Options: an end selector (Low end / High end) in the action, or ask users
  to put Invert first. Precedent for the -1..1 -> 0..1 mapping:
  vigem/xbox.py:258 `_trigger_to_byte((value + 1.0) * 0.5)` (VERIFIED).
- One end and Centre give the same result only at k = 0 and s = 1.

**Combining with Invert and Response Curve.** Actions run in order and each
sees the previous result (S80; ResponseCurveFunctor sets `value.current`).
- Centre mode: f is odd, so inverting before or after gives the same output
  (f(-x) = -f(x), VERIFIED).
- One end mode: order matters. Example k = 1, s = 1, x = 0.2: invert before
  gives -0.872, invert after gives +0.568 (VERIFIED). The Help should say
  which order to use.
- Map to vJoy has **no axis invert**: only `button_inverted`
  (action_plugins/map_to_vjoy/__init__.py:95-124, 244-277; VERIFIED). Axis
  inversion today is Response Curve's Invert (negated curve).
- Response Curve after Axis Sensitivity composes as curve(deadzone(f(x))).
  Its deadzone re-stretches each half to full range (axis_shaping.py:29-36),
  so a reduced Output range s < 1 followed by a Response Curve high
  deadzone < 1 can partly undo the range limit. Expected, but worth one line
  in Help.

**Numeric precision.** Doubles: the formula has no cancellation issues;
the difference to a direct evaluation was 0.0 over all 32768 vJoy steps
(VERIFIED). Output never leaves -s..s for k in -0.5..1, so no clamp is
needed, but a final `clamp(-1, 1)` is cheap insurance (vJoy also clamps).

**Output resolution.**
- vJoy: `VJoyAxis.value` setter (vjoy/vjoy.py:250-275) clamps to -1..1 and
  writes `int(half_range + half_range * value + 0.5)` with `half_range`
  from the driver's `GetVJDAxisMax` (223-229). One count is
  2 / max in -1..1 units; with the usual max 32767 that is 6.1e-5
  (max value VERIFIED as read at run time; 32767 itself UNVERIFIED here).
- Xbox (ViGEm): sticks `round(value * 32767)` (vigem/xbox.py:154-156),
  triggers `round(clamp(v, 0, 1) * 255)` after `(value + 1) * 0.5`
  (159-160, 258): only 256 trigger steps, so a throttle on a trigger at
  high curvature shows coarse steps sooner (VERIFIED code, effect
  UNVERIFIED live).

## 4. How other axis actions treat ranges and throttles

- **Split Axis** (action_plugins/split_axis/__init__.py:50-80): splits at
  `split_value`; each half is re-mapped to -1..1 with
  `util.linear_axis_value_interpolation`; the lower half is negated so both
  halves rest at -1; crossing the split sends -1 to the half being left
  (58-63). Its halves are throttle-shaped (rest at -1), so a One end
  Axis Sensitivity after a Split Axis fits that convention. VERIFIED.
- **Merge Axis** (merge_axis/__init__.py:107-137): reads both inputs'
  current values from the input cache (`inputs.axis_value`, 115-116), so it
  uses calibrated input values, not values shaped by earlier actions on the
  other binding; operations average, min, max, sum (sum clamped -1..1).
  VERIFIED.
- **Dual Axis Deadzone** (dual_axis_deadzone/__init__.py:66-100): also reads
  both axes from the input cache, works in polar form (`atan2`, 80) and
  rescales magnitude between inner and outer limits per axis (88-89), sign
  kept with `copysign` (95). Centre-symmetric only; no throttle mode.
  VERIFIED.
- **Axis Delta** (axis_delta/__init__.py:55-72): uses `value.current` (the
  value shaped by earlier actions, comment 58-59) for its output and
  `event.value` for the delta. VERIFIED.
- No existing action has a "one end / throttle" mode; Xbox trigger output is
  the only place that maps -1..1 to 0..1 (vigem/xbox.py:258). VERIFIED.

## Summary for the plan

1. Curvature -50..+100 is exactly the monotonic range of the formula
   (k >= -0.5 from f'(1) >= 0; k <= 1 from f'(0) >= 0).
2. Curvature +100 behaves like a ~4 % centre deadzone at vJoy resolution;
   say so in Help or cap the top lower (user's choice).
3. One end shapes around -1; decide whether the user picks the end or puts
   Invert first, because order matters in that mode.
4. A new small read-only graph component is cleaner than lifting Response
   Curve's inline block; grid SVGs are reusable. A live dot has no precedent
   on a graph, but DeviceLiveState (33 ms) can feed it.
5. Put the maths in gremlin/axis_shaping.py beside `deadzone`.
