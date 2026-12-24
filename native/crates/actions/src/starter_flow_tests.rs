// SPDX-License-Identifier: GPL-3.0-only

//! The starter set on the real kinds (contract E 5.2, 3.3 item 6): every box of the nine built-in
//! flows (16 S208) is finished by its kind's own rule, so no save leaves one out
//! (`validity.rs` `rules()`), and is written exactly as a version 17 profile writes it, so
//! inserting one changes nothing in its settings (16 S209: actions the program already has).

use gremlin_core::action_library::{load_built_ins, starter::STARTER};
use gremlin_core::profile_model::actions::et_tostring;
use gremlin_core::profile_model::{NoWriteEnv, WriteCtx, Written};

/// A box id a profile can hold (the flow's own `b1..` are local ids, 16 S191 gives new ones).
const PROFILE_ID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

#[test]
fn each_built_in_box_is_finished_and_written_as_a_profile_writes_it() {
    // The registry the reader's check() looks kinds up in, as the program installs it.
    crate::registry::install();
    let rules = crate::validity::rules();
    let env = NoWriteEnv;
    let ctx = WriteCtx { env: &env };
    let flows = load_built_ins(STARTER);
    // 16 S208's nine, every one read (a built-in that can't be read is left out).
    assert_eq!(STARTER.len(), 9, "the starter set");
    assert_eq!(flows.len(), STARTER.len(), "every built-in reads");
    for flow in &flows {
        for b in &flow.boxes {
            let id = b.attribute("id").unwrap_or_default();
            let errors = rules.errors(b);
            assert!(errors.is_empty(), "{} {id}: {errors:?}", flow.name);
            let mut in_profile = b.clone();
            in_profile.set_attribute("id", PROFILE_ID);
            match rules.write(&in_profile, &ctx) {
                Written::Node(written) => assert_eq!(
                    et_tostring(&written),
                    et_tostring(&in_profile),
                    "{} {id} isn't as a profile writes it",
                    flow.name
                ),
                other => panic!("{} {id} isn't written: {other:?}", flow.name),
            }
        }
    }
}
