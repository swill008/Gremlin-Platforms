// SPDX-License-Identifier: GPL-3.0-only

//! The Device Bindings page's notes over the open profile (Python
//! `_HardwareBackend.item_note`, `sequence_leaves`, `sequence_is_simple`): the shared rules are
//! `core::binding_summary`'s; this finds the input the page's key names.

use std::rc::Rc;

use gremlin_core::binding_summary;
use gremlin_core::profile_model::{InputKey as ProfileKey, ProfileModel};
use gremlin_core::usages::UsageFacts;

use super::HardwareNotes;
use crate::backends::logical_layout::ProfileModels;
use crate::binding_pages::control_layout::{InputKey, Leaf};

/// The notes over the open profile (`ProfileHost::with_open`).
pub struct ProfileNotes {
    profile: Rc<dyn ProfileModels>,
    facts: Rc<dyn UsageFacts>,
}

impl ProfileNotes {
    pub fn new(profile: Rc<dyn ProfileModels>, facts: Rc<dyn UsageFacts>) -> Self {
        Self { profile, facts }
    }

    /// `f` over the open profile and the input `real` names; the default when there is none.
    fn with_item<R: Default>(
        &self,
        real: Option<&InputKey>,
        f: impl FnOnce(&ProfileModel, &gremlin_core::profile_xml::Input) -> R,
    ) -> R {
        let Some(real) = real else {
            return R::default();
        };
        let key = ProfileKey::new(&real.device, real.kind, real.id, &real.mode);
        let mut f = Some(f);
        let mut out = None;
        self.profile.with_profile(&mut |model| {
            if let (Some(model), Some(f)) = (model, f.take()) {
                if let Some(item) = model.input(&key) {
                    out = Some(f(model, item));
                }
            }
        });
        out.unwrap_or_default()
    }
}

impl HardwareNotes for ProfileNotes {
    fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String {
        self.with_item(real, |model, item| {
            binding_summary::item_note(model.document(), item, indices)
        })
    }

    fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf> {
        // Python: `sequences[index]` raised past the last binding (logged by the caller, `[]` answered).
        let mut found = true;
        let leaves = self.with_item(
            Some(real),
            |model, item| match binding_summary::binding_leaves(
                &*self.facts,
                model.document(),
                item,
                index,
            ) {
                Some(leaves) => leaves,
                None => {
                    found = false;
                    Vec::new()
                }
            },
        );
        if !found {
            log::error!("Device Bindings page: sequence_leaves raised: out of range: no binding at that place");
        }
        leaves
    }

    fn sequence_is_simple(&self, real: Option<&InputKey>, index: usize) -> bool {
        let mut found = false;
        let simple = self.with_item(real, |model, item| {
            found = true;
            binding_summary::sequence_is_simple(
                model.document(),
                item,
                i64::try_from(index).unwrap_or(i64::MAX),
            )
        });
        // No input: simple (`sequence_is_simple(None, index)`).
        !found || simple
    }
}
