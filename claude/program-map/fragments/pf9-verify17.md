page: 16
section: 2
- FIX-HOLDS (`pf9/verify17`, 2026-12-24, written without cargo, not yet built; Spec: 16 S10, S11, S12; 05 S56, S89; 06 S191): `native/crates/actions/src/chain.rs` (`pressed`: the step each press under way went to, by the source that pressed it, read from `ActionContext::hold_source`; a release ends the step of its own press; the chain moves on only from the step it is at, so of two presses that shared a step the first release moves it on and the other only ends the step), `native/crates/actions/src/tempo.rs` (`Held` and `LeftHeld`, shared with Double Tap: what a reset found held stays held by the source whose press held it, and that source's next release lets it go; `held_points`, the one list of what each state holds, read by the release and by the reset; `press_source`), `native/crates/actions/src/double_tap.rs` (the same: `held_points`, `press_source`, `left`). `waits_for_end` is also true while a reset left something held. No core change.

page: 16
section: 3
- FIX-HOLDS (`pf9/verify17`; Spec: 16 S10, S12; 06 S191): what a Tempo or Double Tap state holds is owned by that box's `held_points`; what a reset left held, and its release, by `tempo::LeftHeld`; who pressed is `ActionContext::hold_source`, also for the Chain's step of each press.

page: 16
section: 10
- **PF9-HOLDS** (2026-12-24, closed 2026-12-24 by FIX-HOLDS on `pf9/verify17`, not yet built; S10, S11, S12; 05 S89; 06 S191; check-stage1 FIX-LIST item 17): one Chain, Tempo or Double Tap fed by two controls could leave a vJoy button held. The Chain kept one pressed step for the whole box, so with control 1 and control 2 both on step 1 the first release cleared it and the second release went to step 2, leaving step 1 held by the second control. A Tempo or exclusive Double Tap reset by the second control's press went back to the start without ending what the first control's press held, and both releases then found it waiting and sent nothing. The same for one press that reaches a Tempo twice (S12). Now the Chain remembers the step of each press by its source, and a reset keeps what the sequence held for its source's release (section 2).

page: 16
section: 10
- **PF9-HOLDS-2** (2026-12-24, open; S10, S12; 06 S191; found by FIX-HOLDS): with three controls on one Tempo or Double Tap, a release of the control whose press reset the box (it holds nothing there) still goes to the box's state machine, so if a third control has started a new sequence in between, that release ends the third control's sequence and the third control's hold stays. Control 1 presses, control 2 presses (reset), control 3 presses (a new sequence), control 2 lets go: on press, control 3's short press stays held. A fix would let only the release of the sequence's own press end it (a stray release, whose press the box never saw, keeps today's behaviour); not built, it waits for the lead.

page: 16
section: 10
- **PF9-HOLDS-3** (2026-12-24, decided by FIX-HOLDS as the smallest reading of 05 S89, to be confirmed; S10): two controls on one Chain whose presses share a step (the second pressed before the first let go): the first release ends the step for its control and moves the chain on; the other release ends the step and leaves the chain where it is. The other reading, each release moving the chain on, would skip the next step after a shared one.

page: 16
section: 11
- FIX-HOLDS (`pf9/verify17`; Spec: 16 S10, S11, S12; 05 S89; 06 S191), in `actions::map_to_vjoy::tests` (one box fed by two controls through the real Map to vJoy hold counts; another input's taps on Buttons 5 and 6 find any hold left behind): VERIFY-17's `rs:actions::map_to_vjoy::tests::a_shared_chain_ends_each_step_with_the_release_of_its_own_press`, `rs:actions::map_to_vjoy::tests::a_reset_of_a_shared_tempo_leaves_no_hold_behind` and `rs:actions::map_to_vjoy::tests::a_reset_of_a_shared_exclusive_double_tap_leaves_no_hold_behind` (failed on 648d35666, run 12:58), `rs:actions::map_to_vjoy::tests::a_reset_of_a_shared_combined_double_tap_leaves_no_hold_behind` (a guard, passed there), and FIX-HOLDS's `rs:actions::map_to_vjoy::tests::one_press_that_reaches_a_box_twice_leaves_no_hold_behind` (S12: a start's two connections to one Tempo, combined Double Tap and Chain; fails on 648d35666 for the Tempo, reasoned from the code: its reset left Button 5 held; the Double Tap and Chain are guards). Not yet built or run.

page: 06
section: 11
- FIX-HOLDS (`pf9/verify17`; S191): a shared Chain, Tempo and Double Tap leave no hold behind when two controls overlap or one press reaches the box twice; the five tests are listed on page 16 section 11 (PF9-HOLDS).
