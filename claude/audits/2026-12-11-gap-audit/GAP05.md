# GAP05: page 05 (actions and editors), section 10 gap audit, 2026-12-11

Open gaps checked against today's code. Gaps already closed, fixed or struck
through were skipped (including the three struck-through rows still marked
"pending the user's test": QT-LOG-BINDING-REMOVAL, RESPONSE-CURVE-HANDLE-DRAG-TWICE,
RESPONSE-CURVE-STUCK-CLICKS).

### 05 G5 — sentence-case type labels; `_TYPE_FILTERS` a second copy of plugin names
Verdict: FIXED
Proof: `gremlin/ui/binding_catalog.py:59-61` `type_filter_names` returns `_TYPE_FILTER_TEXT.get(key) or action_name(tag)`; `_TYPE_FILTERS` (`:36-45`) holds only filter keys and action tags, the words come from the plugin's `name` (`action_name`, `:51-56`). Commit ae635492 "Catch-up batch 3: text, glossary, help and clean-up". `test_type_box_no_actions_ad9.py` (2) passed 2026-12-11.

### 05 G8 — macro stuck-driver key held; relative-axis loop survives quick Stop/Run (AU-117)
Verdict: FIXED
Proof: `gremlin/macro.py:161-167` `_wait_for_step_in_flight` ("Bounded: a step stuck in a driver must not freeze Stop."); `action_plugins/common.py:108-115` `_current` requires `run_scope.alive(run)` and the loop's own token. Tests passed 2026-12-11: `test_audit3_run_stop.py::test_stop_during_a_step_in_progress_ends_the_macro`, `::test_a_step_stuck_in_a_driver_ends_the_other_macros`, `::test_the_logical_device_relative_loop_ends_with_stop`, `test_batch1_run_callers.py::test_the_vjoy_relative_loop_ends_with_stop_and_run_again`.

### 05 G12 — pane OK overwrites changes made while it was open (Q8)
Verdict: FIXED
Proof: `gremlin/profile.py:832-836` `if now is None or bindings_fingerprint(now) != draft.base: raise DraftOutdated(...)` (added in d68f4d88 "Catch-up batch 1: Run lifecycle, module file store and action Library"); `gremlin/ui/control_layout.py:1497-1504` catches it, shows the notice, returns -1. `test_audit3_actions_undo.py::test_ok_after_the_input_changed_under_the_pane_writes_nothing` passed 2026-12-11.

### 05 G22 — binding warnings use `time.time()` (RB11, Q19)
Verdict: FIXED
Proof: `gremlin/ui/profile.py:608` `now = clock.monotonic()`; no `time.time()` left in that file (Grep). Changed in e414d0b3 "Audit fixes F1-F4: data safety, threads, leaks, AD1-AD10, T1, L1, dead code, test guards".

### 05 R11c — (residual) a device swap doesn't update a raw Joystick step
Verdict: VALID
Proof: `gremlin/macro_raw.py` `RawMacroStep(AbstractAction)` defines no `swap_uuid`; the inherited `AbstractAction.swap_uuid` returns False (`gremlin/macro.py:511-513`); Swap Devices calls `a.swap_uuid(...)` on every action (`gremlin/swap_devices.py:123-128`), so a kept unreadable step's saved XML keeps the old device id. The rest of R11c (S117) is fixed (8941bea0).

### 05 SENSITIVITY-WINDOW-STALLED — window stops updating after Advanced then Basic
Verdict: USER
Proof: never reproduced off-screen; error tracing added (01 S98a, 05 S173); needs the user's live test.

### 05 RESPONSE-CURVE-END-POINTS-STOP — right-half and end points don't drag the full range
Verdict: USER
Proof: not reproduced off-screen by RCEND (2026-12-06); needs the user's live drag test with Window trace.

### 05 AXIS-SENSITIVITY-LIVE — S151-S154 untried live
Verdict: USER
Proof: hands-on check with the user's sticks; built and tested off-screen only.

### 05 SENSITIVITY-WINDOW-LIVE — S155-S165 untried live
Verdict: USER
Proof: hands-on check with the user's sticks and buttons; built and tested off-screen only.

### 05 SENSITIVITY-FROM-CARD — Sensitivity… on the input module card menu
Verdict: USER
Proof: parked planned feature; needs the user's answers to Q21-Q23 and a build go (`claude/plans/sensitivity-on-cards-and-disconnected-cards.md`).

## Follow-up (lead's request, 2026-12-11)

- Section 7 RB11: marked FIXED 2026-12-11 (gap audit), `ui/profile.py:608` `clock.monotonic()`, e414d0b3.
- Section 7 RB12: marked FIXED 2026-12-11 (gap audit), `binding_catalog.py:59-61`, ae635492; note kept that `_TYPE_FILTERS` (`:36-45`) still lists which tags get a Type box entry.
- "Open tracker items": a note says the tracker was archived 2026-11-21 (`claude/archive/2026-11-21-tracker/`) and the list is a record only; AU-116, AU-117 and AU-118 struck through and closed by G7, G8 and G1. AU-119, N22, C9 and the test-plan items were left as they are.
