// SPDX-License-Identifier: GPL-3.0-only

//! What Health and Search know in test mode and in the program: [`TestFacts`] and [`EngineFacts`] over the engine.

use super::osc::{read_osc_doc, OSC_DEFAULT_TARGET};
use super::*;

/// What Health knows now, in test mode: the fake devices, the output module and the
/// module files of the user folder.
pub(super) struct TestFacts<'a> {
    pub(super) engine: &'a Engine,
    /// The guid keys of the devices plugged in.
    pub(super) devices: Vec<String>,
}

impl TestFacts<'_> {
    /// OSC's module file document (None when there is no readable file).
    fn osc_doc(&self) -> Option<Value> {
        read_osc_doc(&self.engine.modules_folder)
    }

    /// OSC's module file: (output enabled, target ids) (`osc_device_file.read_server`,
    /// `read_targets`); the defaults when there is no file.
    fn osc(&self) -> (bool, Vec<String>) {
        let doc = self.osc_doc().unwrap_or(Value::Null);
        let enabled = doc
            .get("server")
            .and_then(|s| s.get("output_enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let targets = match doc.get("targets").and_then(Value::as_array) {
            Some(rows) => rows
                .iter()
                .filter_map(|t| t.get("id").and_then(Value::as_str).map(str::to_owned))
                .collect(),
            None => vec![OSC_DEFAULT_TARGET.to_owned()],
        };
        (enabled, targets)
    }
}

impl Facts for TestFacts<'_> {
    fn plugged(&self, guid: &str, _name: &str) -> bool {
        self.devices.contains(&guid_key(guid))
    }

    /// The one naming rule's answer (02 S151, [`Engine::device_name`]).
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.engine.device_name(guid, held)
    }

    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        !self.engine.vjoy.ids().contains(&vjoy_id)
    }

    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.engine.output.vjoy_claim(vjoy_id)
    }

    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> std::collections::BTreeSet<u32> {
        self.engine.vjoy_driver_ids(vjoy_id, kind)
    }

    fn xbox_pad_count(&self) -> u32 {
        u32::try_from(self.engine.output.xbox_pads_on().len()).unwrap_or(1)
    }

    fn xbox_pad_label(&self, pad: u32) -> String {
        self.engine.output.xbox_pad_label(pad)
    }

    /// Test mode keeps its fake "available"; the real program answers from the last ViGEmBus
    /// check (05, fix 2), never asking the driver here.
    fn xbox_available(&self) -> bool {
        self.engine.xbox_state.answer(self.engine.test_mode())
    }

    /// Xbox output (03 S161), as the output module read it.
    fn xbox_output_on(&self) -> bool {
        self.engine.output.xbox_output_on()
    }

    fn osc_target_ids(&self) -> Vec<String> {
        self.osc().1
    }

    fn osc_output_enabled(&self) -> bool {
        self.osc().0
    }

    /// The inputs of OSC's module file as `OscRows.load_dict` loads them
    /// (`gremlin_core::osc_rows`, the one owner of that load).
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        let doc = self.osc_doc()?;
        gremlin_core::osc_rows::load_inputs(doc.get("inputs")?)
            .rows
            .into_iter()
            .find(|r| r.uid_text() == Some(uid))
            .map(|r| (r.input_type, r.id))
    }

    fn file_accessible(&self, path: &str) -> bool {
        file_accessible(path, &self.engine.modules_folder)
    }

    fn logical(&self) -> LogicalDevice {
        self.engine.logical_now()
    }

    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        gremlin_core::keys::KeyTables::new()
            .key_from_code(
                crate::program_key_layout::key_layout().as_ref(),
                scan_code,
                extended,
            )
            .map(|key| key.name().to_owned())
            .unwrap_or_default()
    }
}

impl gremlin_core::usages::UsageFacts for TestFacts<'_> {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.engine.output.vjoy_module_name(vjoy_id)
    }

    /// The vendor and product id of a plugged-in device (15 S24, the Search index's rows).
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        let key = guid_key(guid);
        self.engine
            .source
            .devices()
            .iter()
            .find(|d| guid_key(&guid_text(&d.device_guid)) == key)
            .and_then(|d| {
                Some((
                    u16::try_from(d.vendor_id).ok()?,
                    u16::try_from(d.product_id).ok()?,
                ))
            })
    }
}

/// Whether the file a path names can be opened; a kept sound is in its device's folder in
/// `modules` (03 S152).
fn file_accessible(path: &str, modules: &Path) -> bool {
    gremlin_core::device_sounds::resolve(path, modules)
        .is_some_and(|file| !path.is_empty() && file.is_file() && fs::File::open(&file).is_ok())
}

impl Engine {
    /// The kept answer to the ViGEmBus check (05, fix 2): the screens' driver checks refresh
    /// it, and the program reads it at start.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn xbox_state(&self) -> Arc<crate::xbox_wiring::XboxBusState> {
        Arc::clone(&self.xbox_state)
    }
}

/// The program's facts for Search and Health: [`TestFacts`] over the engine, made afresh for
/// each question, so what a window shows is what the program is now. With the engine gone
/// (quitting) every answer is "nothing".
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the screens installed by the Qt program (feature qt)"
    )
)]
pub(crate) struct EngineFacts(pub(super) Weak<Engine>);

impl EngineFacts {
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    fn ask<T>(&self, none: T, f: impl FnOnce(&TestFacts<'_>) -> T) -> T {
        match self.0.upgrade() {
            Some(engine) => f(&engine.health_facts()),
            None => none,
        }
    }
}

impl Facts for EngineFacts {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.ask(false, |f| f.plugged(guid, name))
    }

    /// The one naming rule's answer for the open profile (02 S151, [`Engine::device_name`]):
    /// the user's name included, so a label adds no alias of its own.
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.0
            .upgrade()
            .map(|engine| engine.device_name(guid, held))
            .unwrap_or_default()
    }

    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.ask(true, |f| f.vjoy_off(vjoy_id))
    }

    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.ask(Claim::default(), |f| f.vjoy_claim(vjoy_id))
    }

    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.ask(BTreeSet::new(), |f| f.vjoy_driver_ids(vjoy_id, kind))
    }

    fn xbox_pad_count(&self) -> u32 {
        self.ask(1, |f| f.xbox_pad_count())
    }

    fn xbox_pad_label(&self, pad: u32) -> String {
        self.ask(String::new(), |f| f.xbox_pad_label(pad))
    }

    fn xbox_available(&self) -> bool {
        self.ask(false, |f| f.xbox_available())
    }

    fn xbox_output_on(&self) -> bool {
        self.ask(true, |f| f.xbox_output_on())
    }

    fn osc_target_ids(&self) -> Vec<String> {
        self.ask(Vec::new(), |f| f.osc_target_ids())
    }

    fn osc_output_enabled(&self) -> bool {
        self.ask(true, |f| f.osc_output_enabled())
    }

    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.ask(None, |f| f.osc_input(uid))
    }

    /// Not asked of a fresh [`TestFacts`]: that lists the devices, and a file needs no list.
    fn file_accessible(&self, path: &str) -> bool {
        self.0
            .upgrade()
            .is_some_and(|engine| file_accessible(path, &engine.modules_folder))
    }

    fn logical(&self) -> LogicalDevice {
        self.ask(LogicalDevice::default(), |f| f.logical())
    }

    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.ask(String::new(), |f| f.key_name(scan_code, extended))
    }
}

impl gremlin_core::usages::UsageFacts for EngineFacts {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.ask(String::new(), |f| {
            gremlin_core::usages::UsageFacts::vjoy_module_name(f, vjoy_id)
        })
    }

    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        self.ask(None, |f| {
            gremlin_core::usages::UsageFacts::device_ids(f, guid)
        })
    }
}
