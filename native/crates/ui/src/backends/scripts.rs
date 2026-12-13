// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of Options > Scripts (04 S84-S89, S96): [`RustScriptsBackend`] is
//! [`ScriptsBackend`] over the script host and two small ports, as
//! `gremlin.ui.rust_install._ScriptsBackend` was over `profile.ScriptManager`, `user_script`,
//! `keyboard`, `logical_device` and `InputType`.
//!
//! The scripts, their variables and the manager that adds, removes and renames them are the
//! script host's ([`ScriptHost`]; the program's is [`owner::OwnerHost`] over
//! `gremlin_core::script_list::ScriptList`, the open profile's scripts). What this file does is
//! what the Python class did on top of them: the text a script row shows, the model class a
//! variable gets, a chosen file's `file:` address as a local path (`to_local_path`), a
//! keyboard key from its scan code (`keyboard.key_from_code`), the input type names
//! (`InputType.to_string` / `to_enum`), the Logical Device control check, the device id's
//! UUID check.
//!
//! One thing stays behind a port: the Logical Device model's `InputIdentifier` objects
//! ([`IdentifierObjects`]; the Qt object is `input_identifier_model::QtIdentifiers`).

use std::sync::Arc;

use gremlin_core::config::normalise_path;
use gremlin_core::error::GremlinError;
use gremlin_core::event::InputType;
use gremlin_core::keys::Key;

use crate::facade::python_exception;
use crate::scripts_window::{
    Field, Handle, JoystickEvent, Kind, PyError, Res, ScriptsBackend, Val, VarInfo,
};

/// One script of the profile as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptRow {
    /// `str(script.path)`.
    pub path: String,
    /// `str(script.name)`.
    pub name: String,
    /// `str(script.shown_load_error)`.
    pub load_error: String,
    /// `script.starting`.
    pub starting: bool,
    /// The handles of `script.shown_variables.values()`.
    pub variables: Vec<Handle>,
}

/// The script host: the profile's scripts, their variables and the manager. Every call
/// raises as Python did: [`PyError`] holds the class name and text.
pub trait ScriptHost: Send + Sync {
    /// `len(manager.scripts)`.
    fn script_count(&self) -> usize;
    /// The script in a row; `None` for a row outside the list (Python's `IndexError`).
    fn script(&self, row: usize) -> Option<ScriptRow>;
    /// The model class a variable has; `None` for a class without one (`KeyError`).
    fn kind(&self, var: Handle) -> Option<Kind>;
    /// `manager.add_script(path)`.
    fn add_script(&self, path: &str) -> Res<()>;
    /// `manager.index_of(Path(path), name)`.
    fn index_of(&self, path: &str, name: &str) -> Res<i32>;
    /// `manager.remove_script(Path(path), name)`.
    fn remove_script(&self, path: &str, name: &str) -> Res<()>;
    /// `manager.rename_script(Path(path), old, new)`.
    fn rename_script(&self, path: &str, old_name: &str, new_name: &str) -> Res<()>;
    /// A "script finished starting" call on any thread; the host calls `handler` for each
    /// start (`user_script.start_notifier.started`).
    fn on_started(&self, handler: Arc<dyn Fn() + Send + Sync>);

    /// `(description, name, xml_tag, is_optional)`.
    fn info(&self, var: Handle) -> Res<VarInfo>;
    /// `variable.is_valid()`.
    fn is_valid(&self, var: Handle) -> Res<bool>;
    /// `variable.value` of a bool, float, int, string, mode or selection variable.
    fn value(&self, var: Handle) -> Res<Val>;
    /// `variable.value = value` (clamps, `ValueError` for text that is no option).
    fn set_value(&self, var: Handle, value: Val) -> Res<()>;
    /// `(min_value, max_value)`.
    fn range(&self, var: Handle) -> Res<(f64, f64)>;
    /// `SelectionVariable.options`.
    fn options(&self, var: Handle) -> Res<Vec<String>>;
    /// `variable.valid_types`.
    fn valid_types(&self, var: Handle) -> Res<Vec<InputType>>;
    /// The chosen key's name; none when no key is chosen.
    fn key_name(&self, var: Handle) -> Res<Option<String>>;
    /// `variable.value = key`.
    fn set_key(&self, var: Handle, key: &Key) -> Res<()>;
    /// `variable.value.label`.
    fn ld_label(&self, var: Handle) -> Res<String>;
    /// The control the variable shows now: its stored uid's control, else the saved type and
    /// number (`_shown_logical`).
    fn ld_shown(&self, var: Handle) -> Res<(InputType, i64)>;
    /// Points the variable at the control and stores that control's permanent id.
    fn ld_set(&self, var: Handle, input_type: InputType, input_id: i64) -> Res<()>;
    /// `variable.choices()` as (permanent id, label).
    fn osc_choices(&self, var: Handle) -> Res<Vec<(String, String)>>;
    /// `variable.is_missing()`.
    fn osc_is_missing(&self, var: Handle) -> Res<bool>;
    /// `variable.uid`.
    fn osc_uid(&self, var: Handle) -> Res<Option<String>>;
    /// `variable.uid = uid`.
    fn set_osc_uid(&self, var: Handle, uid: &str) -> Res<()>;
    /// `InputIdentifier(*variable.value).label`.
    fn physical_label(&self, var: Handle) -> Res<String>;
    /// `variable.value = (uuid, type, id)`; `guid` is the canonical hyphenated UUID.
    fn set_physical(&self, var: Handle, guid: &str, input_type: InputType, id: i64) -> Res<()>;
    /// `variable._input_type`.
    fn virtual_type(&self, var: Handle) -> Res<InputType>;
    /// `variable._input_type = type`.
    fn set_virtual_type(&self, var: Handle, input_type: InputType) -> Res<()>;
    /// `variable.input_id`.
    fn virtual_input_id(&self, var: Handle) -> Res<i64>;
    /// `variable._input_id = id`.
    fn set_virtual_input_id(&self, var: Handle, id: i64) -> Res<()>;
    /// `variable.vjoy_id`.
    fn vjoy_id(&self, var: Handle) -> Res<i64>;
    /// `variable._vjoy_id = id`.
    fn set_vjoy_id(&self, var: Handle, id: i64) -> Res<()>;
}

/// `keyboard.key_from_code` on the current keyboard layout (a `KeyboardError` for a scan
/// code Windows has no key for).
pub trait KeyLookup: Send + Sync {
    /// The key for a scan code and its extended flag.
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Result<Key, GremlinError>;
}

/// The Logical Device model's `InputIdentifier` QObjects (Python's today).
pub trait IdentifierObjects: Send + Sync {
    /// A new identifier for the control, a child of the QObject at `parent`; its address.
    fn create(&self, parent: usize, input_type: InputType, input_id: i64) -> Res<usize>;
    /// The type and number of the identifier at `address`.
    fn fields(&self, address: usize) -> Res<(InputType, i64)>;
}

/// The Scripts page's backend over the owners.
pub struct RustScriptsBackend {
    host: Arc<dyn ScriptHost>,
    keys: Arc<dyn KeyLookup>,
    identifiers: Arc<dyn IdentifierObjects>,
}

fn row_error() -> PyError {
    PyError::new("IndexError", "list index out of range")
}

/// A Python exception for an error of the program.
pub fn py_error(error: &GremlinError) -> PyError {
    PyError::new(python_exception(error).1, error.to_string())
}

/// `InputType.to_enum(text)`.
fn input_type(text: &str) -> Res<InputType> {
    InputType::from_name(text).map_err(|e| py_error(&e))
}

/// Python's `uuid.UUID(text)`: the canonical text, `ValueError` for anything but 32 hex digits
/// once `urn:uuid:`, braces and hyphens are taken out.
fn python_uuid(text: &str) -> Res<String> {
    let lower = text.to_lowercase();
    let bare = lower.strip_prefix("urn:").unwrap_or(&lower);
    let bare = bare.strip_prefix("uuid:").unwrap_or(bare);
    let hex: String = bare
        .trim_matches(['{', '}'])
        .chars()
        .filter(|c| *c != '-')
        .collect();
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PyError::new(
            "ValueError",
            "badly formed hexadecimal UUID string",
        ));
    }
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// `%XX` escapes as UTF-8 (`QUrl::toLocalFile`).
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `gremlin.ui.util.to_local_path(text)` as the path text `str(Path(...))` gives: a `file:`
/// address becomes its local file, anything else is the path as written; nothing is ".".
pub fn to_local_path(path_or_url: &str) -> String {
    let text = gremlin_core::pytext::strip(path_or_url);
    if text.is_empty() {
        return normalise_path("");
    }
    let Some(rest) = text.strip_prefix("file:") else {
        return normalise_path(text);
    };
    let (host, path) = match rest.strip_prefix("//") {
        Some(after) => match after.find('/') {
            Some(slash) => (&after[..slash], &after[slash..]),
            None => (after, ""),
        },
        None => ("", rest),
    };
    let path = percent_decoded(path.split(['?', '#']).next().unwrap_or(""));
    let drive = path.as_bytes();
    let path = if host.is_empty()
        && drive.len() >= 3
        && drive[0] == b'/'
        && drive[1].is_ascii_alphabetic()
        && drive[2] == b':'
    {
        path[1..].to_owned()
    } else {
        path
    };
    let local = if host.is_empty() {
        path
    } else {
        format!("//{host}{path}")
    };
    if local.is_empty() {
        return normalise_path("");
    }
    normalise_path(&local)
}

impl RustScriptsBackend {
    /// The backend over the owners.
    pub fn new(
        host: Arc<dyn ScriptHost>,
        keys: Arc<dyn KeyLookup>,
        identifiers: Arc<dyn IdentifierObjects>,
    ) -> Self {
        Self {
            host,
            keys,
            identifiers,
        }
    }

    fn row(&self, row: usize) -> Res<ScriptRow> {
        self.host.script(row).ok_or_else(row_error)
    }
}

impl ScriptsBackend for RustScriptsBackend {
    fn script_count(&self) -> usize {
        self.host.script_count()
    }

    fn script_text(&self, row: usize, field: Field) -> Res<String> {
        let script = self.row(row)?;
        Ok(match field {
            Field::Path => script.path,
            Field::Name => script.name,
            Field::LoadError => script.load_error,
        })
    }

    fn script_starting(&self, row: usize) -> Res<bool> {
        Ok(self.row(row)?.starting)
    }

    fn script_variables(&self, row: usize) -> Res<Vec<Handle>> {
        Ok(self.row(row)?.variables)
    }

    fn kind(&self, var: Handle) -> Res<Kind> {
        self.host
            .kind(var)
            .ok_or_else(|| PyError::new("KeyError", "kind"))
    }

    fn add_script(&self, qml_url: &str) -> Res<()> {
        self.host.add_script(&to_local_path(qml_url))
    }

    fn index_of(&self, path: &str, name: &str) -> Res<i32> {
        self.host.index_of(&normalise_path(path), name)
    }

    fn remove_script(&self, path: &str, name: &str) -> Res<()> {
        self.host.remove_script(&normalise_path(path), name)
    }

    fn rename_script(&self, path: &str, old_name: &str, new_name: &str) -> Res<()> {
        self.host
            .rename_script(&normalise_path(path), old_name, new_name)
    }

    fn info(&self, var: Handle) -> Res<VarInfo> {
        self.host.info(var)
    }

    fn is_valid(&self, var: Handle) -> Res<bool> {
        self.host.is_valid(var)
    }

    fn value(&self, var: Handle) -> Res<Val> {
        self.host.value(var)
    }

    fn set_value(&self, var: Handle, value: Val) -> Res<()> {
        self.host.set_value(var, value)
    }

    fn range(&self, var: Handle) -> Res<(f64, f64)> {
        self.host.range(var)
    }

    fn options(&self, var: Handle) -> Res<Vec<String>> {
        self.host.options(var)
    }

    fn valid_types(&self, var: Handle) -> Res<Vec<String>> {
        Ok(self
            .host
            .valid_types(var)?
            .into_iter()
            .map(|t| t.name().to_owned())
            .collect())
    }

    fn key_name(&self, var: Handle) -> Res<Option<String>> {
        self.host.key_name(var)
    }

    fn set_key(&self, var: Handle, identifier: &[i64]) -> Res<()> {
        let (Some(scan), Some(extended)) = (identifier.first(), identifier.get(1)) else {
            return Err(row_error());
        };
        let scan = u32::try_from(*scan)
            .map_err(|_| PyError::new("OverflowError", "can't convert negative int to unsigned"))?;
        let key = self
            .keys
            .key_from_code(scan, *extended != 0)
            .map_err(|e| py_error(&e))?;
        self.host.set_key(var, &key)
    }

    fn ld_label(&self, var: Handle) -> Res<String> {
        self.host.ld_label(var)
    }

    fn ld_shown(&self, var: Handle) -> Res<(String, i64)> {
        let (kind, id) = self.host.ld_shown(var)?;
        Ok((kind.name().to_owned(), id))
    }

    fn ld_choose(&self, var: Handle, kind: &str, input_id: i64) -> Res<bool> {
        let chosen = input_type(kind)?;
        if !self.host.valid_types(var)?.contains(&chosen) {
            return Ok(false);
        }
        self.host.ld_set(var, chosen, input_id)?;
        Ok(true)
    }

    fn identifier_object(&self, parent: usize, kind: &str, input_id: i64) -> Res<usize> {
        self.identifiers.create(parent, input_type(kind)?, input_id)
    }

    fn identifier_fields(&self, address: usize) -> Res<(String, i64)> {
        let (kind, id) = self.identifiers.fields(address)?;
        Ok((kind.name().to_owned(), id))
    }

    fn osc_choices(&self, var: Handle) -> Res<Vec<(String, String)>> {
        self.host.osc_choices(var)
    }

    fn osc_is_missing(&self, var: Handle) -> Res<bool> {
        self.host.osc_is_missing(var)
    }

    fn osc_uid(&self, var: Handle) -> Res<Option<String>> {
        self.host.osc_uid(var)
    }

    fn set_osc_uid(&self, var: Handle, uid: &str) -> Res<()> {
        self.host.set_osc_uid(var, uid)
    }

    fn physical_label(&self, var: Handle) -> Res<String> {
        self.host.physical_label(var)
    }

    fn set_physical(&self, var: Handle, event: &JoystickEvent) -> Res<()> {
        let guid = python_uuid(&event.device_guid)?;
        let kind = input_type(&event.event_type)?;
        self.host.set_physical(var, &guid, kind, event.identifier)
    }

    fn canonical_input_type(&self, text: &str) -> Res<String> {
        Ok(input_type(text)?.name().to_owned())
    }

    fn virtual_type(&self, var: Handle) -> Res<String> {
        Ok(self.host.virtual_type(var)?.name().to_owned())
    }

    fn set_virtual_type(&self, var: Handle, kind: &str) -> Res<()> {
        self.host.set_virtual_type(var, input_type(kind)?)
    }

    fn virtual_input_id(&self, var: Handle) -> Res<i64> {
        self.host.virtual_input_id(var)
    }

    fn set_virtual_input_id(&self, var: Handle, id: i64) -> Res<()> {
        self.host.set_virtual_input_id(var, id)
    }

    fn vjoy_id(&self, var: Handle) -> Res<i64> {
        self.host.vjoy_id(var)
    }

    fn set_vjoy_id(&self, var: Handle, id: i64) -> Res<()> {
        self.host.set_vjoy_id(var, id)
    }
}

/// The program's wiring: installs `backend` as the Scripts page's backend and makes every
/// model show its rows again when a script finishes starting
/// (`user_script.start_notifier.started`).
#[cfg(feature = "qt_base")]
pub fn install(backend: &Arc<RustScriptsBackend>) {
    crate::scripts_window::set_backend(backend.clone());
    backend
        .host
        .on_started(Arc::new(crate::scripts_model::started));
}

/// What the program supplies for the Scripts page: the scripts owner (over the one open
/// profile, J3), the label of a physical input, the key tables and the identifier objects.
pub struct ScriptsParts {
    pub list: gremlin_core::script_list::ScriptList,
    pub labels: Arc<dyn owner::PhysicalLabels>,
    pub keys: Arc<dyn KeyLookup>,
    pub identifiers: Arc<dyn IdentifierObjects>,
}

impl RustScriptsBackend {
    /// The backend over the program's scripts owner.
    pub fn from_parts(parts: ScriptsParts) -> Arc<Self> {
        let host = Arc::new(owner::OwnerHost::new(parts.list, parts.labels));
        Arc::new(Self::new(host, parts.keys, parts.identifiers))
    }
}

pub mod owner;

#[cfg(test)]
mod tests;
