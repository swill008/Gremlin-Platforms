// SPDX-License-Identifier: GPL-3.0-only

//! QML-TYPES (J3): what the OSC models' QML types read, without Qt: the program's OSC rows
//! ([`OscDevice`]), the OSC runtime's Listen ([`OscManager`]) and the clipboard, installed once
//! by the app ([`install`]); and the model's rules that need no Qt object
//! (`gremlin/ui/osc_device_model.py`: `read_import_text`, `learned_settings`, `_ordered`).
//! The Qt objects are `osc_device_model_qt` (`OscDeviceManagementModel`, `OscBulkCapture`).

use std::path::Path;
use std::sync::{Arc, Mutex};

use gremlin_core::osc::{self, guess_input_type, py_str, GuessedInput};
use gremlin_core::osc_device::OscDevice;
use gremlin_core::osc_rows::OscRow;
use gremlin_core::sync::lock;
use gremlin_os_win::osc_manager::OscManager;
use serde_json::{Map, Value};

use crate::backends::Clipboard;

/// What the OSC models read (installed once by the app).
pub struct OscModelHost {
    /// OSC's rows and their file (`OscDevice()`).
    pub device: Arc<OscDevice>,
    /// The OSC runtime's Listen (`OscRuntime()`).
    pub manager: OscManager,
    /// The clipboard (`copyText`); `None` where there is none.
    pub clipboard: Option<Arc<dyn Clipboard>>,
}

static HOST: Mutex<Option<Arc<OscModelHost>>> = Mutex::new(None);

/// The installed host (`None` before [`install`]).
pub fn host() -> Option<Arc<OscModelHost>> {
    lock(&HOST).clone()
}

/// Installs the host; replaces an earlier one. Objects made afterwards use it.
pub fn install(host: OscModelHost) {
    *lock(&HOST) = Some(Arc::new(host));
}

/// `IMPORT_TEXT_MAX`.
pub const IMPORT_TEXT_MAX: u64 = 1024 * 1024;

/// `read_import_text(path_or_url)`: (text, error) for a .txt file picked in Import (S22,
/// S162). The error words of a file that can't be read are the C library's (`strerror`).
pub fn read_import_text(path_or_url: &str) -> (String, String) {
    let path = gremlin_core::module_pictures::local_path(path_or_url);
    let failed = |err: &std::io::Error| {
        let why = match err.kind() {
            std::io::ErrorKind::NotFound => "No such file or directory".to_owned(),
            std::io::ErrorKind::PermissionDenied => "Permission denied".to_owned(),
            _ => err.to_string(),
        };
        (String::new(), format!("The file can't be read: {why}"))
    };
    match std::fs::metadata(Path::new(&path)) {
        Err(err) => return failed(&err),
        Ok(meta) if meta.len() > IMPORT_TEXT_MAX => {
            return (
                String::new(),
                "The file is too big to import (over 1 MB).".to_owned(),
            );
        }
        Ok(_) => {}
    }
    match std::fs::read(Path::new(&path)) {
        // Python's text mode: invalid bytes replaced, newlines read as "\n".
        Ok(bytes) => (
            String::from_utf8_lossy(&bytes)
                .replace("\r\n", "\n")
                .replace('\r', "\n"),
            String::new(),
        ),
        Err(err) => failed(&err),
    }
}

/// `learned_settings(address, args)`: the capture settings applied to a captured message.
pub fn learned_settings(
    capture: &Map<String, Value>,
    address: &str,
    args: &[osc::Value],
) -> Map<String, Value> {
    let mut settings = capture.clone();
    if !settings.contains_key("mode") {
        let mode = match guess_input_type(args) {
            GuessedInput::Axis => "axis",
            GuessedInput::Button => "button",
        };
        settings.insert("mode".into(), Value::from(mode));
    }
    settings.insert("address".into(), Value::from(address));
    let data: Vec<Value> = if settings.get("cmd_mode").and_then(Value::as_str) == Some("data") {
        args.iter().map(|a| Value::from(py_str(a))).collect()
    } else {
        Vec::new()
    };
    settings.insert("data".into(), Value::Array(data));
    settings
}

/// `_ordered()`: the rows by (input type, input id).
pub fn ordered(device: &OscDevice) -> Vec<OscRow> {
    let mut rows = device.rows();
    rows.sort_by(|a, b| {
        (a.input_type.name(), a.input_id).cmp(&(b.input_type.name(), b.input_id))
    });
    rows
}

/// The `name` role: "Axis 3 - /osc/axis/3" (`InputType.to_string(type).capitalize()`).
pub fn row_name(row: &OscRow) -> String {
    let kind = row.input_type.name();
    let mut chars = kind.chars();
    let head: String = chars
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    format!("{head}{} {} - {}", chars.as_str().to_lowercase(), row.input_id, row.label)
}

#[cfg(test)]
mod tests;
