page: 16
section: 2
- `test/behaviour/test_flow_central_gates.py` (new, 423 lines; branch `s2/gates-e2e`; Spec: 16 S70-S73, S75, S102, S107, S109): the central box end to end on the real program in test mode (the editor read through `window.read`; Mode, Claim and Pause gates, live words, Module Setup, nothing saved, diffed or put in History).

page: 16
section: 3
- The central box's end-to-end test (`test/behaviour/test_flow_central_gates.py`) owns nothing in the program; it drives the control API (`window.open`, `window.read`, `modes.switch`, `run.pause`, `input.simulate`, `flowEditor.gate.open`, `profile.save`, `profile.diff`, `history.list`).

page: 16
section: 4
- No entry point: the test starts its own program (`Program`) in test mode.

page: 16
section: 10
- GATES-E2E assumptions to settle at the batch build: a gate's own items follow its `flowCentralGate:` item in `window.read`'s flat list; the second device's path is drawn after the stick's (path 8); `input.simulate` works while paused; the Module Setup window's title holds "Module Setup".

page: 16
section: 11
- GATES-E2E (`s2/gates-e2e`, 6 tests in `test/behaviour/test_flow_central_gates.py`; each fails on the T2 head because no `flowCentralGate` object exists there): S70, S71, S75 [test: py:test_the_mode_gate_and_one_claim_gate_are_drawn_once]; S107 [test: py:test_a_press_in_this_mode_shows_no_reason]; S73, S107 [test: py:test_another_mode_makes_the_paths_not_run_and_says_why]; S75, S107, S109 [test: py:test_pause_draws_one_pause_gate_after_the_claim_gate]; S72 [test: py:test_double_click_gesture_opens_the_sticks_module_setup]; S72, S97, S102 [test: py:test_nothing_of_the_box_is_saved_diffed_or_put_in_history].
