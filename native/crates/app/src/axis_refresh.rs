// SPDX-License-Identifier: GPL-3.0-only

//! The axes sent again at Run start and at a mode change (`CodeRunner._refresh_axes`,
//! `_refresh_on_mode_change`, `gremlin/input_refresh.py`; 06 S8, 02 S42): the profile's
//! vJoy Initial Values first, always, through the output module; then, when the Options
//! switch is on, every input device's axes at their current value, as synthetic events
//! through the input modules (only what a module claims enters the wiring).

use gremlin_core::config::{Config, Value as Setting};
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::modules::{InputModules, OutputModule};
use gremlin_core::profile_model::settings::Settings;
use gremlin_core::profile_xml::Profile;
use gremlin_core::wiring::{ControlId, InputState};

use crate::module_sources::ModuleSources;

/// Options > General > Devices: "Refresh axes when Run starts".
pub const ON_RUN_START: &str = "refresh-axis-on-activation";
/// Options > General > Devices: refresh the axes at a mode change.
pub const ON_MODE_CHANGE: &str = "refresh-axis-on-mode-change";

/// Whether the switch is on (`Configuration().value("global", "general", name)`); both
/// are registered on by default (`joystick_gremlin.py`), so a missing or unreadable value
/// counts as on.
pub fn switched_on(config: &Config, name: &str) -> bool {
    match config.value("global", "general", name) {
        Ok(Setting::Bool(on)) => on,
        Ok(Setting::Text(text)) => !text.trim().eq_ignore_ascii_case("false"),
        _ => true,
    }
}

/// The profile's vJoy Initial Values, written through the output module (06 S8, Q7).
pub fn write_initial_values(profile: &Profile, output: &OutputModule) {
    for (vjoy_id, axes) in Settings::from_element(&profile.settings).vjoy_initial_values {
        let Ok(vjoy_id) = u32::try_from(vjoy_id) else {
            continue;
        };
        for (axis, value) in axes {
            if let Ok(axis) = u32::try_from(axis) {
                output.write_vjoy_axis_linear(vjoy_id, axis, value);
            }
        }
    }
}

/// `RefreshPhysicalInputs.refresh_axes`: one synthetic axis event per axis of every input
/// device, at its current value (an axis not moved since the program started is read
/// from the driver once, D-02-Q7); only the axes their input module claims.
pub fn axis_events(
    sources: &ModuleSources,
    modules: &InputModules,
    inputs: &dyn InputState,
) -> Vec<Event> {
    let mut events = Vec::new();
    for (guid, axes) in sources.input_axes() {
        for axis in axes {
            let id = InputId::Index(axis);
            if !modules.forward_joystick(&guid, InputType::JoystickAxis, &id) {
                continue;
            }
            let value = inputs.axis_value(&guid, &ControlId::Index(axis));
            let mut event = Event::new(InputType::JoystickAxis, id, &guid, InputValue::Axis(value));
            // The program made it, not the stick (`JoystickAction`, 02 S44).
            event.synthetic = true;
            events.push(event);
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use gremlin_core::control::ControlApi;
    use serde_json::{json, Value};

    use crate::test_mode::{control_api, Engine};

    const USER: &str = "../../../test/behaviour/user/Gremlin Platforms";
    const XBOX: &str = include_str!("../../../../test/behaviour/profiles/aother_map_to_xbox.xml");
    const AS_BUTTON: &str = include_str!("../../../../test/behaviour/profiles/treat_as_button.xml");

    /// The behaviour suite's user folder under a fresh engine, `profile` loaded and run.
    fn running(tag: &str, profile: &str) -> (Arc<Engine>, Arc<ControlApi>, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("gremlin-app-refresh-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let modules = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(USER)
            .join("modules");
        for name in ["Test Stick", "vJoy 1"] {
            let folder = dir.join("modules").join(name);
            fs::create_dir_all(&folder).unwrap();
            for file in ["module.json", "device.json"] {
                fs::copy(modules.join(name).join(file), folder.join(file)).unwrap();
            }
        }
        let engine = Engine::new(&dir).unwrap();
        let api = control_api(&engine, "test");
        let path = dir.join("profile.xml");
        fs::write(&path, profile).unwrap();
        call(
            &api,
            "profile.load",
            json!({"path": path.to_str().unwrap()}),
        );
        call(&api, "test.reset", json!({}));
        call(&api, "run.start", json!({}));
        (engine, api, dir)
    }

    fn call(api: &ControlApi, name: &str, args: Value) -> Value {
        let reply = api.dispatch(name, Some(&args));
        assert!(reply.get("error").is_none(), "{name}: {reply}");
        reply.get("result").cloned().unwrap_or(reply)
    }

    fn vjoy_changes(api: &ControlApi) -> Vec<Value> {
        call(api, "test.read_outputs", json!({}))["vjoy"]["1"]["changes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    fn done(engine: &Engine, dir: &Path) {
        engine.shutdown();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_run_start_sends_the_resting_axes_through_the_bindings() {
        // Axis 3 drives the left trigger over its full range: the stick at rest (centre)
        // is a half pull, sent at Run start (02 S42), not only when the stick moves.
        let (engine, api, dir) = running("start", XBOX);
        let pad = call(&api, "test.read_outputs", json!({}))["xbox"]["1"].clone();
        assert_eq!(pad["bLeftTrigger"], json!(128), "{pad}");
        assert_eq!(pad["sThumbLX"], json!(0), "{pad}");
        done(&engine, &dir);
    }

    #[test]
    fn the_first_value_after_the_start_is_a_move_from_the_resting_value() {
        // The axis was sent at rest (0) at Run start, so 0 -> 0.7501 jumps across the
        // 0.25..0.75 range: a press and a release (06 S39).
        let (engine, api, dir) = running("jump", AS_BUTTON);
        let device = "Test Stick";
        call(
            &api,
            "test.send_input",
            json!({"device": device, "kind": "axis", "id": 1, "value": 0.7501}),
        );
        let buttons: Vec<Value> = vjoy_changes(&api)
            .into_iter()
            .filter(|c| c["kind"] == "button" && c["id"] == 1)
            .map(|c| c["value"].clone())
            .collect();
        // The rest writes of the start come first (all up), then the jump.
        assert_eq!(buttons[buttons.len() - 2..], [json!(true), json!(false)]);
        done(&engine, &dir);
    }

    #[test]
    fn a_vjoy_opened_at_run_start_is_written_at_rest_and_initial_values_follow() {
        let profile = AS_BUTTON.replace(
            "<startup-mode>Default</startup-mode>",
            "<startup-mode>Default</startup-mode><vjoy-initial-value><vjoy-id>1</vjoy-id>\
             <axis-id>2</axis-id><value>0.5</value></vjoy-initial-value>",
        );
        let (engine, api, dir) = running("open", &profile);
        let changes = vjoy_changes(&api);
        let short: Vec<(String, u64)> = changes
            .iter()
            .map(|c| {
                (
                    c["kind"].as_str().unwrap().to_owned(),
                    c["id"].as_u64().unwrap(),
                )
            })
            .collect();
        // `VJoy.reset` at acquire: axes 1-8, buttons 1-64, hats 1-2, all at rest.
        let mut expected: Vec<(String, u64)> = (1..=8).map(|a| ("axis".to_owned(), a)).collect();
        expected.extend((1..=64).map(|b| ("button".to_owned(), b)));
        expected.extend((1..=2).map(|h| ("hat".to_owned(), h)));
        assert_eq!(short[..expected.len()], expected[..]);
        assert!(changes[..expected.len()]
            .iter()
            .all(|c| c["value"] == json!(0.0)
                || c["value"] == json!(false)
                || c["value"] == json!([0, 0])));
        // Then the Initial Value of axis 2 (06 S8).
        assert_eq!(
            changes[expected.len()],
            json!({"kind": "axis", "id": 2, "value": 0.5})
        );
        done(&engine, &dir);
    }
}
