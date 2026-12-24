// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the program's side of the window **Update your files for the Binding Flow
//! Editor** (16 S277-S306; 01 S263-S268): the files the converter reads and writes
//! ([`RealFs`]: written, flushed and renamed by the shared save's owner, 01 S242), the Recycle
//! Bin ([`crate::recycle_bin`]), File Explorer
//! ([`crate::log_files_host::show`]) and the start gate that holds the rest of the start until
//! the window closes ([`StartGate`]). The window's rules are `gremlin_ui::convert_window`; the
//! conversion itself is `gremlin_core::converter`. The real Recycle Bin and File Explorer are real
//! ports and refuse unless the real program runs (SAFETY-REAL-MODE); the files are the data folder
//! the program was given, so a test over a temporary folder never reaches the user's own.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gremlin_core::clock::Clock;
use gremlin_core::converter::{self, ConvertFs, ConvertPlan, ConvertPorts, Progress, Report};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::module_file_io;
use gremlin_os_win::process_paths::{local_offset, unix_to_local};
use gremlin_ui::convert_window::ConvertEnv;

use crate::shell::start_steps::{Closed, StartConvert};

/// The files on the disk. Every part file the conversion writes (the zip, each converted file, the
/// list of split actions) is written whole and flushed by the shared save's owner, and renamed by
/// its guarded rename, which waits out a moment's refusal (01 S242; 16 S291). The conversion's
/// own order (write, flush, read back and check, then rename) is `gremlin_core::converter`'s.
pub(crate) struct RealFs {
    /// The program's clock: the guarded rename's waits.
    clock: Arc<dyn Clock>,
}

impl RealFs {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }
}

fn walk(folder: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

impl ConvertFs for RealFs {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        module_file_io::write_part(path, bytes, &*self.clock)
    }
    fn sync(&self, path: &Path) -> std::io::Result<()> {
        module_file_io::flush_to_disk(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        module_file_io::rename_guarded(from, to, &*self.clock)
    }
    fn remove(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(path)
    }
    fn list(&self, folder: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        walk(folder, &mut out)?;
        out.sort();
        Ok(out)
    }
    fn size(&self, path: &Path) -> std::io::Result<u64> {
        Ok(std::fs::metadata(path)?.len())
    }
}

/// The real ports: the files, and the Recycle Bin (guarded, [`crate::recycle_bin::recycle`]).
pub(crate) struct RealPorts {
    /// The files, over the program's clock (test mode's shifted clock too): the zip's date and
    /// the renames' waits.
    fs: RealFs,
}

impl RealPorts {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            fs: RealFs::new(clock),
        }
    }
}

impl ConvertPorts for RealPorts {
    fn fs(&self) -> &dyn ConvertFs {
        &self.fs
    }
    fn trash(&self, folder: &Path) -> Result<(), String> {
        crate::recycle_bin::recycle(folder)
    }
    fn now(&self) -> SystemTime {
        self.fs.clock.now()
    }
}

/// What runs when the update window closes at a start (the rest of the start).
type Held = Box<dyn FnOnce(Closed) + Send>;

/// The window's program side, and the start's held continuation.
pub(crate) struct ConverterHost {
    folders: Arc<DataFolders>,
    ports: Arc<dyn ConvertPorts + Send + Sync>,
    /// File Explorer with the zip selected.
    show: Arc<dyn Fn(&Path) + Send + Sync>,
    /// The person's Documents folder (the zip's suggested place); None when Windows has none.
    /// Not asked in test mode ([`ConverterHost::documents_folder`]).
    documents: Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>,
    /// The tray icon's tip: true while the update window waits for the main window (01 S264).
    tip: Arc<dyn Fn(bool) + Send + Sync>,
    /// Asks the main window to open the update window now / when the main window is opened
    /// (the window model's `ConvertGate`); false when it has no gate.
    open: Arc<dyn Fn() -> bool + Send + Sync>,
    wait: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The last profile, scanned too wherever it is (16 S303).
    last: Mutex<Option<PathBuf>>,
    held: Mutex<Option<Held>>,
    /// The start waits for the main window (01 S264).
    waiting: Mutex<bool>,
}

/// Windows' own Documents folder (where the person keeps it, moved or not): the zip's suggested
/// place (16 S283). `%USERPROFILE%\Gremlin Platforms` is not it.
fn real_documents() -> Option<PathBuf> {
    gremlin_os_win::diagnostics::known_folders()
        .into_iter()
        .find(|(_, mark)| *mark == "<Documents>")
        .map(|(path, _)| PathBuf::from(path))
}

/// `YYYY-MM-DD` in local time, for the zip's suggested name.
fn local_date(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    unix_to_local(secs, 0, &local_offset).map_or_else(String::new, |t| {
        format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)
    })
}

impl ConverterHost {
    /// Over the given ports and File Explorer (tests: fakes).
    pub(crate) fn with_ports(
        folders: Arc<DataFolders>,
        ports: Arc<dyn ConvertPorts + Send + Sync>,
        show: Arc<dyn Fn(&Path) + Send + Sync>,
        documents: Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>,
        tip: Arc<dyn Fn(bool) + Send + Sync>,
        open: Arc<dyn Fn() -> bool + Send + Sync>,
        wait: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Arc<Self> {
        Arc::new(Self {
            folders,
            ports,
            show,
            documents,
            tip,
            open,
            wait,
            last: Mutex::new(None),
            held: Mutex::new(None),
            waiting: Mutex::new(false),
        })
    }

    /// The program's own: the real files, Recycle Bin and File Explorer, and the window's
    /// program side installed.
    pub(crate) fn install(folders: Arc<DataFolders>, clock: Arc<dyn Clock>) -> Arc<Self> {
        let host = Self::with_ports(
            folders,
            Arc::new(RealPorts::new(clock)),
            Arc::new(crate::log_files_host::show),
            Arc::new(real_documents),
            Arc::new(crate::tray_host::update_waiting),
            Arc::new(|| gremlin_ui::convert_window_model::request_open(None)),
            Arc::new(gremlin_ui::convert_window_model::request_wait),
        );
        gremlin_ui::convert_window_model::set_backend(Arc::clone(&host) as Arc<dyn ConvertEnv>);
        host
    }

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The scan at a start (16 S277): every old file, and the last profile wherever it is.
    fn scan_start(&self) -> ConvertPlan {
        let mut plan = converter::scan(&self.folders, &*self.ports);
        let last = Self::lock(&self.last).clone();
        if let Some(plan_of_last) = last.and_then(|p| converter::single(&p, &*self.ports)) {
            plan.extend(plan_of_last);
        }
        plan
    }

    /// The window is up: the tray's tip is the program's name again (01 S264).
    fn stop_waiting(&self) {
        let was = std::mem::take(&mut *Self::lock(&self.waiting));
        if was {
            (self.tip)(false);
        }
    }

    /// The zip's suggested folder (16 S283): the person's Documents folder. In test mode (13
    /// S137) it is the test home's own `Documents`, made when missing: Windows names the real
    /// Documents folder whatever USERPROFILE says, and a test copy never suggests a place outside
    /// its home.
    fn documents_folder(&self) -> Option<PathBuf> {
        let Some(home) = self.folders.test_home() else {
            return (self.documents)();
        };
        let folder = home.join("Documents");
        if let Err(why) = std::fs::create_dir_all(&folder) {
            ::log::warn!(target: "system", "Test mode: {} could not be made: {why}", folder.display());
        }
        Some(folder)
    }

    /// The window can't be opened (the main window has no gate): the start goes on.
    fn cannot_open(&self, held: Held) {
        ::log::error!(target: "system", "Update files: the window could not be opened");
        self.stop_waiting();
        held(Closed::Clear);
    }
}

impl ConvertEnv for ConverterHost {
    fn plan(&self, only: Option<&Path>) -> ConvertPlan {
        match only {
            Some(path) => converter::single(path, &*self.ports).unwrap_or_default(),
            None => {
                self.stop_waiting();
                self.scan_start()
            }
        }
    }

    fn suggested_zip(&self) -> String {
        let name = format!(
            "Gremlin Platforms old layout {}.zip",
            local_date(self.ports.now())
        );
        // No Documents folder: the box stays empty and its line says to choose a place.
        self.documents_folder()
            .map(|folder| folder.join(name).display().to_string())
            .unwrap_or_default()
    }

    fn zip_problem(&self, plan: &ConvertPlan, zip: &Path) -> Option<String> {
        converter::zip_problem(plan, zip, &self.folders)
    }

    fn run(&self, plan: &ConvertPlan, zip: &Path, progress: &dyn Fn(Progress)) -> Report {
        // Reached another way (the control API), the fence still holds (13 S137, 16 S283).
        if let Some(why) = converter::zip_outside_test_home(zip, &self.folders) {
            return Report {
                converted: Vec::new(),
                failed: Vec::new(),
                zip: zip.to_path_buf(),
                zip_bytes: 0,
                old_folder: None,
                zip_problem: Some(why),
                unused: Vec::new(),
            };
        }
        converter::run(plan, zip, &*self.ports, progress)
    }

    fn delete_old(&self, report: &Report) -> Result<(), String> {
        let done = converter::delete_old(report, &*self.ports);
        // The window may have closed while this ran; then the line below is all that tells.
        if let Err(why) = &done {
            ::log::warn!(target: "system", "Update files: the old files were not deleted: {why}");
        }
        done
    }

    fn show(&self, path: &Path) {
        (self.show)(path);
    }

    fn closed(&self, ran: bool, one_file: bool) {
        if one_file {
            return;
        }
        self.stop_waiting();
        let held = Self::lock(&self.held).take();
        if let Some(held) = held {
            held(if ran { Closed::Done } else { Closed::NotNow });
        }
    }
}

/// The start gate over the host: what [`crate::shell::start_steps::convert_gate`] asks.
pub(crate) struct StartGate {
    pub(crate) host: Arc<ConverterHost>,
    /// The last profile the settings hold ("" for none).
    pub(crate) last_profile: String,
}

impl StartConvert for StartGate {
    fn files_to_update(&mut self) -> bool {
        let last = (!self.last_profile.is_empty()).then(|| PathBuf::from(&self.last_profile));
        *ConverterHost::lock(&self.host.last) = last;
        !self.host.scan_start().is_empty()
    }

    fn open_window(&mut self, then: Box<dyn FnOnce(Closed) + Send>) {
        *ConverterHost::lock(&self.host.held) = Some(then);
        if !(self.host.open)() {
            let held = ConverterHost::lock(&self.host.held).take();
            if let Some(held) = held {
                self.host.cannot_open(held);
            }
        }
    }

    fn wait_for_main_window(&mut self, then: Box<dyn FnOnce(Closed) + Send>) {
        *ConverterHost::lock(&self.host.held) = Some(then);
        // The tip is set only for a wait that was taken: a window that can't open never had one
        // to clear.
        if (self.host.wait)() {
            *ConverterHost::lock(&self.host.waiting) = true;
            (self.host.tip)(true);
        } else {
            let held = ConverterHost::lock(&self.host.held).take();
            if let Some(held) = held {
                self.host.cannot_open(held);
            }
        }
    }
}

#[cfg(test)]
mod tests;
