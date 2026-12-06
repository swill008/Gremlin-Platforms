# Sensitivity window redesign + preview — build contract, 2026-12-06

Approved: user 2026-12-06 "ok, that looks like it would work. build it" after mock-up
`axis-sensitivity-mockups/redesign/A3-preview-bars.png` (and A1, A2). Notes and answers:
`axis-sensitivity-window-redesign.md`. Open questions were all at their recommended a):
design A tabs ("Normal" / "Precision mode"), Stick-at table replaces the half-way sentence,
"Start from" quick picks first with the matching one lit, "Center (sticks)" / "One end
(throttles)", "Save writes" as one grey sentence, amber message beside Save with Press… lit,
preview always on while the window is open, the dot changes line at once, Stick and Output
bars, "Output now" names the other actions that change the value.
Release held: commit locally only; build and install for the user to test.

## Rules for every agent (CLAUDE.md working standard; pass on)

- Spec first: the spec pages are `claude/program-map/`; never change a spec statement's
  meaning except as listed here (DOCS owns spec edits). Change control in `.claude/CLAUDE.md`.
- NEVER run program code without a temp USERPROFILE — every command, not only tests
  (`USERPROFILE=<scratch dir>`). Tests never load real vJoy.
- Never run `find /`, `find /c`, `ls -R`, `grep -r`, `du` or `tree` from `/`, `/dev`, `/proc`
  or a whole drive (it blue-screens this PC through vJoy). Search named folders only.
- Pipe every shell command: `PYTHONUNBUFFERED=1 <command> 2>&1 | python tools/agent_log.py <AGENT>`;
  pytest with `-v`. Only run the tests for files you change. Don't commit (the lead commits).
- No artifacts. No windows on the main screen. Report start and end clock times.
- On-screen words follow `claude/glossary.md` (no plain "Gremlin": "the program" / "Gremlin-Platforms").
- New threads via `gremlin.threads`, bounded waits, `gremlin.clock`.
- One owner per file: touch only your files; ask the lead for anything else.

## A. MODEL — `gremlin/ui/sensitivity_window.py`, `test/unit/test_sensitivity_window_model.py`,
## the plugin declaration (see 3)

1. **Preview while Run is off.** `precisionLive` ("on"|"off"|"") is now set whenever the window
   has an axis open, Precision mode is on and a button is set — with Run off too. Run on: as
   today (the real `button_pressed` / `button_switched_on`, 100 ms poll). Run off:
   - While held: the same poll reads `inputs.button_pressed` / `inputs.key_pressed` (these work
     with Run off: input cache filled for every driver event, `event_handler.py:263`, keyboard
     hook always on, `event_handler.py:151/454`; claim gate applies, S43).
   - Press on, press off: the window's own preview on/off (`_preview_switched: bool`), off at
     `open()` and when the button or Works changes; flipped by each press of the precision
     button heard on the claimed feed (`InputModuleRuntime().event` for stick buttons,
     `.key_event` for keys — connect key_event while the window has an axis open, not only
     during capture; capture still takes precedence: a press during capture is never a flip).
     Never saved; never touches `input_cache`.
   - The dot changes line at once (the QML already follows `precisionLive`).
   New property `previewing: bool` = Run off and precisionLive != "" (for the "Preview only" line).
2. **Output now.** `outputNow: float` (−1..1, NaN when no live value) =
   `axis_shaping.sensitivity(liveValue, curve in use)` where the curve in use is Precision when
   `precisionLive == "on"`, else Normal, using the window's unsaved values and shape.
   Notify with `liveChanged`.
3. **Left-out actions.** `leftOut: list[str]` = display names of the axis's other actions
   (those in `otherActions`, not the window's own pieces) that change the axis value.
   No hard-coded type list (design for change): each action declares it. Add to the action
   base class (find it: `AbstractActionData` or similar in `gremlin/base_classes.py` /
   `gremlin/actions.py`) a method `changes_axis_value(self) -> bool` defaulting False; override
   True in the axis plugins that reshape the value (check each axis-capable plugin in
   `action_plugins/`: e.g. Response Curve, Axis Sensitivity, Dual Axis Deadzone, Split Axis,
   anything that sets `value.current` to something other than what it got), and in
   Map to vJoy return True only for relative mode (S153). Add a guard test that lists every
   plugin whose `input_types` include `JoystickAxis` with its answer, so a new axis plugin
   must be looked at. Report the list you chose to the lead.
4. **Stick-at table.** `stickTable: list[dict]` = rows `{"name": "Normal"|"Precision",
   "curve": "normal"|"precision", "values": [int, int, int, int]}` — output % (rounded,
   signed for Center, 0..100 for One end) at stick 25/50/75/100 % of travel (Center: x = .25,
   .5, .75, 1; One end: travel from the rest end, so x = −1 + 2·p). Precision row only when
   Precision mode is on. Replaces `halfwayText` (remove it and its tests; unreleased, no shim).
5. **Matching quick pick.** `normalPick: str` / `precisionPick: str` = the Quick pick name whose
   values equal the curve's (Linear, Gentle, Very gentle, Half speed) or "".
6. `writesSentence: str` — one sentence: "Save writes: Axis Sensitivity (Normal), then your
   <outputs>, kept as it is." / "Save writes: Condition (<button> held|switched on) → Axis
   Sensitivity Precision / Normal, then your <outputs>, kept as they are." Keep `writesLines`
   only if a test or the e2e needs it; otherwise remove.
7. Keep every existing slot/property name otherwise.

## B. QML — `qml/SensitivityWindow.qml`, `qml/SensitivityWindowGraph.qml`,
## `test/unit/test_sensitivity_window_ui.py`, `test/unit/sensitivity_window_smoke.py`

Layout per `claude/plans/axis-sensitivity-mockups/redesign/A1-tabs-normal.png`,
`A2-tabs-precision.png`, `A3-preview-bars.png` (look at them):
- Top: **Shape around** ○ **Center (sticks)** ○ **One end (throttles)**; **Gentle at** Start/End
  (One end only), as today.
- Left: the graph (bigger), then the **Stick** and **Output** bars beside it (vertical, from the
  middle for Center, from the bottom for One end; Stick in `Style.live`, Output in the colour of
  the curve in use; label and % under each; hidden with no live value), the key (Normal,
  Precision, Unchanged), the line "Output now: N % · Precision: on (<button> held)" (Precision
  part only when precisionLive set; "(before <leftOut names joined ', '>)" after the % when
  leftOut is not empty), the grey line "Preview only: nothing is sent to vJoy until Run." while
  `previewing` or Run is off, and the Stick-at table (`stickTable`: header "Stick at 25 % 50 %
  75 % 100 %", one row per curve in its colour).
- Right: a TabBar like `qml/WindowScreenSaverMode.qml`'s: **Normal** | **Precision mode**.
  Normal tab: grey line "Used when the precision button is not on." ; **Start from** Linear /
  Gentle / Very gentle / Half speed (the matching one, `normalPick`, shown checked/accent);
  heading **Fine-tune**; Curvature slider + box with one help line "0 is unchanged. Higher:
  gentler near the center, quicker at the edges." (One end: "…near the gentle end…");
  Output range slider + box + % with "Full stick gives this much output." (One end: "Full
  throttle…").
  Precision mode tab: the **Precision mode** switch ("Use a Precision curve", grey
  "Optional. A second curve, used while the button below is on."); **Precision button** box +
  **Press…**; **Works** While held / Press on, press off; then Start from and Fine-tune as the
  Normal tab (shown only when the switch is on).
- Bottom: **Also use for** ticks; "Also on this axis: …" (as today, grey); the
  `writesSentence` in grey normal text (not red, not monospace); **Remove sensitivity**,
  **Cancel**, **Save** bottom right; the save problem in amber (`Style` warning colour; find
  it) right beside Save, and **Press…** highlighted (accent) when the problem is the missing
  button.
- Keep all objectNames the tests use; add objectNames for new parts (tabs, bars, outputNow,
  stickTable, preview line). Update `test_sensitivity_window_ui.py` and the smoke for the new
  layout (tabs switch, bars show/hide, amber message, no half-way text). Check the window at
  the program's usual sizes off-screen (no windows on the main screen).

## C. E2E — `test/unit/test_sensitivity_window_e2e.py`

Add, on the real path (model + claimed feed + input cache, fake vJoy):
- Run off, While held: press the precision button (claimed) → `precisionLive == "on"`,
  `outputNow` follows the Precision curve; release → "off"; nothing written to vJoy.
- Run off, Press on, press off: press → on, release → stays on, press → off; the real
  `button_switched_on` stays False (input cache untouched).
- An unclaimed button never turns the preview on.
- Run on: unchanged real behaviour (already covered? add if not: the dot follows the real state).
- A test that the dot's curve (QML `dotOnPrecision`) follows `precisionLive` (if QML-level, ask
  QML owner to put it in the UI test instead).
Prove at least the first test fails on HEAD (f33e4ddb) before MODEL's change.

## D. DOCS — `claude/program-map/05-actions-editors.md` (+ 02 if touched), `claude/glossary.md`,
## `qml/help/device_bindings_actions.js`, program map README counts, this plan's notes

- S155 changed: the window's layout (Normal / Precision mode tabs; Start from quick picks with
  the matching one lit; Fine-tune; the graph with Stick and Output bars, Output now, the
  Stick-at table replacing the half-way readout; Center (sticks) / One end (throttles); "Save
  writes" sentence; amber save problem beside Save).
- S160 changed + new statement(s): the preview — with Run off the window shows Precision on/off
  from the button (held: the button's state; press on/press off: the window's own preview
  on/off, off when the window opens, never saved), the dot and Output change line at once,
  nothing is sent to any output; with Run on it shows the real state. Output now names other
  actions that change the value (each action declares `changes_axis_value`; Map to vJoy only in
  relative mode).
- Record the decision (D-05-SENSITIVITY-PREVIEW) in section 12 with the user's words.
- Sections 2-5, 10 (gap SENSITIVITY-WINDOW-LIVE stays open until the user tries it), 11 tests.
- Glossary: Start from, Fine-tune, Precision mode (tab), Center (sticks), One end (throttles),
  Output now, Stick / Output bars, Preview only, Stick at (table). Remove "Quick picks" as an
  on-screen label if it is no longer shown (keep the pick names).
- Help topic for the window: rewrite for the new layout and the preview (always on; nothing sent
  until Run; at Run the switch applies from the next stick movement).
- Grep tests for the old words ("Half-way gives", "Quick picks", "Saving writes these actions")
  and list any outside your files to the lead.

---

# Round 2: Advanced curve (Response Curve) — user 2026-12-06 "ok, build that. save the plan and start the build."

Answers (all recommended a): 1 Output now also names Map to Logical Device in relative mode;
2 a Basic / Advanced choice on each tab; 3 Advanced edits a private copy written on Save (Cancel
discards, Save one Undo step); 4 Basic → Advanced starts as the Basic curve turned into points;
5 Advanced → Basic asks first ("Your custom curve will be replaced"). Mock-up:
`axis-sensitivity-mockups/redesign/A4-advanced-curve.png`. Round 1 (sections A-D) still applies;
section A is built (uncommitted).

One owner for curves: the Response Curve maths, data and editor stay in
`action_plugins/response_curve/` and `gremlin/spline.py`; the window borrows them.

## E. SHAPE — `gremlin/sensitivity_shape.py`, `test/unit/test_sensitivity_shape.py`,
## `gremlin/axis_shaping.py` (+ its test file), `gremlin/ui/binding_catalog.py` only for the summary

- `recognise()` accepts, in each curve slot (the lone first action, or the Condition's TRUE /
  FALSE lists), either one Axis Sensitivity **or** one Response Curve action. The returned dict
  keeps its keys; `"normal"` / `"precision"` are the action objects as today (either kind).
  Add `"normal_kind"` / `"precision_kind"`: "basic" | "advanced" (None for precision when off).
  A Response Curve elsewhere (not in a slot) stays one of `"others"`.
- `basic_to_points(*, shape, gentle_end, curvature, output_range, count=9) -> list[tuple[float, float]]`
  in `gremlin/axis_shaping.py`: points on the Basic curve over x = −1..1 (evenly spaced,
  including both ends), for a Piecewise Linear curve (question 4).
- Row summary (S160): Advanced slots read "Sensitivity (Advanced)" or per slot as the lead
  approves — propose wording in your report; keep current wording for Basic.
- Tests first (fail on old code).

## F. MODEL (round 2) — `gremlin/ui/sensitivity_window.py`, `test/unit/test_sensitivity_window_model.py`,
## `action_plugins/response_curve/__init__.py` (+ its tests)

- Per curve: `normalKind` / `precisionKind` ("basic"|"advanced"); slot
  `setKind(curve: "normal"|"precision", kind: str) -> bool`. Basic → Advanced: a private
  Response Curve data object (not in the profile) with a Piecewise Linear curve through
  `basic_to_points(...)` of the current Basic values, deadzone default. Advanced → Basic: drops the
  private copy (the QML asks the user first) and keeps the Basic values the tab had.
- `normalCurveEditor` / `precisionCurveEditor`: QObject the window's QML gives to
  `ResponseCurveAction.qml` as `action` (a `ResponseCurveModel` or a subclass/adapter on the
  private copy), None when Basic. Edits change only the private copy; they mark the window
  changed and refresh the graph, bars, Output now and Stick-at table (`liveChanged` and the
  graph signals). Make `ResponseCurveModel` work on a data object with no binding (the window's
  copy) without changing how it works in the action editor; one owner — no second curve editor.
- Value of an Advanced curve: one shared function in `action_plugins/response_curve/__init__.py`
  (e.g. `response_value(data, x)`: deadzone, then curve, exactly as `ResponseCurveFunctor`), and
  the functor calls it too.
- `open()` reads Advanced slots back (SHAPE's `recognise`; copy the Response Curve data so the
  window edits a copy). `save()` writes a Response Curve action (copy of the private data) in
  that slot instead of Axis Sensitivity; Basic slots write Axis Sensitivity as today. One Undo
  step; Cancel / closing without Save leaves the profile untouched (S127).
- `writesSentence` names "Response Curve (Normal)" / "(Precision)" for Advanced slots.
- `normalPick` / `precisionPick` are "" for Advanced. `stickTable`, `graphNormal`/`graphPrecision`,
  `outputNow` use the shared value function for Advanced.
- Also on this axis / leftOut: the window's own Response Curve in a slot is not "other".
- Tests first: kind switch, conversion through points, private copy (profile untouched until
  Save), Cancel, Save writes Response Curve, reopen reads it back, one Undo step, values match
  the functor.

## G. QML (round 1 section B plus) — `qml/SensitivityWindow.qml`, `qml/SensitivityWindowGraph.qml`,
## `test/unit/test_sensitivity_window_ui.py`, `test/unit/sensitivity_window_smoke.py`

- Section B layout, plus on each tab under the grey line: **Curve** ○ **Basic** ○ **Advanced
  (Response Curve)**, grey "Your own points, curve type and deadzone." Advanced shows a
  **Response Curve** heading and the real editor: a `Loader` of
  `action_plugins/response_curve/ResponseCurveAction.qml` with `action: _model.normalCurveEditor`
  (or precision) in place of Start from and Fine-tune. Advanced → Basic asks first: "Replace
  your custom curve?" / "Your custom curve will be replaced by the Basic curve.", button
  **Replace**, then `setKind`.
- Model property names from round 1 as built: `previewing`, `outputNow`, `leftOut`, `stickTable`,
  `normalPick`, `precisionPick`, `writesSentence` (no `writesLines`, no `halfwayText`);
  `precisionLive` is now set with Run off too (drop the `running &&` at line ~508).

## H. E2E — `test/unit/test_sensitivity_window_e2e.py`

Section C, plus: Advanced Normal saved → profile holds a Response Curve in the FALSE list →
Run → fake vJoy gets the Response Curve's value; Cancel after editing an Advanced curve leaves the
profile unchanged; reopen reads Advanced back; Basic → Advanced → Save gives the same output
(within point spacing) as the Basic curve.

## I. DOCS — section D plus

S155 (Curve Basic / Advanced, the editor), S156 (Save writes a Response Curve for Advanced),
S157 (reads Axis Sensitivity or Response Curve in a slot back), D4 changed (Advanced brings Response
Curve's deadzone; Basic still has none), Output now names Map to Logical Device in relative mode
too, decisions D-05-SENSITIVITY-PREVIEW and D-05-SENSITIVITY-ADVANCED with the user's words,
glossary (Basic, Advanced (Response Curve)), Help. Map sections for every file the other agents
touch (ask them / read their reports via the lead).
