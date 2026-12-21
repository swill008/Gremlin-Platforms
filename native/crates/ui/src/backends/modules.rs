// SPDX-License-Identifier: GPL-3.0-only

//! J2-W9A: the Modules page's Rust backend ([`ModulesBackend`]: Home's cards, Configure
//! Module's list and the module file watch), replacing `rust_install._ModulesBackend` and the
//! page state of `gremlin/ui/module_model.py` (`_image_state`, `_put_image_state`,
//! `_logical_picture`, `_put_logical_picture`, `import_photo`, `_load_module_doc`,
//! `_local_file`, `_takes_image`) line by line.
//!
//! What this file holds is the rule over the owners: the module store and its pictures
//! ([`ModulePicturesOwner`], the one writer), the settings ([`ConfigOwner`]: the `display` /
//! `status` card layout options) and the clock. What no single owner holds (the devices
//! and their photos, the open profile's wires, the output module's claims and vJoy reads,
//! the keyboard and OSC tables, the Logical Device file's place, the store's import and undo
//! half) is the port [`ModulesWorld`]: the app implements it, the tests use fakes.

mod cards;
mod helpers;
mod models;
mod python_text;
mod status;
mod status_options;
mod world;

pub use python_text::{as_uri, os_error_repr, py_int_set_order};
pub use status_options::{status_options, StatusOption};
pub use world::ModulesWorld;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::device_zip::picture_ref;
use gremlin_core::error::GremlinError;
use gremlin_core::module_file_io::{damage_reason, py_path_text, ModuleFileDamaged};
use gremlin_core::module_pictures::{local_path, ModulePicturesOwner, PictureSrc};
use gremlin_core::modules::Claim;
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::owners::{ConfigOwner, Doc};
use gremlin_core::py_repr::str_repr;
use gremlin_core::sync::lock;
use serde_json::Value;

use helpers::{file_name, stamp_of};
use python_text::{collapsed, is_permission, repr_of};

/// `module_model._CFG_SECTION` and `_CFG_GROUP`.
pub const SECTION: &str = "display";
pub const GROUP: &str = "status";
/// `module_model.LOGICAL_GUID`.
pub const LOGICAL_GUID: &str = "F0AF472F-8E17-493B-A1EB-7333EE8543F2";
/// The Logical Device's name in the store.
pub const LOGICAL_NAME: &str = "Logical Device";
/// `module_model._SETUP_EDIT`: Module Setup's edit (`HardwareProfile.beginEditFor(name,
/// "setup")`).
pub const SETUP_EDIT: &str = "setup";
/// `rust_install._ModulesBackend.CLAIM_CHECK_S`: how often an input card looks at its module
/// file for a newer save.
pub const CLAIM_CHECK: Duration = Duration::from_millis(500);
/// `module_model._PHOTO_EXT`.
const PHOTO_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".bmp"];

/// One input card's cached claim: (checked at, the file's stamp, the claim).
type SourceClaim = (Duration, Option<(i64, i64)>, Claim);

/// Per model: the claim caches of the last-input line.
#[derive(Default)]
struct Caches {
    /// slug -> (checked at, stamp, claim).
    source: HashMap<u64, HashMap<String, SourceClaim>>,
    /// slug -> (vJoy id, claim).
    dest: HashMap<u64, HashMap<String, (i64, Claim)>>,
    /// slug -> the last snapshot of its vJoy.
    snap: HashMap<u64, HashMap<String, Value>>,
}

/// The Modules page's backend.
pub struct RustModulesBackend {
    store: Arc<dyn ModulePicturesOwner>,
    config: Arc<dyn ConfigOwner>,
    world: Arc<dyn ModulesWorld>,
    clock: Arc<dyn Clock>,
    caches: Mutex<Caches>,
}

impl RustModulesBackend {
    pub fn new(
        store: Arc<dyn ModulePicturesOwner>,
        config: Arc<dyn ConfigOwner>,
        world: Arc<dyn ModulesWorld>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store,
            config,
            world,
            clock,
            caches: Mutex::new(Caches::default()),
        }
    }

    /// `module_model._plog(action, **parts)`: `Persist <action> k=v ...`, each value as its
    /// Python repr.
    fn plog(&self, action: &str, parts: &[(&str, String)]) {
        let detail: Vec<String> = parts.iter().map(|(k, v)| format!("{k}={v}")).collect();
        self.world
            .persist_log(&format!("Persist {action} {}", detail.join(" ")));
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.store.module_file(name, guid)
    }

    fn read_path(&self, path: &Path) -> Doc {
        self.store.read_path(path)
    }

    /// `registry.read_doc(path)`: `None` for a file that can't be read (the read says so in
    /// the log, once).
    fn read_doc_of(&self, path: &Path) -> Option<Doc> {
        let doc = self.read_path(path);
        if doc.is_empty() && !damage_reason(path).is_empty() {
            return None;
        }
        Some(doc)
    }

    /// `module_model._load_module_doc(name, guid)`: the device's module file ({} when
    /// missing or damaged), with its "load" line.
    fn load_module_doc(&self, name: &str, guid: &str) -> Doc {
        let path = self.module_file(name, guid);
        let shown = str_repr(&py_path_text(&path));
        if !path.is_file() {
            self.plog(
                "load miss",
                &[
                    ("name", str_repr(name)),
                    ("guid", str_repr(guid)),
                    ("path", shown),
                ],
            );
            return Doc::new();
        }
        let Some(data) = self.read_doc_of(&path) else {
            self.plog(
                "load bad",
                &[
                    ("name", str_repr(name)),
                    ("guid", str_repr(guid)),
                    ("path", shown),
                ],
            );
            return Doc::new();
        };
        let claim = data.get("claim").and_then(Value::as_object);
        let count = |key: &str| {
            claim
                .and_then(|c| c.get(key))
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
        };
        let nodes = data
            .get("nodes")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        self.plog(
            "load",
            &[
                ("name", str_repr(name)),
                ("guid", str_repr(guid)),
                ("path", shown),
                ("buttons", count("buttons").to_string()),
                ("axes", count("axes").to_string()),
                ("hats", count("hats").to_string()),
                ("nodes", nodes.to_string()),
                (
                    "view",
                    if data.contains_key("view") {
                        "True"
                    } else {
                        "False"
                    }
                    .to_owned(),
                ),
            ],
        );
        data
    }

    /// `module_model._local_file(source)`: a picked file (a `file:` URL or a plain path) as
    /// a local path, when it is a file.
    fn local_file_of(&self, source: &str) -> Option<PathBuf> {
        let text = source.trim();
        if text.is_empty() {
            return None;
        }
        let path = local_path(text);
        path.is_file().then_some(path)
    }

    /// `_remove_pictures_soon(paths)`: deletes picture files, waiting up to a second for
    /// one still open (the card's picture is read on another thread just after an Undo
    /// shows it, and Windows refuses to delete a file being read).
    fn remove_pictures_soon(&self, paths: &[PathBuf]) -> Result<(), GremlinError> {
        let deadline = self.clock.monotonic() + Duration::from_secs(1);
        loop {
            match self.store.remove_picture_files(paths) {
                Ok(()) => return Ok(()),
                Err(error) if is_permission(&error) => {
                    if self.clock.monotonic() > deadline {
                        return Err(error);
                    }
                    self.clock.sleep(Duration::from_millis(25));
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// `module_model.import_photo(name, guid, source)`: the Logical Device card's Add /
    /// Change Image (03 S88), outside any edit: the picture's reference for the device's
    /// photo, "" when nothing was copied.
    fn import_photo(&self, device_name: &str, guid: &str, source: &str) -> String {
        let name = collapsed(device_name);
        let Some(src) = self.local_file_of(source) else {
            return String::new();
        };
        if name.is_empty() {
            return String::new();
        }
        let path = self.module_file(&name, guid);
        let reason = damage_reason(&path);
        if !reason.is_empty() {
            self.world
                .trace("SAVE", "Configure Module", "importImage", &path, "damaged");
            self.world
                .report_refused(&ModuleFileDamaged::new(&path, &reason));
            return String::new();
        }
        let ext = src
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .filter(|e| PHOTO_EXT.contains(&e.as_str()))
            .unwrap_or_else(|| ".jpg".to_owned());
        let as_name = format!("photo{ext}");
        let pictures = self.store.device_dir(&name, guid).join("pictures");
        let dest = pictures.join(&as_name);
        if dest.is_file() {
            match (std::fs::canonicalize(&dest), std::fs::canonicalize(&src)) {
                (Ok(a), Ok(b)) if a == b => return picture_ref(&as_name),
                (Err(_), _) | (_, Err(_)) => return String::new(),
                _ => {}
            }
        }
        let reference = match self
            .store
            .put_picture(&name, guid, &PictureSrc::Path(src), &as_name)
        {
            Ok(reference) => reference,
            Err(error) => {
                self.plog(
                    "import image failed",
                    &[("name", str_repr(&name)), ("error", repr_of(&error))],
                );
                self.world
                    .trace("SAVE", "Configure Module", "importImage", &dest, "error");
                return String::new();
            }
        };
        let others: Vec<PathBuf> = photo_dot_files(&pictures)
            .into_iter()
            .filter(|p| file_name(p) != as_name)
            .collect();
        let _ = self.store.remove_picture_files(&others);
        self.world
            .trace("SAVE", "Configure Module", "importImage", &dest, "ok");
        reference
    }

    /// `rust_install._ModulesBackend.source_claim`: an input card's claim, read again only
    /// when its module file changed (looked at no more than twice a second).
    fn source_claim(&self, model: u64, slug: &str, name: &str, guid: &str) -> Claim {
        let now = self.clock.monotonic();
        let cached = lock(&self.caches)
            .source
            .get(&model)
            .and_then(|m| m.get(slug))
            .cloned();
        if let Some((at, _, claim)) = &cached {
            if now.saturating_sub(*at) < CLAIM_CHECK {
                return claim.clone();
            }
        }
        let path = self.module_file(name, guid);
        let stamp = stamp_of(&path);
        let claim = match cached {
            Some((_, held, claim)) if held == stamp => claim,
            _ => {
                let doc = if stamp.is_some() {
                    self.load_module_doc(name, guid)
                } else {
                    Doc::new()
                };
                if doc.is_empty() {
                    Claim::default()
                } else {
                    Claim::read(&doc)
                }
            }
        };
        lock(&self.caches)
            .source
            .entry(model)
            .or_default()
            .insert(slug.to_owned(), (now, stamp, claim.clone()));
        claim
    }

    /// `rust_install._ModulesBackend.dest_target`: the vJoy id and claim of an output
    /// card's output module, read once per reload.
    fn dest_target(&self, model: u64, slug: &str, name: &str, guid: &str) -> (i64, Claim) {
        let cached = lock(&self.caches)
            .dest
            .get(&model)
            .and_then(|m| m.get(slug))
            .cloned();
        if let Some(found) = cached {
            return found;
        }
        let vid = self.world.resolve_vjoy_id(name, guid);
        let doc = if vid != 0 {
            Some(self.load_module_doc(name, guid))
        } else {
            None
        };
        let claim = match doc {
            Some(doc) if !doc.is_empty() => Claim::read(&doc),
            _ => Claim::default(),
        };
        lock(&self.caches)
            .dest
            .entry(model)
            .or_default()
            .insert(slug.to_owned(), (vid, claim.clone()));
        (vid, claim)
    }

    /// The notices the page follows (`install_modules`' signal connections), delivered to
    /// `sink` as the Python slots were: at once on the main thread. `Home` is class 0,
    /// Configure Module's list 1 and the module file watch 2 (`module_model::notice`). The
    /// device-change event is not a hub topic: the app calls [`ModulesSink::notice`] with
    /// `(0, "devices")` and `(1, "devices")` for it.
    pub fn follow(hub: &dyn NoticeHub, sink: Arc<dyn ModulesSink>) -> Vec<SubscriptionId> {
        let mut made = Vec::new();
        let routes: [(Topic, &[(i32, &'static str)]); 7] = [
            (Topic::ProfileChanged, &[(0, "profile")]),
            (Topic::ConfigChanged, &[(0, "config")]),
            (Topic::BindingsChanged, &[(0, "bindings")]),
            (Topic::DeviceNamesChanged, &[(0, "names")]),
            (Topic::ModuleFilesChanged, &[(0, "files"), (2, "files")]),
            (Topic::LogicalDeviceReloaded, &[(0, "logical")]),
            (Topic::CantSendChanged, &[(0, "cantsend")]),
        ];
        for (topic, targets) in routes {
            let sink = Arc::clone(&sink);
            let handler: Handler = Arc::new(move |_| {
                for (class, kind) in targets {
                    sink.notice(*class, kind);
                }
            });
            made.push(hub.subscribe(topic, Delivery::Auto, handler));
        }
        made
    }
}

/// `photo.*` files of a folder, sorted by name (case ignored), files only.
fn photo_dot_files(pictures: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(pictures)
        .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    found.retain(|p| p.is_file() && file_name(p).to_lowercase().starts_with("photo."));
    found.sort_by_key(|p| file_name(p).to_lowercase());
    found
}

/// Where the page's notices go: the models' entry point (`module_model::notice`).
pub trait ModulesSink: Send + Sync {
    /// A notice for the models of `class` (0 Home, 1 Configure Module's list, 2 module file
    /// watch).
    fn notice(&self, class: i32, kind: &str);
}

/// Installs the Rust backend as the module models' (replaces an earlier one); the app calls
/// it once at start-up, before any QML loads. The
/// notices are followed with [`RustModulesBackend::follow`]; the app's sink calls
/// `module_model::notice(class, kind, "", "", 0.0, false)`.
pub fn install(backend: Arc<RustModulesBackend>) {
    crate::modules_backend::set_backend(backend);
}

#[cfg(test)]
mod tests;
