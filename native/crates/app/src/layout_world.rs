// SPDX-License-Identifier: GPL-3.0-only

//! What the layout pages (Device Bindings, Keyboard, Logical Device, OSC) ask of the program,
//! answered over the open profile's owner (J2 wave 3, PG-P; permanent adapter).
//! `gremlin_core::layout_world::LayoutWorld` is the port; the UI crate's
//! `RustLayoutProfile` consumes it, so neither crate depends on the other. The profile is
//! read and edited under the owner's lock without the Library's change guard
//! (`ProfileHost::with_open`, not `OpenProfile::with`): the pages' questions are the open
//! profile's own, not a Library batch.

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::usages::UsageFacts;

use crate::device_names::AppInputNames;
use crate::profile_host::ProfileHost;

pub struct AppLayoutWorld {
    host: Arc<ProfileHost>,
    names: Option<Arc<AppInputNames>>,
}

impl AppLayoutWorld {
    pub fn new(host: Arc<ProfileHost>) -> Self {
        Self { host, names: None }
    }

    /// The names a stick gives its inputs (`DeviceDatabase().get_mapping_by_uuid(...)`); the
    /// pages show none without it.
    // TEMP (TMP-316): removed at J3 (WIRE-PAGES' `layout_pages.rs` builds the world with the
    // program's names, `device_names::program()`)
    #[allow(dead_code, reason = "called by the layout pages' install (TMP-316)")]
    pub(crate) fn with_input_names(mut self, names: Arc<AppInputNames>) -> Self {
        self.names = Some(names);
        self
    }
}

impl OpenProfile for AppLayoutWorld {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.host.with_open(|model| f(Some(model)));
    }
}

impl LayoutWorld for AppLayoutWorld {
    fn editing_locked(&self) -> bool {
        self.host.editing_locked()
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.host.facts()
    }

    fn input_name(&self, device: &str, kind: InputType, id: i64) -> Option<String> {
        self.names.as_ref()?.input_name(device, kind, id)
    }

    fn show_notification(&self, title: &str, text: &str) {
        self.host.send_notice(Notice::ShowNotification {
            title: title.to_owned(),
            text: text.to_owned(),
        });
    }

    fn actions_changed(&self) {
        self.host.send_notice(Notice::Plain(Topic::ActionsChanged));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use gremlin_core::event::InputType;
    use gremlin_core::notices::{Delivery, NoticeHub};
    use gremlin_core::profile_model::InputKey;

    use super::*;
    use crate::profile_host::tests::world;

    #[test]
    fn the_pages_read_and_edit_the_open_profile_the_owner_holds() {
        let w = world("layout-world", 0);
        let layout = AppLayoutWorld::new(Arc::clone(&w.host));
        let key = InputKey::new(
            "11111111-1111-4111-8111-111111111111",
            InputType::JoystickButton,
            3,
            "Default",
        );
        let mut seen = Vec::new();
        layout.with(&mut |model| {
            let model = model.expect("the owner always holds a profile");
            model.get_or_create_input(&key);
            seen.push(model.input(&key).is_some());
        });
        assert_eq!(seen, [true]);
        // The owner's own view is the same profile.
        assert!(w.host.with_open(|m| m.input(&key).is_some()));
    }

    #[test]
    fn the_lock_and_the_facts_are_the_owner_s_env() {
        let w = world("layout-world-env", 0);
        let layout = AppLayoutWorld::new(Arc::clone(&w.host));
        assert!(!layout.editing_locked());
        assert!(
            layout.facts().is_none(),
            "the test env has no program facts"
        );
    }

    #[test]
    fn notifications_and_actions_changed_go_to_the_hub() {
        let w = world("layout-world-notices", 0);
        let layout = AppLayoutWorld::new(Arc::clone(&w.host));
        let heard: Arc<Mutex<Vec<String>>> = Arc::default();
        for topic in [Topic::ShowNotification, Topic::ActionsChanged] {
            let heard = Arc::clone(&heard);
            w.hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |notice| {
                    heard.lock().unwrap().push(match notice {
                        Notice::ShowNotification { title, text } => format!("{title}|{text}"),
                        other => format!("{:?}", other.topic()),
                    });
                }),
            );
        }
        layout.show_notification("Title", "Text");
        layout.actions_changed();
        assert_eq!(*heard.lock().unwrap(), ["Title|Text", "ActionsChanged"]);
    }
}
