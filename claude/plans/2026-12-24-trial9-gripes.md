# Trial 9 gripe list (the user's own testing of the installed trial 9, from 2026-12-24 ~20:55)

The user (~21:06): "so this will be the beginning of a gripe list." Each item: the user's words, what is known, status.
Nothing is fixed until the user decides (discussion first; the user's rule of the day).

| # | The user's words | Known so far | Status |
|---|---|---|---|
| G1 | "im trying to drag an action onto the map, none will drop." | The drag starts (Qt logs the drag picture), but the drop is refused in the canvas's drop handling. The control API's insert works, and the Rust insert check allows it. A stuck Before you insert state (insertOpen) is suspected, not proven. This was FIX-LIST 53, never checked live. | Triage running (wf_0f2ea23c-178, TRIAGE-UI.md) |
| G2 | "the map zoom is clunky and wont let me zoom or pan like i want. It needs to follow the mouse and not be grabbed and centered while zooming. so i shuld be able to go beyond the edge of the screen so to speak." | The spec already says the wheel zooms at the pointer, as in the Device Mapping Editor. Suspected cause: the scroll area clamps the view to the content's edges. | Triage running (TRIAGE-UI.md) |
| G3 | "I also dont want the behaviour of a before you insert screen popup. I thought we removeed that" | The records show no removal. The Before you insert box was approved in the Stage 2 answers (picture 09; 16 S194-S196; the D questions). It asks before an insert when a flow's outputs are missing on this PC or already in use, or when the flow tests a mode the profile lacks. DECIDED ~21:10 (question 61 a): no popup; insert at once with sensible defaults and a short status bar note of what was changed (e.g. "vJoy 4 isn't on this PC: its actions now send to vJoy 1", "Created the mode Landing"); one Undo takes the drop back. Changes 16 S194-S196 when built. | Decided; on the fix list (not built yet) |
| G4 | (post-build) | Behaviour 13 failed + 1 error, picture compare 4, parity 3 + 11 errors, unit 2 (one is the J3 gate) | Triage running (TRIAGE-TESTS.md) |
