// SPDX-License-Identifier: GPL-3.0-only

//! What the Calibration, OSC Server and OSC Feedback screens ask of the engine (BACKEND-WIRING
//! group 6): the connected sticks and their axes, the saved curves read again,
//! the live feed of joystick events, the vJoy devices, the Logical Device's controls and the
//! open profile's stateful actions. The adapters in `crate::screen_ports` call these.

use std::path::PathBuf;

use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::flow::FlowGraph;
use gremlin_core::modules::{guid_key, GateSources};
use gremlin_core::owners::Doc;
use gremlin_core::references::{self as refs, IdKey};
use gremlin_core::usages::{input_id_of, reached_boxes_in};
use gremlin_ui::backends::calibration::{CalibrationFeed, JoystickEvent};

use super::facts::TestFacts;
use super::*;

impl Engine {
    /// The connected devices the module layer reads (`device_initialization.physical_devices`).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Calibration screen (feature qt)")
    )]
    pub(crate) fn gate_sources(&self) -> GateSources {
        self.sources.gate_sources()
    }

    /// The axes of a connected stick, in the driver's order; none when it is not connected
    /// (`hardware.device_info(guid).axis_map[i].axis_index`).
    pub(crate) fn stick_axes(&self, guid: &str) -> Option<Vec<u32>> {
        let wanted = guid_key(guid);
        self.sources
            .input_axes()
            .into_iter()
            .find(|(device, _)| guid_key(device) == wanted)
            .map(|(_, axes)| axes)
    }

    /// The module files' folder (`store.modules_dir()`).
    pub(crate) fn modules_dir(&self) -> PathBuf {
        self.modules_folder.clone()
    }

    /// Reload calibration: the curves are read again from the module files
    /// (the module layer swaps them whole).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Calibration screen (feature qt)")
    )]
    pub(crate) fn reload_calibrations(&self) {
        self.modules.on_config_changed();
    }

    /// Hands the Calibration models their live feed (once).
    pub(crate) fn set_calibration_feed(&self, feed: CalibrationFeed) {
        let _ = self.calibration_feed.set(feed);
    }

    /// `_calibration_axis_event`: the raw value of an axis the driver sent, before the
    /// calibration, on its way to the Calibration models.
    pub(super) fn feed_calibration(&self, data: &JoystickInputData) {
        let Some(feed) = self.calibration_feed.get() else {
            return;
        };
        let guid = guid_text(&data.device_guid);
        feed.joystick_event(&JoystickEvent {
            device_guid: &guid,
            is_axis: data.input_type == INPUT_AXIS,
            identifier: u32::from(data.input_index),
            synthetic: false,
            raw: Some(i64::from(data.value)),
        });
    }

    /// `device_change_event`: the Calibration models read the connected sticks again.
    pub(super) fn calibration_device_change(&self) {
        if let Some(feed) = self.calibration_feed.get() {
            feed.device_change();
        }
    }

    /// The vJoy driver as the output module's `VJoyDevices` (what a held device has).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the vJoy Viewer (feature qt)")
    )]
    pub(crate) fn vjoy_devices(&self) -> std::sync::Arc<dyn gremlin_core::modules::VJoyDevices> {
        std::sync::Arc::new(crate::outputs::VJoyOut::new(std::sync::Arc::clone(
            &self.vjoy,
        )))
    }

    /// `output.vjoy_ids()`: the vJoy devices set up in the driver.
    pub(crate) fn vjoy_device_ids(&self) -> Vec<i64> {
        self.vjoy.ids().into_iter().map(i64::from).collect()
    }

    /// Hands the engine the Logical Device's rows (once): the controls Feedback lists.
    pub(crate) fn set_logical_rows(
        &self,
        rows: Arc<gremlin_core::logical_device::LogicalDeviceRows>,
    ) {
        let _ = self.logical_rows.set(rows);
    }

    /// The Logical Device as it is now: the program's rows, so an input added while the
    /// program runs is there for the next Run, Health and Feedback; without them (no
    /// screens), the file as it was read at the start.
    pub(crate) fn logical_now(&self) -> LogicalDevice {
        self.logical_rows
            .get()
            .map_or_else(|| self.logical.clone(), |rows| rows.run_device())
    }

    /// A Logical Device input's value by its uid, else its label (Feedback's source).
    pub(crate) fn logical_value(&self, key: &str) -> Option<InputValue> {
        use gremlin_core::logical_rows::Ref;
        let Some(rows) = self.logical_rows.get() else {
            return self.logical.value_by_name(key);
        };
        rows.read(|rows| {
            let what = rows
                .by_uid(key)
                .map_or(Ref::Label(key), |r| Ref::Ident(r.ident()));
            rows.value(what).ok()
        })
    }

    /// Hands the engine OSC's targets from the program's file owner (once): a script's
    /// `osc.send` finds its target by name there (`osc_output._settings()` targets).
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt program's Scripts install calls it (feature qt)"
        )
    )]
    pub(crate) fn set_script_targets(&self, targets: crate::script_osc::Targets) {
        let _ = self.script_targets.set(targets);
    }

    /// Hands the engine the one owner of each script's load error (the Scripts page's list):
    /// the engine's own list is dropped.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt program's Scripts install calls it (feature qt)"
        )
    )]
    pub(crate) fn set_script_errors(&self, errors: Arc<dyn crate::scripts::ScriptErrors>) {
        *lock(&self.script_errors) = errors;
        *lock(&self.own_scripts) = None;
    }

    /// The Logical Device's controls for a script's `LogicalDeviceVariable`: the program's
    /// rows once its owners stand, none before.
    pub(crate) fn logical_inputs(&self) -> Arc<dyn gremlin_scripting::LogicalInputs> {
        match self.logical_rows.get() {
            Some(rows) => Arc::new(crate::script_logical::AppLogicalInputs(Arc::clone(rows))),
            None => Arc::new(gremlin_scripting::NoLogicalInputs),
        }
    }

    /// `LogicalDevice().to_dict()["controls"]`: the controls in memory, unsaved ones included
    /// (none until the program's owners stand).
    pub(crate) fn logical_controls(&self) -> Vec<Doc> {
        self.logical_rows
            .get()
            .map(|rows| rows.controls())
            .unwrap_or_default()
    }

    /// `action_state.stateful_actions(profile)` of the open profile, for the kinds with
    /// `has_feedback_state`: (action id, "<input> · <mode> · <action>"), sorted by label; none
    /// when no profile is open.
    pub(crate) fn stateful_actions(&self) -> Option<Vec<(String, String)>> {
        let profile = self.open_profile()?;
        let facts = self.health_facts();
        let graph = FlowGraph::of(&profile);
        let mut found: Vec<(String, String)> = Vec::new();
        for item in &profile.inputs {
            let label = self.input_label(&facts, item);
            let mode = if item.mode.is_empty() {
                "Default"
            } else {
                item.mode.as_str()
            };
            for binding in &item.bindings {
                // The boxes the start reaches; a kind sends a state when its declaration says so
                // (`has_feedback_state`, 16 S47).
                for action in reached_boxes_in(&graph, &profile, &binding.id) {
                    let tag = action.attribute("type").unwrap_or("");
                    if !action_registry::get(tag).is_some_and(|d| d.has_feedback_state) {
                        continue;
                    }
                    let id = action.attribute("id").unwrap_or("").to_owned();
                    let text = format!("{label} · {mode} · {}", action_registry::shown_name(tag));
                    if !found.iter().any(|(i, t)| *i == id && *t == text) {
                        found.push((id, text));
                    }
                }
            }
        }
        // A stable sort by the label.
        found.sort_by(|a, b| a.1.cmp(&b.1));
        Some(found)
    }

    /// `action_state._input_label`: the input's own name, else "<device> <control>".
    fn input_label(&self, facts: &TestFacts<'_>, item: &profile_xml::Input) -> String {
        if !item.action_name.is_empty() {
            return item.action_name.clone();
        }
        let device = if item.device_id.is_empty() {
            String::new()
        } else {
            self.device_shown_name(&item.device_id)
        };
        let control = match InputType::from_name(&item.input_type) {
            Ok(input_type) => {
                let id: IdKey = input_id_of(item);
                refs::input_label(facts, input_type, &id)
            }
            Err(_) => item.input_id.clone(),
        };
        format!("{device} {control}").trim().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use gremlin_ui::backends::calibration::CalibrationSink;

    use super::*;

    /// What the Calibration models were told.
    #[derive(Default)]
    struct Told(Mutex<Vec<String>>);

    impl CalibrationSink for Told {
        fn axis_event(&self, guid: &str, axis_id: u32, raw: i64) {
            lock(&self.0).push(format!("axis {guid} {axis_id} {raw}"));
        }
        fn devices_changed(&self) {
            lock(&self.0).push("devices".to_owned());
        }
    }

    fn engine(tag: &str) -> (Arc<Engine>, PathBuf) {
        crate::test_mode::tests::install_actions();
        let dir =
            std::env::temp_dir().join(format!("gremlin-wire6-engine-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (Engine::new(&dir).unwrap(), dir)
    }

    #[test]
    fn an_axis_the_driver_sends_reaches_the_calibration_feed_raw_and_before_the_calibration() {
        let (engine, dir) = engine("feed");
        let sink = Arc::new(Told::default());
        engine.set_calibration_feed(CalibrationFeed::new(sink.clone()));
        let guid = gremlin_drivers::fakes::stick_guid();
        let name = guid_text(&guid);
        // The real path: the fake driver's queue, the pump, `to_event`.
        assert!(engine.deliver(guid, INPUT_AXIS, 2, 12345));
        // A button is no axis; a device change goes to the models once the hot-plug runs.
        assert!(engine.deliver(guid, INPUT_BUTTON, 1, 1));
        let hot = EngineHotPlug(Arc::downgrade(&engine));
        hot.device_change();
        assert_eq!(
            *lock(&sink.0),
            [format!("axis {name} 2 12345"), "devices".to_owned()]
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sticks_axes_and_the_vjoy_ids_come_from_the_connected_devices() {
        let (engine, dir) = engine("axes");
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        let axes = engine.stick_axes(&stick.to_lowercase()).expect("connected");
        assert!(!axes.is_empty());
        assert_eq!(
            engine.stick_axes("11111111-2222-3333-4444-555555555555"),
            None
        );
        assert_eq!(engine.vjoy_device_ids(), vec![1]);
        assert_eq!(engine.modules_dir(), dir.join("modules"));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_logical_devices_controls_are_none_until_the_programs_owners_stand() {
        // The rows' own tests (and `program_owners`) cover the controls once they are given.
        let (engine, dir) = engine("logical");
        assert!(engine.logical_controls().is_empty());
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_stateful_actions_of_the_open_profile_are_labelled_by_input_mode_and_type() {
        let (engine, dir) = engine("stateful");
        assert_eq!(engine.stateful_actions(), None, "no profile");
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        let profile = format!(
            r#"<?xml version="1.0"?><profile version="17"><inputs>
            <input><device-id>{stick}</device-id><input-type>button</input-type><mode>Fly</mode>
              <input-id>3</input-id><binding id="root1"><behavior>button</behavior>
              <connect id="c1" to="tempo1"/></binding></input>
            <input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default</mode>
              <input-id>4</input-id><action-name>My fire</action-name>
              <binding id="root2"><behavior>button</behavior>
              <connect id="c2" to="toggle2"/></binding></input>
            </inputs><library>
            <action id="tempo1" type="tempo"><connect id="c3" point="long" to="toggle1"/></action>
            <action id="toggle1" type="smart-toggle"/>
            <action id="toggle2" type="smart-toggle"/>
            </library><modes><mode>Default</mode><mode>Fly</mode></modes></profile>"#
        );
        let path = dir.join("p.xml");
        fs::write(&path, profile).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
        let found = engine.stateful_actions().expect("a profile is open");
        let labels: Vec<&str> = found.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(found.len(), 3, "{labels:?}");
        // Sorted by label; an input's own name stands in for "<device> <control>".
        assert!(labels.windows(2).all(|w| w[0] <= w[1]), "{labels:?}");
        assert!(
            labels.contains(&"My fire · Default · Smart Toggle"),
            "{labels:?}"
        );
        assert!(
            labels.iter().any(|l| l.ends_with("Button 3 · Fly · Tempo")),
            "{labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|l| l.ends_with("Button 3 · Fly · Smart Toggle")),
            "{labels:?}"
        );
        assert!(found.iter().any(|(id, _)| id == "toggle1"));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 16 S47: a kind sends a state when its declaration says `has_feedback_state`, not when it
    /// is on a hand list. A stand-in kind flagged true is listed; Smart Toggle declared false
    /// is not. Old code: the hand list `STATEFUL` (Smart Toggle and Tempo) is used and the
    /// registry is not read.
    #[test]
    fn the_stateful_actions_follow_has_feedback_state() {
        use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
        let (engine, dir) = engine("stateful-flag");
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        let profile = format!(
            r#"<?xml version="1.0"?><profile version="17"><inputs>
            <input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default</mode>
              <input-id>5</input-id><binding id="s1"><behavior>button</behavior>
              <connect id="c1" to="flagged1"/></binding></input>
            </inputs><library>
            <action id="flagged1" type="stand-in-state"><connect id="c2" to="toggle1"/></action>
            <action id="toggle1" type="smart-toggle"/>
            </library><modes><mode>Default</mode></modes></profile>"#
        );
        let path = dir.join("p.xml");
        fs::write(&path, profile).unwrap();
        let flagged = ActionDeclaration {
            tag: "stand-in-state",
            name: "Stand In State",
            short_name: "",
            heading: Heading::Other,
            inputs: &[InputType::JoystickButton],
            points: Points::Out,
            point_type: None,
            changes_value: false,
            runs_while_paused: false,
            keeps_memory: false,
            has_feedback_state: true,
            is_timing_box: false,
            what_it_does: "",
            form: "",
            icon: "",
            modes: None,
            box_values: &[],
        };
        let mut toggle = action_registry::get("smart-toggle")
            .expect("declared")
            .clone();
        toggle.has_feedback_state = false;
        let found = action_registry::with_declarations(vec![flagged, toggle], || {
            engine.open_here(path.to_str().unwrap()).unwrap();
            engine.stateful_actions().expect("a profile is open")
        });
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "flagged1");
        assert!(
            found[0].1.ends_with("Default · Stand In State"),
            "{found:?}"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 16 S4: the open profile's stateful boxes are the ones a start reaches; a Smart Toggle no
    /// connection reaches (it only has a lane) is not listed. Old code: it walks `root_action`,
    /// which a start has not.
    #[test]
    fn a_stateful_box_no_start_reaches_is_not_listed() {
        let (engine, dir) = engine("stateful-reach");
        let stick = guid_text(&gremlin_drivers::fakes::stick_guid());
        let profile = format!(
            r#"<?xml version="1.0"?><profile version="17"><inputs>
            <input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default</mode>
              <input-id>6</input-id><binding id="s1"><behavior>button</behavior>
              <connect id="c1" to="toggle1"/></binding></input>
            </inputs><library>
            <action id="toggle1" type="smart-toggle"/>
            <action id="toggle2" type="smart-toggle"><lane mode="Default"/></action>
            </library><modes><mode>Default</mode></modes></profile>"#
        );
        let path = dir.join("p.xml");
        fs::write(&path, profile).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
        let found = engine.stateful_actions().expect("a profile is open");
        let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["toggle1"]);
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
