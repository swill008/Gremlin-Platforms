// SPDX-License-Identifier: GPL-3.0-only

//! MAPPER (D-J3-GATE-2026-12-13-B, answer 11; TMP-83): the Auto Mapping Tool's mapper over
//! the program. The mapping itself is `gremlin_core::auto_mapping::generate` over the open
//! profile; this file is what it reads from the program ([`AppMapperWorld`]: the module lists,
//! the plugged-in devices, the vJoy driver, the output module's file) and the one slot the
//! Tools dialog's `run_mapper` calls ([`MapperSlot`], filled once the runtime is up).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use gremlin_core::auto_mapping::{self, DestRow, Limits, MapperWorld, Options, SourceRow};
use gremlin_core::event::InputType;
use gremlin_core::history::{History, StillWriting};
use gremlin_core::history_profile::{record_run, RunInput};
use gremlin_core::modules::{Claim, Kind, Module, MODULE_FILE};
use gremlin_core::owners::{Doc, ModuleStoreOwner};
use gremlin_core::profile_model::CreateEnv;
use gremlin_core::pytext;
use gremlin_core::sync::lock;
use gremlin_ui::backends::auto_mapping::{ModuleRegistry, RustAutoMappingBackend};
use gremlin_ui::tools_window::UndoRefused;
use serde_json::{json, Value};

use crate::profile_host::ProfileHost;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;

/// `Tools.createMappings`' call into the mapper.
pub(crate) trait MapperPort: Send + Sync {
    /// The result line, or the text of the error (the profile is running).
    fn run(
        &self,
        sources: &[String],
        dests: &[String],
        options: &Options,
    ) -> Result<String, String>;
    /// Whether the last run can still be taken back (08 S97): its History entry is there, can
    /// be restored to before and has not been yet; [`StillWriting`] while History's writer is
    /// still writing (08 S24).
    fn can_undo(&self) -> Result<bool, StillWriting> {
        Ok(false)
    }
    /// The last run's History entry, Restore to before this change; the answer line, or why not.
    fn undo(&self) -> Result<String, UndoRefused> {
        Err(UndoRefused::Cannot("There is no run to undo.".to_owned()))
    }
}

/// Where the program's mapper is put once the runtime is up; the Tools dialog's backend asks it.
#[derive(Default)]
pub(crate) struct MapperSlot(Mutex<Option<Arc<dyn MapperPort>>>);

impl MapperSlot {
    pub(crate) fn install(&self, port: Arc<dyn MapperPort>) {
        *lock(&self.0) = Some(port);
    }

    /// The auto-mapping tool's `generate_module_mappings` over the open profile.
    pub(crate) fn run(
        &self,
        sources: &[String],
        dests: &[String],
        options: &Options,
    ) -> Result<String, String> {
        // The port is cloned out: the mapper runs with no lock of the slot held.
        let port = lock(&self.0).clone();
        match port {
            Some(port) => port.run(sources, dests, options),
            None => Err("No profile is open, so Auto Mapping can't run.".to_owned()),
        }
    }

    /// Whether the result's Undo this run can take the last run back (08 S97).
    pub(crate) fn can_undo(&self) -> Result<bool, StillWriting> {
        let port = lock(&self.0).clone();
        port.map_or(Ok(false), |port| port.can_undo())
    }

    /// Takes the last run back (08 S97).
    pub(crate) fn undo(&self) -> Result<String, UndoRefused> {
        let port = lock(&self.0).clone();
        match port {
            Some(port) => port.undo(),
            None => Err(UndoRefused::Cannot(
                "No profile is open, so the run can't be undone.".to_owned(),
            )),
        }
    }
}

/// The program's slot (made by the main window's types, filled by [`install_program`]).
pub(crate) fn program_slot() -> Arc<MapperSlot> {
    static SLOT: OnceLock<Arc<MapperSlot>> = OnceLock::new();
    Arc::clone(SLOT.get_or_init(Arc::default))
}

/// What the mapper asks of the devices and the vJoy driver.
pub(crate) trait MapperFacts: Send + Sync {
    /// The plugged-in devices that are not vJoy: (name, id), `device_initialization.physical_devices`.
    fn physical(&self) -> Vec<(String, String)>;
    /// The vJoy numbers the device list has (`device_initialization.vjoy_devices`).
    fn listed_vjoy(&self) -> Vec<u32>;
    /// The vJoy numbers used as outputs (`device_initialization.output_vjoy_devices`).
    fn output_vjoy(&self) -> Vec<u32>;
    /// `output.vjoy_driver_ids`: what the driver has of a device and kind.
    fn driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32>;
}

/// The facts over the program's device list and engine.
pub(crate) struct ProgramFacts {
    engine: Weak<Engine>,
    devices: Option<Arc<DeviceList>>,
}

impl ProgramFacts {
    pub(crate) fn new(engine: &Arc<Engine>, devices: Option<Arc<DeviceList>>) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            devices,
        }
    }
}

impl MapperFacts for ProgramFacts {
    fn physical(&self) -> Vec<(String, String)> {
        self.devices
            .as_ref()
            .map(|d| {
                d.physical_devices()
                    .into_iter()
                    .map(|d| (d.name, d.guid))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn listed_vjoy(&self) -> Vec<u32> {
        self.devices
            .as_ref()
            .map(|d| {
                d.vjoy_devices()
                    .into_iter()
                    .filter_map(|d| u32::try_from(d.vjoy_id).ok().filter(|id| *id > 0))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn output_vjoy(&self) -> Vec<u32> {
        self.engine
            .upgrade()
            .map(|e| e.output_vjoy_ids())
            .unwrap_or_default()
    }

    fn driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.engine
            .upgrade()
            .map(|e| e.vjoy_driver_ids(vjoy_id, kind))
            .unwrap_or_default()
    }
}

/// `_norm_guid`: `str(value or "").strip().strip("{}")`.
fn norm_guid(value: &str) -> String {
    pytext::strip(value)
        .trim_matches(|c| c == '{' || c == '}')
        .to_owned()
}

/// What `generate` reads, over the program.
pub(crate) struct AppMapperWorld {
    pub lists: RustAutoMappingBackend,
    pub registry: Arc<dyn ModuleRegistry>,
    pub store: Arc<dyn ModuleStoreOwner>,
    pub facts: Arc<dyn MapperFacts>,
    /// `ProfileHost::create_env`: what a new action reads of OSC, the Logical Device and vJoy.
    pub create_env: Arc<dyn Fn(InputType) -> CreateEnv + Send + Sync>,
}

impl MapperWorld for AppMapperWorld {
    fn input_modules(&self) -> Vec<SourceRow> {
        let rows = self.lists.input_module_rows().unwrap_or_else(|error| {
            ::log::error!(target: "system", "Auto Mapping Tool: the input modules: {error}");
            Vec::new()
        });
        rows.into_iter()
            .map(|m: Module| SourceRow {
                slug: m.slug,
                name: m.name,
                guid: norm_guid(&m.bound_guid),
                folder_id: m.folder_id,
                dir: m.dir,
                claim: m.claim,
            })
            .collect()
    }

    fn output_modules(&self) -> Vec<DestRow> {
        let rows = self.lists.output_module_rows().unwrap_or_else(|error| {
            ::log::error!(target: "system", "Auto Mapping Tool: the output modules: {error}");
            Vec::new()
        });
        rows.into_iter()
            .map(|(vjoy_id, m)| {
                // A vJoy with no output module has no folder (03 S119): no file, no name.
                let made = !m.dir.as_os_str().is_empty();
                DestRow {
                    path: if made {
                        m.dir.join(MODULE_FILE)
                    } else {
                        PathBuf::new()
                    },
                    slug: m.slug,
                    name: if made { m.name } else { String::new() },
                    vjoy_id,
                    claim: m.claim,
                }
            })
            .collect()
    }

    /// 03 S119: the output module of a listed vJoy that has none, made as the Xbox pads' are
    /// (its folder, then `device`, `direction` and the bound id).
    fn make_output_module(&self, dest: &DestRow) -> Option<DestRow> {
        let guid = self
            .registry
            .listed_vjoy()
            .into_iter()
            .find(|(id, _)| *id == dest.vjoy_id)
            .map(|(_, guid)| guid)?;
        let name = format!("vJoy Device {}", dest.vjoy_id);
        let dir = self.store.ensure_device_dir(&name, &guid).ok()?;
        let path = dir.join(MODULE_FILE);
        let mut made = |doc: &mut Doc| {
            doc.entry("kind")
                .or_insert_with(|| "control.hardware".into());
            doc.insert("device".to_owned(), name.clone().into());
            doc.insert("direction".to_owned(), "dest".into());
            doc.insert("boundGuidLocal".to_owned(), guid.clone().into());
            true
        };
        let written = self
            .store
            .update_path(&path, &mut made, "Auto Mapping Tool", true);
        matches!(written, Ok(true)).then(|| DestRow {
            slug: dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            name,
            path,
            vjoy_id: dest.vjoy_id,
            claim: Claim::default(),
        })
    }

    /// The plugged-in devices whose own folder is `dir` (`store.device_dir(name, guid)`).
    fn devices_in_folder(&self, dir: &Path) -> Vec<String> {
        self.facts
            .physical()
            .into_iter()
            .filter(|(name, guid)| {
                let text = gremlin_core::pairing::guid_text(guid).unwrap_or_else(|| guid.clone());
                self.registry.device_dir(name, &text) == dir
            })
            .map(|(_, guid)| guid)
            .collect()
    }

    /// `_vjoy_limits`: None for a vJoy the program reads back as an input (GL-313).
    fn vjoy_limits(&self, vjoy_id: u32) -> Option<Limits> {
        if self.facts.listed_vjoy().contains(&vjoy_id)
            && !self.facts.output_vjoy().contains(&vjoy_id)
        {
            return None;
        }
        Some(Limits {
            axes: self.facts.driver_ids(vjoy_id, Kind::Axis),
            buttons: self.facts.driver_ids(vjoy_id, Kind::Button),
            hats: self.facts.driver_ids(vjoy_id, Kind::Hat),
        })
    }

    /// `merge_claim_into_output`'s write: the file as it is now, so nothing saved since is
    /// overwritten; a damaged file is refused and left alone (03 Q15).
    fn write_claim(&self, dest: &DestRow, merged: &Claim) -> bool {
        let claim = claim_json(merged);
        let result = self.store.update_path(
            &dest.path,
            &mut |doc| {
                doc.insert("claim".to_owned(), claim.clone());
                true
            },
            "Auto Mapping Tool",
            true,
        );
        matches!(result, Ok(true))
    }

    fn create_env(&self, behavior: InputType) -> CreateEnv {
        (self.create_env)(behavior)
    }
}

/// The `claim` of a module file as the mapper writes it: no `keysChosen`.
fn claim_json(claim: &Claim) -> Value {
    let list = |ids: &BTreeSet<u32>| Value::from(ids.iter().copied().collect::<Vec<_>>());
    json!({
        "buttons": list(&claim.buttons),
        "axes": list(&claim.axes),
        "hats": list(&claim.hats),
        "keys": claim.keys,
        "friendly": claim.friendly,
    })
}

/// The mapper over the open profile.
pub(crate) struct AppMapper {
    profile: Arc<ProfileHost>,
    world: AppMapperWorld,
    /// Where a run is recorded as one group entry (08 S97, S140); none: not recorded.
    history: Option<Arc<History>>,
    /// The marker of the last run's group entry (`run` in the entry), for Undo this run.
    last_run: Mutex<Option<String>>,
}

impl AppMapper {
    pub(crate) fn new(profile: Arc<ProfileHost>, world: AppMapperWorld) -> Self {
        Self {
            profile,
            world,
            history: None,
            last_run: Mutex::new(None),
        }
    }

    pub(crate) fn with_history(mut self, history: Option<Arc<History>>) -> Self {
        self.history = history;
        self
    }

    /// The run's inputs as the parts of the open group (08 S140): each input as it was before
    /// and after, so Restore to before and to after put them back into the open profile.
    fn record(&self, history: &History, record: &auto_mapping::RunRecord) {
        let path = self
            .profile
            .profile_path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file_name = Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let inputs: Vec<RunInput> = record
            .inputs
            .iter()
            .map(|t| RunInput {
                device_id: t.key.device_id.clone(),
                input_type: t.key.input_type.name().to_owned(),
                input_id: t.key.input_id.to_string(),
                mode: t.key.mode.clone(),
                before: t.before.clone(),
                after: t.after.clone(),
            })
            .collect();
        let names = |id: &str, held: &str| self.profile.device_name(id, held);
        record_run(history, &path, &file_name, &inputs, &names);
    }
}

impl MapperPort for AppMapper {
    fn run(
        &self,
        sources: &[String],
        dests: &[String],
        options: &Options,
    ) -> Result<String, String> {
        let Some(history) = &self.history else {
            return self.profile.with_open(|model| {
                auto_mapping::generate(model, &self.world, sources, dests, options)
            });
        };
        // One run is one History group entry (08 S140): the claims the output module store
        // writes and the inputs recorded below are its parts. Titled once the count is known.
        // The entry carries a marker of its own, so Undo this run finds it again (08 S97).
        let marker = format!(
            "run-{}",
            gremlin_core::clock::program()
                .now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        );
        let mut extra = gremlin_core::history::Entry::new();
        extra.insert("run".into(), marker.clone().into());
        let token = history.begin_group("Auto Mapping Tool", "profile", Some(extra));
        let outcome = self.profile.with_open(|model| {
            auto_mapping::generate_recorded(model, &self.world, sources, dests, options)
        });
        let answer = outcome.map(|(line, record)| {
            self.record(history, &record);
            history.set_group_title(&token, &record.title());
            line
        });
        history.end_group(&token);
        if answer.is_ok() {
            *lock(&self.last_run) = Some(marker);
        }
        answer
    }

    fn can_undo(&self) -> Result<bool, StillWriting> {
        let Some(history) = &self.history else {
            return Ok(false);
        };
        let run = lock(&self.last_run).clone();
        run.map_or(Ok(false), |run| history.can_undo_run(&run))
    }

    fn undo(&self) -> Result<String, UndoRefused> {
        let (Some(history), Some(run)) = (&self.history, lock(&self.last_run).clone()) else {
            return Err(UndoRefused::Cannot("There is no run to undo.".to_owned()));
        };
        // History's own Restore to before this change: the run's inputs, the claims it added
        // and the module it made, in one step.
        let result = history.undo_run(&run)?;
        if result.ok {
            Ok("Run undone. Every input and claim it changed is back as it was.".to_owned())
        } else {
            Err(UndoRefused::Cannot(result.message))
        }
    }
}

/// What the program gives the mapper (the runtime's owners).
pub(crate) struct MapperInputs {
    pub profile: Arc<ProfileHost>,
    pub registry: Arc<dyn ModuleRegistry>,
    pub store: Arc<dyn ModuleStoreOwner>,
    pub facts: Arc<dyn MapperFacts>,
    /// Where a run is recorded (None: not).
    pub history: Option<Arc<History>>,
}

/// Fills the program's slot: the Tools dialog's Create 1:1 Actions maps in the open profile.
pub(crate) fn install_program(inputs: MapperInputs) {
    let MapperInputs {
        profile,
        registry,
        store,
        facts,
        history,
    } = inputs;
    let for_env = Arc::clone(&profile);
    let create_env: Arc<dyn Fn(InputType) -> CreateEnv + Send + Sync> =
        Arc::new(move |behavior| for_env.create_env(behavior));
    // 15 S16: a plugin's binding selects its vJoy output through the same module lists and
    // claim writer (`plugin_host::program::ProgramClaims`).
    *lock(claim_world_slot()) = Some(Arc::new(AppMapperWorld {
        lists: RustAutoMappingBackend::new(Arc::clone(&registry)),
        registry: Arc::clone(&registry),
        store: Arc::clone(&store),
        facts: Arc::clone(&facts),
        create_env: Arc::clone(&create_env),
    }));
    let world = AppMapperWorld {
        lists: RustAutoMappingBackend::new(Arc::clone(&registry)),
        registry,
        store,
        facts,
        create_env,
    };
    program_slot().install(Arc::new(
        AppMapper::new(profile, world).with_history(history),
    ));
}

fn claim_world_slot() -> &'static Mutex<Option<Arc<AppMapperWorld>>> {
    static WORLD: Mutex<Option<Arc<AppMapperWorld>>> = Mutex::new(None);
    &WORLD
}

/// The output modules' lists and claim writer the mapper uses, for a plugin's binding (15 S16);
/// None before the runtime is up.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the plugin host's program side (feature qt)")
)]
pub(crate) fn claim_world() -> Option<Arc<AppMapperWorld>> {
    lock(claim_world_slot()).clone()
}

#[cfg(test)]
mod tests;
