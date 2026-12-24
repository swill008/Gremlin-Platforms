// SPDX-License-Identifier: GPL-3.0-only

//! What Save Diagnostics reads from the program (the devices, versions, profile, window state,
//! recent events, the state text): the logs folder, the settings file, the Input Tester's folder,
//! the device list and the module files, the open profile, the trace's recent lines and snapshot.
//! The window state is the window plumbing's store text; the version facts are D-J3-DIAG-VERSIONS
//! (Qt and the embedded Python; no Qt-for-Python binding). The Running now file's sections
//! (01 S254) are read in [`running`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use gremlin_core::device_pack::PackExport;
use gremlin_core::device_zip;
use gremlin_core::doctor::{self, Scope};
use gremlin_core::modules::read_modules;
use gremlin_core::notices::MainThread;
use gremlin_core::profile_xml;
use gremlin_core::trace;
use gremlin_os_win::diagnostics::{
    self, DeviceRow, DiagError, DiagSource, Item, ModuleRow, ProfileFacts, RunningSection,
    VersionFacts,
};
use gremlin_ui::backends::device_pack::PackOwners;
use gremlin_ui::main_thread_qt::QtMainThread;
use gremlin_ui::window_plumbing::tools::{qt::QtSeam, Seam};
use gremlin_ui_shim::pictures_ffi::{png_bytes, QImage};
use serde_json::{Map, Value};

use crate::pack_owners::AppPackOwners;
use crate::runtime::devices::{DeviceInfo, DeviceList};
use crate::test_mode::Engine;

mod running;

#[cfg(test)]
mod export_tests;

pub(crate) use running::{CallReads, RunningNow};

/// `window_state.state_text()` (main thread); an `Err` is a failed read, which the report notes.
pub(crate) type WindowStateFn = Arc<dyn Fn() -> Result<String, DiagError> + Send + Sync>;

/// `window_state.state_text()`: the store's reader, which the window trace's install sets;
/// The error given when no window trace was installed.
pub(crate) fn window_state() -> WindowStateFn {
    Arc::new(|| {
        gremlin_ui::window_plumbing::state::global()
            .state_text()
            .ok_or_else(|| DiagError::NotSetUp("window trace not installed".to_owned()))
    })
}

/// How long the main thread gets to take the window pictures.
const SHOTS_LIMIT: Duration = Duration::from_secs(20);

/// A zip file name from a device or window name: no character Windows refuses, never empty,
/// and different from the names in `taken` (a twin gets " (2)"); the name joins `taken`.
fn unique_name(raw: &str, taken: &mut Vec<String>) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_end_matches('.').to_owned();
    let base = if clean.is_empty() {
        "unnamed".to_owned()
    } else {
        clean
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        name = format!("{base} ({n})");
        n += 1;
    }
    taken.push(name.clone());
    name
}

/// Every device with a module as a .gmap, all modes, built by Device Pack export (read only:
/// nothing is written, the open profile's wires go in as they are now). The open profile is
/// lent only while a device's plan takes its wires (a plain value); the .gmap (the module, its
/// pictures, the zip) is built after the lend ends, so the window's thread, which lends the
/// profile for every edit, never waits for a build (D-THREADS-S3).
pub(crate) fn exports_of(owners: &dyn PackOwners) -> Vec<Item> {
    let exporter = PackExport {
        store: owners.store(),
        env: owners.gmap_env(),
        world: owners.export_world(),
        port: owners.export_port(),
    };
    let text = |row: &Map<String, Value>, key: &str| {
        row.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let mut taken = Vec::new();
    let mut out = Vec::new();
    for row in owners.export_world().known_devices() {
        if !device_zip::truthy(row.get("hasFile")) {
            continue;
        }
        let (name, guid) = (text(&row, "name"), text(&row, "guid"));
        let notes = Map::new();
        // `assemble` in two steps: the plan under the lend, the build after it.
        let mut planned = None;
        owners.with_profile(&mut |open| {
            planned = Some(exporter.plan_pack(
                &name,
                None,
                &notes,
                open.as_ref().map(|(_, model)| &**model),
                &guid,
                owners.gmap_env(),
            ));
        });
        let result = match planned {
            Some(Ok(plan)) => exporter.build_pack(&plan).map(|(data, _info)| data),
            Some(Err(why)) => Err(why),
            None => Err("the export didn't run".to_owned()),
        };
        out.push((unique_name(&name, &mut taken), result));
    }
    out
}

/// What the vJoy driver reports for each vJoy device, one block each.
fn vjoy_report_text(devices: &[DeviceInfo]) -> String {
    let mut out = String::new();
    for d in devices.iter().filter(|d| d.is_virtual()) {
        let axes: Vec<String> = d.axes.iter().map(u32::to_string).collect();
        out.push_str(&format!(
            "vJoy {}: {} ({})\n  Axes: {} ({})\n  Buttons: {}\n  Hats: {}\n",
            d.vjoy_id,
            d.name,
            d.guid,
            d.axes.len(),
            axes.join(", "),
            d.button_count,
            d.hat_count
        ));
    }
    out
}

/// The shown windows' pictures as the window's thread took them: each one's zip name and its
/// picture (None: the window couldn't be pictured).
type Grabbed<P> = Vec<(String, Option<P>)>;

/// On the window's thread: a picture of every shown window through the window tools' own grab,
/// kept in memory. No encoding and no file work here (after-checkpoint question 27 a).
fn grab_windows() -> Grabbed<QImage> {
    let seam = QtSeam;
    let mut taken = Vec::new();
    seam.windows()
        .into_iter()
        .filter(|w| w.visible)
        .map(|win| {
            (
                unique_name(&win.title, &mut taken),
                seam.grab_image(win.ptr),
            )
        })
        .collect()
}

/// The window pictures for the zip: `grab` takes them on `main` within `limit`, then `encode`
/// makes each a PNG file's bytes on the calling thread (the save's worker), so the window's
/// thread only grabs.
fn pictures<P: Send + 'static>(
    main: &dyn MainThread,
    limit: Duration,
    grab: impl FnOnce() -> Grabbed<P> + Send + 'static,
    encode: impl Fn(&P) -> Option<Vec<u8>>,
) -> Vec<Item> {
    let Ok(grabbed) = crate::shell::window_calls::hop(main, limit, grab) else {
        return vec![(
            "windows".to_owned(),
            Err("the program's window thread didn't answer in time".to_owned()),
        )];
    };
    grabbed
        .into_iter()
        .map(|(name, picture)| {
            let png = match picture {
                None => Err("the window couldn't be pictured".to_owned()),
                Some(p) => encode(&p).ok_or_else(|| "the picture couldn't be written".to_owned()),
            };
            (name, png)
        })
        .collect()
}

/// How many shown windows `main` counts within `limit`; `None` when it doesn't answer in time
/// (a busy window thread is never read as no window open, after-checkpoint question 19 a).
fn count_windows(main: &dyn MainThread, limit: Duration) -> Option<usize> {
    crate::shell::window_calls::hop(main, limit, || {
        QtSeam.windows().iter().filter(|w| w.visible).count()
    })
    .ok()
}

/// The program's facts for Save Diagnostics.
pub(crate) struct ProgramDiagSource {
    pub logs: PathBuf,
    /// `Path(util.userprofile_path()) / "configuration.json"`.
    pub settings: PathBuf,
    /// `input_tester_link.tester_dir()`: `<data folder>/tester`.
    pub tester: PathBuf,
    pub modules: PathBuf,
    /// The Device Library's folder (hidden in the zip's texts as `<Device Library folder>`).
    pub library: PathBuf,
    pub devices: Arc<DeviceList>,
    pub engine: Weak<Engine>,
    pub window_state: WindowStateFn,
    pub version: String,
    /// The Library's Export / Import Device owners: the device exports are built over them.
    pub pack_owners: Arc<AppPackOwners>,
    /// What the Running now file reads beside the engine and the logs (01 S254).
    pub running: RunningNow,
}

/// `versions()`'s facts (D-J3-DIAG-VERSIONS: the Qt version, and the embedded Python's under
/// "python"; no Qt-for-Python field). `versions` always writes "frozen": true (the built program).
pub(crate) fn version_facts(version: &str) -> VersionFacts {
    let (windows, build, edition) = diagnostics::windows_facts()
        .map_or((String::new(), None, None), |(w, b, e)| (w, Some(b), e));
    VersionFacts {
        version: version.to_owned(),
        windows,
        python: gremlin_scripting::python_version(),
        windows_build: build,
        windows_edition: edition,
        qt: Some(gremlin_ui_shim::qt_version()),
    }
}

/// The doctor's list as README.txt's first lines (01 S236): every registered check is run now
/// (they only read), with `scope` deciding which lines may be written in full.
pub(crate) fn doctor_list(scope: Scope) -> String {
    doctor::global().run(None, &scope).text()
}

impl DiagSource for ProgramDiagSource {
    fn doctor_text(&self, scope: Scope) -> Option<String> {
        Some(doctor_list(scope))
    }

    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.logs.clone())
    }

    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.settings.clone())
    }

    fn folders(&self) -> Vec<diagnostics::Folder> {
        // The settings file lies in the user data folder.
        let data = self.settings.parent().map(|p| p.display().to_string());
        diagnostics::folder_pairs(&[
            (data.as_deref().unwrap_or(""), diagnostics::DATA_FOLDER),
            (
                &self.library.display().to_string(),
                diagnostics::LIBRARY_FOLDER,
            ),
        ])
    }

    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.tester.clone())
    }

    fn devices(&self) -> Value {
        let rows: Vec<DeviceRow> = self
            .devices
            .joystick_devices()
            .into_iter()
            .map(|d| DeviceRow {
                is_virtual: d.is_virtual(),
                name: d.name,
                guid: d.guid,
                vendor_id: i64::from(d.vendor_id),
                product_id: i64::from(d.product_id),
                axes: i64::try_from(d.axes.len()).unwrap_or(0),
                buttons: i64::from(d.button_count),
                hats: i64::from(d.hat_count),
            })
            .collect();
        let modules: Vec<ModuleRow> = read_modules(&self.modules)
            .into_iter()
            .map(|m| ModuleRow {
                is_output: m.is_output(),
                name: m.name,
                bound_guid: m.bound_guid,
                folder: m.slug,
                file_name: "module.json".to_owned(),
            })
            .collect();
        let listed = self.devices.joystick_devices();
        diagnostics::devices(&Ok(rows), &Ok(modules), &|guid: &str| {
            let wanted = trace::parse_uuid(guid);
            Ok(wanted.is_some() && listed.iter().any(|d| trace::parse_uuid(&d.guid) == wanted))
        })
    }

    fn versions(&self) -> Value {
        diagnostics::versions(&version_facts(&self.version))
    }

    fn profile(&self) -> Option<ProfileFacts> {
        let engine = self.engine.upgrade()?;
        let (path, profile) = engine.open_profile_with_path()?;
        Some(ProfileFacts {
            fpath: path,
            xml: Ok(profile_xml::write(&profile)),
        })
    }

    fn window_state(&self) -> Result<String, DiagError> {
        (self.window_state)()
    }

    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(trace::global().recent_lines())
    }

    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok(state_text(trace::global()))
    }

    fn log_exception(&self, text: &str) {
        ::log::error!(target: "system", "{text}");
    }

    fn module_files(&self) -> Vec<(String, String)> {
        read_modules(&self.modules)
            .into_iter()
            .filter_map(|m| {
                let bytes = std::fs::read(self.modules.join(&m.slug).join("module.json")).ok()?;
                Some((m.slug, String::from_utf8_lossy(&bytes).into_owned()))
            })
            .collect()
    }

    fn device_exports(&self) -> Vec<Item> {
        exports_of(self.pack_owners.as_ref())
    }

    fn history_files(&self) -> Vec<(String, String)> {
        let Some(folder) = self.modules.parent().map(|p| p.join("history")) else {
            return Vec::new();
        };
        let mut files: Vec<(String, String)> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|p| {
                let name = p.file_name()?.to_string_lossy().into_owned();
                Some((
                    name,
                    String::from_utf8_lossy(&std::fs::read(&p).ok()?).into_owned(),
                ))
            })
            .collect();
        files.sort();
        files
    }

    fn vjoy_report(&self) -> String {
        vjoy_report_text(&self.devices.joystick_devices())
    }

    fn window_count(&self) -> Option<usize> {
        count_windows(&QtMainThread, diagnostics::WINDOW_COUNT_LIMIT)
    }

    /// Any thread (the save collects the zip on a worker): every read in [`running`] is safe
    /// there, and what the window's thread owns is read through a bounded hop.
    fn running_now(&self) -> Vec<RunningSection> {
        self.running
            .sections(self.engine.upgrade().as_deref(), &self.logs)
    }

    fn window_screenshots(&self) -> Vec<Item> {
        pictures(&QtMainThread, SHOTS_LIMIT, grab_windows, png_bytes)
    }
}

/// state.txt: the trace's state snapshot, then the Memory section (01 S224): the same read as
/// `perf.memory`, taken now. It is not a snapshot section: those are also written when Tracing
/// turns on, and memory is read only when someone asks (01 S214).
fn state_text(tracer: &trace::Tracer) -> String {
    let mut text = tracer.snapshot_text();
    for line in crate::shell::memory_calls::diagnostics_lines(tracer) {
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// `<data folder>/tester` (`input_tester_link.tester_dir`).
pub(crate) fn tester_dir(data_folder: &Path) -> PathBuf {
    data_folder.join("tester")
}

/// `<data folder>/diagnostics`: the folder `support.bundle` writes its zips to, `program.dump`
/// its dumps and the session recordings theirs; `crash.list` and the Running now file read it.
pub(crate) fn diagnostics_dir(data_folder: &Path) -> PathBuf {
    data_folder.join(gremlin_core::session_file::FOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_versions_entry_has_qt_and_the_embedded_python_and_no_pyside() {
        let v = diagnostics::versions(&version_facts("1.0.30"));
        assert_eq!(v["program"], "Gremlin-Platforms R2");
        assert_eq!(v["version"], "1.0.30");
        assert!(
            v["python"].as_str().is_some_and(|p| p.starts_with("3.")),
            "{v}"
        );
        assert!(v["qt"].as_str().is_some_and(|q| q.starts_with('6')), "{v}");
        assert_eq!(v["frozen"], true);
        assert!(v.get("pyside").is_none(), "{v}");
        assert!(
            v["windows"]
                .as_str()
                .is_some_and(|w| w.starts_with("Windows-")),
            "{v}"
        );
    }

    fn vjoy(id: i32) -> DeviceInfo {
        DeviceInfo {
            guid: "AB-12".to_owned(),
            name: "vJoy Device".to_owned(),
            vendor_id: 0x1234,
            product_id: 0xBEAD,
            axes: vec![0, 1, 2],
            axis_lookup: Vec::new(),
            button_count: 32,
            hat_count: 1,
            vjoy_id: id,
        }
    }

    /// Fails on the old code: there was no vJoy driver report.
    #[test]
    fn the_vjoy_report_lists_each_vjoys_axes_buttons_and_hats_and_no_other_device() {
        let mut stick = vjoy(0);
        stick.vendor_id = 0x044F;
        let text = vjoy_report_text(&[vjoy(1), stick, vjoy(2)]);
        assert!(text.contains("vJoy 1: vJoy Device (AB-12)"), "{text}");
        assert!(text.contains("vJoy 2: "), "{text}");
        assert!(text.contains("Axes: 3 (0, 1, 2)"), "{text}");
        assert!(
            text.contains("Buttons: 32") && text.contains("Hats: 1"),
            "{text}"
        );
        assert_eq!(text.matches("Buttons:").count(), 2, "{text}");
    }

    /// 01 S224: state.txt has a Memory section with the perf.memory read, taken when the zip
    /// is saved, also with Tracing off and nothing ticked; the snapshot sections stay first.
    /// Fails on the old code: state.txt was the snapshot only.
    #[test]
    fn state_text_has_the_memory_section_after_the_snapshot() {
        use gremlin_core::clock::{Clock, SystemClock};
        use gremlin_core::trace_memory::{
            Breakdown, MemorySource, MemorySources, ProcessMemory, ScreenCard,
        };

        struct Fixed;
        impl MemorySource for Fixed {
            fn process(&self) -> Result<ProcessMemory, String> {
                Ok(ProcessMemory {
                    private_bytes: 123_456_789,
                    private_ram_bytes: 1,
                    working_set_bytes: 1,
                    graphics: Vec::new(),
                    threads: 7,
                    handles: 8,
                    drivers: Vec::new(),
                    cpu_seconds: 1.0,
                    cpu_count: 4,
                    uptime_s: 2.0,
                })
            }
            fn breakdown(&self, _top_files: usize) -> Result<Breakdown, String> {
                Err("not asked".to_owned())
            }
            fn screen_cards(&self) -> Vec<ScreenCard> {
                Vec::new()
            }
        }

        let tracer = trace::Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
        tracer.register_snapshot("Program", || vec!["Program: version 1.2.3".to_owned()]);
        tracer.set_memory_sources(MemorySources {
            process: Some(Arc::new(Fixed)),
            windows: None,
            census: None,
            graphics: None,
        });
        assert!(!tracer.enabled());
        let text = state_text(&tracer);
        let program = text.find("Program: version 1.2.3").unwrap();
        let memory = text.find("\nMemory (read when the zip was saved").unwrap();
        assert!(program < memory, "{text}");
        assert!(text.contains("\"private_bytes\": 123456789"), "{text}");
        assert!(text.contains("\"processor_percent\""), "{text}");
        assert!(text.contains("\"lines\": []"), "{text}");
        // Not a snapshot section: the snapshot alone has no memory read.
        assert!(!tracer.snapshot_text().contains("private_bytes"));
    }

    /// Fails on the old code: Save Diagnostics had no doctor list (`doctor_list` did not exist).
    #[test]
    fn the_doctor_list_for_the_zip_starts_with_doctor() {
        let off = Scope {
            profile: false,
            settings: false,
        };
        assert!(doctor_list(off).starts_with("Doctor:"));
    }

    /// A window's thread that never takes a job.
    struct Busy;

    impl MainThread for Busy {
        fn is_main(&self) -> bool {
            false
        }
        fn post(&self, _job: Box<dyn FnOnce() + Send>) {}
    }

    /// 01 S254 (after-checkpoint question 19 a): a window's thread that doesn't count the
    /// windows in time gives no count, not 0. Fails on the old code: `window_count` answered 0
    /// (`unwrap_or(0)`), so a busy window thread read as no window open.
    #[test]
    fn a_busy_window_thread_gives_no_count_not_zero() {
        assert_eq!(count_windows(&Busy, Duration::from_millis(20)), None);
    }

    /// A window's thread that is never the caller's: each job runs on a thread of its own.
    struct Elsewhere;

    impl MainThread for Elsewhere {
        fn is_main(&self) -> bool {
            false
        }
        fn post(&self, job: Box<dyn FnOnce() + Send>) {
            std::thread::spawn(job);
        }
    }

    /// After-checkpoint question 27 a (01 S251): the window's thread only takes the pictures;
    /// each is encoded on the save's own thread, and a window that couldn't be pictured or a
    /// picture that couldn't be encoded says so in the zip. Fails on the old code: the encode,
    /// write, read and delete of every picture ran inside the hop, on the window's thread
    /// (`grab_windows` saved each picture to a file there and read it back).
    #[test]
    fn the_pictures_are_encoded_off_the_window_thread() {
        use std::sync::Mutex;
        use std::thread::{self, ThreadId};

        let grabbed_on = Arc::new(Mutex::new(None::<ThreadId>));
        let on = Arc::clone(&grabbed_on);
        let encoded_on = Mutex::new(Vec::new());
        let items = pictures(
            &Elsewhere,
            Duration::from_secs(10),
            move || {
                *on.lock().unwrap() = Some(thread::current().id());
                vec![
                    ("Main".to_owned(), Some(7_u8)),
                    ("Gone".to_owned(), None),
                    ("Blank".to_owned(), Some(0)),
                ]
            },
            |p: &u8| {
                encoded_on.lock().unwrap().push(thread::current().id());
                (*p != 0).then(|| vec![*p])
            },
        );
        let window_thread = *grabbed_on.lock().unwrap();
        let encoded_on = encoded_on.into_inner().unwrap();
        let here = thread::current().id();
        assert_ne!(
            window_thread.expect("the grab ran"),
            here,
            "the grab ran on the window's thread"
        );
        assert_eq!(encoded_on, vec![here, here]);
        assert_eq!(
            items,
            vec![
                ("Main".to_owned(), Ok(vec![7])),
                (
                    "Gone".to_owned(),
                    Err("the window couldn't be pictured".to_owned())
                ),
                (
                    "Blank".to_owned(),
                    Err("the picture couldn't be written".to_owned())
                ),
            ]
        );
    }

    /// Fails on the old code: no zip file names were made from device and window names.
    #[test]
    fn zip_names_are_clean_and_twins_get_a_number() {
        let mut taken = Vec::new();
        assert_eq!(
            unique_name("Stick: Left/Right?", &mut taken),
            "Stick_ Left_Right_"
        );
        assert_eq!(unique_name("Stick", &mut taken), "Stick");
        assert_eq!(unique_name("stick", &mut taken), "stick (2)");
        assert_eq!(unique_name("  ", &mut taken), "unnamed");
    }
}
