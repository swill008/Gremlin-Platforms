// SPDX-License-Identifier: GPL-3.0-only

//! Export / Import Device's Rust backend (08 S49-S51, S72-S79, S106-S107), the
//! [`PackBackend`] over `gremlin_core::device_pack` (`PackImport`, `PackExport`,
//! `ImportUndo`) and the module store. It is the whole Export / Import Device backend.
//!
//! What it does itself: the marshalling (the window's selection document into a
//! [`Selection`], an outcome into the program's result dict), the plans and built packs kept by
//! number until Export saves or writes them, the one Restore Import record, and the
//! background export thread. What it takes from the program is [`PackOwners`]: the module
//! store (`PackStore`), the Logical Device's and OSC's files (`PackWorld`), the export
//! side's reads (`ExportWorld`, `GmapEnv`, `ExportPort`), the open profile, the autosave and
//! the OS; the app implements it over its real owners (`app::pack_owners`).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::device_pack::{
    pack_mode_inputs, ExportInfo, ExportPlan, ExportWorld, ImportUndo, PackExport, PackImport,
    PackStore, PackWorld, Selection,
};
use gremlin_core::device_zip::{self, GmapEnv};
use gremlin_core::library_build::{self, ExportPort};
use gremlin_core::os_errors::{os_error_text, OsStyle};
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::pyjson;
use gremlin_core::sync::lock;
use gremlin_core::threads;
use serde_json::{json, Map, Value};

use crate::device_pack_window::{Assembled, Finish, PackBackend, PackError, R};

type Doc = Map<String, Value>;

/// What an import or a Restore Import changed, for the signals sent after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Changed {
    /// `configChanged` and `profileChanged` (a finished import).
    Imported,
    /// A Restore Import: `logicalDeviceModified` / `oscDeviceModified` when rows went, and
    /// `configChanged` / `profileChanged` as for an import.
    Undone { logical: bool, osc: bool },
}

/// The open profile and its token (`None`: no profile is open).
pub type OpenProfile<'a> = Option<(&'a str, &'a mut ProfileModel)>;

/// The owners Export / Import Device reads and writes through.
pub trait PackOwners: Send + Sync {
    fn store(&self) -> &dyn PackStore;
    fn world(&self) -> &dyn PackWorld;
    fn export_world(&self) -> &dyn ExportWorld;
    fn gmap_env(&self) -> &dyn GmapEnv;
    fn export_port(&self) -> &dyn ExportPort;
    /// Runs `f` with the open profile and its token (`None`: no profile is open). The
    /// token tells one open profile from another: Restore Import puts the wires back only
    /// into the profile it took them from.
    fn with_profile(&self, f: &mut dyn FnMut(OpenProfile<'_>));
    /// `util.export_dir()`.
    fn export_dir(&self) -> String;
    /// `store.match_known_device(name, guid)` as its row (`name`, `guid`, `connected`,
    /// `hasFile`, `fileName`).
    fn match_device(&self, name: &str, guid: &str) -> Option<Doc>;
    /// `hardware_profile._autosave(name, guid, "pack", label, open profile paths)`: why it
    /// was not kept, or "".
    fn autosave(&self, name: &str, guid: &str, label: &str) -> String;
    /// `device_pack.drop_preview()`: the pictures staged for the window go.
    fn drop_preview(&self);
    /// `QDesktopServices.openUrl(QUrl(folder_url))`.
    fn show_folder(&self, folder_url: &str);
    /// The signals sent after an import or a Restore Import.
    fn announce(&self, changed: Changed);
    /// The program's one Undo Import book (08 gap #22), shared with Module Setup.
    fn import_undo(&self) -> Arc<Mutex<ImportUndo>>;
}

/// What Export keeps by number until it saves or writes it.
enum Held {
    /// `assemble`: the built `.gmap` and what the window shows of it.
    Built(Vec<u8>, ExportInfo),
    /// `plan_pack`: what the worker builds and writes.
    Plan(ExportPlan),
}

/// The Export / Import Device window's backend over the Device Pack owner.
pub struct RustPackBackend {
    owners: Arc<dyn PackOwners>,
    /// The program's one Undo Import book (08 gap #22): this window's slot is Restore Import.
    undo: Arc<Mutex<ImportUndo>>,
    held: Mutex<(u64, HashMap<u64, Held>)>,
    /// The one background export: whether it runs, and its result until a window takes it.
    export: Mutex<(bool, Option<String>)>,
    me: Weak<RustPackBackend>,
}

fn dump(value: &Value) -> Value {
    value.clone()
}

/// `registry.read_doc(path) or {}`: a module file's content, `{}` when it is missing or
/// damaged.
fn read_doc(path: &Path) -> Doc {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| pyjson::parse(&text).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// The window's selection document as `apply_zip` reads it: `items`, `outputs`
/// (slug to module name), `createLogical`, `targetGuid`, `links` (a program or profile by its
/// path in the file, to the file here).
pub fn selection_of(chosen: &Doc) -> Selection {
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => pyjson::dumps(other, &pyjson::Style::DEFAULT),
    };
    Selection {
        items: chosen
            .get("items")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(text).collect())
            .unwrap_or_default(),
        outputs: chosen
            .get("outputs")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, v)| (k.clone(), text(v))).collect())
            .unwrap_or_default(),
        create_logical: device_zip::truthy(chosen.get("createLogical")),
        target_guid: chosen.get("targetGuid").map(text).unwrap_or_default(),
        links: chosen
            .get("links")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(path, here)| Some((path.clone(), here.as_str()?.to_owned())))
            .collect(),
        // What comes in a file waits until the user links it (08 S137).
        keep_links: false,
        // The Device Pack window's own import: always one block below everything (16 S97).
        keep_places: false,
    }
}

impl RustPackBackend {
    pub fn new(owners: Arc<dyn PackOwners>) -> Arc<Self> {
        let undo = owners.import_undo();
        Arc::new_cyclic(|me| Self {
            owners,
            undo,
            held: Mutex::new((1, HashMap::new())),
            export: Mutex::new((false, None)),
            me: me.clone(),
        })
    }

    fn importer(&self) -> PackImport<'_> {
        PackImport {
            places: self.owners.export_port().places(),
            ..PackImport::new(self.owners.store(), self.owners.world())
        }
    }

    fn exporter(&self) -> PackExport<'_> {
        PackExport {
            store: self.owners.store(),
            env: self.owners.gmap_env(),
            world: self.owners.export_world(),
            port: self.owners.export_port(),
        }
    }

    fn hold(&self, value: Held) -> u64 {
        let mut held = lock(&self.held);
        let number = held.0;
        held.0 += 1;
        held.1.insert(number, value);
        number
    }

    fn take(&self, number: u64) -> R<Held> {
        lock(&self.held)
            .1
            .remove(&number)
            .ok_or_else(|| PackError::NotFound(format!("nothing is held under {number}")))
    }

    /// A result dict of the import functions: `{"ok", "device", "report",
    /// "canUndo"}` or `{"ok": False, "error"}`.
    fn applied(out: &gremlin_core::device_pack::ApplyOutcome, can: bool) -> Doc {
        let mut d = Doc::new();
        d.insert("ok".into(), out.ok.into());
        if out.ok {
            d.insert("device".into(), out.device.clone().into());
            d.insert("report".into(), out.report.clone().into());
            d.insert("canUndo".into(), can.into());
            // The files are in but the wires are not: the window shows it as a failure.
            if out.partial {
                d.insert("partial".into(), true.into());
            }
        } else {
            d.insert("error".into(), out.error.clone().into());
            // A refused import (the profile runs, 04 S49) has no text: the window says nothing.
            if out.error.is_empty() {
                d.insert("silent".into(), true.into());
            }
        }
        d
    }

    fn with_open<T>(&self, mut f: impl FnMut(OpenProfile<'_>) -> T) -> R<T> {
        let mut out = None;
        self.owners.with_profile(&mut |p| out = Some(f(p)));
        out.ok_or_else(|| PackError::Refused("the open profile couldn't be reached".to_owned()))
    }

    fn pack_bytes(path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| gremlin_core::device_pack::read_failure(&e, path))
    }
}

impl PackBackend for RustPackBackend {
    fn is_file(&self, path: &str) -> R<bool> {
        Ok(Path::new(path).is_file())
    }
    fn is_inside(&self, path: &str) -> R<bool> {
        Ok(self.owners.export_port().is_inside_modules(Path::new(path)))
    }
    fn export_dir(&self) -> R<String> {
        Ok(self.owners.export_dir())
    }
    fn shown_name_of(&self, name: &str, guid: &str) -> R<String> {
        Ok(self.owners.store().shown_name_of(name, guid))
    }
    fn folder_name_for(&self, shown: &str) -> R<String> {
        Ok(self.owners.store().folder_name_for(shown))
    }
    fn known_devices(&self) -> R<Vec<Doc>> {
        Ok(self.owners.export_world().known_devices())
    }
    fn module_file(&self, name: &str, guid: &str) -> R<String> {
        Ok(self
            .owners
            .store()
            .module_file(name, guid)
            .display()
            .to_string())
    }
    fn damage_of(&self, path: &str) -> R<String> {
        Ok(self.owners.store().damage_of(Path::new(path)))
    }
    fn match_device(&self, name: &str, guid: Option<&str>) -> R<Option<Doc>> {
        Ok(self.owners.match_device(name, guid.unwrap_or("")))
    }
    fn export_refusal(&self, path: &str) -> R<String> {
        Ok(self.exporter().export_refusal(Path::new(path)))
    }
    fn read_module(&self, path: &str) -> R<Doc> {
        Ok(read_doc(Path::new(path)))
    }
    fn file_size(&self, path: &str) -> R<u64> {
        std::fs::metadata(path)
            .map(|m| m.len())
            .map_err(|e| PackError::Os(os_error_text(&e, path, OsStyle::WinError)))
    }
    fn shown_photo_ref(&self, name: &str, guid: &str, doc: &Doc) -> R<String> {
        let world = self.owners.export_world();
        Ok(self.importer().shown_photo_ref(doc, &|reference| {
            world.resolve(name, guid, reference).is_some()
        }))
    }
    fn named_refs(&self, doc: &Doc) -> R<Vec<String>> {
        let store = self.owners.store();
        let as_value = Value::Object(doc.clone());
        let refs = device_zip::named_refs_with(&as_value, &|d| {
            d.as_object().is_some_and(|d| store.makes_device_photo(d))
        });
        Ok(refs.into_iter().collect())
    }
    fn resolve(&self, name: &str, guid: &str, reference: &str) -> R<Option<String>> {
        Ok(self
            .owners
            .export_world()
            .resolve(name, guid, reference)
            .map(|p| p.display().to_string()))
    }
    fn profile_inputs(&self, guid: &str) -> R<Option<Vec<(String, bool)>>> {
        self.with_open(|p| pack_mode_inputs(p.as_ref().map(|(_, m)| &**m), guid))
    }
    fn describe_zip(&self, path: &str) -> R<Value> {
        // A refusal is answered as a string, not an exception.
        Ok(match self.importer().describe(path) {
            Ok(doc) => Value::Object(doc),
            Err(text) => Value::String(text),
        })
    }
    fn apply_zip(&self, path: &str, target: &str, chosen: &Doc, guid: &str) -> R<Value> {
        let selection = selection_of(chosen);
        let bytes = match Self::pack_bytes(path) {
            Ok(b) => b,
            Err(e) => return Ok(json!({"ok": false, "error": e})),
        };
        let importer = self.importer();
        let mut undo = lock(&self.undo).take_pack();
        // Put back before anything is returned: a failed ask keeps the import before it.
        let done = self.with_open(|p| match p {
            Some((token, profile)) => importer.apply_recorded(
                &mut undo,
                token,
                &bytes,
                target,
                &selection,
                Some(profile),
                false,
                guid,
            ),
            None => importer
                .apply_recorded(&mut undo, "", &bytes, target, &selection, None, false, guid),
        });
        lock(&self.undo).put_pack(undo);
        let (out, can) = done?;
        if out.ok {
            self.owners.announce(Changed::Imported);
        }
        Ok(Value::Object(Self::applied(&out, can)))
    }
    fn import_as_new(&self, path: &str, target: &str, chosen: &Doc) -> R<Value> {
        let selection = selection_of(chosen);
        let importer = self.importer();
        let mut undo = lock(&self.undo).take_pack();
        // Put back before anything is returned: a failed ask keeps the import before it.
        let done = self.with_open(|p| match p {
            Some((token, profile)) => {
                importer.import_as_new(&mut undo, token, path, target, &selection, Some(profile))
            }
            None => importer.import_as_new(&mut undo, "", path, target, &selection, None),
        });
        lock(&self.undo).put_pack(undo);
        let (out, folder) = done?;
        let mut result = Self::applied(&out, out.ok);
        if out.ok {
            result.insert("folder".into(), folder.into());
            result.insert("target".into(), "new".into());
            self.owners.announce(Changed::Imported);
        }
        Ok(Value::Object(result))
    }
    fn preview_import(&self, path: &str, target: &str, chosen: &Doc, guid: &str) -> R<Value> {
        let selection = selection_of(chosen);
        let importer = self.importer();
        let doc = self
            .with_open(|p| {
                importer.preview_import(
                    path,
                    target,
                    &selection,
                    guid,
                    p.as_ref().map(|(_, m)| &**m),
                )
            })?
            .map_err(PackError::Refused)?;
        Ok(Value::Object(doc))
    }
    fn preview_new(&self, path: &str, target: &str, chosen: &Doc) -> R<Value> {
        let selection = selection_of(chosen);
        let importer = self.importer();
        let doc = self
            .with_open(|p| {
                importer.preview_new(path, target, &selection, p.as_ref().map(|(_, m)| &**m))
            })?
            .map_err(PackError::Refused)?;
        Ok(Value::Object(doc))
    }
    fn direction_for(&self, name: &str, guid: &str) -> R<String> {
        Ok(self.importer().direction_of(name, guid).to_owned())
    }
    fn autosave(&self, name: &str, guid: &str, label: &str) -> R<String> {
        Ok(self.owners.autosave(name, guid, label))
    }
    fn undo_import(&self, force: bool) -> R<Value> {
        let mut undo = lock(&self.undo).take_pack();
        let done = self
            .with_open(|p| undo.undo_import(force, self.owners.store(), self.owners.world(), p));
        lock(&self.undo).put_pack(undo);
        let out = done?;
        let mut d = Doc::new();
        d.insert("ok".into(), out.ok.into());
        if out.ok {
            d.insert("report".into(), out.report.clone().into());
            self.owners.announce(Changed::Undone {
                logical: out.logical_changed,
                osc: out.osc_changed,
            });
        } else {
            if out.ask {
                d.insert("ask".into(), true.into());
                d.insert("changed".into(), json!(out.changed));
            }
            d.insert("error".into(), out.error.clone().into());
            if out.error.is_empty() && !out.ask {
                d.insert("silent".into(), true.into());
            }
        }
        Ok(dump(&Value::Object(d)))
    }
    fn drop_import_undo(&self) -> R<()> {
        lock(&self.undo).drop_import_undo();
        Ok(())
    }
    fn drop_preview(&self) -> R<()> {
        self.owners.drop_preview();
        Ok(())
    }
    fn can_undo_import(&self) -> R<bool> {
        Ok(lock(&self.undo).can_undo())
    }
    fn assemble(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> R<Assembled> {
        let exporter = self.exporter();
        let env = self.owners.gmap_env();
        let built = self.with_open(|p| {
            exporter.assemble(name, modes, notes, p.as_ref().map(|(_, m)| &**m), guid, env)
        })?;
        Ok(match built {
            Ok((data, info)) => Assembled::Built(self.hold(Held::Built(data, info))),
            Err(why) => Assembled::Refused(why),
        })
    }
    fn save_pack(&self, built: u64, dest: &str) -> R<Value> {
        match self.take(built)? {
            Held::Built(data, info) => Ok(self.exporter().save_pack(&data, &info, Path::new(dest))),
            Held::Plan(_) => Err(PackError::WrongType(format!("{built} is a plan"))),
        }
    }
    fn plan_pack(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> R<Assembled> {
        let exporter = self.exporter();
        let env = self.owners.gmap_env();
        let planned = self.with_open(|p| {
            exporter.plan_pack(name, modes, notes, p.as_ref().map(|(_, m)| &**m), guid, env)
        })?;
        Ok(match planned {
            Ok(plan) => Assembled::Built(self.hold(Held::Plan(plan))),
            Err(why) => Assembled::Refused(why),
        })
    }
    fn start_export(&self, plan: u64, dest: &str, finish: Finish) -> R<()> {
        let me = self
            .me
            .upgrade()
            .ok_or_else(|| PackError::Refused("the backend is gone".to_owned()))?;
        let dest = dest.to_owned();
        threads::start(
            "Export / Import Device export",
            move || {
                // A panic in the write ends as a failure message, never as "Exporting..."
                // for ever.
                let written = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    me.write_pack(plan, &dest)
                }))
                .unwrap_or_else(|why| Err(PackError::Internal(panic_text(&*why))));
                finish(&*me, written);
            },
            None,
        )
        .map(|_| ())
        .map_err(|e| PackError::Thread(e.to_string()))
    }
    fn show_folder(&self, folder_url: &str) -> R<()> {
        self.owners.show_folder(folder_url);
        Ok(())
    }
    fn write_pack(&self, plan: u64, dest: &str) -> R<Value> {
        match self.take(plan)? {
            Held::Plan(plan) => Ok(self.exporter().write_pack(&plan, Path::new(dest))),
            Held::Built(..) => Err(PackError::WrongType(format!("{plan} is a built pack"))),
        }
    }
    fn export_failure(&self, dest: &str, fallback: &str) -> R<String> {
        Ok(library_build::export_failure(
            self.owners.export_port(),
            Path::new(dest),
            "",
            fallback,
        ))
    }
    fn dest_exists(&self, path: &str) -> R<bool> {
        Ok(Path::new(path).exists())
    }
    fn discard_plan(&self, plan: u64) -> R<()> {
        lock(&self.held).1.remove(&plan);
        Ok(())
    }
    fn export_size(
        &self,
        name: &str,
        modes: Option<&[String]>,
        notes: &Doc,
        guid: &str,
    ) -> R<Result<usize, String>> {
        let exporter = self.exporter();
        let env = self.owners.gmap_env();
        self.with_open(|p| {
            exporter
                .assemble(name, modes, notes, p.as_ref().map(|(_, m)| &**m), guid, env)
                .map(|(data, _)| data.len())
        })
    }
    fn has_profile(&self) -> R<bool> {
        self.with_open(|p| p.is_some())
    }
    fn import_refusal(
        &self,
        path: &str,
        target: &str,
        chosen: &Doc,
        guid: &str,
    ) -> R<Option<String>> {
        // A file that can't be read is the import's own answer.
        let Ok(bytes) = Self::pack_bytes(path) else {
            return Ok(None);
        };
        let selection = selection_of(chosen);
        let importer = self.importer();
        let why = self.with_open(|p| {
            importer.refusal(
                &bytes,
                target,
                guid,
                &selection,
                p.as_ref().map(|(_, m)| &**m),
            )
        })?;
        Ok((!why.is_empty()).then_some(why))
    }
    fn export_running(&self) -> bool {
        lock(&self.export).0
    }
    fn export_begin(&self) -> bool {
        let mut state = lock(&self.export);
        if state.0 {
            return false;
        }
        *state = (true, None);
        true
    }
    fn export_end(&self, result: Option<String>) {
        let mut state = lock(&self.export);
        state.0 = false;
        if result.is_some() {
            state.1 = result;
        }
    }
    fn export_take_result(&self) -> Option<String> {
        lock(&self.export).1.take()
    }
}

/// What a panic said, as the text the export failure gives.
fn panic_text(why: &(dyn std::any::Any + Send)) -> String {
    let said = why
        .downcast_ref::<&str>()
        .map(|t| (*t).to_owned())
        .or_else(|| why.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    format!("the export stopped unexpectedly ({said})")
}

/// Installs the Rust backend as the window's (replaces any earlier one); the app calls it
/// once at start-up, before any QML loads.
pub fn install(owners: Arc<dyn PackOwners>) -> Arc<RustPackBackend> {
    let backend = RustPackBackend::new(owners);
    crate::device_pack_window::set_backend(backend.clone());
    backend
}
