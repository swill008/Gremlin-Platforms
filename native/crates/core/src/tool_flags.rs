// SPDX-License-Identifier: GPL-3.0-only

//! The start flags the program and the Input Tester share (02 S155): one reader, so both read
//! them the same way, and their text, so the program can pass them on when it starts the tester.
//!
//! * `--qml-debug[=SET]` and `--qml-debug-transport=tcp|local:<name>|native`: the QML debug
//!   server (01 S220).
//! * `--qml-census`: the QML object census (01 S218).
//! * `--test-home <folder>` | `--test-home=<folder>` (absolute): a test copy's user folder
//!   (13 S136). The tester takes the user folder only (no test mode, no fake drivers).
//! * `--memory-lines`: the Input Tester's process and window memory lines in tester.log (the
//!   tester's own flag; the program does not pass it on).
//!
//! Qt's own `-qmljsdebugger <value>` is stepped over the way Qt's command-line reader takes it,
//! so its value is never read as a flag. Every other argument is left to the caller's reader.

use std::iter::Peekable;
use std::path::PathBuf;
use std::slice::Iter;

/// The shared flags, read from the command line once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolFlags {
    /// `--qml-debug` | `--qml-debug=SET` (with `--qml-debug-transport`).
    pub qml_debug: Option<QmlDebugAsk>,
    /// `--qml-census`.
    pub qml_census: bool,
    /// `--test-home <folder>` | `--test-home=<folder>` (absolute).
    pub test_home: Option<PathBuf>,
    /// `--memory-lines` (the Input Tester's).
    pub memory_lines: bool,
    /// `"<flag>: <why>"` for each flag refused.
    pub refused: Vec<String>,
}

/// What `--qml-debug` asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QmlDebugAsk {
    pub services: Services,
    pub transport: Transport,
}

/// The debug services: all (the default) or a named set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Services {
    All,
    Named(Vec<Service>),
}

/// One named set of debug services.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Debugger,
    Inspector,
    Profiler,
    Native,
    Preview,
    Messages,
    EventReplay,
}

/// How the debug server is reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transport {
    /// Listens on 127.0.0.1 at a port picked at start.
    Tcp,
    /// Connects out to the local socket a tool listens on.
    Local(String),
    /// The native connector (no port).
    Native,
}

impl Service {
    pub const ALL: [Service; 7] = [
        Service::Debugger,
        Service::Inspector,
        Service::Profiler,
        Service::Native,
        Service::Preview,
        Service::Messages,
        Service::EventReplay,
    ];

    /// The set's name on the command line and in the control API.
    pub fn key(self) -> &'static str {
        match self {
            Service::Debugger => "debugger",
            Service::Inspector => "inspector",
            Service::Profiler => "profiler",
            Service::Native => "native",
            Service::Preview => "preview",
            Service::Messages => "messages",
            Service::EventReplay => "eventreplay",
        }
    }

    /// Qt's service keys for the set: Qt's own `QQmlDebuggingEnabler::*Services()` lists, and
    /// the keys found in the shipped plugins (`qmldbg_preview.dll` QmlPreview,
    /// `qmldbg_quickeventreplay.dll` EventReplay, `qmldbg_messages.dll` DebugMessages).
    pub fn qt_keys(self) -> &'static [&'static str] {
        match self {
            Service::Debugger => &["V8Debugger", "QmlDebugger", "DebugMessages"],
            Service::Inspector => &["QmlInspector"],
            Service::Profiler => &["CanvasFrameRate", "EngineControl", "DebugMessages"],
            Service::Native => &["NativeQmlDebugger"],
            Service::Preview => &["QmlPreview"],
            Service::Messages => &["DebugMessages"],
            Service::EventReplay => &["EventReplay"],
        }
    }

    fn from_key(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == text)
    }
}

impl Services {
    /// `all`, or a comma list of set names; an unknown name refuses the whole set.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() || text == "all" {
            return Ok(Services::All);
        }
        let mut named = Vec::new();
        for part in text.split(',').map(str::trim) {
            let Some(service) = Service::from_key(part) else {
                return Err(format!(
                    "\"{part}\" is not a service set; use all or a comma list of {}",
                    Service::ALL.map(Service::key).join(", ")
                ));
            };
            if !named.contains(&service) {
                named.push(service);
            }
        }
        Ok(Services::Named(named))
    }

    /// The set names, as `qml.debug.status` shows them (`["all"]` for all).
    pub fn names(&self) -> Vec<String> {
        match self {
            Services::All => vec!["all".to_owned()],
            Services::Named(named) => named.iter().map(|s| s.key().to_owned()).collect(),
        }
    }

    /// Qt's keys comma-joined, each once; "" for all (no `services:` list).
    pub fn qt_keys(&self) -> String {
        match self {
            Services::All => String::new(),
            Services::Named(named) => {
                let mut keys: Vec<&str> = Vec::new();
                for key in named.iter().flat_map(|s| s.qt_keys()) {
                    if !keys.contains(key) {
                        keys.push(key);
                    }
                }
                keys.join(",")
            }
        }
    }
}

impl Transport {
    /// `tcp`, `local:<name>` (8-64 letters, digits or dashes) or `native`.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "tcp" => Ok(Transport::Tcp),
            "native" => Ok(Transport::Native),
            other => match other.strip_prefix("local:") {
                Some(name) if local_name_ok(name) => Ok(Transport::Local(name.to_owned())),
                Some(_) => {
                    Err("a local socket name is 8 to 64 letters, digits or dashes".to_owned())
                }
                None => Err(format!(
                    "\"{other}\" is not a connection; use tcp, local:<name> or native"
                )),
            },
        }
    }

    /// `tcp`, `local` or `native` (`qml.debug.status`).
    pub fn kind(&self) -> &'static str {
        match self {
            Transport::Tcp => "tcp",
            Transport::Local(_) => "local",
            Transport::Native => "native",
        }
    }

    /// The text [`Transport::parse`] reads back.
    pub fn text(&self) -> String {
        match self {
            Transport::Local(name) => format!("local:{name}"),
            other => other.kind().to_owned(),
        }
    }
}

impl QmlDebugAsk {
    /// The flags that ask for this again: `--qml-debug` (all services) or `--qml-debug=SET`,
    /// then `--qml-debug-transport=...` unless it is TCP.
    pub fn args(&self) -> Vec<String> {
        let mut out = vec![match self.services {
            Services::All => "--qml-debug".to_owned(),
            Services::Named(_) => format!("--qml-debug={}", self.services.names().join(",")),
        }];
        if self.transport != Transport::Tcp {
            out.push(format!("--qml-debug-transport={}", self.transport.text()));
        }
        out
    }
}

fn local_name_ok(name: &str) -> bool {
    (8..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `-qmljsdebugger=<value>` / `--qmljsdebugger=<value>`, and `-qmljsdebugger <value>`: Qt's own
/// debug argument as Qt's command-line reader takes it; true for the two-argument form (the
/// value is the next argument).
pub fn qt_debugger_form(arg: &str) -> Option<(bool, Option<&str>)> {
    let bare = arg
        .strip_prefix('-')
        .map(|a| a.strip_prefix('-').unwrap_or(a))?;
    if bare == "qmljsdebugger" {
        return Some((true, None));
    }
    bare.strip_prefix("qmljsdebugger=")
        .map(|v| (false, Some(v)))
}

/// `--name=value` as (`--name`, Some(value)), else (`arg`, None).
pub fn split_eq(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((name, value)) if name.starts_with("--") => (name, Some(value)),
        _ => (arg, None),
    }
}

/// A flag's value: the next argument unless it is an option.
pub fn value_next(rest: &mut Peekable<Iter<'_, String>>) -> Option<String> {
    rest.next_if(|next| !next.starts_with('-')).cloned()
}

/// A flag that takes no value: true, or a refused line for `--name=value`.
pub fn switch_on(refused: &mut Vec<String>, name: &str, inline: Option<&str>) -> bool {
    if inline.is_some() {
        refused.push(format!("{name}: takes no value"));
        return false;
    }
    true
}

impl ToolFlags {
    /// Reads the shared flags from `args` (the command line without the program name); every
    /// other argument is skipped.
    pub fn read(args: &[String]) -> Self {
        let mut flags = Self::default();
        let mut debug: Option<Option<String>> = None;
        let mut transport: Option<String> = None;
        let mut rest = args.iter().peekable();
        while let Some(arg) = rest.next() {
            if let Some((two_args, _)) = qt_debugger_form(arg) {
                if two_args {
                    rest.next();
                }
                continue;
            }
            let (name, inline) = split_eq(arg);
            match name {
                "--qml-debug" => debug = Some(inline.map(str::to_owned)),
                "--qml-debug-transport" => match inline {
                    Some(text) => transport = Some(text.to_owned()),
                    None => flags.refused.push(
                        "--qml-debug-transport: give =tcp, =local:<name> or =native".to_owned(),
                    ),
                },
                "--qml-census" => flags.qml_census |= switch_on(&mut flags.refused, name, inline),
                "--memory-lines" => {
                    flags.memory_lines |= switch_on(&mut flags.refused, name, inline);
                }
                "--test-home" => {
                    let given = inline.map(str::to_owned).or_else(|| value_next(&mut rest));
                    match given.map(PathBuf::from) {
                        Some(folder) if folder.is_absolute() => flags.test_home = Some(folder),
                        Some(folder) => flags.refused.push(format!(
                            "--test-home: the folder must be absolute, not \"{}\"",
                            folder.display()
                        )),
                        None => flags.refused.push("--test-home: give a folder".to_owned()),
                    }
                }
                _ => {}
            }
        }
        flags.qml_debug = match (debug, transport) {
            (None, None) => None,
            (None, Some(_)) => {
                flags
                    .refused
                    .push("--qml-debug-transport: only with --qml-debug".to_owned());
                None
            }
            (Some(set), transport) => {
                let services = Services::parse(set.as_deref().unwrap_or("all"));
                let transport = Transport::parse(transport.as_deref().unwrap_or("tcp"));
                match (services, transport) {
                    (Ok(services), Ok(transport)) => Some(QmlDebugAsk {
                        services,
                        transport,
                    }),
                    (Err(why), _) => {
                        flags.refused.push(format!("--qml-debug: {why}"));
                        None
                    }
                    (_, Err(why)) => {
                        flags.refused.push(format!("--qml-debug-transport: {why}"));
                        None
                    }
                }
            }
        };
        flags
    }

    /// The same flags as text, as [`ToolFlags::read`] reads them back (`--test-home` as two
    /// arguments); refused flags are not repeated.
    pub fn args(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(ask) = &self.qml_debug {
            out.extend(ask.args());
        }
        if self.qml_census {
            out.push("--qml-census".to_owned());
        }
        if let Some(home) = &self.test_home {
            out.push("--test-home".to_owned());
            out.push(home.to_string_lossy().into_owned());
        }
        if self.memory_lines {
            out.push("--memory-lines".to_owned());
        }
        out
    }
}

#[cfg(test)]
mod tests;
