// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's Windows side for Screen Saver Mode: what Windows reports ([`FakeWindows`], set
//! by `test.set_windows`) and what the window's scans find ([`FakeScans`], set by
//! `test.set_scans`). Neither reaches Windows: no HID read, no `powercfg`, no elevated process,
//! no screen saver, no display off. The window's Refresh buttons run on [`FakeScans`] whenever
//! the mode is on the fakes ([`super::Ssm::fakes`]), which is every test-mode run and every
//! cargo test.

use std::sync::{Arc, Mutex};

use gremlin_core::control::{CallError, Code};
use gremlin_core::screen_saver::{InputDevice, WindowsApi};
use gremlin_core::sync::lock;
use gremlin_os_win::hid_report_scan::PresentDevice;
use gremlin_os_win::power_requests::ProgramRequest;
use serde_json::{json, Map, Value};

/// What `test.set_windows` sets: a PC with no screen saver, Windows waits of "never", no idle
/// time and no program in front, until a test says otherwise.
#[derive(Clone, Default)]
struct Readings {
    screen_saver_path: String,
    screen_saver_wait_s: i64,
    display_off_wait_s: i64,
    windows_idle_s: f64,
    display_required: bool,
    screen_saver_running: bool,
    fullscreen_busy: bool,
    locked: bool,
    foreground_program: String,
}

impl Readings {
    fn json(&self) -> Value {
        json!({
            "screen_saver_path": self.screen_saver_path,
            "screen_saver_wait_s": self.screen_saver_wait_s,
            "display_off_wait_s": self.display_off_wait_s,
            "windows_idle_s": self.windows_idle_s,
            "display_required": self.display_required,
            "screen_saver_running": self.screen_saver_running,
            "fullscreen_busy": self.fullscreen_busy,
            "locked": self.locked,
            "foreground_program": self.foreground_program,
        })
    }
}

/// Windows as the test says (see [`Readings`]); starting a screen saver and turning displays
/// off do nothing.
#[derive(Default)]
pub(crate) struct FakeWindows {
    readings: Mutex<Readings>,
    /// The keyboards and mice `test.plug_keyboard` plugged (the Wake PC tab's list).
    keyboards: Mutex<Vec<InputDevice>>,
}

fn text_arg(args: &Map<String, Value>, key: &str, into: &mut String) -> Result<(), CallError> {
    match args.get(key) {
        None => Ok(()),
        Some(Value::String(s)) => {
            s.clone_into(into);
            Ok(())
        }
        Some(_) => Err(CallError::new(format!("'{key}' is text."), Code::BadArgs)),
    }
}

fn flag_arg(args: &Map<String, Value>, key: &str, into: &mut bool) -> Result<(), CallError> {
    match args.get(key) {
        None => Ok(()),
        Some(Value::Bool(b)) => {
            *into = *b;
            Ok(())
        }
        Some(_) => Err(CallError::new(
            format!("'{key}' is true or false."),
            Code::BadArgs,
        )),
    }
}

fn number_arg(args: &Map<String, Value>, key: &str) -> Result<Option<f64>, CallError> {
    match args.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 0.0)
            .map(Some)
            .ok_or_else(|| {
                CallError::new(format!("'{key}' is a number, 0 or more."), Code::BadArgs)
            }),
    }
}

impl FakeWindows {
    /// `test.set_windows`: the named readings change, the others stay; answers all of them.
    pub(crate) fn set(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        const KEYS: [&str; 9] = [
            "screen_saver_path",
            "screen_saver_wait_s",
            "display_off_wait_s",
            "windows_idle_s",
            "display_required",
            "screen_saver_running",
            "fullscreen_busy",
            "locked",
            "foreground_program",
        ];
        if let Some(bad) = args.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(CallError::new(
                format!("No reading '{bad}'; use {}.", KEYS.join(", ")),
                Code::BadArgs,
            ));
        }
        let mut next = lock(&self.readings).clone();
        text_arg(args, "screen_saver_path", &mut next.screen_saver_path)?;
        text_arg(args, "foreground_program", &mut next.foreground_program)?;
        flag_arg(args, "display_required", &mut next.display_required)?;
        flag_arg(args, "screen_saver_running", &mut next.screen_saver_running)?;
        flag_arg(args, "fullscreen_busy", &mut next.fullscreen_busy)?;
        flag_arg(args, "locked", &mut next.locked)?;
        if let Some(n) = number_arg(args, "screen_saver_wait_s")? {
            next.screen_saver_wait_s = n as i64;
        }
        if let Some(n) = number_arg(args, "display_off_wait_s")? {
            next.display_off_wait_s = n as i64;
        }
        if let Some(n) = number_arg(args, "windows_idle_s")? {
            next.windows_idle_s = n;
        }
        let answer = next.json();
        *lock(&self.readings) = next;
        Ok(answer)
    }

    /// `test.plug_keyboard`: a keyboard, a mouse or both on the Wake PC tab's list; answers the
    /// device. `kinds` is "keyboard", "mouse" or both, separated by commas.
    pub(crate) fn plug_keyboard(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let name = match args.get("name") {
            Some(Value::String(s)) if !s.is_empty() => s.clone(),
            _ => return Err(CallError::new("'name' is text.".to_owned(), Code::BadArgs)),
        };
        let mut kinds: Vec<String> = Vec::new();
        let text = match args.get("kinds") {
            None => "keyboard",
            Some(Value::String(s)) => s.as_str(),
            Some(_) => {
                return Err(CallError::new("'kinds' is text.".to_owned(), Code::BadArgs));
            }
        };
        for word in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
            if word != "keyboard" && word != "mouse" {
                return Err(CallError::new(
                    format!("'kinds' is keyboard, mouse or both, not '{word}'."),
                    Code::BadArgs,
                ));
            }
            if !kinds.iter().any(|k| k == word) {
                kinds.push(word.to_owned());
            }
        }
        if kinds.is_empty() {
            return Err(CallError::new(
                "'kinds' is keyboard, mouse or both.".to_owned(),
                Code::BadArgs,
            ));
        }
        kinds.sort();
        let mut devices = lock(&self.keyboards);
        let device = InputDevice {
            physical_id: format!("FAKE\\INPUT_{}", devices.len() + 1),
            name,
            kinds,
        };
        let answer = json!({
            "physical_id": device.physical_id,
            "name": device.name,
            "kinds": device.kinds,
        });
        devices.push(device);
        Ok(answer)
    }

    fn read(&self) -> Readings {
        lock(&self.readings).clone()
    }
}

impl WindowsApi for FakeWindows {
    fn screen_saver_path(&self) -> Result<String, String> {
        Ok(self.read().screen_saver_path)
    }
    fn screen_saver_wait_s(&self) -> Result<i64, String> {
        Ok(self.read().screen_saver_wait_s)
    }
    fn display_off_wait_s(&self) -> Result<i64, String> {
        Ok(self.read().display_off_wait_s)
    }
    fn windows_idle_s(&self) -> f64 {
        self.read().windows_idle_s
    }
    fn display_required(&self) -> bool {
        self.read().display_required
    }
    fn screen_saver_running(&self) -> bool {
        self.read().screen_saver_running
    }
    fn foreground_is_own(&self) -> bool {
        false
    }
    fn fullscreen_busy(&self) -> bool {
        self.read().fullscreen_busy
    }
    fn locked(&self) -> bool {
        self.read().locked
    }
    fn start_screen_saver(&self, _path: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn power_off_displays(&self) -> Result<(), String> {
        Ok(())
    }
    fn foreground_program(&self) -> String {
        self.read().foreground_program
    }
    fn input_devices(&self) -> Vec<InputDevice> {
        lock(&self.keyboards).clone()
    }
    fn device_name(&self, _handle: u64) -> String {
        String::new()
    }
    fn device_physical_id(&self, _handle: u64) -> String {
        String::new()
    }
}

/// What `test.set_scans` sets.
#[derive(Clone, Default)]
struct ScanState {
    /// Refresh Devices: (name, instance id, reports per second).
    devices: Vec<(String, String, f64)>,
    /// Refresh Programs / System: Windows' power requests.
    requests: Vec<ProgramRequest>,
    /// Whether Windows lets a program be ignored (`false`: "refused").
    set_ignored_accepted: bool,
}

/// The window's scans in test mode: the rows a test set, no Windows read, no elevation.
#[derive(Default)]
pub(crate) struct FakeScans {
    state: Mutex<ScanState>,
}

fn device_rows(value: &Value) -> Result<Vec<(String, String, f64)>, CallError> {
    let bad = || {
        CallError::new(
            "'devices' is a list of {name, rate, virtual}.".to_owned(),
            Code::BadArgs,
        )
    };
    let list = value.as_array().ok_or_else(bad)?;
    list.iter()
        .enumerate()
        .map(|(i, row)| {
            let row = row.as_object().ok_or_else(bad)?;
            let name = row.get("name").and_then(Value::as_str).ok_or_else(bad)?;
            let rate = row.get("rate").and_then(Value::as_f64).unwrap_or(0.0);
            let id = row
                .get("id")
                .and_then(Value::as_str)
                .map_or_else(|| format!("FAKE\\HID_{}", i + 1), str::to_owned);
            Ok((name.to_owned(), id, rate))
        })
        .collect()
}

fn request_rows(value: &Value) -> Result<Vec<ProgramRequest>, CallError> {
    let bad = || {
        CallError::new(
            "'requests' is a list of {name, kind, display, system, detail, ignored, path}."
                .to_owned(),
            Code::BadArgs,
        )
    };
    let list = value.as_array().ok_or_else(bad)?;
    list.iter()
        .map(|row| {
            let row = row.as_object().ok_or_else(bad)?;
            let text = |k: &str| {
                row.get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let flag = |k: &str| row.get(k).and_then(Value::as_bool).unwrap_or(false);
            let name = row.get("name").and_then(Value::as_str).ok_or_else(bad)?;
            let mut request = ProgramRequest::new(name, &text("path"), &text("kind"));
            request.detail = text("detail");
            request.ignored = flag("ignored");
            for (key, kind) in [("display", "Display"), ("system", "System")] {
                if flag(key) {
                    request.kinds.push(kind.to_owned());
                }
            }
            request.also_awake = flag("display") && flag("system");
            Ok(request)
        })
        .collect()
}

/// The Devices tab's saved rows `test.set_scans` `remembered` gives, as the window stores them
/// (`DeviceRow::to_json`); `[{id, mode, name?}]`, `mode` automatic or manual.
pub(crate) fn remembered_rows(value: &Value) -> Result<Vec<Value>, CallError> {
    let bad = || {
        CallError::new(
            "'remembered' is a list of {id, mode, name?}; mode is automatic or manual.".to_owned(),
            Code::BadArgs,
        )
    };
    let list = value.as_array().ok_or_else(bad)?;
    list.iter()
        .map(|row| {
            let row = row.as_object().ok_or_else(bad)?;
            let id = row.get("id").and_then(Value::as_str).ok_or_else(bad)?;
            let mode = match row.get("mode").and_then(Value::as_str) {
                Some(m @ ("automatic" | "manual")) => m,
                _ => return Err(bad()),
            };
            let name = row.get("name").and_then(Value::as_str).unwrap_or(id);
            Ok(json!({
                "key": gremlin_ui::screen_saver_window::device_key(name, id),
                "name": name,
                "instance_ids": [id],
                "rate": 0.0,
                "choice": mode,
                "virtual": false,
                "last_seen": "",
            }))
        })
        .collect()
}

impl FakeScans {
    /// `test.set_scans`: the named parts change, the others stay; answers the counts.
    pub(crate) fn set(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        const KEYS: [&str; 5] = ["devices", "requests", "set_ignored", "helper", "remembered"];
        if let Some(bad) = args.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(CallError::new(
                format!("No scan '{bad}'; use {}.", KEYS.join(", ")),
                Code::BadArgs,
            ));
        }
        let mut next = lock(&self.state).clone();
        if let Some(v) = args.get("devices") {
            next.devices = device_rows(v)?;
        }
        if let Some(v) = args.get("requests") {
            next.requests = request_rows(v)?;
        }
        if let Some(v) = args.get("set_ignored") {
            next.set_ignored_accepted = match v.as_str() {
                Some("accepted") => true,
                Some("refused") => false,
                _ => {
                    return Err(CallError::new(
                        "'set_ignored' is accepted or refused.".to_owned(),
                        Code::BadArgs,
                    ))
                }
            };
        }
        if let Some(v) = args.get("helper") {
            // Test mode never starts the Device Helper: the one answer there is.
            if v.as_str() != Some("refused") {
                return Err(CallError::new(
                    "'helper' is refused: test mode never starts the Device Helper.".to_owned(),
                    Code::BadArgs,
                ));
            }
        }
        if let Some(v) = args.get("remembered") {
            remembered_rows(v)?;
        }
        let answer = json!({
            "devices": next.devices.len(),
            "requests": next.requests.len(),
            "set_ignored": if next.set_ignored_accepted { "accepted" } else { "refused" },
        });
        *lock(&self.state) = next;
        Ok(answer)
    }

    /// Refresh Devices' rows.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window scans")
    )]
    pub(crate) fn devices(&self) -> Vec<(String, String, f64)> {
        lock(&self.state).devices.clone()
    }

    /// The devices "connected now" for the helper's power-off (the scan's rows).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window scans")
    )]
    pub(crate) fn present(&self) -> Vec<PresentDevice> {
        lock(&self.state)
            .devices
            .iter()
            .map(|(name, id, _)| PresentDevice {
                instance_id: id.clone(),
                path: String::new(),
                description: name.clone(),
            })
            .collect()
    }

    /// Windows' power requests.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window scans")
    )]
    pub(crate) fn requests(&self) -> Vec<ProgramRequest> {
        lock(&self.state).requests.clone()
    }

    /// Whether Windows lets a program be ignored.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window scans")
    )]
    pub(crate) fn set_ignored_accepted(&self) -> bool {
        lock(&self.state).set_ignored_accepted
    }
}

/// The two fakes of one mode.
#[derive(Clone)]
pub(crate) struct Fakes {
    pub(crate) windows: Arc<FakeWindows>,
    pub(crate) scans: Arc<FakeScans>,
}

impl Fakes {
    pub(crate) fn new() -> Self {
        Self {
            windows: Arc::new(FakeWindows::default()),
            scans: Arc::new(FakeScans::default()),
        }
    }
}
