// SPDX-License-Identifier: GPL-3.0-only

//! The engine's OSC side: OSC Feedback over the engine, OSC's module file and a script's `osc.send` targets.

use super::*;

/// OSC's default target id (`osc_device_file.default_target`: uuid5 of "target:default"),
/// the one target a module file without "targets" has.
pub(super) const OSC_DEFAULT_TARGET: &str = "296f02b125fa584ea2f77f94cd8de38d";

/// OSC's module file document in the modules folder (None when there is no readable file).
/// OSC Feedback over the engine: OSC's module file, the engine's mode and Run state, the
/// output module's vJoy values, the Logical Device and the OSC host; it polls on the input
/// thread and sends through the Run's OSC sender.
pub(super) fn osc_feedback(
    me: &Arc<OnceLock<Weak<Engine>>>,
    modules_folder: &Path,
    input: &InputThread<Event>,
    host: &Host,
    osc: &Arc<AppOscHost>,
    output: &OutputModule,
) -> Arc<OscFeedback> {
    let folder = modules_folder.to_path_buf();
    let cell = Arc::clone(me);
    let engine_of = Arc::clone(me);
    let poster = input.clone();
    let feedback = OscFeedback::new(
        Arc::new(move || Ok(read_osc_doc(&folder))),
        Arc::new(AppFeedbackSources {
            run: Arc::new(move || {
                cell.get()
                    .and_then(Weak::upgrade)
                    .map(|engine| {
                        let state = lock(&engine.state);
                        (state.mode.clone(), state.running.then_some(state.paused))
                    })
                    .unwrap_or_default()
            }),
            vjoy: Arc::new(ModuleReader(output.clone())),
            logical: Arc::new(move |key| engine_of.get()?.upgrade()?.logical_value(key)),
            osc: Arc::downgrade(osc),
        }),
        Arc::new(input.clone()),
        // Ends quietly when the input thread has stopped.
        Arc::new(move |job| {
            let _ = poster.call(job);
        }),
        Box::new(host.clone()),
        gremlin_core::trace::global().clone(),
    );
    osc.set_feedback(&feedback);
    feedback
}

/// OSC output's routes (server and targets) from OSC's module file now (`osc_output._settings`);
/// the defaults when there is no file.
pub(super) fn read_osc_routes(modules_folder: &Path) -> gremlin_os_win::osc_net::OscRoutes {
    read_osc_doc(modules_folder)
        .and_then(|doc| match doc {
            Value::Object(doc) => Some(OscManager::routes_of(&ModuleFile { doc })),
            _ => None,
        })
        .unwrap_or_default()
}

pub(super) fn read_osc_doc(modules_folder: &Path) -> Option<Value> {
    let wanted = guid_key(UUID_OSC);
    fs::read_dir(modules_folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|dir| {
            fs::read_to_string(dir.join("device.json"))
                .ok()
                .and_then(|text| gremlin_core::pyjson::parse(&text).ok())
                .and_then(|doc| doc.get("id").and_then(Value::as_str).map(guid_key))
                .is_some_and(|id| id == wanted)
        })
        .and_then(|dir| {
            // `registry.read_doc`: a damaged file (bad JSON, not UTF-8) is skipped and named
            // in the log; one that can't be read or isn't an object gives nothing.
            let path = dir.join("module.json");
            let bytes = fs::read(&path).ok()?;
            let parsed = String::from_utf8(bytes.clone())
                .map_err(|_| gremlin_core::pyjson::utf8_error_text(&bytes).unwrap_or_default())
                .and_then(|text| gremlin_core::pyjson::parse(&text));
            match parsed {
                Ok(doc) => doc.is_object().then_some(doc),
                Err(error) => {
                    log::warn!(target: "system", "Skipped damaged file {}: {error}", path.display());
                    None
                }
            }
        })
}

/// OSC's targets as `(id, name)` from OSC's module file in `modules_folder` (`read_targets`: a
/// file without "targets" has the one "Default" target).
pub(super) fn osc_targets(modules_folder: &Path) -> Vec<(String, String)> {
    let doc = read_osc_doc(modules_folder).unwrap_or(Value::Null);
    let text = |target: &serde_json::Map<String, Value>, key: &str| {
        target
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    match doc.get("targets").and_then(Value::as_array) {
        Some(rows) => rows
            .iter()
            .filter_map(Value::as_object)
            .map(|t| (text(t, "id"), text(t, "name")))
            .collect(),
        None => {
            let target = gremlin_core::osc_files::default_target();
            vec![(text(&target, "id"), text(&target, "name"))]
        }
    }
}

impl Engine {
    /// Where a script's `osc.send` finds its target by name.
    pub(super) fn script_osc_targets(&self) -> Targets {
        if let Some(owned) = self.script_targets.get() {
            return Arc::clone(owned);
        }
        let folder = self.modules_folder.clone();
        Arc::new(move || osc_targets(&folder))
    }
}
