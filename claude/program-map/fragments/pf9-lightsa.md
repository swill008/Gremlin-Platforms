page: 16
section: 2
- PF9-LIGHTSA (`pf9/lightsa`, 2026-12-24; Spec: 16 S59, S105, S107, S112; D-16-LIGHTS-PER-CONTROL): `native/crates/ui/src/flow_editor_window/lights.rs` (`Lights`, each control's own lights by its Setup row key, `control_key`, `records_with`, `put`, `clear`, `line`, `json`; `PRESS_KEEPS_THE_LINE`, the status bar's 2 s rule; `output_action`, which marks a lit output box `output`), `native/crates/ui/src/flow_editor_window.rs` (`FlowEditor.lights` replaces `lights`, `last_event`, `press` and `shown`; `fade`, `fade_highlights`, `set_fade_highlights`), `native/crates/ui/src/flow_editor_model.rs` (`fadeHighlights`, `setFadeHighlights`), `qml/flow_lights.js` (`parse` of `{status, controls}`, `merge`, `litAt`; `boxState` "output"), `qml/FlowLive.qml` (each control's fade, held by press to find's reads, `litKeys`), `qml/FlowCanvas.qml` (`litControls`), `qml/FlowBox.qml` (the bright fill of a lit control or output box), `qml/FlowSetupPanel.qml` (a lit row, the found row's edge, `showFound` opens and scrolls), `qml/FlowMenuBar.qml` and `qml/flow_actions.js` (View › Fade Highlights), `qml/WindowBindingFlowEditor.qml` (kept with the view), `qml/Style.qml` (`okBrightText`), and the tests `test/qml/gremlin_style/tst_flow_setup_panel.qml` (new), `tst_flow_live.qml`, `tst_flow_canvas.qml`.

page: 16
section: 3
- Each control's lights (D-16-LIGHTS-PER-CONTROL): the records they show and the status bar's event line are `lights::Lights` (Rust); when each control's lights go out (2 s after its last event, from its release while held, never with Fade Highlights off) is `qml/FlowLive.qml` with `flow_lights.js` `litAt`; held is press to find's pressed rule (`flow_find.js`; an axis counts when the program's one `Significance` counts it, D-16-AXIS-ONE-RULE: asked through the `FlowEditor.axisSignificant` invokable, `Rules::axis_significant`, not a rule of the editor's own).

page: 16
section: 4
- `flowEditor.fadeHighlights {on}` (View › Fade Highlights, branch pf9/lightsa; `FlowEditor::set_fade_highlights`, kept in the window memory with Follow Presses).

page: 16
section: 10
- **LIGHTS-HELD-UNREAD** (open, 2026-12-24, pf9/lightsa; 16 S112): held is read by press to find's reads, which run only while the window is shown and only for controls in the Setup tree as filtered (BF-W2-4), so a held control hidden by Bound or by a Find text fades 2 s after its last event.

page: 16
section: 11
- PF9-LIGHTSA (S105, S107, S112, D-16-LIGHTS-PER-CONTROL): [test: rs:ui::flow_editor_window::lights::tests::two_controls_pressed_together_both_stay_lit, rs:ui::flow_editor_window::lights::tests::a_lit_output_box_is_marked_and_a_middle_box_is_not, rs:ui::flow_editor_window::lights::tests::an_axis_move_names_itself_only_2_s_after_a_press, rs:ui::flow_editor_window::lights::tests::a_press_and_a_release_of_different_controls_never_join, rs:ui::flow_editor_window::tests::fade_highlights_is_on_at_first_and_can_be_switched_off, qml:tst_flow_live.qml::test_two_controls_light_together_and_fade_on_their_own, qml:tst_flow_live.qml::test_a_held_control_stays_lit_until_its_release, qml:tst_flow_live.qml::test_with_fade_highlights_off_the_lights_stay, qml:tst_flow_live.qml::test_an_axis_moving_more_than_a_third_is_found, qml:tst_flow_live.qml::test_a_small_wobble_is_not_found, qml:tst_flow_live.qml::test_an_axis_that_stopped_is_not_lit_after_its_fade, qml:tst_flow_canvas.qml::test_a_swept_axis_is_found_once_until_it_has_been_quiet, rs:ui::flow_editor_window::tests::the_editors_axis_decision_is_the_programs_significance, qml:tst_flow_canvas.qml::test_a_lit_control_box_and_output_box_are_bright, qml:tst_flow_setup_panel.qml::test_a_found_press_scrolls_a_far_row_into_view_and_lights_it, qml:tst_flow_setup_panel.qml::test_a_found_press_opens_a_group_folded_by_hand]

page: 16
section: 2
- PF9-AXIS2 (same branch, 2026-12-24; Spec: 16 S105, S112, D-16-AXIS-ONE-RULE; replaces AXISMOVE's percentage path): `qml/flow_find.js` (`tick` takes a `significant` function; `moving`, the samples and the percentage removed; `HIT_GAP_MS`), `qml/FlowLive.qml` (`_significant`; `movementPct` removed), `native/crates/ui/src/flow_editor_window.rs` (`Rules::axis_significant`, asks `input_listener::significance::program()`) and `flow_editor_model.rs` (`axisSignificant` invokable; `controllerMovementPct` removed), `native/crates/ui/src/backends/flow_editor.rs` and `native/crates/app/src/flow_editor_host/env.rs` (`controller_movement_pct` removed), tests in `tst_flow_live.qml`, `tst_flow_canvas.qml` and `flow_editor_window/tests.rs`.
