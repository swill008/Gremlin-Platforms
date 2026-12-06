# Sensitivity window — redesign ideas (2026-12-06, planning only)

User, 2026-12-06: "give me ideas for a better gui here. this is difficult to understand.
also use image generation with what the program can actually build."

Mock-ups (built from crops of the real window and Screen Saver Mode's tabs, so every
control is one the program already has): `axis-sensitivity-mockups/redesign/`
A1-tabs-normal.png, A2-tabs-precision.png (design A), B-side-by-side.png (design B).

What makes today's window hard (stage 2 build, `f33e4ddb`):
1. Normal and Precision repeat the same block stacked, so the window is long and alike.
2. Curvature numbers mean nothing alone; the one half-way sentence wraps under the graph.
3. The graph is small and far right, away from the controls it shows.
4. "Saving writes these actions" is red code text, so it reads as an error.
5. The problem message is red, bottom left, far from the greyed Save.
6. Precision button: "None" far from Press…; "Works:" not lined up.
7. Quick picks sit under the sliders, though most people would start with them.

Ideas (in both designs): graph left and bigger with the live dot; a Stick-at
25/50/75/100 % table under it; Quick picks first ("Start from"), the picked one lit;
sliders under "Fine-tune" with one help line each; Precision button, Press… and Works
together; "Save writes" as one grey sentence; Also use for at the bottom.
Design A: Normal / Precision tabs (TabBar as Screen Saver Mode). Design B: Normal and
Precision as two columns side by side.

Status: questions to the user; nothing approved.

## User, 2026-12-06 (follow-up)

- Likes the redesign. Precision tab label: just "Precision mode" (no button in the tab).
- Live dot should follow the Precision line when precision is on. Checked in code:
  `qml/SensitivityWindow.qml:490` `dotOnPrecision: _model.precisionLive === "on"`;
  `precisionLive` is set only while Run is on (`sensitivity_window.py` `_sync_poll`:
  `want = running and precision_on and button`). So while stopped (when the window is used
  for editing) the dot never switches; while running it should, but no test checks the dot
  itself and it has not been tried live. Spec S155/S160 say the live Precision state shows
  only while running. Open question to the user: switch the dot while stopped too.

## User, 2026-12-06 (preview)

- Preview inside the window, no Test button: on whenever the window is open (answer to
  "how does the preview start": a, always on).
- Asked whether the dot moves slower/faster to show the curve. Checked
  `qml/SensitivityWindowGraph.qml:132-146`: dot x = stick position, y = curve value at that
  x (`valueAt`), redrawn about 30 times a second (`_live_timer` 33 ms), no animation. The dot
  rides the curve in step with the stick; the sensitivity shows in how far the dot moves up
  and down, not in time (the action changes how far, never how fast). Offered: Stick and
  Output bars beside the graph.
- Mock-up A3-preview-bars.png: Precision mode tab, preview on, Stick and Output bars beside the graph, "Output now" line.
- Mock-up A4-advanced-curve.png: Normal tab, Curve Basic / Advanced (Response Curve) with the Response Curve editor inside (user asked 2026-12-06; recommendation, not approved).

## Approved to build (user, 2026-12-06)

"ok, that looks like it would work. build it" (redesign, preview, bars, all open questions at a)
and "ok, build that. save the plan and start the build." (Advanced curve, questions 1-5 at a).
Build contract: `axis-sensitivity-redesign-contract.md`.
- User 2026-12-06 "a": a hand-added Response Curve alone at the start of an axis binding is read
  by the window as its Advanced Normal curve (kept in place on Save). Row summary wording
  "(Advanced)" still pending.
