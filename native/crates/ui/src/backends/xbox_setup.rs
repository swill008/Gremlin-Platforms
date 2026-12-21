// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox Setup window's Rust backend (06, D-XBOX-PADS), the [`PadBackend`] over
//! the output module's Xbox pads. It covers the calls (`output.xbox_pad_count`,
//! `output.set_xbox_pad_count`, `output.xbox_bindings_on_pads`) and the **Xbox output** switch
//! (03 S147), line by line:
//!
//! - the count is the highest pad that has its own Xbox output module, 1 when none
//!   (`xbox_pad_count`);
//! - turning pads 1 to `n` on makes the missing "Xbox 360 N" modules, deletes the Xbox
//!   modules above `n` (bindings to them are kept), in one History step, then reads the
//!   output modules again and sends `xboxPadsChanged` (`set_xbox_pad_count`);
//! - the switch is the key `output_enabled` in pad 1's module (made when missing, on when
//!   absent), written in the same History step as the count (`apply_setup`);
//! - the question before pads are turned off lists every Map to Xbox in the open profile
//!   that sends to those pads (`xbox_bindings_on_pads`).
//!
//! What this file holds is the rule. The module files are read from the modules folder
//! (`modules::read_modules`, the output module's own read) and made and deleted through the
//! module store's owner ([`ModuleStoreOwner`]: `ensure_device_dir` + `update_path`, `delete`);
//! the open profile (group D) is the port [`PadUsages`]: the app implements it, the tests use
//! a fake.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::modules::{
    is_gremlin_xbox_name, read_modules, xbox_output_enabled, xbox_pad_of, MODULE_FILE,
    XBOX_OUTPUT_KEY,
};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::owners::{Doc, HistoryOwner, ModuleStoreOwner};
use gremlin_core::references::Target;
use gremlin_core::usages::{Ref, Usage};

use crate::xbox_device_window::TARGETS;
use crate::xbox_setup::{PadBackend, MAX_PADS};

/// Who the module changes are made as (`output.set_xbox_pad_count`'s default `who`).
pub const WHO: &str = "Xbox Setup";

/// The open profile's uses (every use in the current profile), group D.
pub trait PadUsages: Send + Sync {
    /// Every use in the open profile, in the walk's order; none without a profile.
    fn usages(&self) -> Vec<Ref>;
    /// The use's device as the program names it (`output._usage_device_name`).
    fn device_name(&self, usage: &Usage) -> String;
}

/// The pad's module name when it has none (`output.xbox_pad_name`).
pub fn pad_name(pad: i32) -> String {
    if pad == 1 {
        "Xbox 360 Controller".to_owned()
    } else {
        format!("Xbox 360 {pad}")
    }
}

/// The History group's title (03 S142): the count, the switch, or both.
fn group_title(count: i32, count_changed: bool, on: bool, output_changed: bool) -> String {
    let state = if on { "On" } else { "Off" };
    match (count_changed, output_changed) {
        (false, true) => format!("Xbox output: {state}"),
        (true, true) => format!("Xbox pads: {count}, output {state}"),
        _ => format!("Xbox pads: {count}"),
    }
}

/// The Xbox Setup backend.
pub struct RustPadBackend {
    store: Arc<dyn ModuleStoreOwner>,
    /// The modules folder (`<user folder>/modules`).
    folder: PathBuf,
    /// `output.refresh`: reads every output module again (it sends `cantSendChanged`).
    refresh: Arc<dyn Fn() + Send + Sync>,
    usages: Arc<dyn PadUsages>,
    history: Arc<dyn HistoryOwner>,
    notices: Arc<dyn NoticeHub>,
}

impl RustPadBackend {
    pub fn new(
        store: Arc<dyn ModuleStoreOwner>,
        folder: PathBuf,
        refresh: Arc<dyn Fn() + Send + Sync>,
        usages: Arc<dyn PadUsages>,
        history: Arc<dyn HistoryOwner>,
        notices: Arc<dyn NoticeHub>,
    ) -> Self {
        Self {
            store,
            folder,
            refresh,
            usages,
            history,
            notices,
        }
    }

    /// The Xbox output modules, read from the folder now (`registry.outputs()` kept to Gremlin's
    /// Xbox names): (name, bound guid).
    fn xbox_outputs(&self) -> Vec<(String, String)> {
        read_modules(&self.folder)
            .into_iter()
            .filter(|m| m.is_output() && is_gremlin_xbox_name(&m.name))
            .map(|m| (m.name, m.bound_guid))
            .collect()
    }

    /// `store.update(name, "", made, who)`: the module `name` as an output of the Xbox kind
    /// (`kind` "control.hardware", `device` the name, `direction` "dest"), its folder made
    /// first when missing.
    fn make_module(&self, name: &str) -> Result<(), String> {
        let dir = self
            .store
            .ensure_device_dir(name, "")
            .map_err(|e| gremlin_core::os_errors::plain_error_reason(&e))?;
        let mut made = |doc: &mut Doc| {
            doc.entry("kind")
                .or_insert_with(|| "control.hardware".into());
            doc.insert("device".to_owned(), name.into());
            doc.insert("direction".to_owned(), "dest".into());
            true
        };
        self.store
            .update_path(&dir.join(MODULE_FILE), &mut made, WHO, true)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Writes the **Xbox output** switch into pad 1's module (made when missing), through the
    /// module store's owner like [`Self::make_module`]. Nothing is written when it already
    /// says `on`.
    fn write_output(&self, on: bool) -> Result<(), String> {
        let name = pad_name(1);
        let dir = self
            .store
            .ensure_device_dir(&name, "")
            .map_err(|e| gremlin_core::os_errors::plain_error_reason(&e))?;
        let mut change = |doc: &mut Doc| {
            doc.entry("kind")
                .or_insert_with(|| "control.hardware".into());
            doc.entry("device").or_insert_with(|| name.clone().into());
            doc.entry("direction").or_insert_with(|| "dest".into());
            if doc.get(XBOX_OUTPUT_KEY).and_then(|v| v.as_bool()) == Some(on) {
                return false;
            }
            doc.insert(XBOX_OUTPUT_KEY.to_owned(), on.into());
            true
        };
        self.store
            .update_path(&dir.join(MODULE_FILE), &mut change, WHO, true)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// The Xbox output modules by pad (`output.xbox_modules()`: the first of a pad wins).
    fn by_pad(&self) -> BTreeMap<i32, (String, String)> {
        let mut found = BTreeMap::new();
        for (name, guid) in self.xbox_outputs() {
            let pad = i32::try_from(xbox_pad_of(&name)).unwrap_or(1);
            found.entry(pad).or_insert((name, guid));
        }
        found
    }

    /// `output.xbox_pad_label`: the pad's module name, else its name to be.
    fn pad_label(&self, pad: i32) -> String {
        self.by_pad()
            .get(&pad)
            .map_or_else(|| pad_name(pad), |(name, _)| name.clone())
    }

    /// The steps of `set_xbox_pad_count` inside its History group. An error leaves the rest
    /// undone.
    fn make_and_delete(&self, count: i32) -> Result<(), String> {
        let have = self.by_pad();
        for pad in 2..=count {
            if !have.contains_key(&pad) {
                self.make_module(&pad_name(pad))?;
            }
        }
        // `registry.outputs()` read fresh: a module made above is within `count`.
        for (name, guid) in self.xbox_outputs() {
            if i32::try_from(xbox_pad_of(&name)).unwrap_or(1) > count {
                let error = self.store.delete(&name, &guid, true, WHO);
                if !error.is_empty() {
                    log::warn!(target: "system", "{name} not removed: {error}");
                }
            }
        }
        Ok(())
    }
}

impl PadBackend for RustPadBackend {
    fn pad_count(&self) -> i32 {
        self.by_pad()
            .keys()
            .next_back()
            .copied()
            .unwrap_or(1)
            .max(1)
    }

    fn output_on(&self) -> bool {
        xbox_output_enabled(&self.folder)
    }

    fn apply_setup(&self, n: i32, output_on: bool) {
        let count = n.clamp(1, MAX_PADS);
        let count_changed = count != self.pad_count();
        let output_changed = output_on != self.output_on();
        let title = group_title(count, count_changed, output_on, output_changed);
        (self.refresh)();
        let token = self.history.begin_group(&title, "modules", None);
        let done = self.make_and_delete(count).and_then(|()| {
            if output_changed {
                self.write_output(output_on)
            } else {
                Ok(())
            }
        });
        self.history.end_group(&token);
        match done {
            Ok(()) => {
                (self.refresh)();
                self.notices
                    .send(Notice::Plain(Topic::XboxPadsChanged), Origin::Rust);
            }
            Err(why) => {
                log::error!("Xbox Setup: apply {n} (output {output_on}) failed: {why}");
            }
        }
    }

    fn bindings_on_pads(&self, pads: &[i32]) -> Vec<String> {
        if pads.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for reference in self.usages.usages() {
            let Target::Xbox(pad, value) = &reference.target else {
                continue;
            };
            let Ok(pad) = i32::try_from(*pad) else {
                continue;
            };
            if reference.usage.role != "sends-output" || !pads.contains(&pad) {
                continue;
            }
            let control = TARGETS
                .iter()
                .find(|(v, _)| v == value)
                .map_or(value.as_str(), |(_, label)| *label);
            let usage = &reference.usage;
            found.push(format!(
                "{} · {} → {} · {} ({})",
                self.usages.device_name(usage),
                usage.input_label,
                self.pad_label(pad),
                control,
                usage.mode
            ));
        }
        found
    }
}

/// What the window's model hears from the hub (the Qt side: `xbox_setup_model::pads_changed`).
pub trait PadSink: Send + Sync {
    /// The pad count may have changed: every live model reads it again.
    fn pads_changed(&self);
}

/// Subscribes the model to `xboxPadsChanged` (a plain function slot:
/// called at once on the main thread). Returns the
/// subscription, for [`NoticeHub::unsubscribe`].
pub fn follow(hub: &dyn NoticeHub, sink: Arc<dyn PadSink>) -> SubscriptionId {
    let handler: Handler = Arc::new(move |_| sink.pads_changed());
    hub.subscribe(Topic::XboxPadsChanged, Delivery::Auto, handler)
}

/// The Qt side of [`PadSink`]: the model's entry point.
#[cfg(feature = "qt_base")]
pub struct QtPadSink;

#[cfg(feature = "qt_base")]
impl PadSink for QtPadSink {
    fn pads_changed(&self) {
        crate::xbox_setup_model::pads_changed();
    }
}

/// Installs the Rust backend as the window's (replaces any earlier one) and follows the hub
/// for the model; the app calls it once at start-up, before any QML loads (`install_xbox_setup`
/// is the entry point).
#[cfg(feature = "qt_base")]
pub fn install(backend: RustPadBackend, hub: &dyn NoticeHub) -> SubscriptionId {
    crate::xbox_setup::set_backend(Arc::new(backend));
    follow(hub, Arc::new(QtPadSink))
}

#[cfg(test)]
mod tests;
