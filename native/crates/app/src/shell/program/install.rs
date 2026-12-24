// SPDX-License-Identifier: GPL-3.0-only

//! `AppProgram`'s install steps over the built runtime: the main window's context objects,
//! Save Diagnostics, the device tool windows and what runs once `Main.qml` is up.

use super::start_window::MainBackend;
use super::AppProgram;
use crate::runtime::Runtime;
use crate::shell::start_steps::{self, StartArgs};
use crate::shell::StartupError;
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::notices::NoticeHub;
use gremlin_core::trace;
use gremlin_ui::backends;
use gremlin_ui::diagnostics_window::choice::TraceControl;
use gremlin_ui_shim::app_ffi::app_shim;
use std::path::Path;
use std::sync::Arc;

impl AppProgram {
    /// The QML modules the program registers, and the main
    /// window's `backend` and `uiState` over the owners (`Backend(engine)` then the context
    /// properties); the constructor's last step,
    /// `profileChanged`, before `Main.qml` loads.
    pub(super) fn install_main_window(
        &mut self,
        engine: usize,
        config: &Arc<Config>,
        runtime: &Runtime,
        profile: Option<Arc<crate::profile_host::ProfileHost>>,
    ) {
        let (Some(folders), Some(notices), Some(profile), Some(tester)) = (
            self.folders.as_ref(),
            self.notices.clone(),
            profile,
            crate::tester_wiring::program(),
        ) else {
            return;
        };
        // the `Gremlin.Device` (DeviceModuleMarker's only job, TMP-40), `Gremlin.UI`,
        // and `Gremlin.Config` modules and the types registered in them, `ModelFactory`.
        crate::main_window::install_program_types(
            config,
            &self.main_window_address,
            Arc::clone(&notices),
            tester.link,
            gremlin_core::file_refs::Places::new(
                &self.user_profile.to_string_lossy(),
                &folders.profiles_dir().to_string_lossy(),
            ),
        );
        // MH-OUTDEV: the vJoy selector's port over the engine's output module.
        if let Some(engine) = runtime.engine() {
            crate::output_devices::install(engine);
        }
        let window = crate::main_window::build(crate::main_window::Inputs {
            config,
            folders,
            notices: Arc::clone(&notices),
            profile,
            held: runtime.held().clone(),
            clock: Arc::clone(&self.clock),
            devices: runtime.devices(),
            version: self.version.clone(),
            exe: &self.exe,
            root: &self.root,
            test_mode: self.test_mode(),
        });
        app_shim::engine_set_context_object(engine, "backend", window.installed.backend);
        app_shim::engine_set_context_object(engine, "uiState", window.installed.ui_state);
        // The signal hub as a QObject (made by `install_program_types`).
        app_shim::engine_set_context_object(engine, "signal", gremlin_ui::signal_object::address());
        // `whatsNew` was made first, in `install_screens`: before the Update model records the
        // running version (01 S121).
        // MH-WIN: `windowTrace` and `memoryRelease` before Main.qml loads (its first page loads
        // are seen); Screen Saver Mode's line of the Save Window State block
        // (`on, keeping displays off no`).
        let ssm_text: Option<gremlin_ui::backends::window_trace::ScreenSaverText> =
            runtime.engine().map(|engine| {
                let ssm = Arc::clone(engine.screen_saver());
                Arc::new(move || {
                    let status = ssm.mode().status();
                    format!(
                        "{}, keeping displays off {}",
                        if status.listening { "on" } else { "off" },
                        if status.keeping_off { "yes" } else { "no" }
                    )
                }) as _
            });
        let (release, trace) = crate::main_window::window_trace_objects(engine, ssm_text);
        // MH-WIN: the three context properties of the window trace, the memory release and the
        // device photo maker (the maker works over the module files' owner).
        app_shim::engine_set_context_object(engine, "windowTrace", trace);
        app_shim::engine_set_context_object(engine, "memoryRelease", release);
        if let Some((owner, env)) = runtime.pictures() {
            let maker = crate::main_window::device_photo_maker(owner, env, engine);
            app_shim::engine_set_context_object(engine, "devicePhotoMaker", maker);
        }
        window
            .installed
            .call("profile_changed", &serde_json::json!([]));
        // FG-WATCH: auto-load's foreground watcher, started now when the option is on.
        self.process_watch = Some(crate::process_watch::wire_program(
            config,
            &notices,
            window.installed.backend,
        ));
        self.restart_on_exit = Arc::clone(&window.restart_on_exit);
        self.main_window = Some(window);
    }

    /// Save Diagnostics (01 S126-S132, S212, S213): the program's facts and its device exports
    /// (the Library's pack owners), the Running now file's reads (S254), this PC's names and
    /// Desktop, the tracer for the trace-first countdown and how the last run ended (S251).
    pub(super) fn install_diagnostics(
        &self,
        runtime: &Runtime,
        pack_owners: Arc<crate::pack_owners::AppPackOwners>,
    ) {
        let (Some(engine), Some(devices), Some(folders), Some(config)) = (
            runtime.engine(),
            runtime.devices(),
            self.folders.as_ref(),
            self.config.as_ref(),
        ) else {
            return;
        };
        let source = Arc::new(crate::diag_source::ProgramDiagSource {
            logs: folders.logs_dir(),
            settings: self.user_folder.join("configuration.json"),
            tester: crate::diag_source::tester_dir(Path::new(&folders.data_folder())),
            modules: self.user_folder.join("modules"),
            library: folders.library_dir(),
            devices: Arc::clone(devices),
            engine: Arc::downgrade(engine),
            window_state: crate::diag_source::window_state(),
            version: self.version.clone(),
            pack_owners,
            running: crate::diag_source::RunningNow {
                diagnostics: crate::diag_source::diagnostics_dir(&self.user_folder),
                reads: crate::diag_source::CallReads::program(
                    Arc::downgrade(engine),
                    Arc::clone(config) as _,
                    self.test_mode(),
                    crate::tester_wiring::program(),
                ),
            },
        });
        let targets = Arc::new(crate::trace_targets::ProgramTraceTargets::new(
            Arc::clone(devices),
            engine,
            trace::global().clone(),
        ));
        backends::diagnostics::install(Arc::new(diagnostics_backend(
            source,
            Arc::clone(&self.clock),
            Arc::new(backends::diagnostics::TracerControl::new(
                trace::global().clone(),
                targets,
            )),
        )));
    }

    /// WIRE-4: Reset Devices + Drivers + HidHide + Update (`tool_hosts`); in test mode over fakes
    /// that touch no device, driver, HidHide state or network.
    pub(super) fn install_device_tools(
        &self,
        runtime: &Runtime,
        config: &Arc<Config>,
        profile: Option<Arc<crate::profile_host::ProfileHost>>,
        tester: crate::tester_wiring::TesterWiring,
        hardware: Option<Arc<gremlin_ui::backends::hardware_host::RustHardwareHost>>,
    ) {
        let devices = runtime.devices().cloned();
        let env = crate::tool_hosts::ToolEnv {
            test_mode: self.test_mode(),
            config: Arc::clone(config),
            clock: Arc::clone(&self.clock),
            folders: match &self.folders {
                Some(folders) => Arc::clone(folders),
                None => return,
            },
            joysticks: Arc::new(move || {
                devices
                    .as_ref()
                    .map(|d| d.joystick_devices())
                    .unwrap_or_default()
            }),
            version: self.version.clone(),
            exe_dir: self.exe.parent().map(Path::to_path_buf).unwrap_or_default(),
            tester,
            hardware,
        };
        let profile = profile.map(|p| p as Arc<dyn crate::tool_hosts::OpenProfile>);
        match crate::tool_hosts::ToolBackends::build(&env, profile) {
            Ok(tools) => {
                tools.install(runtime.engine().map(|engine| engine.xbox_state()));
                // `device_change_event`: the two windows list the devices again.
                if let Some(engine) = runtime.engine() {
                    engine.follow_device_changes(Arc::new(crate::tool_hosts::devices_changed));
                }
            }
            Err(error) => {
                ::log::error!(target: "system", "Device tool windows not installed: {error}");
            }
        }
    }

    /// The steps once `Main.qml` is up (the update gate, `process_cmd_args`, the update check, the
    /// settings and folder notices; the vJoy notice follows in `build_app`): HYBRID-AUDIT G2-G4.
    /// With files in the old layout (16 S277, 01 S263) the Update your files window comes first and
    /// everything after it is its continuation, which runs when it closes (01 S268).
    pub(super) fn after_main_loaded(
        &self,
        config: &Arc<Config>,
        notices: &Arc<dyn NoticeHub>,
        args: &StartArgs,
    ) -> Result<(), StartupError> {
        let backend = self.main_window.as_ref().map_or(0, |w| w.installed.backend);
        // `update_model.startup(self.updater)`: said after a failed update, then the check when
        // the user wants one (01 S11); called at once.
        let updater = self
            .updater_address
            .load(std::sync::atomic::Ordering::SeqCst);
        let rest = {
            let (args, launch_dir) = (args.clone(), self.launch_dir.clone());
            let (config, notices, folders) = (
                Arc::clone(config),
                Arc::clone(notices),
                self.folders.clone(),
            );
            move |closed: start_steps::Closed| -> Result<(), StartupError> {
                if backend != 0 {
                    let mut window = MainBackend { backend };
                    start_steps::process_cmd_args_after(
                        trace::global(),
                        &args,
                        &launch_dir,
                        &config,
                        folders.as_deref(),
                        notices.as_ref(),
                        &mut window,
                        closed,
                    )?;
                }
                if updater != 0
                    && !gremlin_ui::action_editor_models::invoke_json(updater, "startup", &[])
                {
                    ::log::error!(target: "system", "Update: the model has no startup call");
                }
                if let Some(folders) = folders.as_ref() {
                    start_steps::announce_start_notices(&config, folders, &notices);
                }
                Ok(())
            }
        };
        let (Some(folders), true) = (self.folders.as_ref(), backend != 0) else {
            return rest(start_steps::Closed::Clear);
        };
        let mut gate = crate::converter_host::StartGate {
            host: crate::converter_host::ConverterHost::install(
                Arc::clone(folders),
                Arc::clone(&self.clock),
            ),
            last_profile: start_steps::last_profile(config, Some(&**folders)),
        };
        let hub = Arc::clone(notices);
        start_steps::convert_gate(args, &mut gate, Box::new(rest), move |error| {
            // The start can't end any more: the person is told in a box.
            ::log::error!(target: "system", "Start after the update window: {}", error.details);
            hub.send(
                gremlin_core::notices::Notice::ShowError {
                    message: error.summary,
                    details: error.details,
                },
                gremlin_core::notices::Origin::Rust,
            );
        })
    }
}

/// The Save Diagnostics backend as the program installs it: this PC's names, and Suggested
/// asking the previous-run record how the last run ended (01 S251, S233). One function so a
/// test builds exactly what the program installs.
fn diagnostics_backend(
    source: Arc<dyn backends::diagnostics::ProgramFacts>,
    clock: Arc<dyn Clock>,
    trace: Arc<dyn TraceControl>,
) -> backends::diagnostics::RustDiagnosticsBackend {
    backends::diagnostics::RustDiagnosticsBackend::new(
        source,
        Arc::new(backends::diagnostics::SystemHost::new(Arc::new(
            app_shim::desktop_location,
        ))),
        clock,
        trace,
    )
    .with_last_run(Arc::new(crate::previous_run::last_run_clean))
}

#[cfg(test)]
mod tests;
