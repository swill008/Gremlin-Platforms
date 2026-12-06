# Axis sensitivity — stage 2 plan: the Sensitivity window

Status: **planning only, not approved to build** (2026-12-05).
History and earlier options: `axis-sensitivity-plan-2.md`.
Code analysis: `claude/audits/2026-12-05-axis-sensitivity-analysis/`.

---

## 1. Where we are

| Item | State |
|---|---|
| Stage 1: the **Axis Sensitivity** action | Built, installed, local commit `c3f00d32` (held for the next release) |
| Stage 2: the **Sensitivity window** | This plan |

## 2. Decisions already made

| # | Decision |
|---|---|
| D1 | Two stages: the action first (done), the window second |
| D2 | Curvature −50 to +90; Output range 10–100 % |
| D3 | Shape around **Center** / **One end**; One end has **Gentle at Start / End** |
| D4 | No deadzone of its own |
| D5 | Precision is optional; its button works **While held** or **Press on, press off** |
| D6 | Real stick buttons and keyboard keys only — no Logical Device |
| D7 | The precision button's own binding is never touched |
| D8 | A button's on/off lives in the shared input cache ("Switched on"), not privately like Smart Toggle |
| D9 | No Health check for Precision |

## 3. What stage 2 adds

### 3.1 Switched on (new, shared)

- The input cache already keeps "down right now" for every stick button and keyboard key.
- It will also keep **on / off** for each, flipped on every press while Run is on.
- Condition's button / key test gets a second choice: **Pressed** (today) or **Switched on** (new).
- Help notes: Smart Toggle on the same button can disagree with Switched on.

### 3.2 The menu item

- Right-click an axis on Device Bindings › **Sensitivity…**
- Axis rows only, between **Module Setup…** and **Appearance…**
- Hidden while the profile runs (as Add Action is)

### 3.3 The Sensitivity window (one axis)

| Part | Contents |
|---|---|
| Shape | **Shape around** Center / One end; **Gentle at** Start / End |
| Normal | **Curvature**, **Output range** |
| Graph | Normal (and Precision when on) against the unchanged line |
| Precision mode (optional switch) | Precision **Curvature** and **Output range**; **Precision button** with **Press…** (stick button or key, hold Esc to cancel); **Works:** While held / Press on, press off |
| Bottom | "Saving writes these actions" list; **Cancel**, **Save** |

### 3.4 What Save writes (only the axis's binding, one Undo step)

| Precision | Actions written to the axis |
|---|---|
| Off | Axis Sensitivity (Normal) → your outputs |
| On | Condition (real button: Pressed or Switched on) → TRUE: Axis Sensitivity (Precision) / FALSE: Axis Sensitivity (Normal) → your outputs, once |

- Save needs a button when Precision is on.
- Reopening the window reads the axis back.
- Every piece stays editable on the Device Bindings page.
- The axis shows as one binding row: "2 actions" (Precision off) or "3 actions" (on).
- The new sensitivity applies from the next axis movement after the button press (Help says so).

### 3.5 Upstream

| | R13 | develop | Ours after stage 2 |
|---|---|---|---|
| Condition "Pressed" on a button | no | yes | yes |
| Condition "Switched on" | no | no | **new** |
| A sensitivity window | no | no | **new** |

## 4. Effort

| Scope | Total | Made of |
|---|---|---|
| Stage 2 without extras | ~35–40 min | agents ~15–20 (rough guess, no timings row for a builder window) + lead checks ~5 + quick tests ~9 + build and install ~3 (2026-12-05 rows) |
| With extras 1–4, 6, 7 | ~50–55 min | as above + ~15 for the extras (rough guesses) |

## 5. Open questions (recommended answer is always a)

**1. Add a live dot on the graph showing where the stick is now?**

- a) **Yes** (recommended)
- b) **No**

**2. Add a half-way readout under the graph (e.g. "Half-way gives 30 % output")?**

- a) **Yes** (recommended)
- b) **No**

**3. Show a summary on the axis row on Device Bindings (e.g. "Sensitivity · Precision: Button 5")?**

- a) **Yes** (recommended)
- b) **No**

**4. Add a Remove sensitivity button to the window?**

- a) **Yes** (recommended)
- b) **No**

**5. Add "Also use for" other axes (one shared sensitivity for X and Y)?**

- a) **Yes** (recommended)
- b) **No**

**6. Add Quick picks (Linear, Gentle, Very gentle, Half speed)?**

- a) **Yes** (recommended)
- b) **No**

**7. Show precision on/off in the trace and live in the window?**

- a) **Yes** (recommended)
- b) **No**

**8. Add a Help recipe for a sound when precision switches?**

- a) **Yes** (recommended)
- b) **No**

**9. Check the precision button at Press… and say when Gremlin isn't reading it?**

- a) **Yes** (recommended)
- b) **No**

**10. What does the window do with an axis you changed by hand?**

- a) **Show what it reads; change only its own pieces on Save** (recommended)
- b) **Offer to rebuild, with a warning**
- c) **Refuse**

**11. Offer Switched on in Condition everywhere, not only through the window?**

- a) **Yes, everywhere** (recommended)
- b) **Only through the window**

**12. When does a button's on/off reset?**

- a) **To off each time Run starts** (recommended)
- b) **Keep it until the program closes**

**13. Do hats get Switched on too?**

- a) **No, stick buttons and keys only** (recommended)
- b) **Yes**

**14. Spec 05 S126: add the Sensitivity… item to the axis row menu?**

- a) **Approve** (recommended)
- b) **Change it**

**15. Spec 05 S127: the window's Save is one Undo step?**

- a) **Approve** (recommended)
- b) **Change it**

**16. Spec 05: new statements for the window (sections 3.3 and 3.4)?**

- a) **Approve** (recommended)
- b) **Change them**

**17. Spec 05: Switched on as a Condition test?**

- a) **Approve** (recommended)
- b) **Change it**

**18. Spec 02: the input cache keeps each button's and key's on/off?**

- a) **Approve** (recommended)
- b) **Change it**

**19. Health "missing button" to-do (separate from stage 2)?**

- a) **To-do: a bound button that no longer exists on a plugged-in stick** (recommended)
- b) **To-do that also covers "bound but not ticked"**
- c) **No to-do**


## 6. Answers (user, 2026-12-05: "ok for all except: 8, no; 19, no")

- 1-7: a) yes — live dot, half-way readout, row summary, Remove sensitivity, Also use for, Quick picks, precision shown in the trace and live in the window.
- 8: b) no Help recipe for a sound.
- 9: a) check the button at Press….
- 10: a) show what it reads; change only its own pieces on Save.
- 11: a) Switched on offered everywhere in Condition.
- 12: a) reset to off at Run start.
- 13: a) stick buttons and keys only (no hats).
- 14-18: a) spec changes approved (05 S126, S127, window statements, Switched on in Condition; 02 input cache on/off).
- 19: c) no Health to-do.

Status: plan settled; not started — waits for the user's "build".
