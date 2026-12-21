// SPDX-License-Identifier: GPL-3.0-only

//! The settings read from OSC's module file: the server block, the output targets and the
//! routes the sender holds.

use gremlin_core::osc_files;
use gremlin_core::stores::ModuleFile;

/// The server part of OSC's module file, every key filled and cleaned as
/// `osc_device_file.clean_server` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscServerSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub autorelease_no_arg: bool,
    pub autorelease_delay_ms: u32,
    pub pad_args: bool,
    pub output_enabled: bool,
    pub reply_to_sender: bool,
    pub allow_senders: Vec<String>,
    /// Feedback's switches (D-09-OSC-FEEDBACK, S102-S106).
    pub feedback_enabled: bool,
    pub resend_run: bool,
    pub resend_mode: bool,
    pub resend_profile: bool,
    pub sync_enabled: bool,
    /// Always starts with "/" (a bad one is the default).
    pub sync_address: String,
    /// Most messages a second per address; at least 1.
    pub feedback_rate: u32,
}

/// Feedback's sync address by default (`SERVER_DEFAULTS["sync_address"]`).
pub const DEFAULT_SYNC_ADDRESS: &str = "/gremlin/sync";
/// Feedback's rate by default (`SERVER_DEFAULTS["feedback_rate"]`).
pub const DEFAULT_FEEDBACK_RATE: u32 = 50;

/// Default listening port (`osc_device_file.SERVER_DEFAULTS`).
pub const DEFAULT_PORT: u16 = 8001;
/// The "Default" target (`osc_device_file.default_target`).
pub const DEFAULT_TARGET_PORT: u16 = 8000;
const DEFAULT_TARGET_ID: &str = "296f02b125fa584ea2f77f94cd8de38d";

impl Default for OscServerSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            host: String::new(),
            port: DEFAULT_PORT,
            autorelease_no_arg: true,
            autorelease_delay_ms: 250,
            pad_args: false,
            output_enabled: true,
            reply_to_sender: true,
            allow_senders: Vec::new(),
            feedback_enabled: true,
            resend_run: true,
            resend_mode: true,
            resend_profile: true,
            sync_enabled: true,
            sync_address: DEFAULT_SYNC_ADDRESS.to_owned(),
            feedback_rate: DEFAULT_FEEDBACK_RATE,
        }
    }
}

type Json = serde_json::Value;

/// Python's `str(value or "")`, trimmed: null, false, 0 and "" are empty.
fn py_text(value: Option<&Json>) -> String {
    match value {
        Some(Json::String(s)) => s.trim().to_owned(),
        Some(Json::Number(n)) if n.as_f64() != Some(0.0) => n.to_string(),
        Some(Json::Bool(true)) => "True".to_owned(),
        Some(other @ (Json::Array(_) | Json::Object(_))) => other.to_string(),
        _ => String::new(),
    }
}

/// `_flag`: bool, "true/1/yes/on", "false/0/no/off/", numbers; anything else the default.
fn flag(value: Option<&Json>, default: bool) -> bool {
    match value {
        Some(Json::Bool(b)) => *b,
        Some(Json::String(s)) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" | "" => false,
            _ => default,
        },
        Some(Json::Number(n)) => n.as_f64() != Some(0.0),
        _ => default,
    }
}

/// `_port`: whole number text 1..=65535 (commas dropped); else the default.
fn port(value: Option<&Json>, default: u16) -> u16 {
    gremlin_core::pyfloat::python_int(&py_text(value).replace(',', ""))
        .and_then(|n| u16::try_from(n).ok())
        .filter(|n| *n >= 1)
        .unwrap_or(default)
}

/// `_rate`: a whole number of at least 1 (a decimal is cut, commas dropped); else the default.
fn rate(value: Option<&Json>, default: u32) -> u32 {
    let text = py_text(value).replace(',', "");
    match gremlin_core::pyfloat::python_float(&text) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(n) if n.is_finite() && n.trunc() >= 1.0 => n.trunc().min(f64::from(u32::MAX)) as u32,
        _ => default,
    }
}

/// `_delay`: milliseconds 0..=10000, a decimal is cut; else the default.
fn delay(value: Option<&Json>, default: u32) -> u32 {
    let text = py_text(value).replace(',', "");
    match gremlin_core::pyfloat::python_float(&text) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(n) if n.is_finite() => n.trunc().clamp(0.0, 10000.0) as u32,
        _ => default,
    }
}

impl OscServerSettings {
    /// The file's `server` block over the defaults (all defaults when it has none).
    pub fn from_module(module: &ModuleFile) -> Self {
        let defaults = Self::default();
        let Some(server) = module.server() else {
            return defaults;
        };
        Self {
            enabled: flag(server.get("enabled"), defaults.enabled),
            host: py_text(server.get("host")),
            port: port(server.get("port"), defaults.port),
            autorelease_no_arg: flag(
                server.get("autorelease_no_arg"),
                defaults.autorelease_no_arg,
            ),
            autorelease_delay_ms: delay(
                server.get("autorelease_delay_ms"),
                defaults.autorelease_delay_ms,
            ),
            pad_args: flag(server.get("pad_args"), defaults.pad_args),
            output_enabled: flag(server.get("output_enabled"), defaults.output_enabled),
            reply_to_sender: flag(server.get("reply_to_sender"), defaults.reply_to_sender),
            allow_senders: osc_files::clean_senders(server.get("allow_senders"))
                .into_iter()
                .filter_map(|entry| match entry {
                    Json::String(text) => Some(text),
                    _ => None,
                })
                .collect(),
            feedback_enabled: flag(server.get("feedback_enabled"), defaults.feedback_enabled),
            resend_run: flag(server.get("resend_run"), defaults.resend_run),
            resend_mode: flag(server.get("resend_mode"), defaults.resend_mode),
            resend_profile: flag(server.get("resend_profile"), defaults.resend_profile),
            sync_enabled: flag(server.get("sync_enabled"), defaults.sync_enabled),
            sync_address: {
                let address = py_text(server.get("sync_address"));
                if address.starts_with('/') {
                    address
                } else {
                    defaults.sync_address
                }
            },
            feedback_rate: rate(server.get("feedback_rate"), defaults.feedback_rate),
        }
    }
}

fn new_target_id() -> String {
    let mut raw = [0_u8; 16];
    if getrandom::fill(&mut raw).is_err() {
        raw = [0xA5; 16];
    }
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

impl OscRoutes {
    /// The output switches and targets from the module file (`osc_device_file.read_server`
    /// and `read_targets`): a file without `targets` has the one "Default" target, 127.0.0.1:8000;
    /// rows that are not objects are dropped; a missing, repeated or "reply" id gets a new one;
    /// a bad port becomes 8000.
    pub fn from_module(module: &ModuleFile) -> Self {
        let settings = OscServerSettings::from_module(module);
        let targets = match module.doc.get("targets") {
            None => vec![OscTarget {
                id: DEFAULT_TARGET_ID.to_owned(),
                name: "Default".to_owned(),
                host: "127.0.0.1".to_owned(),
                port: DEFAULT_TARGET_PORT,
            }],
            Some(Json::Array(rows)) => clean_targets(rows),
            Some(_) => Vec::new(),
        };
        Self {
            output_enabled: settings.output_enabled,
            reply_to_sender: settings.reply_to_sender,
            targets,
        }
    }
}

/// The file's target rows, cleaned by the one owner of the rules (`osc_files::clean_targets`).
fn clean_targets(rows: &[Json]) -> Vec<OscTarget> {
    let raw = Json::Array(rows.to_vec());
    let cleaned = osc_files::clean_targets(Some(&raw), &mut || Ok(new_target_id()));
    cleaned
        .unwrap_or_default()
        .iter()
        .map(|row| {
            let text = |key: &str| {
                row.get(key)
                    .and_then(Json::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            OscTarget {
                id: text("id"),
                name: text("name"),
                host: text("host"),
                port: row
                    .get("port")
                    .and_then(Json::as_u64)
                    .and_then(|p| u16::try_from(p).ok())
                    .unwrap_or(DEFAULT_TARGET_PORT),
            }
        })
        .collect()
}

/// A fixed target from OSC's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscTarget {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
}

/// The output settings the sender holds (`osc_device_file` server and targets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscRoutes {
    pub output_enabled: bool,
    pub reply_to_sender: bool,
    pub targets: Vec<OscTarget>,
}

impl Default for OscRoutes {
    fn default() -> Self {
        Self {
            output_enabled: true,
            reply_to_sender: true,
            targets: Vec::new(),
        }
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn config_numbers_are_read_as_python() {
        assert_eq!(port(Some(&Json::String("\u{ff18}\u{ff10}".into())), 9), 80);
        assert_eq!(port(Some(&Json::String("8_0".into())), 9), 80);
        assert_eq!(rate(Some(&Json::String("1_0.9".into())), 3), 10);
        assert_eq!(delay(Some(&Json::String("\u{ff15}".into())), 3), 5);
    }
}
