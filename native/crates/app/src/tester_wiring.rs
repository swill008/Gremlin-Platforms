// SPDX-License-Identifier: GPL-3.0-only

//! Feature `qt`: the Input Tester's link and the HidHide watch over the program. One
//! [`TesterLink`] (`gremlin_os_win::input_tester_link`) and one [`HidHideWatch`]
//! (`gremlin_drivers::hidhide_watch`) over one HidHide driver, made once by [`build`]; the
//! HidHide window, the Reset Devices report and the setup talk to the same link and driver.
//!
//! The two know each other (the link's result goes to the watch's trace line; the watch asks
//! the link for the last HidHide change and tells it of changes), so each is held through a
//! cell the other fills once both exist.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::trace::{self, parse_uuid};
use gremlin_drivers::abi::Guid;
use gremlin_drivers::device_paths;
use gremlin_drivers::hidhide::{self, FakeHidHide, HidHide};
use gremlin_drivers::hidhide_setup::Setup;
use gremlin_drivers::hidhide_watch::{
    Around, HidHideWatch, Saved, Stale, Stick as WatchStick, WatchDriver,
};
use gremlin_drivers::tester_probe;
use gremlin_os_win::input_tester_link::{
    self as tester, HidRow, HidhideRead, Sources, Stick, TesterLink, Vjoy,
};
use gremlin_os_win::process_paths::{
    game_path_problems, running_images, running_programs, stale_text, started_before,
    ProcessSource, WinProcesses,
};
use gremlin_ui::backends::trace::TraceTargets;
use serde_json::Value;

use crate::input_tester_link::{tester_link, AppHost, HostPorts};
use crate::runtime::device_env::HidHideLog;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;
use crate::trace_targets::ProgramTraceTargets;

/// The program's one HidHide driver, link and watch.
#[derive(Clone)]
pub(crate) struct TesterWiring {
    pub(crate) link: TesterLink,
    pub(crate) watch: HidHideWatch,
    pub(crate) driver: Arc<dyn HidHide>,
    /// The processes the watch and the window read (none in test mode).
    pub(crate) processes: Arc<dyn ProcessSource + Send + Sync>,
}

static PROGRAM: OnceLock<TesterWiring> = OnceLock::new();

/// Keeps the program's wiring (once): the main window's Input Tester button and the quit read it.
pub(crate) fn set_program(wiring: TesterWiring) {
    let _ = PROGRAM.set(wiring);
}

/// The program's wiring, `None` before start-up built it.
pub(crate) fn program() -> Option<TesterWiring> {
    PROGRAM.get().cloned()
}

/// Quit: the HidHide watch's timer and the link's result watch end.
pub(crate) fn stop() {
    if let Some(wiring) = PROGRAM.get() {
        wiring.watch.stop();
        wiring.link.stop_watch();
    }
}

/// What the link and the watch are built over.
pub(crate) struct TesterInputs<'a> {
    pub(crate) engine: &'a Arc<Engine>,
    pub(crate) devices: Arc<DeviceList>,
    pub(crate) config: Arc<Config>,
    pub(crate) clock: Arc<dyn Clock>,
    /// The folder of the program's exe (the tester is beside it).
    pub(crate) program_dir: &'a Path,
    /// The user folder (`--gremlin-dir`): the tester reads `configuration.json` and `logs\` there.
    pub(crate) user_folder: &'a Path,
    /// The data folder (`--tester-root`): its `tester\` holds expected.json, result.json and
    /// tester.log (02 S106, S107, S116).
    pub(crate) data_folder: &'a Path,
    /// The modules folder (the Xbox pads' modules).
    pub(crate) modules: &'a Path,
    pub(crate) test_mode: bool,
    /// The start flags every tester it starts gets after its two folders
    /// (`StartFlags::tester_args`, 02 S155).
    pub(crate) tester_args: Vec<String>,
}

/// The saved HidHide setup, one `Setup` per call (the settings, the driver, the log).
struct ProgramSaved {
    config: Arc<Config>,
    driver: Arc<dyn HidHide>,
}

impl ProgramSaved {
    fn with_setup<T>(&self, f: impl FnOnce(&Setup<'_>) -> T) -> T {
        let env = HidHideLog::plain();
        f(&Setup::new(&*self.config, &*self.driver, &env))
    }
}

impl Saved for ProgramSaved {
    fn games(&self) -> Result<Vec<String>, String> {
        self.with_setup(|s| s.load_games())
            .map(|games| games.into_iter().map(|g| g.path).collect())
    }
    fn hidhide_managed(&self) -> Result<bool, String> {
        self.with_setup(|s| s.hidhide_managed())
    }
    fn saved_cloak(&self) -> Result<Option<bool>, String> {
        self.with_setup(|s| s.saved_cloak())
    }
    fn saved_block_list(&self) -> Result<Option<bool>, String> {
        self.with_setup(|s| s.saved_block_list())
    }
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        self.with_setup(|s| s.saved_hidden())
    }
}

/// What the watch asks of the rest of the program.
struct ProgramAround {
    link: Arc<OnceLock<TesterLink>>,
    devices: Arc<DeviceList>,
    processes: Arc<dyn ProcessSource + Send + Sync>,
    /// Whether the watch wants the device-change notice (one listener, switched).
    hooked: Arc<AtomicBool>,
    /// DirectInput's answer for a device id: the real reader in the program, none in test
    /// mode (fake device ids).
    hid_reader: Option<HidReader>,
}

/// DirectInput's HID instance path for a device id ("" when it can't be read).
type HidReader = fn(Guid) -> String;

impl Around for ProgramAround {
    fn game_path_problems(&self, games: &[String]) -> Result<Vec<String>, String> {
        let images = running_images(&*self.processes);
        let games: Vec<&str> = games.iter().map(String::as_str).collect();
        let images: Vec<&str> = images.iter().map(String::as_str).collect();
        Ok(game_path_problems(&games, &images))
    }

    fn change_known(&self) -> bool {
        self.link
            .get()
            .is_some_and(|link| link.last_hidhide_change().is_some())
    }

    fn stale_programs(&self, listed: &[String]) -> Result<Vec<Stale>, String> {
        let Some(change) = self
            .link
            .get()
            .and_then(|link| link.last_hidhide_change().map(|c| c.0))
        else {
            return Ok(Vec::new());
        };
        let wanted: Vec<&str> = listed.iter().map(String::as_str).collect();
        let programs = running_programs(&*self.processes, None);
        Ok(started_before(&programs, &wanted, Some(change))
            .into_iter()
            .map(|(path, start)| Stale {
                text: stale_text(&path, start, change),
                start: format!("{}.{:06}", tester::iso_seconds(start), start.microsecond),
                path,
            })
            .collect())
    }

    fn tester_changed(&self, what: &str) -> Result<(), String> {
        if let Some(link) = self.link.get() {
            link.hidhide_changed(what);
        }
        Ok(())
    }

    fn result_text(&self, result: &Value) -> (String, bool) {
        tester::result_text(Some(result))
    }

    fn physical_sticks(&self) -> Result<Vec<WatchStick>, String> {
        Ok(self
            .devices
            .physical_devices()
            .into_iter()
            .filter_map(|d| {
                Some(WatchStick {
                    uuid: parse_uuid(&d.guid)?,
                    vid_pid: Some((i64::from(d.vendor_id), i64::from(d.product_id))),
                    name: d.name,
                })
            })
            .collect())
    }

    /// `device_paths.hid_instance(uuid)`: the stick's own HID instance path, asked of the
    /// device paths' owner (DirectInput, in this process).
    fn hid_path(&self, uuid: trace::DeviceKey) -> Result<String, String> {
        let reader = self
            .hid_reader
            .as_ref()
            .map(|r| r as &dyn Fn(Guid) -> String);
        Ok(device_paths::hid_instance(uuid, reader))
    }

    fn connect_device_change(&self, on: bool) -> Result<(), String> {
        self.hooked.store(on, Ordering::SeqCst);
        Ok(())
    }
}

/// The facts `expected.json` is built from.
struct ProgramSources {
    engine: Weak<Engine>,
    devices: Arc<DeviceList>,
    saved: ProgramSaved,
    watch_driver: Arc<dyn WatchDriver>,
    watch: Arc<OnceLock<HidHideWatch>>,
    targets: ProgramTraceTargets,
    modules: std::path::PathBuf,
}

fn read_of(state: gremlin_drivers::hidhide::HidHideState) -> HidhideRead {
    HidhideRead {
        cloak: state.cloak,
        inverse: state.inverse,
        apps: state.apps,
        devices: state.devices,
    }
}

/// The devices `profile` has inputs for that are not `here`; the Keyboard, OSC and the Logical
/// Device are always there.
fn unplugged_sticks(
    profile: &gremlin_core::profile_xml::Profile,
    here: &[Option<u128>],
) -> Vec<String> {
    let always = gremlin_core::device_class::INTERNAL_INPUTS
        .map(|k| parse_uuid(k.fixed_id().unwrap_or_default()));
    let mut found: Vec<String> = Vec::new();
    for input in &profile.inputs {
        let uuid = parse_uuid(&input.device_id);
        if uuid.is_none() || always.contains(&uuid) || here.contains(&uuid) {
            continue;
        }
        if !found.iter().any(|f| parse_uuid(f) == uuid) {
            found.push(input.device_id.clone());
        }
    }
    found
}

/// A plugged stick for the tester's facts; `driver_name` is its driver's own name, before a
/// twin's number (`DeviceList::driver_name`), else its shown name.
fn stick_of(info: &crate::runtime::devices::DeviceInfo, driver_name: Option<String>) -> Stick {
    Stick {
        name: info.name.clone(),
        windows_name: driver_name.unwrap_or_else(|| info.name.clone()),
        vendor_id: i64::from(info.vendor_id),
        product_id: i64::from(info.product_id),
        guid: info.guid.clone(),
        uuid: info.guid.to_lowercase(),
    }
}

impl Sources for ProgramSources {
    fn hidhide_managed(&self) -> Result<bool, String> {
        self.saved.hidhide_managed()
    }

    fn driver_state(&self) -> Result<Option<HidhideRead>, String> {
        Ok(self.watch_driver.read_state().map(read_of))
    }

    fn watch_state(&self) -> Option<HidhideRead> {
        self.watch.get()?.last_state().map(read_of)
    }

    fn saved_cloak(&self) -> Result<Option<bool>, String> {
        self.saved.saved_cloak()
    }

    fn saved_block_list(&self) -> Result<Option<bool>, String> {
        self.saved.saved_block_list()
    }

    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        self.saved.saved_hidden()
    }

    fn game_paths(&self) -> Result<Vec<String>, String> {
        self.saved.games()
    }

    fn hid_rows(&self) -> Result<Vec<HidRow>, String> {
        Ok(self
            .watch_driver
            .hid_rows()
            .into_iter()
            .map(|row| HidRow {
                instance_ids: row.instance_ids,
                instance_id: Some(row.instance_id),
            })
            .collect())
    }

    /// `hidhide_watch._stick_rows(dev, rows)`: the watch's own rule (the twins rule included).
    fn stick_rows(&self, stick: &Stick, rows: &[HidRow]) -> Result<Vec<HidRow>, String> {
        let Some(watch) = self.watch.get() else {
            return Ok(Vec::new());
        };
        let uuid = parse_uuid(&stick.uuid).ok_or("not an id")?;
        let ids: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                if row.instance_ids.is_empty() {
                    row.instance_id.clone().into_iter().collect()
                } else {
                    row.instance_ids.clone()
                }
            })
            .collect();
        let found = WatchStick {
            uuid,
            name: stick.name.clone(),
            vid_pid: Some((stick.vendor_id, stick.product_id)),
        };
        Ok(watch
            .stick_row_indices(&found, &ids)
            .into_iter()
            .filter_map(|i| rows.get(i).cloned())
            .collect())
    }

    fn physical_devices(&self) -> Result<Vec<Option<Stick>>, String> {
        Ok(self
            .devices
            .physical_devices()
            .iter()
            .map(|d| Some(stick_of(d, self.devices.driver_name(&d.guid))))
            .collect())
    }

    fn vjoy_devices(&self) -> Result<Vec<Option<Vjoy>>, String> {
        Ok(self
            .devices
            .vjoy_devices()
            .into_iter()
            .map(|d| {
                Some(Vjoy {
                    id: i64::from(d.vjoy_id),
                    guid: d.guid,
                })
            })
            .collect())
    }

    fn device_name(&self, uuid: &str) -> Result<String, String> {
        self.engine
            .upgrade()
            .map(|e| e.device_shown_name(uuid))
            .ok_or_else(|| "the program is ending".to_owned())
    }

    fn target_texts(&self, uuid: &str) -> Result<Vec<String>, String> {
        Ok(self.targets.targets(uuid).into_values().collect())
    }

    fn unplugged_profile_sticks(&self) -> Vec<String> {
        let Some(profile) = self.engine.upgrade().and_then(|e| e.open_profile()) else {
            return Vec::new();
        };
        let here: Vec<_> = self
            .devices
            .physical_devices()
            .iter()
            .chain(&self.devices.vjoy_devices())
            .map(|d| parse_uuid(&d.guid))
            .collect();
        unplugged_sticks(&profile, &here)
    }

    fn plugged_xbox_pads(&self) -> Result<Vec<i64>, String> {
        Ok(self
            .engine
            .upgrade()
            .map(|e| e.output_module().plugged_xbox_pads())
            .unwrap_or_default()
            .into_iter()
            .map(i64::from)
            .collect())
    }

    fn xbox_module_pads(&self) -> Vec<i64> {
        crate::xbox_wiring::xbox_module_pads(&self.modules)
    }

    /// `output.xbox_slot(pad)`: the XInput slot ViGEm gave the pad (the output module asks the
    /// Xbox bus; none for a pad that is not plugged in).
    fn xbox_slot(&self, pad: i64) -> Result<Option<i64>, String> {
        let Ok(pad) = u32::try_from(pad) else {
            return Ok(None);
        };
        Ok(self
            .engine
            .upgrade()
            .and_then(|e| e.output_module().xbox_slot(pad))
            .map(i64::from))
    }
}

/// Builds the program's HidHide driver, watch and Input Tester link. The watch is not started
/// ([`HidHideWatch::install`] and `start` follow the program's order).
pub(crate) fn build(inputs: TesterInputs<'_>) -> TesterWiring {
    let (driver, watch_driver, processes): (
        Arc<dyn HidHide>,
        Arc<dyn WatchDriver>,
        Arc<dyn ProcessSource + Send + Sync>,
    ) = if inputs.test_mode {
        let fake = Arc::new(FakeHidHide::default());
        (
            Arc::clone(&fake) as _,
            fake as _,
            Arc::new(crate::tool_hosts::NoProcesses),
        )
    } else {
        let real = Arc::new(hidhide::real());
        (Arc::clone(&real) as _, real as _, Arc::new(WinProcesses))
    };
    let link_cell: Arc<OnceLock<TesterLink>> = Arc::default();
    let watch_cell: Arc<OnceLock<HidHideWatch>> = Arc::default();
    let watch_hooked = Arc::new(AtomicBool::new(false));
    let link_hooked = Arc::new(AtomicBool::new(false));
    let saved = || ProgramSaved {
        config: Arc::clone(&inputs.config),
        driver: Arc::clone(&driver),
    };
    let watch = HidHideWatch::new(
        Arc::clone(&watch_driver),
        Arc::new(trace::global().clone()),
        Arc::new(saved()),
        Arc::new(ProgramAround {
            link: Arc::clone(&link_cell),
            devices: Arc::clone(&inputs.devices),
            processes: Arc::clone(&processes),
            hooked: Arc::clone(&watch_hooked),
            hid_reader: (!inputs.test_mode).then_some(tester_probe::directinput_instance_path),
        }),
        Arc::clone(&inputs.clock),
    );
    let _ = watch_cell.set(watch.clone());
    let sources = ProgramSources {
        engine: Arc::downgrade(inputs.engine),
        devices: Arc::clone(&inputs.devices),
        saved: saved(),
        watch_driver,
        watch: Arc::clone(&watch_cell),
        targets: ProgramTraceTargets::new(
            Arc::clone(&inputs.devices),
            inputs.engine,
            gremlin_core::trace::global().clone(),
        ),
        modules: inputs.modules.to_path_buf(),
    };
    let fingerprint = saved();
    let traced = Arc::clone(&watch_cell);
    let hook = Arc::clone(&link_hooked);
    let ports = HostPorts {
        // The saved HidHide setup as text; "" when it can't be read.
        setup_fingerprint: Box::new(move || {
            let read = (
                fingerprint.hidhide_managed(),
                fingerprint.saved_cloak(),
                fingerprint.saved_block_list(),
                fingerprint.saved_hidden(),
                fingerprint.games(),
            );
            match read {
                (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e)) => format!("{a:?}|{b:?}|{c:?}|{d:?}|{e:?}"),
                _ => String::new(),
            }
        }),
        device_change: Box::new(move |on| {
            hook.store(on, Ordering::SeqCst);
            Ok(())
        }),
        result_traced: Box::new(move |result| {
            if let Some(watch) = traced.get() {
                watch.tester_result(result);
            }
        }),
    };
    let clock = Arc::clone(&inputs.clock);
    let link = tester_link(
        AppHost::new(
            inputs.program_dir,
            inputs.user_folder,
            inputs.data_folder,
            Arc::clone(&clock),
            ports,
        ),
        Arc::new(sources),
        clock,
        inputs.test_mode,
    );
    link.set_pass_on(inputs.tester_args);
    let _ = link_cell.set(link.clone());
    // One listener on the device-change notice for each of them, switched by what hooked it.
    {
        let engine = inputs.engine;
        let (watching, linking) = (watch_hooked, link_hooked);
        let (watch_for, link_for) = (watch.clone(), link.clone());
        engine.follow_device_changes(Arc::new(move || {
            if watching.load(Ordering::SeqCst) {
                watch_for.device_changed();
            }
            if linking.load(Ordering::SeqCst) {
                link_for.device_changed();
            }
        }));
    }
    TesterWiring {
        link,
        watch,
        driver,
        processes,
    }
}

#[cfg(test)]
pub(crate) mod tests;
