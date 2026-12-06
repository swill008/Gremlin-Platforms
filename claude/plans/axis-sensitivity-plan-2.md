# Axis sensitivity — plan 2 (Sensitivity window), 2026-12-05

Status: **planning only, not approved to build.** The user asked to save this
as plan 2, run a code analysis of how the current system works
(`claude/audits/2026-12-05-axis-sensitivity-analysis/`), then come back and
plan it.

## The ask (user, 2026-12-05)

"I want to be able to add sensitivity to an axis and be able to bind that to
the axis in the device bindings … so I can reduce or increase the
sensitivity of an axis easily." Later: two sensitivities on one axis, the
second chosen by pressing a button ("lets not use modes").

## What exists today (checked in code and spec page 05)

- **Response Curve**: axis action; curve types Piecewise Linear, Cubic Spline,
  Cubic Bezier Spline; drag points; Invert, Symmetric, 4 deadzone values. It
  can change sensitivity, but only by dragging points (no number).
- **Condition**: works on axis bindings; Joystick / Keyboard conditions can
  test a button or key held; runs a TRUE or FALSE list.
- **Reference**: shares one action between bindings ("one edit changes all").
- Upstream: R13 (`v13.1`) had an unused `sensitivity = 1.0` field on Response
  Curve; `develop` removed it. Neither has a sensitivity control or window.

## Plan 1 (for comparison)

A new **Axis Sensitivity** action (Curvature −50…+100, 0 = unchanged; Output
range 10–100 %; small result graph). Two sensitivities on one axis: a
Condition on a button, Axis Sensitivity "Precision" in TRUE, "Normal" in
FALSE, then the outputs. Set up by hand on the Device Bindings page.

## Plan 2 (this plan)

1. Right-click an axis on Device Bindings → new item **Sensitivity…** (axis
   rows only, after Appearance…).
2. The **Sensitivity** window opens: Shape around (Centre for sticks / One end
   for throttles); **Normal** Curvature and Output range; a graph of the
   result against the unchanged line; a **Precision mode** switch. On:
   **Precision** gets its own Curvature and Output range, and a **Precision
   button** box with **Press…** to bind any stick button or keyboard key
   (works while held).
3. **Save** writes ordinary actions to the axis: precision off → Axis
   Sensitivity (Normal) before the existing outputs; precision on → Condition
   (button held) with Axis Sensitivity Precision (TRUE) / Normal (FALSE),
   then the existing outputs, kept once (if the shaped value carries out of
   the Condition; read in code 2026-12-05: Condition passes the same `Value`
   object to its list, Response Curve sets `value.current` in place; not yet
   tried — needs a spec statement and a test).
4. Afterwards each action can be edited on the Device Bindings page, or the
   window opened again; it reads the binding back.

Mock-ups (made from the user's screenshots on request, 2026-12-05):
`claude/plans/axis-sensitivity-mockups/` — 1 right-click menu, 2 window with
Precision off, 3 window with Precision on, 4 the X Axis after Save. Picture 4's
layout of the Condition's lists is a guess, not checked.

## Open questions (my recommendation is a)

1. Plan: a) plan 2 (window + the Axis Sensitivity action it uses); b) plan 1
   now, the window later.
2. Window vs a binding changed by hand: a) show what it can read, name what it
   can't, change only its own pieces on Save; b) offer to rebuild with a
   warning; c) refuse ("Edit this axis on the Device Bindings page").
3. Precision button: a) while held (works today with Condition); b) a choice
   of While held or Press on / press off (needs a new kept on/off state).
4. Outputs: a) written once after the Condition (if the test proves the
   shaped value carries through; otherwise fall back to b and tell the user);
   b) copied into both lists.
5. Shape around Centre / One end: a) yes; b) Centre only.
6. Own deadzone: a) no (use Response Curve or Dual Axis Deadzone alongside);
   b) yes.

## Effort (quoted 2026-12-05)

About 35–45 min end to end: agent batch ~15–20 min (no timings.md row for a
builder window; rough guess) + lead checks and map ~5 min + quick tests
~7 min + build and install ~3 min (2026-11-26 rows). Plan 1 alone: ~25 min.

## Code analysis (2026-12-05, `claude/audits/2026-12-05-axis-sensitivity-analysis/`)

Read before planning resumes; its README lists what it changes in this plan:
outputs-once works today but needs a spec statement (Split Axis does the
opposite, 05 Q10); the switch applies at the next axis movement; the
precision button must be claimed; mock-up 4 is wrong (one row per binding,
"3 actions"); the window writes through the page model as one Undo step and
never while the profile runs; Save requires a button when Precision is on;
new questions on Curvature +100 (soft ~4 % centre deadzone), the One end rest
end, relative-mode Map to vJoy, and "Centre"/"Center"; spec 05 S126, S127,
maybe S142 would change. Upstream precedent: R13's
`examples/ch stick and pedals/sc.py` sniper curve on a held button.

## Answers (user, 2026-12-05: "1a, 2a, 3a, 4a, 5, do all three held, press on/press off, build stage 1")

Two stages (stage 1 the action, being built; stage 2 the window); Curvature
capped at +90; One end gets "Gentle at: Start / End"; relative mode checked in
stage 1; kept: Shape around, no own deadzone; the Precision button offers both
**While held** and **Press on / press off** (stage 2). Open for stage 2: where
the press on / press off state lives (see the chat question of 2026-12-05).
Stage 1 contract: `axis-sensitivity-stage1-contract.md`; spec 05 S80a, S151-S154.

## Stage 2 restated (2026-12-05, after "lets use real buttons")

Stage 1 built (`c3f00d32`, held). Stage 2 uses **real buttons and keys only**
(no Logical Device, nothing added to the button's own binding):

1. **Switched on** (new, shared): the input cache that keeps "down now" for
   every stick button and keyboard key also keeps on/off, flipped on each
   press while Run is on, off at Run start. Condition's button/key test:
   **Pressed** or **Switched on**. Button must be ticked in Module Setup.
   Existing private toggles that nothing else can read: Smart Toggle, Macro
   repeat Toggle, Pause/Resume Toggle, Change Mode (modes).
2. Right-click › **Sensitivity…** (axis rows, between Module Setup… and
   Appearance…, hidden while running).
3. The window: Shape around / Gentle at, Normal curve, graph, Precision mode,
   Precision curve, Precision button (Press…, Esc cancels), Works: While held /
   Press on, press off, "Saving writes" list, Cancel / Save.
4. Save writes only the axis binding, one Undo step: [Axis Sensitivity Normal,
   outputs] or [Condition(real button Pressed / Switched on) → TRUE Precision /
   FALSE Normal, outputs once]. Button required when Precision is on.
5. Reopen reads the axis back; pieces stay editable on Device Bindings.
6. The page shows one binding row ("3 actions" / "2 actions").
7. Applies from the next axis movement (Help says so).

Dropped questions: the button's existing actions (untouched), Undo across two
inputs (one input only), Logical Device. Open: hand-changed axis; Switched on
offered generally; reset at Run start; hats; spec changes 05 S126, S127, new
window and Switched-on statements, 02 input cache. Effort ~35-40 min.

Decided 2026-12-05 (user: "we will keep it as suggested"): a button's on/off
lives in the shared input cache ("Switched on"), not privately like Smart
Toggle / Macro Toggle / Pause-Resume Toggle (those switch their own actions;
here one input switches another, which only the shared cache can carry).
Help notes that Smart Toggle on the same button can disagree with Switched on.
