# 06 Upstream comparison: axis sensitivity, conditions, action-writing tools

Agent UPSTREAM, 2026-12-05, 19:27 to 19:33. Read-only, git only.

Refs used:
- R13 = tag `v13.1`.
- develop = `upstream/develop` at `c479d342` (2026-11-23).
- ours = `HEAD` of `feature/steam-controller` (`2a0267fd`).

File:line references are taken from `git show <ref>:<path>`.

## Summary table

| Feature | R13 (`v13.1`) | develop | Ours today (HEAD) |
|---|---|---|---|
| Response curve types | Cubic Spline, Cubic Bezier Spline | Piecewise Linear (default), Cubic Spline, Cubic Bezier Spline | Same three as develop |
| Curve presets | NOT FOUND | NOT FOUND | NOT FOUND |
| A "sensitivity" or curvature number | Field `sensitivity = 1.0`. Nothing reads it and no UI shows it. | NOT FOUND | NOT FOUND (outside `claude/`) |
| Deadzone (four-point: low, centre-low, centre-high, high) | Yes, inside Response Curve | Yes, inside Response Curve | Yes, inside Response Curve; the maths sits in `gremlin/axis_shaping.py` |
| Dual-axis (circular) deadzone | NOT FOUND (no such plugin) | Yes, `dual_axis_deadzone` | Yes, `dual_axis_deadzone` |
| Output range or "saturation" for absolute axes | NOT FOUND | NOT FOUND | NOT FOUND |
| `axis_scaling` | Remap action, relative mode only | Map to vJoy and Map to Logical Device, relative mode only | Same as develop (relative only) |
| Conditions on an axis binding | Activation conditions on a container or action; joystick axis-range condition | Condition action accepts axis input; range comparator | Condition action accepts axis input |
| A value shaped inside a condition reaches later actions | Yes inside one container (shared `Value`); no across containers | Yes: one `Value` object goes through the whole tree | Yes: same as develop |
| Tools that write actions for the user | Create 1:1 mapping; Profile Creator (rebinds the actions of a template profile); Swap Devices | Auto Mapper (writes Map to vJoy); Swap Devices | Auto Mapping tool; Swap Devices |
| Precision or "slow mode" by button | Only as a user-plugin recipe (CH Fighterstick example: a fire button switches to a 50 % "sniper" curve) | NOT FOUND | NOT FOUND |
| User-plugin or script examples for axis curves | `examples/ch stick and pedals/sc.py` | NOT FOUND (`user_scripts/example.py` shows only variable types) | NOT FOUND |

## 1. Response curves, deadzones, axis scaling

### R13

- Curve types: the combo box offers "Cubic Spline" and "Cubic Bezier Spline" only
  (`v13.1:action_plugins/response_curve/__init__.py:1061-1063`). The same two names are in `curve_name_map` (`:1266-1269`). Other curve controls: an "Invert" button (`:1075`), a "Diagonal Symmetry" check box (`:1080`) and "Force smooth curves" for Bezier handles (`:1087`).
- Presets: NOT FOUND. `git grep -n -i preset v13.1 -- action_plugins/response_curve` returns nothing.
- Runtime: `ResponseCurveFunctor.process_event` sets `value.current = self.response_fn(self.deadzone_fn(value.current))` (`:1246-1248`). The deadzone runs first and the curve second. The deadzone function is `gremlin/input_devices.py:881` (`def deadzone(value, low, low_center, high_center, high)`).
- The `sensitivity` field: `self.sensitivity = 1.0` is set in `ResponseCurve.__init__` (`:1278`). It is never read:
  - `git grep -n "\.sensitivity" v13.1` finds only that line.
  - `_parse_xml` (`:1293-1314`) and `_generate_xml` (`:1316-1341`) neither read nor write it.
  - The functor (`:1227-1248`) does not use it.
  - No widget shows it.
  - History: the line already exists in the first upstream import. Running `git log -S"self.sensitivity"` lists `0ba95bae` (2015-03-03, "Joystick Gremlin code"), which has it at `action/response_curve.py:1010`. It moved into the plugin system in `1b31f814` (2016-08-21). It was removed from develop when `98029c57` (2021-02-21, "Move not yet converted actions to a separate folder") moved the old plugin out. It was a dead placeholder for its whole life.
- Axis scaling: the R13 Remap action has `axis_scaling` (default 1.0, `v13.1:action_plugins/remap/__init__.py:331`; XML `axis-scaling` at `:400` and `:426`). It is used only in the relative branch: `value.current * (self.axis_scaling / 1000.0)` (`:221-224`). The absolute branch writes `value.current` unchanged (`:218-220`).
- Saturation or output range for absolute axes: NOT FOUND. `git grep -n -i "saturation" v13.1` returns nothing.

### develop

- Curve types: Piecewise Linear, Cubic Spline and Cubic Bezier Spline (`upstream/develop:action_plugins/response_curve/__init__.py:432-451`). The default is `spline.PiecewiseLinear()` (`:502`). The documentation lists the types at `gh_page/interface/actions.md:298-305`, Invert and Symmetric at `:308`, and the deadzone fields at `:296`. It says the curve must come before Map to vJoy (`:311-314`) and that the game should use a linear curve (`:317`).
- Presets: NOT FOUND (`git grep -n -i preset upstream/develop -- action_plugins/response_curve`).
- "Sensitivity": the word appears only in prose, at `gh_page/quickstart.md:67` ("increasing or reducing the sensitivity of particular areas"). There is no field, option or UI for it (`git grep -n -i sensitivity upstream/develop`).
- Runtime: `ResponseCurveFunctor.__call__` applies the deadzone and then the curve: `value.current = self.data.curve(dz_value)` (`:98-112`). The deadzone function moved into the plugin (`:62`). The data model has two fields only: `deadzone` and `curve` (`:501-502`).
- Dual-axis deadzone: a new action with an inner circular deadzone and an outer square deadzone (`upstream/develop:action_plugins/dual_axis_deadzone/__init__.py:53-83`). It is documented at `gh_page/interface/actions.md:114-128`.
- Axis scaling: Map to vJoy uses `self.data.axis_scaling * self.SCALING_MULTIPLIER`, still only in the relative branch (`upstream/develop:action_plugins/map_to_vjoy/__init__.py:79-87`). The documentation says "The relative axis option also allows specifying a scaling factor" (`gh_page/interface/actions.md:215`). Map to Logical Device has the same field (`action_plugins/map_to_logical_device/__init__.py:94`, `:354`).
- Saturation or absolute output range: NOT FOUND (`git grep -n -i saturation upstream/develop`).

### Ours (HEAD)

- Same three curve types (`HEAD:action_plugins/response_curve/__init__.py:493`, `:501`).
- The functor applies the deadzone and then the curve (`:83-90`).
- The deadzone maths is shared in `HEAD:gremlin/axis_shaping.py:10` (with OSC `shape()` at `:39`).
- `axis_scaling` is used only in relative mode (`HEAD:action_plugins/map_to_vjoy/__init__.py:104-110`).
- No sensitivity field, no presets, no output range. `git grep -n -i "sensitiv\|saturation\|preset"` over HEAD, excluding `claude/`, finds only the quickstart sentence.

## 2. Conditions on axis bindings; does a shaped value reach later actions?

### R13

- Conditions are activation conditions on a container (or on an action). The kinds are keyboard, joystick, vJoy and input-action. A joystick condition on an axis stores `range-low` and `range-high` (`v13.1:gremlin/base_classes.py:121-178`, with the range at `:146-150` and `:166-168`).
- In the execution graph, container conditions come before the actions (`v13.1:gremlin/execution_graph.py:297-300`). Conditions are built at `:195-228`. A failed condition skips to the next condition node (`:246-271`).
- Value flow: `ContainerCallback.__call__` makes one `Value` from the event (`execution_graph.py:46-64`). It deep-copies it once, with the comment "all others share one to propagate changes across" (`:66-68`), and passes that one object through the graph (`:76`).
- Result: inside one container, a Response Curve changes `value.current` and every later action in that container sees the change. Each container gets its own callback and its own `Value`, so a shaped value does not cross into another container.

### develop

- The Condition action accepts Joystick Axis, Button, Hat and Keyboard input (`upstream/develop:action_plugins/condition/__init__.py:364-369`). For axis input it runs `_process_axis`, which picks the true or false branch on every move (`:76-77`, `:107-119`).
- The condition kinds are VJoy, Keyboard, Joystick, Current Input and Logical Device (`action_plugins/condition/condition.py:312`, `:469`, `:556`, `:695`, `:728`). An axis uses the range comparator (`action_plugins/condition/comparator.py:66-78`).
- Value flow:
  - `ActionSequence._create_value` makes one `Value` per event (`upstream/develop:gremlin/code_runner.py:90-115`).
  - `AbstractFunctor._process_event` passes that same object to every child (`gremlin/base_classes.py:564-584`; `any([functor(event, value, properties) for functor in functors])`).
  - `RootFunctor` does the same (`action_plugins/root/__init__.py:41-47`).
  - The condition and root paths never call `Value.clone()`. It is used only by double-tap, smart-toggle and tempo (`git grep -n "\.clone()" upstream/develop -- gremlin action_plugins`).
- Result: a Response Curve inside a Condition's true branch changes `value.current`, and actions after the Condition (siblings in the root) see the shaped value. Actions in the branch see it as well.

### Ours (HEAD)

- Same model as develop. One `Value` per event (`HEAD:gremlin/code_runner.py:360-373`).
- `_process_event` loops `functor(event, value, properties)` over every child, with no copy (`HEAD:gremlin/base_classes.py:688-706`).
- `ConditionFunctor._process_axis` evaluates the condition on every move and resets the old branch when the chosen branch changes (`HEAD:action_plugins/condition/__init__.py:106-118`).
- Result: a value shaped inside a Condition branch reaches the later actions. This matters for the plan: if the sensitivity actions sit inside the Condition and the Map to vJoy sits after it, the shaped value is what gets written.

## 3. Tools that write actions for the user

- R13 "Create 1:1 mapping": `v13.1:joystick_gremlin.py:337-380`. For every axis, button and hat of the current device and mode, it adds a "basic" container with a Remap action to the next unused vJoy 1 input. It is wired at `:508-509`. It never adds curves or conditions.
- R13 Profile Creator: `v13.1:joystick_gremlin.py:253-276` asks for a "Profile to load as template". `gremlin/ui/profile_creator.py:34-38` shows all actions of that profile and lets the user bind them to new buttons, which makes a customised copy. It copies containers as they are (`profile_creator.py:82`) and does not write new kinds of actions.
- R13 Swap Devices: `joystick_gremlin.py:278-295`. It changes device references and writes no actions.
- R13 "input setup" wizard: NOT FOUND (`git grep -n -i "wizard\|input.setup" v13.1 -- '*.py'` matches no such tool).
- develop Auto Mapper: `upstream/develop:gremlin/auto_mapper.py:34-280`. It writes `MapToVjoyData` for unused vJoy axes, buttons and hats (`:15`, `:266-271`). It is called from `gremlin/ui/tools.py:29-57` (`createMappings`) and also gives Swap Devices (`tools.py:64`). It does not write Response Curve or Condition actions (`git grep -n "response\|condition" upstream/develop -- gremlin/auto_mapper.py` finds only a docstring at `:45`).
- Ours: Auto Mapping tool (`HEAD:gremlin/auto_mapping_tool.py`, `HEAD:gremlin/ui/tools.py:30`, `HEAD:qml/DialogAutoMappingTool.qml`) and Swap Devices.
- No tool in any of the three refs writes a Condition together with shaping actions. The planned Sensitivity window would be the first tool that writes Condition and curve actions for the user.

## 4. Precision, "slow mode" or axis scaling by button

- R13: no built-in feature. The only recipe is the user-plugin example described in section 5.
- develop: NOT FOUND.
  - `git grep -n -i "precision\|slow.mode\|sensitiv" upstream/develop -- '*.py' '*.qml' '*.md'` finds only `quickstart.md:67` and unrelated `.claude/skills` text.
  - `user_scripts/` holds only `README.md` and `example.py`. `example.py` shows the variable types (Bool, Float, Integer, Keyboard, Logical Device, Mode, String) and has no axis shaping.
  - `gh_page/help/faq.md` and `gh_page/technical/scripts.md` have no such recipe (same grep).
- Ours: NOT FOUND (same grep over HEAD, excluding `claude/`).
- The closest built-in method in all three refs is manual: a Condition on a button, with a different Response Curve in each branch. No documentation describes it. In develop this works for axis input because of the shared `Value` described in section 2.

## 5. R13 user-plugin example for axis curves

- `v13.1:examples/ch stick and pedals/README:15-18`: "Two sensitivity curves, one for normal flight and another one which is activated when the guns are fired. This provides a form of ESP but with direct user control over when it is active."
- `v13.1:examples/ch stick and pedals/sc.py`:
  - `default_curve` (`:24-32`): a `CubicSpline` with a softened centre ((0.25, 0.15), (0.75, 0.65)) and a full ±1 output.
  - `sniper_curve` (`:33-39`): a `CubicSpline` with its output limited to ±0.5 ((0.5, 0.175), (1.0, 0.5)). It combines a softer centre with a reduced output range, which is what the plan calls curvature plus output range.
  - `set_weapon_group` (`:79-87`): switches `active_curve` to `sniper_curve` while any fire button is held. It goes back to the default when all are released, so several buttons count as one hold.
  - Buttons 1 and 4 call it (`:112-119`). Axes 1 and 2 write `active_curve(event.value)` to vJoy X and Y (`:134-141`).
- This example is the precedent for a "precision button" in upstream: a script, not an action, and a hold (momentary) rather than a toggle.
- develop removed the `examples/` folder. `git ls-tree -r --name-only upstream/develop | grep -i example` finds only `user_scripts/example.py`.

## Commands used for NOT FOUND claims

- `git grep -n -i "sensitivity" v13.1`, `upstream/develop`, `HEAD -- ':!claude'`
- `git grep -n -i "preset" <ref> -- action_plugins/response_curve` (all three refs)
- `git grep -n -i "saturation\|axis_scaling\|scaling\b\|precision\|slow.mode\|sensitiv" <ref> -- '*.py' '*.qml' '*.md' ':!claude'` (all three refs)
- `git grep -n "\.sensitivity" v13.1`
- `git log -S"self.sensitivity"` on `v13.1`, `upstream/develop` and `1b31f814~1`
- `git ls-tree -r --name-only upstream/develop | grep -i "example\|user_plugin\|doc"`
