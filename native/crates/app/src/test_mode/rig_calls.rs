// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's clock and state calls (control API batch 1, test mode only, 13 S32):
//! `test.clock.set` (13 S58) and `test.snapshot` / `test.restore` (13 S59), with the
//! engine's own snapshot hooks.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{self, Clock};
use gremlin_core::config::{Entry, Key};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use gremlin_core::data_folder::DataFolders;
use serde_json::{json, Map, Value};

use super::snapshots::{is_marked_test_home, valid_name, SnapshotOwner, Taken};
use super::{device_name, guid_text, stick_seed, Engine, RUN_WAIT};

impl Engine {
    /// `test.clock.set {iso | epoch_ms | real}` (13 S58): the wall clock of the program
    /// (saved dates, History) and of the engine reads that time from now on; monotonic time,
    /// sleeps and timers never move (`test.step_clock` moves those).
    fn clock_set(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let Some(fakes) = &self.fakes else {
            return Err(CallError::new(
                "test.clock.set: test mode only.",
                Code::Failed,
            ));
        };
        let iso = args.get("iso").and_then(Value::as_str);
        let epoch_ms = args.get("epoch_ms").and_then(Value::as_i64);
        let real = args.get("real").and_then(Value::as_bool) == Some(true);
        if usize::from(iso.is_some()) + usize::from(epoch_ms.is_some()) + usize::from(real) != 1 {
            return Err(CallError::new(
                "test.clock.set takes iso, epoch_ms or real: true.",
                Code::BadArgs,
            ));
        }
        let clocks: Vec<&dyn Clock> = std::iter::once(&fakes.clock as &dyn Clock)
            .chain(fakes.program_clock.as_deref())
            .collect();
        if real {
            for c in &clocks {
                if let Some(shift) = c.wall_shift() {
                    shift.clear();
                }
            }
        } else {
            let at = match (iso, epoch_ms) {
                (Some(text), _) => parse_iso(text).ok_or_else(|| {
                    CallError::new(
                        format!(
                            "'{text}' isn't a time like 2026-03-07T04:05:59Z (a zone is needed)."
                        ),
                        Code::BadArgs,
                    )
                })?,
                (None, ms) => from_epoch_ms(ms.unwrap_or_default()).ok_or_else(|| {
                    CallError::new(
                        format!("epoch_ms must be within years 1 to 9999 (got {ms:?})."),
                        Code::BadArgs,
                    )
                })?,
            };
            for c in &clocks {
                clock::set_wall(*c, at);
            }
        }
        // What saved dates read: the program clock where it can be set, else the engine's.
        let now = clocks
            .iter()
            .rev()
            .find(|c| c.wall_shift().is_some())
            .map_or_else(|| fakes.clock.now(), |c| c.now());
        Ok(json!({
            "now": iso_utc(now),
            "epoch_ms": epoch_ms_of(now),
            "elapsed_ms": fakes.clock.elapsed().as_millis(),
        }))
    }

    /// `test.snapshot {name}` (13 S59).
    fn snapshot_call(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let name = args.get("name").and_then(Value::as_str).unwrap_or_default();
        check_name(name)?;
        self.refuse_unmarked_home()?;
        let (files, bytes) = self
            .snapshots
            .snapshot(name)
            .map_err(|e| CallError::new(e, Code::Failed))?;
        Ok(json!({"snapshot": name, "files": files, "bytes": bytes}))
    }

    /// `test.restore {name}` (13 S59).
    fn restore_call(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let name = args.get("name").and_then(Value::as_str).unwrap_or_default();
        check_name(name)?;
        self.refuse_unmarked_home()?;
        let restored = self.snapshots.restore(name).map_err(|e| {
            let code = if e.starts_with("No snapshot") {
                Code::NotFound
            } else {
                Code::Failed
            };
            CallError::new(e, code)
        })?;
        Ok(json!({
            "restored": name,
            "files": restored.files,
            "windows_closed": restored.closed,
            "put_back": restored.put_back,
            "not_put_back": restored.unhooked,
        }))
    }

    /// `test.paths` (13 S137): the folders this copy uses, all inside the test home, and the
    /// chosen folders the fence refused with the folder used instead.
    fn paths_call(&self, _args: &Map<String, Value>) -> Result<Value, CallError> {
        let home = self
            .user_folder
            .parent()
            .unwrap_or(&self.user_folder)
            .to_path_buf();
        let folders = DataFolders::new(home.clone(), Some(self.sources.config_shared()))
            .with_test_home(home.clone());
        let text = |path: PathBuf| path.display().to_string();
        // The fence records a refused folder when it is looked up, so the folders are read first
        // and the fallbacks after them.
        let mut answer = json!({
            "home": text(home.clone()),
            "marker": is_marked_test_home(&self.user_folder),
            "data": folders.data_folder(),
            "logs": text(folders.logs_dir()),
            "profiles": text(folders.profiles_dir()),
            "modules": text(folders.modules_dir()),
            "scripts": text(folders.scripts_dir()),
            "export": text(folders.export_dir()),
            "history": text(folders.history_dir()),
            "plugins": text(folders.plugins_dir()),
            "library": text(folders.library_dir()),
            "actionLibrary": text(folders.action_library_dir()),
            "updates": text(folders.updates_dir()),
        });
        let fallbacks: Vec<Value> = folders
            .fallbacks()
            .into_iter()
            .map(|(chosen, used)| json!({"chosen": chosen, "used": used}))
            .collect();
        answer["fallbacks"] = Value::Array(fallbacks);
        Ok(answer)
    }

    /// Snapshots work only in a home the test harness marked, never any other folder.
    fn refuse_unmarked_home(&self) -> Result<(), CallError> {
        if !is_marked_test_home(&self.user_folder) {
            return Err(CallError::new(
                "Snapshots work only in a test home: a temporary USERPROFILE that the test \
                 harness marked with gremlin-test-home.marker, never your own Gremlin Platforms \
                 folder.",
                Code::Refused,
            ));
        }
        Ok(())
    }
}

fn check_name(name: &str) -> Result<(), CallError> {
    if valid_name(name) {
        Ok(())
    } else {
        Err(CallError::new(
            "A snapshot name is 1-40 of a-z, 0-9, _ and -.",
            Code::BadArgs,
        ))
    }
}

/// The calls (only over the fakes: `register_calls` returns before them otherwise).
pub(super) fn register(api: &ControlApi, engine: &Arc<Engine>) {
    type Handler = fn(&Engine, &Map<String, Value>) -> Result<Value, CallError>;
    let add = |name: &str, spec: CallSpec, handler: Handler| {
        let engine = Arc::clone(engine);
        api.register(name, spec, Arc::new(move |args| handler(&engine, args)));
    };
    add(
        "test.clock.set",
        CallSpec::new(
            "Test mode: the wall clock (saved dates, History) reads this time from now on \
             {iso | epoch_ms | real}; timers don't move (test.step_clock moves them).",
        )
        .arg(
            "iso",
            Arg::new(ArgType::Str).help("A time with its zone, e.g. 2026-03-07T04:05:59Z."),
        )
        .arg(
            "epoch_ms",
            Arg::new(ArgType::Int).help("Milliseconds since 1970-01-01 UTC."),
        )
        .arg(
            "real",
            Arg::new(ArgType::Bool).help("true: back to the real time."),
        ),
        Engine::clock_set,
    );
    add(
        "test.paths",
        CallSpec::new(
            "Test mode: the folders in use, all inside the test home, and the chosen folders \
             outside it that were not used.",
        )
        .reads(),
        Engine::paths_call,
    );
    add(
        "test.recycle_bin",
        CallSpec::new(
            "Test mode: what the test's Recycle Bin was given, in order, and where each is now \
             (in the test home's Recycle Bin folder); the real Recycle Bin is never used.",
        )
        .reads(),
        |_, _| Ok(super::fake_bin::answer()),
    );
    let name = || {
        Arg::new(ArgType::Str)
            .required()
            .help("1-40 of a-z, 0-9, _ and -.")
    };
    add(
        "test.snapshot",
        CallSpec::new(
            "Test mode: keeps the test home's program state {name} (settings flushed first).",
        )
        .timeout(LONG_TIMEOUT)
        .arg("name", name()),
        Engine::snapshot_call,
    );
    add(
        "test.restore",
        CallSpec::new(
            "Test mode: puts a snapshot back {name}: windows closed and the profile stopped first.",
        )
        .timeout(LONG_TIMEOUT)
        .arg("name", name()),
        Engine::restore_call,
    );
}

// ---- The engine's own snapshot hooks ----------------------------------------------------

/// Settings, the Run, fake devices and fake outputs (13 S59).
pub(super) fn add_engine_hooks(engine: &Arc<Engine>) {
    let me = Arc::downgrade(engine);
    let hooks: [Arc<dyn SnapshotOwner>; 4] = [
        Arc::new(SettingsHook(me.clone())),
        Arc::new(RunHook(me.clone())),
        Arc::new(DevicesHook(me.clone())),
        Arc::new(OutputsHook(me)),
    ];
    for hook in hooks {
        if let Err(error) = engine.snapshots.add_hook(hook) {
            log::error!(target: "system", "Test mode: {error}");
        }
    }
}

impl Engine {
    /// Adds a program-side snapshot hook (the main window's owners: `shell::snapshot_hooks`).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the main window's hooks (feature qt)")
    )]
    pub(crate) fn add_snapshot_hook(&self, hook: Arc<dyn SnapshotOwner>) -> Result<(), String> {
        self.snapshots.add_hook(hook)
    }
}

fn engine_of(me: &Weak<Engine>) -> Result<Arc<Engine>, String> {
    me.upgrade()
        .ok_or_else(|| "the program is closing".to_owned())
}

fn wrong_blob() -> String {
    "the snapshot's state is not this owner's".to_owned()
}

/// Settings: written to `configuration.json` before the files are kept (the flush), the held
/// values put back after.
struct SettingsHook(Weak<Engine>);

impl SnapshotOwner for SettingsHook {
    fn owner(&self) -> &'static str {
        "settings"
    }

    fn take(&self) -> Result<Taken, String> {
        let engine = engine_of(&self.0)?;
        let config = engine.sources.config();
        config.flush();
        Ok(Box::new(config.snapshot()))
    }

    fn before_restore(&self) -> Result<Vec<String>, String> {
        // A save still waiting would write over the restored file.
        engine_of(&self.0)?.sources.config().flush();
        Ok(Vec::new())
    }

    fn put_back(&self, taken: &Taken) -> Result<(), String> {
        let entries = taken
            .downcast_ref::<Vec<(Key, Entry)>>()
            .ok_or_else(wrong_blob)?;
        engine_of(&self.0)?
            .sources
            .config()
            .restore(entries.clone());
        Ok(())
    }
}

/// The Run: stopped before a restore; the engine's own open profile (the headless test
/// mode's) opened again after it.
struct RunHook(Weak<Engine>);

impl SnapshotOwner for RunHook {
    fn owner(&self) -> &'static str {
        "run"
    }

    fn take(&self) -> Result<Taken, String> {
        let engine = engine_of(&self.0)?;
        let path = gremlin_core::sync::lock(&engine.state).path.clone();
        Ok(Box::new(path))
    }

    fn before_restore(&self) -> Result<Vec<String>, String> {
        engine_of(&self.0)?
            .on_input(Engine::stop_here, RUN_WAIT)
            .map_err(|e| e.text)?;
        Ok(Vec::new())
    }

    fn put_back(&self, taken: &Taken) -> Result<(), String> {
        let path = taken
            .downcast_ref::<String>()
            .ok_or_else(wrong_blob)?
            .clone();
        if path.is_empty() || !Path::new(&path).is_file() {
            return Ok(());
        }
        engine_of(&self.0)?
            .on_input(move |engine| engine.open_here(&path).map(|_| ()), RUN_WAIT)
            .map_err(|e| e.text)?
    }
}

/// One fake stick, to plug in again.
#[derive(Clone)]
struct Stick {
    id: String,
    name: String,
    seed: u32,
    axes: u32,
    buttons: u32,
    hats: u32,
}

/// Fake devices: the fake sticks plugged when the snapshot was taken (vJoy's own devices
/// are not sticks and stay).
struct DevicesHook(Weak<Engine>);

impl DevicesHook {
    fn sticks(engine: &Engine) -> Vec<Stick> {
        let Some(fakes) = &engine.fakes else {
            return Vec::new();
        };
        use gremlin_drivers::source::JoystickSource as _;
        fakes
            .source
            .devices()
            .iter()
            .filter_map(|d| {
                let id = guid_text(&d.device_guid);
                Some(Stick {
                    seed: stick_seed(&id)?,
                    name: device_name(d),
                    axes: d.axis_count,
                    buttons: d.button_count,
                    hats: d.hat_count,
                    id,
                })
            })
            .collect()
    }
}

impl SnapshotOwner for DevicesHook {
    fn owner(&self) -> &'static str {
        "devices"
    }

    fn take(&self) -> Result<Taken, String> {
        Ok(Box::new(Self::sticks(&*engine_of(&self.0)?)))
    }

    fn put_back(&self, taken: &Taken) -> Result<(), String> {
        let wanted = taken.downcast_ref::<Vec<Stick>>().ok_or_else(wrong_blob)?;
        let engine = engine_of(&self.0)?;
        let Some(fakes) = &engine.fakes else {
            return Ok(());
        };
        let now = Self::sticks(&engine);
        for stick in now.iter().filter(|s| !wanted.iter().any(|w| w.id == s.id)) {
            let guid = engine.find_device(&stick.id).map_err(|e| e.text)?;
            fakes.source.unplug(guid);
            engine.wait_listed(guid, false);
        }
        for stick in wanted.iter().filter(|w| !now.iter().any(|s| s.id == w.id)) {
            let guid = fakes.source.plug(
                &stick.name,
                stick.seed,
                stick.axes,
                stick.buttons,
                stick.hats,
            );
            engine.wait_listed(guid, true);
        }
        Ok(())
    }
}

/// Fake outputs: at rest and forgotten after a restore (as `test.reset`).
struct OutputsHook(Weak<Engine>);

impl SnapshotOwner for OutputsHook {
    fn owner(&self) -> &'static str {
        "outputs"
    }

    fn take(&self) -> Result<Taken, String> {
        Ok(Box::new(()))
    }

    fn put_back(&self, _taken: &Taken) -> Result<(), String> {
        engine_of(&self.0)?.reset();
        Ok(())
    }
}

// ---- Times ------------------------------------------------------------------------------

/// The latest time `test.clock.set` takes: 9999-12-31T23:59:59.999Z, in milliseconds (the
/// earliest is its negative, year 1). Anything beyond is refused, never an overflow.
const MAX_EPOCH_MS: i64 = 253_402_300_799_999;

/// None when `ms` is outside years 1 to 9999.
fn from_epoch_ms(ms: i64) -> Option<SystemTime> {
    if ms.unsigned_abs() > MAX_EPOCH_MS.unsigned_abs() {
        return None;
    }
    let magnitude = Duration::from_millis(ms.unsigned_abs());
    if ms >= 0 {
        SystemTime::UNIX_EPOCH.checked_add(magnitude)
    } else {
        SystemTime::UNIX_EPOCH.checked_sub(magnitude)
    }
}

fn epoch_ms_of(t: SystemTime) -> i64 {
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(i64::MAX),
    }
}

/// Days from 1970-01-01 for a civil date (proleptic Gregorian); None for a year so large the
/// arithmetic would overflow.
fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    if !(-1_000_000..=1_000_000).contains(&year) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// `YYYY-MM-DDTHH:MM:SS[.fff](Z|+hh:mm|-hh:mm)`; None for anything else (a zone is needed,
/// so a local time is never guessed).
fn parse_iso(text: &str) -> Option<SystemTime> {
    let text = text.trim();
    let (date, rest) = text.split_once(['T', ' '])?;
    let mut d = date.split('-');
    let (year, month, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    if d.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (clock_part, zone_secs) = if let Some(clock_part) = rest.strip_suffix(['Z', 'z']) {
        (clock_part, 0)
    } else {
        let at = rest.rfind(['+', '-'])?;
        let (clock_part, zone) = rest.split_at(at);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let (hh, mm) = zone[1..].split_once(':')?;
        let (hh, mm): (i64, i64) = (hh.parse().ok()?, mm.parse().ok()?);
        if hh > 23 || mm > 59 {
            return None;
        }
        (clock_part, sign * (hh * 3600 + mm * 60))
    };
    let (whole, fraction) = clock_part.split_once('.').unwrap_or((clock_part, ""));
    let mut c = whole.split(':');
    let (hour, minute, second): (i64, i64, i64) = (
        c.next()?.parse().ok()?,
        c.next()?.parse().ok()?,
        c.next()?.parse().ok()?,
    );
    if c.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let millis: i64 = if fraction.is_empty() {
        0
    } else {
        if !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        format!("{fraction:0<3}")[..3].parse().ok()?
    };
    let secs = days_from_civil(year, month, day)?
        .checked_mul(86_400)?
        .checked_add(hour * 3600 + minute * 60 + second - zone_secs)?;
    from_epoch_ms(secs.checked_mul(1000)?.checked_add(millis)?)
}

/// `t` as UTC `YYYY-MM-DDTHH:MM:SSZ`.
fn iso_utc(t: SystemTime) -> String {
    let secs = epoch_ms_of(t).div_euclid(1000);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // civil_from_days (the inverse of days_from_civil).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_with_their_zone_and_print_as_utc() {
        let t = parse_iso("2026-03-07T04:05:59Z").unwrap();
        assert_eq!(iso_utc(t), "2026-03-07T04:05:59Z");
        assert_eq!(epoch_ms_of(t), 1_772_856_359_000);
        let shifted = parse_iso("2026-03-07T06:05:59.5+02:00").unwrap();
        assert_eq!(epoch_ms_of(shifted), 1_772_856_359_500);
        assert_eq!(
            iso_utc(parse_iso("1999-12-31T23:59:59-01:00").unwrap()),
            "2000-01-01T00:59:59Z"
        );
        for bad in [
            "2026-03-07T04:05:59",
            "2026-13-07T04:05:59Z",
            "yesterday",
            "2026-03-07Z",
        ] {
            assert!(parse_iso(bad).is_none(), "{bad}");
        }
    }
}
