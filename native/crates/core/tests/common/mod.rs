// SPDX-License-Identifier: GPL-3.0-only

//! The action table of the program for an integration test: `health` shows a box by its registry name
//! (`action_registry::shown_name`) and nothing else installs a table here. It is the real table of the actions
//! crate (a dev-dependency), the one rule that builds each kind's declaration.

/// Installs the real table in core's registry (the first table stays, so calling it twice is safe).
pub fn install_registry() {
    gremlin_actions::registry::install();
}
