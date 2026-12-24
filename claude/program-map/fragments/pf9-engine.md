page: 06
section: 2
- Engine fix round (2026-12-24, ENGINE; Spec: 06 S191, S193, S196; D-06-HOLDER, D-06-TIMER-RECORD): `native/crates/core/src/wiring/graph.rs` (`Walk.holder`), `wiring/context.rs` (`with_property` sets the holder under DisableAutoRelease; `hold_source` uses it), `wiring/graph/run.rs` (`emit_round`: every box's timer send is its own record), `wiring/graph/pause.rs`.

page: 06
section: 11
- Engine fix round (2026-12-24, ENGINE), new tests: `rs:actions::map_to_vjoy::tests::two_controls_on_one_smart_toggle_let_go_of_the_vjoy_button`, `rs:actions::map_to_logical_device::tests::two_controls_on_one_smart_toggle_let_go_of_the_logical_button`, `rs:actions::smart_toggle::tests::a_tempo_pulse_that_switches_the_toggle_off_records_its_output`; `two_controls_flip_one_smart_toggle` now uses the real Map to vJoy.

page: 16
section: 10
- **BF-W1-18 update** (2026-12-24, ENGINE): D-06-HOLDER replaces the clause "a release that does not come back through its press's binding, under a DisableAutoRelease parent, counts for the start it came through": under DisableAutoRelease the sending box (the Smart Toggle) is the holder, so two controls into one Smart Toggle are one source and either switch-off lets go.

page: 06
section: 11
- Engine fix round, second pass (2026-12-24, ENGINE), new tests: `rs:actions::map_to_vjoy::tests::two_controls_on_one_smart_toggle_let_go_of_a_hat_direction`, `..._let_go_of_an_axis_end`, `two_smart_toggles_into_one_map_hold_it_until_the_last_lets_go`, `rs:actions::tempo::tests::a_tempos_long_press_records_its_send_from_the_threshold_timer`, `rs:actions::double_tap::tests::an_exclusive_double_taps_single_tap_records_its_send_from_the_timer`; the shared `DeviceRecords` and `later_records` live in `tempo/test_util.rs`; the Tempo pulse test has its own stick (PULSED).
