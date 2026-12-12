// SPDX-License-Identifier: GPL-3.0-only

//! OSC's Module Setup "Server" section (09 S96, S97, S160, D-09-OSC-FILE, D-09-OSC-OUTPUT,
//! D-09-OSC-DISCOVERY, D-09-OSC-COMPANION; moved from `OscServerModel` in
//! `gremlin/ui/osc_option.py`): checks every setting and target, keeps the state the page
//! shows and the message line.
//!
//! No Qt. OSC's file (read and write, with the "OSC file could not be saved" log and trace
//! lines), the allow-list edits, discovery and the clipboard stay with their owners in Python
//! until stage J (RUST-OSC-FILE); the model reaches them through [`ServerBackend`].

use std::sync::{Arc, Mutex};

use gremlin_core::pytext::{casefold, is_space, strip};
use serde_json::{json, Map, Value};

use crate::py_value::{py_int, py_str, PyInt};

/// Bitfocus Companion's OSC listener on this PC (name, host, port).
pub const COMPANION_TARGET: (&str, &str, i64) = ("Companion", "127.0.0.1", 12321);
pub const COMPANION_HINT: &str =
    "In Companion: Settings \u{203a} OSC \u{203a} turn on OSC Listener.";
pub const NOT_SAVED: &str = "Not written. The OSC file could not be saved.";
const PORT_WHY: &str = "A port is a whole number from 1 to 65535.";
const DELAY_WHY: &str = "The delay is a whole number of milliseconds (0 to 10000).";
const RATE_WHY: &str = "The rate is a whole number of messages a second (1 or more).";

/// One thing the page must be told, in the order it happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Changed,
    Message,
    Found,
    PcAddresses,
    /// Not a signal: the model's own handler for this notice comes next, so the models made
    /// before it hear the notice first (Python ran every model's handler in the order they
    /// were made, the writer's nested among them).
    NoticeStart(Notice),
    /// Not a signal: the model's own handler for this notice is done, so the models made
    /// after it hear the notice.
    NoticeDone(Notice),
}

/// `osc_device_file.SERVER_DEFAULTS`.
pub fn server_default(key: &str) -> Option<Value> {
    Some(match key {
        "enabled" | "autorelease_no_arg" | "output_enabled" | "reply_to_sender"
        | "feedback_enabled" | "resend_run" | "resend_mode" | "resend_profile" | "sync_enabled" => {
            json!(true)
        }
        "host" => json!(""),
        "port" => json!(8001),
        "autorelease_delay_ms" => json!(250),
        "pad_args" | "announce" | "find_devices" => json!(false),
        "sync_address" => json!("/gremlin/sync"),
        "feedback_rate" => json!(50),
        "allow_senders" => json!([]),
        _ => return None,
    })
}

/// `str(text).replace(",", "")` then `int`.
fn number(text: &str) -> Option<PyInt> {
    py_int(&text.replace(',', ""))
}

fn is_label(label: &str) -> bool {
    // `$` also matches before one final newline.
    let body = label.strip_suffix('\n').unwrap_or(label);
    (1..=63).contains(&body.len())
        && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !body.starts_with('-')
        && !body.ends_with('-')
}

/// `ipaddress.ip_address(text)` succeeds (an IPv6 address may end `%scope`).
fn is_ip(text: &str) -> bool {
    if text.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    match text.split_once('%') {
        None => text.parse::<std::net::Ipv6Addr>().is_ok(),
        Some((addr, scope)) => {
            !scope.is_empty() && !scope.contains('%') && addr.parse::<std::net::Ipv6Addr>().is_ok()
        }
    }
}

/// `check_host`: why the host can't be used ("" when it can).
pub fn check_host(text: &str) -> String {
    let host = strip(text);
    if host.is_empty() || is_ip(host) {
        return String::new();
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    let parts: Vec<&str> = name.split('.').collect();
    let all_digits = parts
        .iter()
        .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if name.chars().count() <= 253 && parts.iter().all(|p| is_label(p)) && !all_digits {
        return String::new();
    }
    format!("\"{host}\" is not an IP address or a computer name.")
}

fn check_port(text: &str) -> Result<i64, &'static str> {
    match number(text).and_then(|n| n.small()) {
        Some(p) if (1..=65535).contains(&p) => Ok(p),
        _ => Err(PORT_WHY),
    }
}

fn check_delay(text: &str) -> Result<i64, &'static str> {
    match number(text).and_then(|n| n.small()) {
        Some(d) if (0..=10000).contains(&d) => Ok(d),
        _ => Err(DELAY_WHY),
    }
}

fn check_rate(text: &str) -> Result<PyInt, &'static str> {
    match number(text) {
        Some(r) if r.at_least(1) => Ok(r),
        _ => Err(RATE_WHY),
    }
}

/// `check_target`: `{name, host, port}` checked against the others, or why not.
pub fn check_target(
    name: &str,
    host: &str,
    port: &str,
    targets: &[Map<String, Value>],
    own_id: &str,
) -> Result<(String, String, i64), String> {
    let name = strip(name);
    let host = strip(host);
    if name.is_empty() {
        return Err("Give the target a name.".into());
    }
    for other in targets {
        let other_name = other.get("name").and_then(Value::as_str).unwrap_or("");
        let other_id = other.get("id").and_then(Value::as_str);
        if casefold(other_name) == casefold(name) && other_id != Some(own_id) {
            return Err(format!("There is already a target named \"{name}\"."));
        }
    }
    if host.is_empty() {
        return Err("Type the computer to send to.".into());
    }
    let why = check_host(host);
    if !why.is_empty() {
        return Err(why);
    }
    let port = check_port(port).map_err(str::to_owned)?;
    Ok((name.to_owned(), host.to_owned(), port))
}

/// A device found on the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub host: String,
    pub port: i64,
}

/// The answer of an allow-list edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SenderResult {
    pub ok: bool,
    pub why: String,
    /// The file could not be written (`OSError`); logged and traced by the owner.
    pub error: bool,
}

/// A notice Python's signals sent while a call into Python was running (its nested handlers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// `oscServerSettingsChanged` / `oscDeviceReloaded`: read OSC's file again.
    Reload,
    /// `oscDevicesFound`: read the found list again.
    Found,
}

/// What the page needs from OSC's file, discovery and the PC (Python).
pub trait ServerBackend: Send + Sync {
    /// The notices that came in during the last call (Python ran its handlers inside the
    /// call; the model runs them right after it, before anything else).
    fn take_notices(&self) -> Vec<Notice> {
        Vec::new()
    }
    /// `osc_device_file.read_server()`.
    fn read_server(&self) -> Map<String, Value>;
    /// `osc_device_file.read_targets()`.
    fn read_targets(&self) -> Vec<Map<String, Value>>;
    /// `write_server(settings, "OSC Module Setup")`; true when written. A failed write is
    /// logged and traced by the owner and reads false.
    fn write_server(&self, settings: &Map<String, Value>) -> bool;
    /// `write_targets(targets, "OSC Module Setup")`; the same.
    fn write_targets(&self, targets: &[Map<String, Value>]) -> bool;
    fn new_id(&self) -> String;
    /// `osc_option.add_sender(text)`.
    fn add_sender(&self, text: &str) -> SenderResult;
    /// `osc_option.remove_sender(entry)`: `ok` is whether it was there.
    fn remove_sender(&self, entry: &str) -> SenderResult;
    /// Starts or stops discovery for a changed switch or port; true when the found list
    /// must be read again.
    fn apply_discovery(&self, key: &str, port: &str, announce: bool, find: bool) -> bool;
    /// The devices discovery found (an unreadable list reads empty).
    fn found(&self) -> Vec<Found>;
    fn discovery_available(&self) -> bool;
    /// This PC's addresses an app can send to (never empty).
    fn pc_addresses(&self) -> Vec<String>;
    /// Puts text on the clipboard; false without a GUI application.
    fn copy_text(&self, text: &str) -> bool;
}

static BACKEND: Mutex<Option<Arc<dyn ServerBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn ServerBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn ServerBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `OscServerModel`'s state.
#[derive(Debug, Clone, Default)]
pub struct Server {
    server: Map<String, Value>,
    targets: Vec<Map<String, Value>>,
    found: Vec<Found>,
    pc: Vec<String>,
    message: String,
    failed: bool,
}

fn same(a: Option<&Value>, b: &Value) -> bool {
    match (a, b) {
        (Some(Value::Number(x)), Value::Number(y)) => {
            x == y || (x.as_f64().is_some() && x.as_f64() == y.as_f64())
        }
        (Some(x), y) => x == y,
        (None, _) => false,
    }
}

impl Server {
    /// The constructor: reads the file, discovery and the PC's addresses.
    pub fn new(be: &dyn ServerBackend) -> Server {
        let mut s = Server {
            pc: be.pc_addresses(),
            ..Server::default()
        };
        s.reload(be);
        s.refresh_found(be);
        s
    }

    pub fn message(&self) -> &str {
        &self.message
    }
    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn pc_addresses(&self) -> &[String] {
        &self.pc
    }
    pub fn found(&self) -> &[Found] {
        &self.found
    }
    pub fn targets(&self) -> &[Map<String, Value>] {
        &self.targets
    }

    /// `_get`.
    pub fn get(&self, key: &str) -> Value {
        self.server
            .get(key)
            .cloned()
            .or_else(|| server_default(key))
            .unwrap_or(Value::Null)
    }

    /// Python truthiness of a setting.
    pub fn flag(&self, key: &str) -> bool {
        match self.get(key) {
            Value::Bool(b) => b,
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            Value::Null => false,
        }
    }

    /// `str(self._get(key))`.
    pub fn text(&self, key: &str) -> String {
        py_str(&self.get(key))
    }

    /// `host`: `str(get("host") or "")`.
    pub fn host(&self) -> String {
        if self.flag("host") {
            self.text("host")
        } else {
            String::new()
        }
    }

    /// `allowSenders`.
    pub fn allow_senders(&self) -> Vec<String> {
        match self.get("allow_senders") {
            Value::Array(a) => a
                .iter()
                .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `reload`.
    pub fn reload(&mut self, be: &dyn ServerBackend) -> Vec<Event> {
        self.server = be.read_server();
        self.targets = be.read_targets();
        vec![Event::Changed]
    }

    /// The handlers Python ran inside the call that just ended, in their order.
    pub fn drain(&mut self, be: &dyn ServerBackend, out: &mut Vec<Event>) {
        for notice in be.take_notices() {
            out.push(Event::NoticeStart(notice));
            match notice {
                Notice::Reload => out.extend(self.reload(be)),
                Notice::Found => out.extend(self.refresh_found(be)),
            }
            out.push(Event::NoticeDone(notice));
        }
    }

    /// `_say`.
    fn say(&mut self, text: &str, failed: bool, out: &mut Vec<Event>) {
        if text != self.message || failed != self.failed {
            self.message = text.to_owned();
            self.failed = failed;
            out.push(Event::Message);
        }
    }

    /// `setValue(key, value)`; `value` as Python's `str()` of it and as `bool()` of it.
    pub fn set_value(
        &mut self,
        be: &dyn ServerBackend,
        key: &str,
        text: &str,
        truthy: bool,
    ) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        if server_default(key).is_none() || key == "allow_senders" {
            return (false, out);
        }
        let value = match key {
            "host" => {
                let why = check_host(text);
                if !why.is_empty() {
                    self.say(&why, true, &mut out);
                    return (false, out);
                }
                json!(strip(text))
            }
            "port" => match check_port(text) {
                Ok(v) => json!(v),
                Err(why) => {
                    self.say(why, true, &mut out);
                    return (false, out);
                }
            },
            "autorelease_delay_ms" => match check_delay(text) {
                Ok(v) => json!(v),
                Err(why) => {
                    self.say(why, true, &mut out);
                    return (false, out);
                }
            },
            "feedback_rate" => match check_rate(text) {
                Ok(v) => v.value(),
                Err(why) => {
                    self.say(why, true, &mut out);
                    return (false, out);
                }
            },
            "sync_address" => {
                let v = strip(text);
                if !v.starts_with('/') {
                    self.say("An OSC address starts with /.", true, &mut out);
                    return (false, out);
                }
                json!(v)
            }
            _ => json!(truthy),
        };
        self.say("", true, &mut out);
        if same(self.server.get(key), &value) {
            return (true, out);
        }
        let mut settings = self.server.clone();
        settings.insert(key.to_owned(), value.clone());
        let written = be.write_server(&settings);
        self.drain(be, &mut out);
        if !written {
            self.say(NOT_SAVED, true, &mut out);
            return (false, out);
        }
        out.extend(self.reload(be));
        let refresh = be.apply_discovery(
            key,
            &self.text("port"),
            self.flag("announce"),
            self.flag("find_devices"),
        );
        self.drain(be, &mut out);
        if refresh {
            out.extend(self.refresh_found(be));
        }
        (same(self.server.get(key), &value), out)
    }

    /// `addSender(text)`.
    pub fn add_sender(&mut self, be: &dyn ServerBackend, text: &str) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        let r = be.add_sender(text);
        self.drain(be, &mut out);
        if r.error {
            self.say(NOT_SAVED, true, &mut out);
            return (false, out);
        }
        out.extend(self.reload(be));
        if !r.why.is_empty() {
            self.say(&r.why, true, &mut out);
            return (false, out);
        }
        self.say("", true, &mut out);
        (r.ok, out)
    }

    /// `removeSender(entry)`.
    pub fn remove_sender(&mut self, be: &dyn ServerBackend, entry: &str) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        let r = be.remove_sender(entry);
        self.drain(be, &mut out);
        if r.error {
            self.say(NOT_SAVED, true, &mut out);
            return (false, out);
        }
        out.extend(self.reload(be));
        (r.ok, out)
    }

    fn write_targets(
        &mut self,
        be: &dyn ServerBackend,
        targets: &[Map<String, Value>],
        out: &mut Vec<Event>,
    ) -> bool {
        let written = be.write_targets(targets);
        self.drain(be, out);
        if !written {
            self.say(NOT_SAVED, true, out);
            return false;
        }
        out.extend(self.reload(be));
        true
    }

    /// `addTarget`.
    pub fn add_target(
        &mut self,
        be: &dyn ServerBackend,
        name: &str,
        host: &str,
        port: &str,
    ) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        let (name, host, port) = match check_target(name, host, port, &self.targets, "") {
            Ok(t) => t,
            Err(why) => {
                self.say(&why, true, &mut out);
                return (false, out);
            }
        };
        let mut target = Map::new();
        target.insert("name".into(), json!(name));
        target.insert("host".into(), json!(host));
        target.insert("port".into(), json!(port));
        target.insert("id".into(), json!(be.new_id()));
        let mut all = self.targets.clone();
        all.push(target);
        if !self.write_targets(be, &all, &mut out) {
            return (false, out);
        }
        self.say(&format!("Added target {name}."), false, &mut out);
        (true, out)
    }

    /// `editTarget`.
    pub fn edit_target(
        &mut self,
        be: &dyn ServerBackend,
        id: &str,
        name: &str,
        host: &str,
        port: &str,
    ) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        if !self
            .targets
            .iter()
            .any(|t| t.get("id").and_then(Value::as_str) == Some(id))
        {
            return (false, out);
        }
        let (name, host, port) = match check_target(name, host, port, &self.targets, id) {
            Ok(t) => t,
            Err(why) => {
                self.say(&why, true, &mut out);
                return (false, out);
            }
        };
        let all: Vec<_> = self
            .targets
            .iter()
            .map(|t| {
                let mut t = t.clone();
                if t.get("id").and_then(Value::as_str) == Some(id) {
                    t.insert("name".into(), json!(name));
                    t.insert("host".into(), json!(host));
                    t.insert("port".into(), json!(port));
                }
                t
            })
            .collect();
        if !self.write_targets(be, &all, &mut out) {
            return (false, out);
        }
        self.say(&format!("Changed target {name}."), false, &mut out);
        (true, out)
    }

    /// `removeTarget`.
    pub fn remove_target(&mut self, be: &dyn ServerBackend, id: &str) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        let Some(gone) = self
            .targets
            .iter()
            .find(|t| t.get("id").and_then(Value::as_str) == Some(id))
            .cloned()
        else {
            return (false, out);
        };
        let all: Vec<_> = self
            .targets
            .iter()
            .filter(|t| t.get("id").and_then(Value::as_str) != Some(id))
            .cloned()
            .collect();
        if !self.write_targets(be, &all, &mut out) {
            return (false, out);
        }
        let shown = match gone.get("name").and_then(Value::as_str) {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ => gone
                .get("host")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        };
        self.say(&format!("Removed target {shown}."), false, &mut out);
        (true, out)
    }

    /// `addCompanionTarget`: the message shown.
    pub fn add_companion_target(&mut self, be: &dyn ServerBackend) -> (String, Vec<Event>) {
        let (name, host, port) = COMPANION_TARGET;
        let own = self
            .targets
            .iter()
            .find(|t| {
                casefold(t.get("name").and_then(Value::as_str).unwrap_or("")) == casefold(name)
            })
            .cloned();
        let (done, said, mut out) = match own {
            None => {
                let (done, out) = self.add_target(be, name, host, &port.to_string());
                (done, "Added target Companion", out)
            }
            Some(own)
                if own.get("name").and_then(Value::as_str) == Some(name)
                    && own.get("host").and_then(Value::as_str) == Some(host)
                    && own.get("port").and_then(Value::as_i64) == Some(port) =>
            {
                (true, "Target Companion is ready", Vec::new())
            }
            Some(own) => {
                let id = own
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let (done, out) = self.edit_target(be, &id, name, host, &port.to_string());
                (done, "Changed target Companion", out)
            }
        };
        if !done {
            return (self.message.clone(), out);
        }
        let text = format!("{said} ({host}:{port}). {COMPANION_HINT}");
        self.say(&text, false, &mut out);
        (text, out)
    }

    /// `refreshFound`.
    pub fn refresh_found(&mut self, be: &dyn ServerBackend) -> Vec<Event> {
        let devices = be.found();
        if devices != self.found {
            self.found = devices;
            return vec![Event::Found];
        }
        Vec::new()
    }

    /// `addFoundTarget`: the name made unique.
    pub fn add_found_target(
        &mut self,
        be: &dyn ServerBackend,
        name: &str,
        host: &str,
        port: &str,
    ) -> (bool, Vec<Event>) {
        let trimmed = strip(if name.is_empty() { host } else { name });
        let base = if trimmed.is_empty() { host } else { trimmed };
        let names: Vec<String> = self
            .targets
            .iter()
            .map(|t| casefold(t.get("name").and_then(Value::as_str).unwrap_or("")))
            .collect();
        let mut unique = base.to_owned();
        let mut n = 2;
        while names.contains(&casefold(&unique)) {
            unique = format!("{base} {n}");
            n += 1;
        }
        self.add_target(be, &unique, host, port)
    }

    /// `refreshPcAddresses`.
    pub fn refresh_pc_addresses(&mut self, be: &dyn ServerBackend) -> Vec<Event> {
        let addresses = be.pc_addresses();
        if addresses != self.pc {
            self.pc = addresses;
            return vec![Event::PcAddresses];
        }
        Vec::new()
    }

    /// `copyText`.
    pub fn copy_text(&mut self, be: &dyn ServerBackend, text: &str) -> (bool, Vec<Event>) {
        let mut out = Vec::new();
        if !be.copy_text(text) {
            return (false, out);
        }
        self.say(&format!("Copied {text}."), false, &mut out);
        (true, out)
    }
}

/// Python `str.isspace` helper kept for callers that trim a typed value.
pub fn is_blank(text: &str) -> bool {
    text.chars().all(is_space)
}

#[cfg(test)]
mod tests;
