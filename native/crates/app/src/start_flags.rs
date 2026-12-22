// SPDX-License-Identifier: GPL-3.0-only

//! The start flags added for the memory and QML tools (2026-12-22): one reader for every one of
//! them, so each is read once and the same way (`claude/plans/2026-12-22-build-now-contract.md`
//! section 2).
//!
//! * `--qml-debug[=SET]` and `--qml-debug-transport=tcp|local:<name>|native`: the QML debug
//!   server (01 S220), started by `qml_debug`.
//! * `--qt-env NAME=VALUE` (repeatable): a Qt switch for this start only, from the checked list
//!   [`QT_ENV_RULES`] (13 S135); anything else is refused.
//! * `--qml-census` (01 S218), `--release-hidden-graphics` (S221), `--shared-graphics-device`
//!   (S222): read by their owners from [`StartFlags`].
//! * `--test-home <folder>` and `--test-screen <name>` (13 S136).
//! * `--asked-by=<text>`: who asked for this start (written by a restart).
//!
//! Qt's own `-qmljsdebugger` is kept from Qt unless `--qml-debug` asks for it ([`StartFlags::qt_argv`]).
//! A restart passes the next start's flags on ([`next_start_args`]); none of them is saved, and a
//! plain restart starts without them (S220 "never remembered").
//!
//! The `-h` text is unchanged and `StartArgs` (`start_steps.rs`) ignores these options.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// The longest `--asked-by` text kept (longer text is cut).
pub(crate) const ASKED_BY_MAX: usize = 80;
/// Who asked when no `--asked-by` was given.
pub(crate) const COMMAND_LINE: &str = "command line";
/// The program's own switch for Qt's glyph-cache logging (not a Qt variable): it adds
/// [`GLYPH_CACHE_RULE`] to Qt's logging rules (`qt_categories::set_start_rules`).
pub(crate) const GLYPH_CACHE_SWITCH: &str = "GREMLIN_QT_GLYPH_CACHE_LOG";
/// The logging rule [`GLYPH_CACHE_SWITCH`] adds.
pub(crate) const GLYPH_CACHE_RULE: &str = "qt.scenegraph.text.glyphcache*=true";

/// Every start flag of this reader, read from the command line once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StartFlags {
    /// `--qml-debug` | `--qml-debug=SET` (with `--qml-debug-transport`).
    pub qml_debug: Option<QmlDebugAsk>,
    /// `--qt-env NAME=VALUE`, each checked against [`QT_ENV_RULES`] (the refused ones are not here).
    pub qt_env: Vec<(String, String)>,
    /// `--qml-census`.
    pub qml_census: bool,
    /// `--release-hidden-graphics`.
    pub release_hidden_graphics: bool,
    /// `--shared-graphics-device`.
    pub shared_graphics_device: bool,
    /// `--test-home <folder>` | `--test-home=<folder>` (absolute).
    pub test_home: Option<PathBuf>,
    /// `--test-screen <name>` (only with `--test-home`).
    pub test_screen: Option<String>,
    /// `--asked-by=<text>` (at most [`ASKED_BY_MAX`] characters).
    pub asked_by: Option<String>,
    /// Qt's own `-qmljsdebugger` value, if one was given (a Qt tool that started the copy).
    pub qt_debugger_arg: Option<String>,
    /// `"<flag>: <why>"` for each flag refused, logged once at start.
    pub refused: Vec<String>,
}

/// What `--qml-debug` asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QmlDebugAsk {
    pub services: Services,
    pub transport: Transport,
}

/// The debug services: all (the default) or a named set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Services {
    All,
    Named(Vec<Service>),
}

/// One named set of debug services.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Service {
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
pub(crate) enum Transport {
    /// Listens on 127.0.0.1 at a port picked at start.
    Tcp,
    /// Connects out to the local socket a tool listens on.
    Local(String),
    /// The native connector (no port).
    Native,
}

impl Service {
    pub(crate) const ALL: [Service; 7] = [
        Service::Debugger,
        Service::Inspector,
        Service::Profiler,
        Service::Native,
        Service::Preview,
        Service::Messages,
        Service::EventReplay,
    ];

    /// The set's name on the command line and in the control API.
    pub(crate) fn key(self) -> &'static str {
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
    pub(crate) fn qt_keys(self) -> &'static [&'static str] {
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
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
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
    pub(crate) fn names(&self) -> Vec<String> {
        match self {
            Services::All => vec!["all".to_owned()],
            Services::Named(named) => named.iter().map(|s| s.key().to_owned()).collect(),
        }
    }

    /// Qt's keys comma-joined, each once; "" for all (no `services:` list).
    pub(crate) fn qt_keys(&self) -> String {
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
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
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
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Transport::Tcp => "tcp",
            Transport::Local(_) => "local",
            Transport::Native => "native",
        }
    }

    /// The text [`Transport::parse`] reads back.
    pub(crate) fn text(&self) -> String {
        match self {
            Transport::Local(name) => format!("local:{name}"),
            other => other.kind().to_owned(),
        }
    }
}

fn local_name_ok(name: &str) -> bool {
    (8..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The values a checked Qt switch takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Allowed {
    /// One of these texts.
    Values(&'static [&'static str]),
    /// A whole number in this range (both ends included).
    Range(u32, u32),
}

/// One Qt switch a start may set (13 S135).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QtEnvRule {
    pub name: &'static str,
    pub values: Allowed,
    /// Slow: accepted only in test mode (test copies), never through `program.restart`.
    pub slow: bool,
    /// The S135 item it is.
    pub what: &'static str,
}

const ONE: Allowed = Allowed::Values(&["1"]);

/// The checked list (13 S135). Every name was found in the shipped Qt DLLs
/// (`claude/plans/2026-12-22-qml-tooling/QT-KNOBS.md`); [`GLYPH_CACHE_SWITCH`] is the program's.
pub(crate) const QT_ENV_RULES: &[QtEnvRule] = &[
    QtEnvRule {
        name: "QSG_RENDER_LOOP",
        values: Allowed::Values(&["basic", "threaded", "windows"]),
        slow: false,
        what: "render loop",
    },
    QtEnvRule {
        name: "QSG_NO_DEPTH_BUFFER",
        values: ONE,
        slow: false,
        what: "no depth buffer",
    },
    QtEnvRule {
        name: "QSG_NO_STENCIL_BUFFER",
        values: ONE,
        slow: false,
        what: "no stencil buffer",
    },
    QtEnvRule {
        name: "QSG_SAMPLES",
        values: Allowed::Values(&["0", "2", "4", "8"]),
        slow: false,
        what: "sampling",
    },
    QtEnvRule {
        name: "QSG_ATLAS_WIDTH",
        values: Allowed::Range(64, 8192),
        slow: false,
        what: "texture atlas width",
    },
    QtEnvRule {
        name: "QSG_ATLAS_HEIGHT",
        values: Allowed::Range(64, 8192),
        slow: false,
        what: "texture atlas height",
    },
    QtEnvRule {
        name: "QSG_ATLAS_OVERLAY",
        values: ONE,
        slow: false,
        what: "texture atlas overlay",
    },
    QtEnvRule {
        name: "QT_D3D_NO_SUBALLOC",
        values: ONE,
        slow: false,
        what: "no sub-allocation",
    },
    QtEnvRule {
        name: "QT_D3D_MAX_FRAME_LATENCY",
        values: Allowed::Range(0, 4),
        slow: false,
        what: "frame latency",
    },
    QtEnvRule {
        name: "QT_RHI_LEAK_CHECK",
        values: ONE,
        slow: false,
        what: "graphics leak check",
    },
    QtEnvRule {
        name: "QML_DISABLE_DISK_CACHE",
        values: ONE,
        slow: false,
        what: "disk cache off",
    },
    QtEnvRule {
        name: "QV4_MM_AGGRESSIVE_GC",
        values: ONE,
        slow: true,
        what: "aggressive script clean-up",
    },
    QtEnvRule {
        name: "QML_IMPORT_TRACE",
        values: ONE,
        slow: false,
        what: "import tracing",
    },
    QtEnvRule {
        name: GLYPH_CACHE_SWITCH,
        values: ONE,
        slow: false,
        what: "glyph-cache logging",
    },
];

/// Why a Qt switch was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum QtEnvRefusal {
    /// Not on the checked list.
    Unknown(String),
    /// On the list, with a value it doesn't take.
    BadValue(String),
    /// Slow, and not a test copy.
    Slow(String),
}

impl QtEnvRefusal {
    pub(crate) fn text(&self) -> &str {
        match self {
            QtEnvRefusal::Unknown(t) | QtEnvRefusal::BadValue(t) | QtEnvRefusal::Slow(t) => t,
        }
    }
}

/// The rule for `name`, if it is on the list.
pub(crate) fn qt_env_rule(name: &str) -> Option<&'static QtEnvRule> {
    QT_ENV_RULES.iter().find(|r| r.name == name)
}

/// Checks one switch: on the list, a value it takes, and slow ones only when `slow_allowed`.
pub(crate) fn check_qt_env(
    name: &str,
    value: &str,
    slow_allowed: bool,
) -> Result<(), QtEnvRefusal> {
    let Some(rule) = qt_env_rule(name) else {
        return Err(QtEnvRefusal::Unknown(format!(
            "{name} is not on the list of Qt switches: {}",
            QT_ENV_RULES
                .iter()
                .map(|r| r.name)
                .collect::<Vec<_>>()
                .join(", ")
        )));
    };
    let fits = match rule.values {
        Allowed::Values(values) => values.contains(&value),
        Allowed::Range(low, high) => {
            value.bytes().all(|b| b.is_ascii_digit())
                && value
                    .parse::<u32>()
                    .is_ok_and(|n| (low..=high).contains(&n))
        }
    };
    if !fits {
        let takes = match rule.values {
            Allowed::Values(values) => values.join(", "),
            Allowed::Range(low, high) => format!("a whole number from {low} to {high}"),
        };
        return Err(QtEnvRefusal::BadValue(format!(
            "{name} ({}) takes {takes}, not \"{value}\"",
            rule.what
        )));
    }
    if rule.slow && !slow_allowed {
        return Err(QtEnvRefusal::Slow(format!(
            "{name} ({}) is slow and only for test copies",
            rule.what
        )));
    }
    Ok(())
}

/// `-qmljsdebugger=<value>` / `--qmljsdebugger=<value>`, and `-qmljsdebugger <value>`: Qt's own
/// debug argument as Qt's command-line reader takes it; true for the two-argument form (the
/// value is the next argument).
fn qt_debugger_form(arg: &str) -> Option<(bool, Option<&str>)> {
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
fn split_eq(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((name, value)) if name.starts_with("--") => (name, Some(value)),
        _ => (arg, None),
    }
}

/// A switch's value: the next argument unless it is an option.
fn value_next(rest: &mut std::iter::Peekable<std::slice::Iter<'_, String>>) -> Option<String> {
    rest.next_if(|next| !next.starts_with('-')).cloned()
}

/// A switch that takes no value: true, or a refused line for `--name=value`.
fn switch_on(refused: &mut Vec<String>, name: &str, inline: Option<&str>) -> bool {
    if inline.is_some() {
        refused.push(format!("{name}: takes no value"));
        return false;
    }
    true
}

/// Cuts `text` to [`ASKED_BY_MAX`] characters.
pub(crate) fn asked_by_text(text: &str) -> String {
    text.chars().take(ASKED_BY_MAX).collect()
}

impl StartFlags {
    /// Reads the flags from `args` (the command line without the program name). `test_mode`:
    /// slow Qt switches are taken (a test copy).
    pub(crate) fn read(args: &[String], test_mode: bool) -> Self {
        let mut flags = Self::default();
        let mut debug: Option<Option<String>> = None;
        let mut transport: Option<String> = None;
        let mut rest = args.iter().peekable();
        while let Some(arg) = rest.next() {
            if let Some((two_args, value)) = qt_debugger_form(arg) {
                let value = match value {
                    Some(v) => Some(v.to_owned()),
                    None if two_args => rest.next().cloned(),
                    None => None,
                };
                flags.qt_debugger_arg = value;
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
                "--qt-env" => {
                    let given = inline.map(str::to_owned).or_else(|| value_next(&mut rest));
                    flags.take_qt_env(given.as_deref(), test_mode);
                }
                "--qml-census" => flags.qml_census |= switch_on(&mut flags.refused, name, inline),
                "--release-hidden-graphics" => {
                    flags.release_hidden_graphics |= switch_on(&mut flags.refused, name, inline)
                }
                "--shared-graphics-device" => {
                    flags.shared_graphics_device |= switch_on(&mut flags.refused, name, inline)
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
                "--test-screen" => {
                    match inline.map(str::to_owned).or_else(|| value_next(&mut rest)) {
                        Some(screen) if !screen.trim().is_empty() => {
                            flags.test_screen = Some(screen);
                        }
                        _ => flags
                            .refused
                            .push("--test-screen: give a screen name".to_owned()),
                    }
                }
                "--asked-by" => match inline {
                    Some(text) if !text.trim().is_empty() => {
                        flags.asked_by = Some(asked_by_text(text));
                    }
                    _ => flags.refused.push("--asked-by: give =<who>".to_owned()),
                },
                _ => {}
            }
        }
        if flags.test_screen.is_some() && flags.test_home.is_none() {
            flags.test_screen = None;
            flags
                .refused
                .push("--test-screen: only with --test-home".to_owned());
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

    fn take_qt_env(&mut self, given: Option<&str>, test_mode: bool) {
        let Some((name, value)) = given.and_then(|g| g.split_once('=')) else {
            self.refused.push("--qt-env: give NAME=VALUE".to_owned());
            return;
        };
        match check_qt_env(name, value, test_mode) {
            Ok(()) => {
                self.qt_env.retain(|(n, _)| n != name);
                self.qt_env.push((name.to_owned(), value.to_owned()));
            }
            Err(refusal) => self.refused.push(format!("--qt-env: {}", refusal.text())),
        }
    }

    /// Why `--test-home` cannot be used: the start ends (exit code 2, the text on stderr).
    pub(crate) fn test_home_error(&self) -> Option<&str> {
        self.refused
            .iter()
            .find(|line| line.starts_with("--test-home:"))
            .map(String::as_str)
    }

    /// Who asked for this start: `--asked-by` or "command line".
    pub(crate) fn who(&self) -> &str {
        self.asked_by.as_deref().unwrap_or(COMMAND_LINE)
    }

    /// The Qt variables to set before Qt starts (the program's own switches left out).
    pub(crate) fn qt_variables(&self) -> impl Iterator<Item = (&str, &str)> {
        self.qt_env
            .iter()
            .filter(|(name, _)| name != GLYPH_CACHE_SWITCH)
            .map(|(n, v)| (n.as_str(), v.as_str()))
    }

    /// The Qt logging rules the switches add (for `qt_categories::set_start_rules`).
    pub(crate) fn qt_start_rules(&self) -> Vec<String> {
        self.qt_env
            .iter()
            .filter(|(name, _)| name == GLYPH_CACHE_SWITCH)
            .map(|_| GLYPH_CACHE_RULE.to_owned())
            .collect()
    }

    /// Qt's argument list (`argv`, program first): every `-qmljsdebugger` form is dropped, and
    /// with `--qml-debug` a Qt tool's own one comes back with its host fixed to 127.0.0.1.
    pub(crate) fn qt_argv(&self, argv: &[String]) -> Vec<String> {
        let mut out = Vec::with_capacity(argv.len());
        let mut rest = argv.iter();
        while let Some(arg) = rest.next() {
            match qt_debugger_form(arg) {
                Some((true, _)) => {
                    rest.next();
                }
                Some((false, _)) => {}
                None => out.push(arg.clone()),
            }
        }
        if let (Some(_), Some(given)) = (&self.qml_debug, &self.qt_debugger_arg) {
            out.push(format!("-qmljsdebugger={}", local_host(given)));
        }
        out
    }

    /// The start's lines in system.log: each refused flag (Error) and each accepted Qt switch
    /// (Warning, with who asked). The debug server's line is `qml_debug`'s.
    pub(crate) fn log_at_start(&self) {
        for line in &self.refused {
            ::log::error!(target: "system", "Start flag refused: {line}");
        }
        for (name, value) in &self.qt_env {
            let what = qt_env_rule(name).map_or("", |r| r.what);
            ::log::warn!(
                target: "system",
                "Qt switch for this start: {name}={value} ({what}), asked by {}",
                self.who()
            );
        }
    }
}

/// A Qt tool's `-qmljsdebugger` value with the host 127.0.0.1: a `host:` is replaced, a `port:`
/// form without one gets it.
pub(crate) fn local_host(given: &str) -> String {
    let mut port = false;
    let mut host = false;
    let mut parts: Vec<String> = given
        .split(',')
        .map(|token| {
            if token.starts_with("host:") {
                host = true;
                "host:127.0.0.1".to_owned()
            } else {
                port |= token.starts_with("port:");
                token.to_owned()
            }
        })
        .collect();
    if port && !host {
        parts.push("host:127.0.0.1".to_owned());
    }
    parts.join(",")
}

/// What the next start gets (S220, S135): set by `program.restart {qt_env}` and
/// `qml.debug.start`, read once by the restart command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NextStart {
    pub qml_debug: Option<QmlDebugAsk>,
    pub qt_env: Vec<(String, String)>,
    pub asked_by: String,
}

static NEXT_START: Mutex<Option<NextStart>> = Mutex::new(None);

/// Keeps what the next start gets (process-wide, until the restart reads it).
pub(crate) fn set_next_start(next: NextStart) {
    *NEXT_START.lock().unwrap_or_else(PoisonError::into_inner) = Some(next);
}

/// What [`set_next_start`] kept (taken: read once).
pub(crate) fn take_next_start() -> Option<NextStart> {
    NEXT_START
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// The next start's arguments (`argv` is the running one, program first; the answer has no
/// program): the running arguments without any `--qml-debug*`, `--qt-env` pair, `--asked-by`
/// or `-qmljsdebugger`, then `next`'s flags and `--asked-by=<who>`.
pub(crate) fn next_start_args(argv: &[String], next: &NextStart) -> Vec<String> {
    let mut out = Vec::with_capacity(argv.len());
    let mut rest = argv.iter().skip(1).peekable();
    while let Some(arg) = rest.next() {
        if let Some((two_args, _)) = qt_debugger_form(arg) {
            if two_args {
                rest.next();
            }
            continue;
        }
        let (name, inline) = split_eq(arg);
        match name {
            "--qml-debug" | "--qml-debug-transport" | "--asked-by" => {}
            "--qt-env" => {
                if inline.is_none() {
                    rest.next_if(|next| !next.starts_with('-'));
                }
            }
            _ => out.push(arg.clone()),
        }
    }
    if let Some(ask) = &next.qml_debug {
        let set = ask.services.names().join(",");
        out.push(if set == "all" {
            "--qml-debug".to_owned()
        } else {
            format!("--qml-debug={set}")
        });
        if ask.transport != Transport::Tcp {
            out.push(format!("--qml-debug-transport={}", ask.transport.text()));
        }
    }
    for (name, value) in &next.qt_env {
        out.push("--qt-env".to_owned());
        out.push(format!("{name}={value}"));
    }
    if !next.asked_by.trim().is_empty() {
        out.push(format!("--asked-by={}", asked_by_text(&next.asked_by)));
    }
    out
}

#[cfg(test)]
mod tests;
