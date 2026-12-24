page: 16
section: 2
- `native/crates/ui/src/flow_editor_window/tests_setup_claims.rs` (new, branch pf9-setup): the Setup tree lists only what an input module claims (03 S13, 16 S62); `SetupSource.gate` (`backends/flow_editor.rs`) is the engine's `InputGate` (`Engine::input_gate`), read in `setup.rs` `tree_devices`.

page: 16
section: 11
- `rs:` ui `flow_editor_window::tests_setup_claims` (3): `a_stick_reporting_128_buttons_and_claiming_29_has_29_button_rows`, `only_the_claimed_axes_are_listed`, `a_bound_control_its_module_does_not_claim_is_not_listed_and_filters_follow` (FIX-LIST 18).
