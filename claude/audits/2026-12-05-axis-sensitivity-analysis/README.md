# Axis sensitivity — how the current system works (2026-12-05)

Read-only code analysis for plan 2 (`claude/plans/axis-sensitivity-plan-2.md`):
six parallel agents, 19:26-19:33. Facts are marked VERIFIED (read in code,
with file:line) or UNVERIFIED.

| File | Covers |
|---|---|
| `01-value-flow.md` | Driver event to vJoy; one `Value` per event per binding; a value shaped inside a Condition list reaches later actions (throwaway test passed); the axis binding does not run on the button press; how "held" is read; claim gate |
| `02-actions-and-storage.md` | Plugin definition and auto-registration; profile XML; Reference sharing; checklist of everything that must name a new action |
| `03-device-bindings-ui.md` | Right-click menu (`control_menu.js`), where a Sensitivity… item fits; one row per binding, not per action; Add Action; edit lock while running; Bindings [n] counts actions |
| `04-builders-undo-capture.md` | Auto Mapping Tool's writes; Undo lives in the page model (one step per `_set_sequences`); no tool markers; `InputListenerModel` capture; building a Condition in code |
| `05-curves-and-graph.md` | Value range −1..1 after calibration; the formula is monotonic only for Curvature −50..+100; +100 acts as a ~4 % soft deadzone; One end mode and Invert order; new small graph, reuse grid images; live dot source |
| `06-upstream.md` | R13 / develop / ours table; R13's `sensitivity = 1.0` never used; R13's `examples/ch stick and pedals/sc.py` "sniper" curve on a held button is the only precedent |

## What it means for plan 2

1. Outputs written once after the Condition work today (01, 02, 06 agree) but no spec statement says so, and Split Axis deliberately does the opposite (05 Q10): needs a new statement and a test.
2. The new sensitivity applies at the next axis movement, not at the button press (01).
3. The precision button must be claimed by an input module, or Condition always reads it as not pressed (01).
4. Mock-up 4 is wrong: the page shows one row per binding ("3 actions", Bindings [3]); a Condition's lists appear only in the action pane (03).
5. The window must write through the page model as one Undo step, refuse while the profile runs, and close an open action pane first (03, 04).
6. The window can recognise its own pieces only by shape and type; action labels can be renamed (04).
7. Save must require a Precision button when Precision is on: an empty Condition is dropped on save (04).
8. New questions: Curvature +100 soft deadzone (keep or cap); One end rest end (choose or Invert first); relative-mode Map to vJoy and sensitivity (unchecked); "Centre" vs "Center" in the glossary (02, 05).
9. Spec statements that would change: 05 S126 (row menu), S127 (Undo), maybe S142 (target boxes) (03).
