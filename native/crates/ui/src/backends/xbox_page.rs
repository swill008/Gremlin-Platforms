// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page, Rust backend (06): [`XboxBackend`] (the Output View's profile reads,
//! the pads' live values, the ViGEmBus line, the two places the page opens) over the open
//! profile and the output module's pads.
//! (the input text, `xbox_maps_for_item`, `output.xbox_*`, `vigem.xbox.XboxProxy.snapshot`).
//!
//! What this file holds is the rule: which inputs have a Map to Xbox and how they are named
//! (`devices`), every Map to Xbox in the profile (`bound`), the pad's live values from its
//! last report (`snapshot_of`) and the driver line's reads. What only the program knows is
//! [`XboxPageWorld`]: the open profile (the profile owner, `ProfileHost`), the
//! device and Logical Device names, the output module's pads and the OS calls. The page's
//! notices (`bindingsChanged`, `deviceNamesChanged`, `logicalDeviceModified`,
//! `xboxPadsChanged`) are [`subscribe`].

use std::collections::HashMap;
use std::sync::Arc;

use gremlin_core::notices::{Delivery, Notice, NoticeHub, SubscriptionId, Topic};
use gremlin_core::pairing::guid_text;
use gremlin_core::profile_xml::{Input, Profile};
use gremlin_core::references::{IdKey, Target};
use gremlin_core::usages::{input_id_of, item_usages_for, iter_usages, Ref, UsageFacts};

use crate::xbox_device_window::{BoundRef, Device, DriverStatus, InputKind, Item, XboxBackend};

/// The ViGEmBus releases page the page's link opens.
pub const VIGEM_DOWNLOAD: &str = "https://github.com/nefarius/ViGEmBus/releases";

/// A pad's last report (`XUSB_REPORT`), as the output module holds it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadReport {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub left_x: i16,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
}

/// What only the program knows.
pub trait XboxPageWorld: Send + Sync {
    /// Runs `read` over the open profile (`None` when none is open); the profile is not held
    /// past the call.
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>));
    /// What the usage walk asks of the program (claims, driver ids, pads, OSC, Logical Device).
    fn facts(&self) -> Arc<dyn UsageFacts>;
    /// `pairing.device_label(guid)`.
    fn device_label(&self, guid: &str) -> String;
    /// The Logical Device input's `choice_label` when the input exists
    /// (`LogicalDevice().exists(ident)`); `input_type` is the profile's name for the type.
    fn logical_label(&self, input_type: &str, number: i64) -> Option<String>;
    /// `output.xbox_pads_on()`.
    fn pads_on(&self) -> Vec<i64>;
    /// `output.xbox_pad_label(pad)`.
    fn pad_label(&self, pad: i64) -> String;
    /// `XboxProxy().snapshot(pad)`'s source: the pad's last report; `None` when it is not
    /// plugged in (never plugs one in).
    fn report(&self, pad: i64) -> Option<PadReport>;
    /// `output.xbox_driver_installed()`.
    fn driver_installed(&self) -> bool;
    /// `output.xbox_driver_version()`.
    fn driver_version(&self) -> String;
    /// `output.xbox_driver_problem()`.
    fn driver_problem(&self) -> (String, String);
    /// `QDesktopServices.openUrl`.
    fn open_url(&self, url: &str);
    /// `subprocess.Popen(["rundll32.exe", "shell32.dll,Control_RunDLL", "joy.cpl"])`; the error
    /// text of a failed start.
    fn open_joy_cpl(&self) -> Result<(), String>;
    /// Xbox output is on (03 S161): the program's output module owns the switch; the app
    /// overrides this. Off, the page says so instead of the driver line.
    fn output_on(&self) -> bool {
        true
    }
    /// `os.name == "nt"`.
    fn is_windows(&self) -> bool {
        true
    }
}

pub struct RustXboxBackend {
    world: Arc<dyn XboxPageWorld>,
}

/// `str(value)` of an input id as the page holds it (a number, a key's (scan code, extended)).
fn id_text(id: &IdKey) -> String {
    match id {
        IdKey::Num(n) => n.to_string(),
        IdKey::Wide(n) => n.to_string(),
        IdKey::Key(scan, ext) => format!("({scan}, {})", if *ext { "True" } else { "False" }),
        IdKey::Text(t) => t.clone(),
    }
}

/// `str.capitalize()` of an ASCII word.
fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

fn kind_of(input_type: &str) -> InputKind {
    match input_type {
        "axis" => InputKind::Axis,
        "button" => InputKind::Button,
        "hat" => InputKind::Hat,
        _ => InputKind::Other,
    }
}

impl RustXboxBackend {
    pub fn new(world: Arc<dyn XboxPageWorld>) -> Self {
        Self { world }
    }

    /// "Button 1", or "Button 1 — Name" for a named Logical Device input.
    fn input_text(&self, label: &str, item: &Input) -> String {
        let id = input_id_of(item);
        // `int(item.input_id)`: a key's id is a tuple and a text id may not be a number.
        let number = match &id {
            IdKey::Num(n) => Some(*n),
            IdKey::Text(t) => gremlin_core::pyfloat::python_int(t),
            _ => None,
        };
        let Some(number) = number else {
            return id_text(&id);
        };
        if label == "Logical Device" {
            if let Some(label) = self.world.logical_label(&item.input_type, number) {
                return label;
            }
        }
        let kind = match gremlin_core::event::InputType::from_name(&item.input_type) {
            Ok(kind) => capitalize(kind.name()),
            Err(_) => "Input".to_owned(),
        };
        format!("{kind} {number}")
    }

    /// `snapshot`: every control of a pad's report as the output module hands it over.
    pub fn snapshot_of(report: &PadReport) -> HashMap<String, f64> {
        let buttons = u32::from(report.buttons);
        let button = |mask: u32| if buttons & mask != 0 { 1.0 } else { 0.0 };
        let stick = |raw: i16| {
            if raw == 0 {
                0.0
            } else {
                (f64::from(raw) / 32767.0).clamp(-1.0, 1.0)
            }
        };
        let mut out = HashMap::new();
        for (name, value) in [
            ("left_stick_x", stick(report.left_x)),
            ("left_stick_y", stick(report.left_y)),
            ("right_stick_x", stick(report.right_x)),
            ("right_stick_y", stick(report.right_y)),
            ("left_trigger", f64::from(report.left_trigger) / 255.0),
            ("right_trigger", f64::from(report.right_trigger) / 255.0),
            ("a", button(0x1000)),
            ("b", button(0x2000)),
            ("x", button(0x4000)),
            ("y", button(0x8000)),
            ("left_shoulder", button(0x0100)),
            ("right_shoulder", button(0x0200)),
            ("left_thumb", button(0x0040)),
            ("right_thumb", button(0x0080)),
            ("start", button(0x0010)),
            ("back", button(0x0020)),
            ("guide", button(0x0400)),
            ("dpad_up", button(0x0001)),
            ("dpad_down", button(0x0002)),
            ("dpad_left", button(0x0004)),
            ("dpad_right", button(0x0008)),
            ("dpad", button(0x000F)),
        ] {
            out.insert(name.to_owned(), value);
        }
        out
    }

    /// The page's devices, one pass: the uses of every input are worked out together with one
    /// answer from the program per question (`item_usages_for`), and a device's label is read
    /// once for the device, not once per input.
    fn build_devices(&self) -> Vec<Device> {
        let facts = self.world.facts();
        let mut out = Vec::new();
        self.world.with_profile(&mut |profile| {
            out.clear();
            let Some(profile) = profile else {
                return;
            };
            let all: Vec<&Input> = profile.inputs.iter().collect();
            let uses = gremlin_core::trace_response::timed("map.usages_batch", || {
                item_usages_for(profile, facts.as_ref(), &all)
            });
            let found: Vec<(&Input, Vec<Ref>)> = all.iter().copied().zip(uses).collect();
            let mut order: Vec<&str> = Vec::new();
            for item in &profile.inputs {
                if !order.contains(&item.device_id.as_str()) {
                    order.push(&item.device_id);
                }
            }
            for device in order {
                let guid = guid_text(device).unwrap_or_else(|| device.to_owned());
                // The label is read when the device has a row to show, once.
                let mut label: Option<String> = None;
                let mut rows = Vec::new();
                for (item, refs) in found.iter().filter(|(i, _)| i.device_id == device) {
                    let maps: Vec<(i64, String)> = refs
                        .iter()
                        .filter(|r| {
                            matches!(r.target, Target::Xbox(..))
                                && r.usage.role == "sends-output"
                                && r.usage.own
                                && r.usage.action_tag == "map-to-xbox"
                        })
                        .filter_map(|r| match &r.target {
                            Target::Xbox(pad, control) => Some((*pad, control.clone())),
                            _ => None,
                        })
                        .collect();
                    if maps.is_empty() {
                        continue;
                    }
                    rows.push(Item {
                        kind: kind_of(&item.input_type),
                        id: match input_id_of(item) {
                            IdKey::Num(n) => Some(n),
                            _ => None,
                        },
                        text: self.input_text(
                            label.get_or_insert_with(|| self.world.device_label(&guid)),
                            item,
                        ),
                        maps,
                    });
                }
                // A row was made, so the label was read.
                if let Some(name) = label {
                    out.push(Device {
                        guid,
                        name,
                        items: rows,
                    });
                }
            }
        });
        out
    }

    /// The page hears these notices: each tells the models what changed (`kind`: "bindings",
    /// "names", "logical", "pads"). The handlers run where the hub delivers (the main thread,
    /// as the signal slots did).
    pub fn subscribe(
        hub: &Arc<dyn NoticeHub>,
        changed: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Vec<SubscriptionId> {
        [
            (Topic::BindingsChanged, "bindings"),
            // 47: a profile that was loaded replaces every binding the view shows.
            (Topic::ProfileChanged, "bindings"),
            (Topic::DeviceNamesChanged, "names"),
            (Topic::LogicalDeviceModified, "logical"),
            (Topic::XboxPadsChanged, "pads"),
        ]
        .into_iter()
        .map(|(topic, kind)| {
            let changed = changed.clone();
            hub.subscribe(
                topic,
                Delivery::Auto,
                Arc::new(move |_: &Notice| changed(kind)),
            )
        })
        .collect()
    }
}

impl XboxBackend for RustXboxBackend {
    fn devices(&self) -> Vec<Device> {
        gremlin_core::trace_response::timed("list.xbox_page", || self.build_devices())
    }

    fn bound(&self) -> Vec<BoundRef> {
        let facts = self.world.facts();
        let mut out = Vec::new();
        self.world.with_profile(&mut |profile| {
            out.clear();
            let Some(profile) = profile else {
                return;
            };
            for r in iter_usages(profile, facts.as_ref()) {
                let Target::Xbox(pad, control) = r.target else {
                    continue;
                };
                if r.usage.role != "sends-output"
                    || !r.usage.own
                    || !matches!(r.usage.action_tag.as_str(), "map-to-vjoy" | "map-to-xbox")
                {
                    continue;
                }
                let name = self.world.device_label(&r.usage.device_guid);
                out.push((pad, r.usage.device_guid.clone(), name, control));
            }
        });
        out
    }

    fn pads_on(&self) -> Vec<i64> {
        self.world.pads_on()
    }

    fn pad_label(&self, pad: i64) -> String {
        self.world.pad_label(pad)
    }

    fn state(&self, pad: i64) -> HashMap<String, f64> {
        self.world
            .report(pad)
            .map(|r| Self::snapshot_of(&r))
            .unwrap_or_default()
    }

    fn driver(&self) -> DriverStatus {
        let installed = self.world.driver_installed();
        let version = if installed {
            self.world.driver_version()
        } else {
            String::new()
        };
        let mut status = DriverStatus::load(installed, &version, self.world.driver_problem());
        status.output_off = !self.world.output_on();
        status
    }

    fn open_download(&self) {
        self.world.open_url(VIGEM_DOWNLOAD);
    }

    fn open_game_controllers(&self) {
        if !self.world.is_windows() {
            return;
        }
        if let Err(why) = self.world.open_joy_cpl() {
            log::warn!(target: "system", "joy.cpl failed: {why}");
        }
    }
}

/// The program's wiring: the page's backend. Installing again replaces the first.
pub fn install(backend: Arc<RustXboxBackend>) {
    crate::xbox_device_window::set_backend(backend);
}

#[cfg(test)]
mod count_tests;
#[cfg(test)]
mod tests;
