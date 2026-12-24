page: 16
section: 2
- FIX-HOLDS-57B (`pf9/f57b`, 2026-12-24, written without cargo, not yet built; Spec: 16 S10, S12, S14; 06 S191; question 19 a): `native/crates/actions/src/tempo.rs` (`LeftHeld::reset`, the one reset rule of Tempo and Double Tap: every reset's press holds what the reset sends for its own source until that source's next release, whichever source it is; a reset by a release still only sets). `double_tap.rs` unchanged. The Chain is untouched (05 S56, S89). No core change.

page: 16
section: 3
- FIX-HOLDS-57B (`pf9/f57b`; Spec: 16 S10, S12; 06 S191): who holds what a reset's press sends is still owned by `tempo::LeftHeld::reset`; it no longer tells the sequence's own source from another.

page: 16
section: 10
- **PF9-HOLDS-57B** (closed 2026-12-24 by FIX-HOLDS-57B on `pf9/f57b`, not yet built; S12; 06 S191; user: "approved as recommended", question 19 a): one press reaching an on-press Tempo by two connections, or a press after a lost release, left the long point's button set. The reset's press now holds until that control's next release. `one_press_that_reaches_a_box_twice_leaves_no_hold_behind` reads vJoy with no probe taps. Risk: the combined Double Tap and Chain guards of that test lost their probe taps and are reasoned, not run.

page: 16
section: 11
- FIX-HOLDS-57B (`pf9/f57b`; Spec: 16 S12; 06 S191), in `actions::map_to_vjoy::tests`: `rs:actions::map_to_vjoy::tests::one_press_that_reaches_a_box_twice_leaves_no_hold_behind` (no probe taps; fails on 88ea6c388), `rs:actions::map_to_vjoy::tests::a_lost_release_leaves_nothing_down` (new; fails on 88ea6c388). Not yet built or run.

page: 06
section: 11
- FIX-HOLDS-57B (`pf9/f57b`; S191): a reset's press holds until its control's release; tests on page 16 section 11 (PF9-HOLDS-57B).
