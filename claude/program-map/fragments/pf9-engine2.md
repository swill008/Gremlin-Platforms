page: 16
section: 3
- PF9-ENGINE2 (2026-12-24, `pf9/engine2`; Spec: 16 S112, 06 S203): `core/wiring/dispatch.rs` owns the axis rate window for a first record and a later one (`axis_hold`, new, split out of `path_begin`; `later_record` now returns the held observers; `path_end` gets them from `graph/run.rs` `emit_round`), and `is_refresh` (a synthetic axis event) gives no record to the observers.

page: 16
section: 11
- PF9-ENGINE2 (`pf9/engine2`; Spec: 16 S112, 06 S203): `core::wiring::path_record::tests::axis_window::a_boxs_later_record_of_an_axis_event_is_held_to_the_axis_rate_window` (pulse releases inside one rate window give one editor record, the newest at the window's end) and `a_refresh_axis_event_builds_no_record_for_the_editor`. Both fail on 34829c79c.

page: 16
section: 12
- PF9-ENGINE2: D-16-NO-REFRESH-LIGHTS added to 16 S112 and its section 12 table (taken as recommended, Stage 1 rule).
