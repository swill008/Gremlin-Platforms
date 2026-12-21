// SPDX-License-Identifier: GPL-3.0-only

//! Description: a note on a binding. It does nothing at run time.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{property_text, Action, ActionContext, ActionFactory, BuildContext};

/// Does nothing when run.
struct Description;

impl Action for Description {
    fn process(
        &mut self,
        _event: &Event,
        _value: &mut Value,
        _ctx: &mut ActionContext<'_>,
    ) -> bool {
        false
    }
}

/// Reads the "description" property; a missing one is a ProfileError, so the build fails.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    if property_text(element, "description").is_none() {
        return Err(GremlinError::profile(
            "A property named 'description' is missing.".to_owned(),
        ));
    }
    Ok(Some(Box::new(Description)))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("description", build);
}
