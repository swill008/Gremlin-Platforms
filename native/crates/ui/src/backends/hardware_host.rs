// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's `HardwareProfile` host, Rust backend (MAIN-HOSTS; DME-HOST; 07):
//! [`RustHardwareHost`] is [`HardwareHost`] over the module store ([`RustMapStore`], the J2-W9B
//! backend, reused as it is), the module files' owner ([`ModulePicturesOwner`]), the template
//! files (`core::device_zip::template`), and two ports: [`HardwareWorld`] (what only the program
//! knows: the clock, the folders, the open profile's labels, the photo maker, the clipboard
//! hook, the test mode's print answer) and [`HardwarePictures`] (the pictures Qt makes; the app's
//! [`QtPictures`] is `ui_shim::pictures_ffi`, golden-tested there). Python:
//! `rust_install._ProfileHardwareBackend` (the "what the HardwareProfile model reads" half) over
//! `gremlin/ui/hardware_profile.py`.
//!
//! Every Qt call that touches a clipboard, printer or window goes through [`HardwarePictures`]:
//! the tests run over a fake, and the real [`QtPictures`] asserts the off-screen platform in its
//! own test before it touches either.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::device_zip::template::{self, TemplateEnv};
use gremlin_core::module_file_io;
use gremlin_core::module_pictures::ModulePicturesOwner;
use gremlin_core::store_host::StoreEnv;
use serde_json::Value;

use crate::backends::map_store::RustMapStore;
use crate::device_map::hardware::{self, MapStore};
use crate::device_map::photo_url::{self, PlaneStore};
use crate::device_map::pictures;
use crate::hardware_profile_model::{set_host, HardwareHost};
use gremlin_ui_shim::pictures_ffi::PageSetup;

/// `test_api.enabled()` and its queued answer for the print dialog (13 S48).
#[derive(Debug, Clone, PartialEq)]
pub enum PrintMode {
    /// A real run: the printer dialog opens.
    Dialog,
    /// Test mode: no dialog; the queued answer is the PDF file to print to, `None` for none
    /// (the print is cancelled).
    Answer(Option<PathBuf>),
}

/// What only the program knows (the app implements it; the tests use a fake).
pub trait HardwareWorld: Send + Sync {
    /// `datetime.now().isoformat(timespec="seconds")` (local time).
    fn now(&self) -> String;
    /// `_install_root()`: the program's folder, `os.path.normcase`d.
    fn install_root(&self) -> PathBuf;
    /// `Path.home()`.
    fn home(&self) -> PathBuf;
    /// `QStandardPaths` Pictures ("" when none).
    fn pictures_location(&self) -> String;
    /// `util.export_dir()`.
    fn export_dir(&self) -> PathBuf;
    /// The open profile's modes and, for `guid`, that device's inputs as plain JSON
    /// (`labels::profile_from_json`'s form); `null` for no profile.
    fn label_profile(&self, guid: &str) -> Value;
    /// `_hook_profile_generation()`: the chips' profile generation follows the profile.
    fn hook_profile_generation(&self);
    /// `clipboard.dataChanged` reaches `hardware_profile_model::clipboard_changed` (once).
    fn hook_clipboard(&self);
    /// `device_photo.want(name, guid)`: the photo maker makes the picture again.
    fn want_device_photo(&self, device_name: &str, guid: &str);
    /// Test mode's print answer.
    fn print_mode(&self) -> PrintMode;
}

/// The pictures Qt makes and reads. A picture crosses as the model's raw form (16 bytes: width,
/// height, bytes per line, format; then the bits).
pub trait HardwarePictures: Send + Sync {
    /// `color_at` over the `QQuickWindow` at this address ("" for none).
    fn color_at(&self, address: u64, x: f64, y: f64) -> String;
    /// Qt's reader of a program resource: (0, 0) when unreadable.
    fn image_size(&self, source: &str) -> (i64, i64);
    /// `save_area`: PNG, JPG or a one-page PDF, `width` x `height` pixels. Runs on a worker.
    fn save_area(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        path: &Path,
        fmt: &str,
        setup: &PageSetup,
    ) -> bool;
    /// `print_area`: with a `pdf` the printer writes that file and no dialog opens.
    fn print_area(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        title: &str,
        setup: &PageSetup,
        pdf: Option<&Path>,
    ) -> bool;
    fn clipboard_has_image(&self) -> bool;
    /// (data there, picture files, the picture as a PNG when there are no files).
    fn clipboard_pictures(&self) -> (bool, Vec<PathBuf>, Option<Vec<u8>>);
    /// `png_bytes` of a picture's raw pixels.
    fn png_of(&self, raw: &[u8]) -> Option<Vec<u8>>;
    /// `QImage(path)` reads.
    fn readable(&self, path: &str) -> bool;
    /// `adjust_photo` of the picture at `source` (a path or `:/` resource) as a PNG.
    fn adjusted_png(&self, source: &str, bright: f64, contrast: f64, grey: f64) -> Option<Vec<u8>>;
}

/// `hardware_profile._setup` read as `page_layout` reads it: the paper (`""` for fit), the
/// orientation and the margin in inches.
pub fn page_setup(setup: &Value) -> PageSetup {
    let truthy = gremlin_core::device_zip::truthy;
    // `PAPERS.get(str(setup.get("paper") or "fit"))`.
    let paper = match setup.get("paper") {
        Some(Value::String(s))
            if matches!(
                s.as_str(),
                "letter" | "legal" | "tabloid" | "a3" | "a4" | "a5"
            ) =>
        {
            s.clone()
        }
        _ => String::new(),
    };
    // `MARGINS.get(str(setup.get("margin") or "quarter"), 0.25)`.
    let margin = match setup.get("margin") {
        Some(Value::String(s)) if s == "none" => 0.0,
        Some(Value::String(s)) if s == "half" => 0.5,
        _ => 0.25,
    };
    PageSetup {
        paper,
        landscape: truthy(setup.get("landscape")),
        margin,
    }
}

/// The host over the Rust owners.
pub struct RustHardwareHost {
    owner: Arc<dyn ModulePicturesOwner>,
    env: Arc<dyn StoreEnv>,
    clock: Arc<dyn Clock>,
    store: RustMapStore,
    world: Arc<dyn HardwareWorld>,
    pictures: Arc<dyn HardwarePictures>,
}

impl RustHardwareHost {
    pub fn new(
        owner: Arc<dyn ModulePicturesOwner>,
        env: Arc<dyn StoreEnv>,
        clock: Arc<dyn Clock>,
        world: Arc<dyn HardwareWorld>,
        pictures: Arc<dyn HardwarePictures>,
    ) -> Self {
        Self {
            store: RustMapStore::new(Arc::clone(&owner), Arc::clone(&env), Arc::clone(&clock)),
            owner,
            env,
            clock,
            world,
            pictures,
        }
    }

    fn local(text: &str) -> PathBuf {
        PathBuf::from(crate::backends::scripts::to_local_path(text))
    }
}

/// The template files' owner, as `device_zip` reads it.
struct Templates<'a>(&'a RustHardwareHost);

impl TemplateEnv for Templates<'_> {
    fn makes_device_photo(&self, doc: &Value) -> bool {
        self.0.owner.makes_device_photo(Some(doc), None)
    }
    fn modules_folder(&self) -> PathBuf {
        self.0.owner.folder()
    }
    fn template_dir(&self, name: &str) -> PathBuf {
        self.0.store.template_dir(name)
    }
    fn write_file(&self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        module_file_io::write_bytes(path, data, self.0.clock.as_ref())
            .map_err(|e| std::io::Error::other(e.text))
    }
}

impl HardwareHost for RustHardwareHost {
    fn store(&self) -> &dyn MapStore {
        &self.store
    }
    fn now(&self) -> String {
        self.world.now()
    }
    fn install_root(&self) -> PathBuf {
        self.world.install_root()
    }
    /// Python's `persist_log` prints only while its module switch is on, and nothing turns
    /// the switch on: nothing to do.
    fn persist_log(&self, _message: &str) {}
    fn to_local_path(&self, url: &str) -> PathBuf {
        Self::local(url)
    }
    fn local_image(&self, url: &str) -> Option<PathBuf> {
        hardware::local_image(url, &|text| Self::local(text))
    }
    fn pictures_location(&self) -> String {
        self.world.pictures_location()
    }
    fn home(&self) -> PathBuf {
        self.world.home()
    }
    fn label_profile(&self, guid: &str) -> Value {
        self.world.label_profile(guid)
    }
    fn hook_profile_generation(&self) {
        self.world.hook_profile_generation();
    }
    fn plane(&self) -> &dyn PlaneStore {
        self
    }
    /// `_image_files(_as_urls(urls))`: the local picture files among the addresses.
    fn picture_files(&self, urls: &Value) -> Vec<PathBuf> {
        let Value::Array(items) = urls else {
            return Vec::new();
        };
        let local: Vec<PathBuf> = items
            .iter()
            .filter_map(|item| {
                let text = match item {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                let text = gremlin_core::pytext::strip(&text).to_owned();
                // `QUrl.isLocalFile()`: the scheme is `file`, in any case.
                let is_file = text
                    .get(..5)
                    .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"));
                is_file.then(|| Self::local(&format!("file:{}", &text[5..])))
            })
            .collect();
        hardware::image_files(&local)
    }
    fn qrc_size(&self, source: &str) -> (i64, i64) {
        self.pictures.image_size(source)
    }
    fn export_dir(&self) -> PathBuf {
        self.world.export_dir()
    }

    fn export_template(&self, name: &str, url: &str) -> String {
        let lead = "Export failed.";
        let trimmed = gremlin_core::pytext::strip(name);
        let path = (!trimmed.is_empty()).then(|| {
            self.store
                .template_dir(trimmed)
                .join(hardware::TEMPLATE_FILE)
        });
        if !path
            .as_deref()
            .is_some_and(|p| hardware::read_template(p).is_some())
        {
            return hardware::missing_template(lead, path.as_deref(), name);
        }
        let mut out = Self::local(url);
        let file = out
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        const EXT: &str = ".gtemplate";
        if !pictures::suffix(&file).eq_ignore_ascii_case(EXT) {
            out.set_file_name(format!("{file}{EXT}"));
        }
        let failed =
            |out: &Path| hardware::export_failure(out, lead, "", hardware::TEMPLATE_FILE_PROBLEM);
        if !out
            .parent()
            .is_some_and(|p| p.as_os_str().is_empty() || p.is_dir())
        {
            return failed(&out);
        }
        let data = match template::build_gtemplate(trimmed, &Templates(self)) {
            Ok(data) => data,
            Err(_) => return failed(&out),
        };
        match module_file_io::write_bytes(&out, &data, self.clock.as_ref()) {
            Ok(()) => String::new(),
            Err(_) => failed(&out),
        }
    }

    fn import_template(&self, url: &str) -> String {
        let path = Self::local(url);
        if std::fs::read(&path).is_err() {
            // Python's `syslog.exception`; no Python traceback (user, 2026-12-12).
            log::error!(target: "system", "Template import of {url} failed");
            return String::new();
        }
        template::import_gtemplate(&path, &Templates(self))
    }

    fn hook_clipboard(&self) {
        self.world.hook_clipboard();
    }
    fn color_at(&self, address: u64, x: f64, y: f64) -> String {
        if address == 0 {
            return String::new();
        }
        self.pictures.color_at(address, x, y)
    }

    fn start_area_export(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        url: &str,
        fmt: &str,
        setup_json: &str,
        done: Box<dyn Fn(bool, String) + Send + Sync>,
    ) -> bool {
        let raw = raw.to_vec();
        let path = Self::local(url);
        let fmt = fmt.to_owned();
        let setup = page_setup(&hardware::setup_of(setup_json));
        let pictures = Arc::clone(&self.pictures);
        let started = gremlin_core::threads::start(
            "Device Map export",
            move || {
                let ok = pictures.save_area(&raw, width, height, &path, &fmt, &setup);
                let error = if ok {
                    String::new()
                } else {
                    hardware::export_failure(
                        &path,
                        "Export failed.",
                        "",
                        hardware::PICTURE_FALLBACK,
                    )
                };
                done(ok, error);
            },
            None,
        );
        match started {
            Ok(_) => true,
            Err(e) => {
                log::error!(target: "system", "Could not start the export");
                // Python's `.exception(...)` ends its traceback with `RuntimeError: can't start
                // new thread` (`hardware_profile.save_area_async`, `threads.start`).
                log::debug!("{}", export_start_failure(&e));
                false
            }
        }
    }

    fn print_area(&self, raw: &[u8], width: i32, height: i32, title: &str, setup: &str) -> bool {
        let setup = page_setup(&hardware::setup_of(setup));
        let title = if title.is_empty() {
            "Device Map"
        } else {
            title
        };
        match self.world.print_mode() {
            // Test mode (13 S48): no dialog; no answer cancels.
            PrintMode::Answer(None) => false,
            PrintMode::Answer(Some(pdf)) => {
                self.pictures
                    .print_area(raw, width, height, title, &setup, Some(&pdf))
            }
            PrintMode::Dialog => self
                .pictures
                .print_area(raw, width, height, title, &setup, None),
        }
    }

    fn clipboard_has_image(&self) -> bool {
        self.pictures.clipboard_has_image()
    }
    fn clipboard_pictures(&self) -> (bool, Vec<PathBuf>, Option<Vec<u8>>) {
        self.pictures.clipboard_pictures()
    }
    fn png_of(&self, raw: &[u8]) -> Option<Vec<u8>> {
        self.pictures.png_of(raw)
    }

    /// `hardware_profile.adjusted_photo_url`: a copy of a picture with its look applied, kept in
    /// a cache beside the module files ("" when nothing is changed or it can't be read).
    fn adjusted_photo_url(&self, url: &str, look: &Value) -> String {
        let Some((bright, contrast, grey)) = photo_url::look_of(look) else {
            return String::new();
        };
        let source = photo_url::look_source(url, &|text| Self::local(text));
        if !self.pictures.readable(&source) {
            return String::new();
        }
        let stamp = std::fs::metadata(&source)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos().to_string())
            .unwrap_or_default();
        let folder = self.owner.folder().join("cache").join("look");
        let target = folder.join(photo_url::look_file_name(
            &source, &stamp, bright, contrast, grey,
        ));
        // A copy cut short (a crash while it was written) is made again.
        if !target.is_file() || !self.pictures.readable(&target.to_string_lossy()) {
            let Some(png) = self.pictures.adjusted_png(&source, bright, contrast, grey) else {
                return String::new();
            };
            if module_file_io::write_bytes(&target, &png, self.clock.as_ref()).is_err() {
                return String::new();
            }
            // Only the latest few are kept.
            let listed: Vec<(PathBuf, i128)> = std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.starts_with("photo-") && name.ends_with(".png")
                })
                .map(|e| {
                    let nanos = e
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_nanos() as i128);
                    (e.path(), nanos)
                })
                .collect();
            for stale in photo_url::stale_look_files(&listed) {
                let _ = std::fs::remove_file(stale);
            }
        }
        crate::device_library_window::qurl_from_local_file(&target.to_string_lossy())
    }

    /// `defaultExportUrl`: `<export folder>/<shown name's folder name>.gmap`.
    fn default_export_url(&self, device_name: &str, guid: &str) -> String {
        let collapsed = device_name.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = if collapsed.is_empty() {
            "Device".to_owned()
        } else {
            collapsed
        };
        let shown = self.env.devices().shown_name_of(&name, guid);
        let stem = gremlin_core::modules::folder_name_for(&shown);
        gremlin_core::library_build::as_uri(&self.world.export_dir().join(format!("{stem}.gmap")))
    }
}

impl PlaneStore for RustHardwareHost {
    fn makes_device_photo(&self, doc: &Value, folder: Option<&Path>) -> bool {
        self.owner.makes_device_photo(Some(doc), folder)
    }
    fn device_photo_current(&self, folder: &Path, doc: &Value) -> bool {
        self.owner.device_photo_current(folder, Some(doc))
    }
    fn want_device_photo(&self, device_name: &str, guid: &str) {
        self.world.want_device_photo(device_name, guid);
    }
}

/// What the app calls at start-up: the Device Mapping Editor's models work through this host
/// (`set_hardware_profile_backend`'s replacement).
pub fn install(host: Arc<RustHardwareHost>) {
    set_host(host);
}

/// [`HardwarePictures`] over the Qt picture work (`ui_shim::pictures_ffi`).
pub struct QtPictures;

impl HardwarePictures for QtPictures {
    fn color_at(&self, address: u64, x: f64, y: f64) -> String {
        gremlin_ui_shim::pictures_ffi::color_at_window(address as usize, x, y)
    }
    fn image_size(&self, source: &str) -> (i64, i64) {
        gremlin_ui_shim::pictures_ffi::image_size(source)
    }
    fn save_area(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        path: &Path,
        fmt: &str,
        setup: &PageSetup,
    ) -> bool {
        use gremlin_ui_shim::pictures_ffi as p;
        p::save_area(&p::image_from_raw(raw), width, height, path, fmt, setup)
    }
    fn print_area(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        title: &str,
        setup: &PageSetup,
        pdf: Option<&Path>,
    ) -> bool {
        use gremlin_ui_shim::pictures_ffi as p;
        p::print_area(&p::image_from_raw(raw), width, height, title, setup, pdf)
    }
    fn clipboard_has_image(&self) -> bool {
        gremlin_ui_shim::pictures_ffi::clipboard_has_image()
    }
    fn clipboard_pictures(&self) -> (bool, Vec<PathBuf>, Option<Vec<u8>>) {
        use gremlin_ui_shim::pictures_ffi as p;
        let read = p::clipboard_pictures();
        let files: Vec<PathBuf> = read.files.iter().map(PathBuf::from).collect();
        if !files.is_empty() || !read.there {
            return (read.there, files, None);
        }
        (read.there, Vec::new(), p::png_bytes(&read.image))
    }
    fn png_of(&self, raw: &[u8]) -> Option<Vec<u8>> {
        use gremlin_ui_shim::pictures_ffi as p;
        p::png_bytes(&p::image_from_raw(raw))
    }
    fn readable(&self, path: &str) -> bool {
        !gremlin_ui_shim::pictures_ffi::load_picture(Path::new(path)).is_null()
    }
    fn adjusted_png(&self, source: &str, bright: f64, contrast: f64, grey: f64) -> Option<Vec<u8>> {
        use gremlin_ui_shim::pictures_ffi as p;
        let image = p::load_picture(Path::new(source));
        if image.is_null() {
            return None;
        }
        p::png_bytes(&p::adjust_photo(&image, bright, contrast, grey))
    }
}

#[cfg(test)]
mod tests;

/// The debug line for an export thread that did not start: `<class>: <text>` as the end of
/// Python's traceback reads.
fn export_start_failure(e: &gremlin_core::error::GremlinError) -> String {
    format!(
        "Device Map export: {}: {e}",
        crate::facade::python_exception(e).1
    )
}
