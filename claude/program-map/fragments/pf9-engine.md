page: 06
section: 2
- Engine fix round (2026-12-24, ENGINE; Spec: 06 S191, S193, S196; D-06-HOLDER, D-06-TIMER-RECORD): `native/crates/core/src/wiring/graph.rs` (`Walk.holder`), `wiring/context.rs` (`with_property` sets the holder under DisableAutoRelease; `hold_source` uses it), `wiring/graph/run.rs` (`emit_round`: every box's timer send is its own record), `wiring/graph/pause.rs`.

page: 06
section: 11
- Engine fix round (2026-12-24, ENGINE), new tests: `rs:actions::map_to_vjoy::tests::two_controls_on_one_smart_toggle_let_go_of_the_vjoy_button`, `rs:actions::map_to_logical_device::tests::two_controls_on_one_smart_toggle_let_go_of_the_logical_button`, `rs:actions::smart_toggle::tests::a_tempo_pulse_that_switches_the_toggle_off_records_its_output`; `two_controls_flip_one_smart_toggle` now uses the real Map to vJoy.
