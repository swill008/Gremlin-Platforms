// SPDX-License-Identifier: GPL-3.0-only

//! What the OSC page's model does to OSC's rows (`gremlin/ui/osc_device_model.py`: the module
//! functions `normalize_settings`, `deadzone_error`, `row_fields`, `find_duplicate`,
//! `settings_of`, `add_input`, `import_text`, `parse_import_line`, `update_settings`,
//! `companion_actions`, `companion_text`, `seen_addresses`, `seen_matching`, and the model's
//! slots `createConfiguredInput`, `createMappedInput`, `importInputs`). Each runs on the rows
//! whole (one lock); the notices go out after, in Python's order: the edit is named, then
//! `oscDeviceModified`; a refused add says `showError`. The screen's own part (resetting the
//! list, selecting the input it is told about) is the caller's.
//!
//! The TouchOSC import (`touchosc_rows`, `touchosc_preview`, `import_touchosc`, the slots
//! `previewTouchOsc` / `importTouchOsc`) is in `tosc.rs` over `osc_tosc`'s reader.
//!
//! Bulk capture is `osc_bulk.rs`.
//!
//! Not here: the import file reader (`read_import_text`: it reads a file and does not touch
//! the rows) and the Listen slots (the runtime's).

use std::fmt::Write as _;

use serde_json::{Map, Value};

use crate::error::Quiet;
use crate::event::InputType;
use crate::notices::{Notice, Origin};
use crate::osc;
use crate::osc_device::OscDevice;
use crate::osc_files::{self, OscResult};
use crate::osc_rows::{
    float_of, match_key_of, py_int, to_enum, truthy, type_of_mode, value_str, OscRow, OscRows,
    RowError, ENC_ACCELS, ENC_FORMATS, ENC_OUTPUTS, MODES,
};
use crate::pytext;
use crate::trace::{OscArea, OscOpts, Tracer};

mod tosc;
pub use tosc::touchosc_rows;

/// `TYPE_LOCKED`.
pub const TYPE_LOCKED: &str =
    "Remove this input's actions first: an axis and a button use different actions.";
/// `DEADZONE_LIMIT`.
pub const DEADZONE_LIMIT: f64 = 0.99;
/// `COMPANION_SOURCE_PORT`.
pub const COMPANION_SOURCE_PORT: i64 = 9001;
/// `PATTERN_COMPANION_NOTE`.
pub const PATTERN_COMPANION_NOTE: &str = "Companion sends exact addresses; set one per button.";

/// What the Add and Import windows give back about an input: Python's `(row, error)`.
pub type Added = (Option<OscRow>, String);

/// `str(value or "")`.
fn text_or_empty(value: Option<&Value>) -> String {
    match value {
        Some(v) if truthy(v) => value_str(v),
        _ => String::new(),
    }
}

/// `_opt_float(value, default)`: `float(value)`, or the default when Python's raises.
fn opt_float(value: &Value, default: f64) -> f64 {
    match value {
        Value::Bool(b) => f64::from(u8::from(*b)),
        other => float_of(other).unwrap_or(default),
    }
}

fn float_json(f: f64) -> Value {
    osc_files::float_value(f)
}

/// `str(value or "").strip().lower()` of a setting.
fn clean_word(value: &Value) -> String {
    pytext::lower(pytext::strip(&text_or_empty(Some(value))))
}

/// `normalize_settings(raw)`: a QVariantMap from QML as the row's settings fields. Keys left
/// out are not returned, so an update only touches what was sent.
pub fn normalize_settings(src: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(v) = src.get("mode") {
        let word = pytext::lower(pytext::strip(&if truthy(v) {
            value_str(v)
        } else {
            "button".to_owned()
        }));
        out.insert(
            "mode".into(),
            Value::from(if MODES.contains(&word.as_str()) {
                word
            } else {
                "button".to_owned()
            }),
        );
    }
    if let Some(v) = src.get("cmd_mode") {
        let is_data = pytext::lower(&value_str(v)) == "data";
        out.insert(
            "cmd_mode".into(),
            Value::from(if is_data { "data" } else { "message" }),
        );
    }
    if let Some(v) = src.get("data") {
        let items: Vec<Value> = match v {
            Value::Null => Vec::new(),
            Value::String(text) => text
                .split(',')
                .map(|part| pytext::strip(part).to_owned())
                .filter(|part| !part.is_empty())
                .map(Value::from)
                .collect(),
            Value::Array(list) => list.iter().map(|i| Value::from(value_str(i))).collect(),
            Value::Object(map) => map.keys().cloned().map(Value::from).collect(),
            _ => Vec::new(),
        };
        out.insert("data".into(), Value::Array(items));
    }
    if let Some(v) = src.get("source") {
        out.insert(
            "source".into(),
            Value::from(py_int(v).map_or(0, |n| n.max(0))),
        );
    }
    if let Some(v) = src.get("range_min") {
        out.insert("range_min".into(), float_json(opt_float(v, 0.0)));
    }
    if let Some(v) = src.get("range_max") {
        out.insert("range_max".into(), float_json(opt_float(v, 1.0)));
    }
    if let Some(v) = src.get("trigger") {
        let empty = v.is_null() || v.as_str() == Some("");
        out.insert(
            "trigger".into(),
            if empty {
                Value::Null
            } else {
                Value::Bool(truthy(v))
            },
        );
    }
    if let Some(v) = src.get("delay_ms") {
        let empty = v.is_null() || v.as_str() == Some("");
        out.insert(
            "delay_ms".into(),
            if empty {
                Value::Null
            } else {
                py_int(v).map_or(Value::Null, |n| Value::from(n.max(0)))
            },
        );
    }
    if let Some(v) = src.get("enc_format") {
        let word = clean_word(v);
        out.insert(
            "enc_format".into(),
            Value::from(if ENC_FORMATS.contains(&word.as_str()) {
                word
            } else {
                "auto".to_owned()
            }),
        );
    }
    if let Some(v) = src.get("enc_step") {
        let step = opt_float(v, 0.05);
        out.insert(
            "enc_step".into(),
            float_json(if step > 0.0 { step } else { 0.05 }),
        );
    }
    if let Some(v) = src.get("enc_output") {
        let word = clean_word(v);
        out.insert(
            "enc_output".into(),
            Value::from(if ENC_OUTPUTS.contains(&word.as_str()) {
                word
            } else {
                "axis".to_owned()
            }),
        );
    }
    if let Some(v) = src.get("enc_accel") {
        let word = clean_word(v);
        out.insert(
            "enc_accel".into(),
            Value::from(if ENC_ACCELS.contains(&word.as_str()) {
                word
            } else {
                "off".to_owned()
            }),
        );
    }
    if let Some(v) = src.get("invert") {
        out.insert("invert".into(), Value::Bool(truthy(v)));
    }
    for name in ["deadzone_low", "deadzone_high"] {
        if let Some(v) = src.get(name) {
            out.insert(name.into(), float_json(opt_float(v, 0.0)));
        }
    }
    out
}

/// `deadzone_error(low, high)`: "" or why a centre deadzone (low..high) is refused.
pub fn deadzone_error(low: f64, high: f64) -> String {
    if !(-DEADZONE_LIMIT..=0.0).contains(&low) {
        return "Deadzone low must be a number from -0.99 to 0.".to_owned();
    }
    if !(0.0..=DEADZONE_LIMIT).contains(&high) {
        return "Deadzone high must be a number from 0 to 0.99.".to_owned();
    }
    String::new()
}

/// `row_fields(fields, current)`: `normalize_settings` output as the row's fields:
/// `deadzone_low` / `deadzone_high` merged with the input's current deadzone into
/// "deadzone".
pub fn row_fields(fields: &Map<String, Value>, current: (f64, f64)) -> Map<String, Value> {
    let split = ["deadzone_low", "deadzone_high"];
    let mut out: Map<String, Value> = fields
        .iter()
        .filter(|(k, _)| !split.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if split.iter().any(|k| fields.contains_key(*k)) {
        let part_of = |name: &str, held: f64| {
            fields
                .get(name)
                .map_or(held, |v| float_of(v).unwrap_or(held))
        };
        out.insert(
            "deadzone".into(),
            Value::Array(vec![
                float_json(part_of("deadzone_low", current.0)),
                float_json(part_of("deadzone_high", current.1)),
            ]),
        );
    }
    out
}

/// `is_axis_input(mode, enc_output)`: axis inputs (Invert and deadzone apply): Axis, and an
/// Encoder driving an axis.
pub fn is_axis_input(mode: &str, enc_output: &str) -> bool {
    mode == "axis" || (mode == "encoder" && enc_output == "axis")
}

/// `settings_of(row)`: the row's settings as the page edits them.
pub fn settings_of(row: &OscRow) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("mode".into(), row.mode.clone().into());
    m.insert("cmd_mode".into(), row.cmd_mode.clone().into());
    m.insert(
        "data".into(),
        Value::Array(row.data.iter().cloned().map(Value::from).collect()),
    );
    m.insert("source".into(), row.source.into());
    m.insert("range_min".into(), float_json(row.range_min));
    m.insert("range_max".into(), float_json(row.range_max));
    m.insert(
        "trigger".into(),
        row.trigger.map_or(Value::Null, Value::Bool),
    );
    m.insert(
        "delay_ms".into(),
        row.delay_ms.map_or(Value::Null, Value::from),
    );
    m.insert("enc_format".into(), row.enc_format.clone().into());
    m.insert("enc_step".into(), float_json(row.enc_step));
    m.insert("enc_output".into(), row.enc_output.clone().into());
    m.insert("enc_accel".into(), row.enc_accel.clone().into());
    m.insert("invert".into(), row.invert.into());
    m.insert("deadzone_low".into(), float_json(row.deadzone.0));
    m.insert("deadzone_high".into(), float_json(row.deadzone.1));
    m
}

fn strings_of(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| a.iter().map(value_str).collect())
        .unwrap_or_default()
}

/// `find_duplicate(address, settings, skip_uid)`: the row that would answer the same messages
/// (`OscRow.match_key`).
pub fn find_duplicate(
    rows: &OscRows,
    address: &str,
    settings: &Map<String, Value>,
    skip_uid: &str,
) -> Option<OscRow> {
    let cmd_mode = settings
        .get("cmd_mode")
        .map_or_else(|| "message".to_owned(), value_str);
    let source = settings
        .get("source")
        .and_then(|v| py_int(v).ok())
        .unwrap_or(0);
    let key = match_key_of(
        address,
        &cmd_mode,
        &strings_of(settings.get("data")),
        source,
    );
    rows.rows()
        .into_iter()
        .find(|r| r.uid.as_str() != Some(skip_uid) && r.match_key() == key)
}

/// What stops `settings` from becoming a new input: a refused address, an input that
/// already answers it (returned with the reason) or a bad dead zone. The Add window asks it
/// before it closes (82), and [`add_input_in`] before it adds.
pub fn new_input_problem(
    rows: &OscRows,
    settings: &Map<String, Value>,
) -> Option<(Option<OscRow>, String)> {
    let address = pytext::strip(&text_or_empty(settings.get("address"))).to_owned();
    let mut fields = normalize_settings(settings);
    if !fields.contains_key("mode") {
        fields.insert("mode".into(), Value::from("button"));
    }
    let error = osc::check(&address, true);
    if !error.is_empty() {
        return Some((None, error));
    }
    if let Some(existing) = find_duplicate(rows, &address, &fields, "") {
        return Some((Some(existing), format!("{address} is already in the list.")));
    }
    let fields = row_fields(&fields, (0.0, 0.0));
    let mode = fields.get("mode").map(value_str).unwrap_or_default();
    let enc_output = fields
        .get("enc_output")
        .map_or_else(|| "axis".to_owned(), value_str);
    if is_axis_input(&mode, &enc_output) {
        if let Some(Value::Array(zone)) = fields.get("deadzone") {
            let at = |i: usize| zone.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let error = deadzone_error(at(0), at(1));
            if !error.is_empty() {
                return Some((None, error));
            }
        }
    }
    None
}

/// `add_input(settings)` on the rows: (the row, "") or (the existing row or None, the error).
pub fn add_input_in(rows: &mut OscRows, tracer: &Tracer, settings: &Map<String, Value>) -> Added {
    if let Some(problem) = new_input_problem(rows, settings) {
        return problem;
    }
    let address = pytext::strip(&text_or_empty(settings.get("address"))).to_owned();
    let mut fields = normalize_settings(settings);
    if !fields.contains_key("mode") {
        fields.insert("mode".into(), Value::from("button"));
    }
    let mut fields = row_fields(&fields, (0.0, 0.0));
    let mode = fields.get("mode").map(value_str).unwrap_or_default();
    let enc_output = fields
        .get("enc_output")
        .map_or_else(|| "axis".to_owned(), value_str);
    if !is_axis_input(&mode, &enc_output) {
        fields.shift_remove("invert");
        fields.shift_remove("deadzone");
    }
    // The reason is returned to the window; no error log for it.
    let _quiet = Quiet::enter();
    let input_type = type_of_mode(&mode, &enc_output);
    match rows.create(input_type, &address, None, None, &fields) {
        Ok(row) => (Some(row), String::new()),
        Err(error) => {
            tracer.osc(
                OscArea::Setup,
                &format!("{address} not added: {}", error.value),
                OscOpts {
                    blocked: true,
                    ..OscOpts::default()
                },
            );
            (None, error.to_string())
        }
    }
}

/// `splitlines()`: Python's line ends (`\n`, `\r`, `\r\n`, `\v`, `\f`, the separators).
fn py_splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        ) {
            lines.push(&text[start..at]);
            let mut end = at + c.len_utf8();
            if c == '\r' && chars.peek().is_some_and(|(_, n)| *n == '\n') {
                chars.next();
                end += 1;
            }
            start = end;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// What an import line's type suffix gives: (settings, note).
fn suffix_settings(suffix: &str) -> Option<Map<String, Value>> {
    let pairs: &[(&str, Value)] = match suffix {
        "" | "B" => &[("mode", Value::from("button"))],
        "A" => &[("mode", Value::from("axis"))],
        "BNP" => &[
            ("mode", Value::from("button")),
            ("trigger", Value::Bool(true)),
        ],
        "C" => &[("mode", Value::from("change"))],
        "E" => &[
            ("mode", Value::from("encoder")),
            ("enc_format", Value::from("auto")),
            ("enc_output", Value::from("axis")),
        ],
        _ => return None,
    };
    Some(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// `parse_import_line(line)`: (address, settings, note) for one import line, None if it holds
/// no address. The separator is a space or a comma.
pub fn parse_import_line(line: &str) -> Option<(String, Map<String, Value>, Option<String>)> {
    let text = pytext::strip(line);
    let rest = text.strip_prefix('/')?;
    let addr_len = rest
        .char_indices()
        .find(|(_, c)| pytext::is_space(*c) || *c == ',')
        .map_or(rest.len(), |(i, _)| i);
    if addr_len == 0 {
        return None;
    }
    let address = &text[..=addr_len];
    let tail = &text[1 + addr_len..];
    // `\s*(?:[,\s]\s*(?P<rest>.*))?$`: the spaces, one comma, the spaces, the rest.
    let mut tail = tail.trim_start_matches(pytext::is_space);
    if let Some(after) = tail.strip_prefix(',') {
        tail = after.trim_start_matches(pytext::is_space);
    }
    let suffix = pytext::strip(pytext::strip(tail).trim_matches(',')).to_owned();
    match suffix_settings(&pytext::upper(&suffix)) {
        Some(settings) => Some((address.to_owned(), settings, None)),
        None => Some((
            address.to_owned(),
            Map::from_iter([("mode".to_owned(), Value::from("button"))]),
            Some(format!("unknown type '{suffix}', added as a button")),
        )),
    }
}

/// `import_text(text)` on the rows: the rows added, and "Added N, skipped M" plus notes.
pub fn import_text_in(rows: &mut OscRows, tracer: &Tracer, text: &str) -> (Vec<OscRow>, String) {
    let mut added: Vec<OscRow> = Vec::new();
    let mut skipped = 0;
    let mut notes: Vec<String> = Vec::new();
    for raw in py_splitlines(text) {
        if pytext::strip(raw).is_empty() {
            continue;
        }
        let Some((address, settings, note)) = parse_import_line(raw) else {
            skipped += 1;
            notes.push(format!(
                "'{}': not an OSC address, skipped",
                pytext::strip(raw)
            ));
            continue;
        };
        let mut given = Map::new();
        given.insert("address".into(), Value::from(address));
        given.extend(settings);
        let (row, error) = add_input_in(rows, tracer, &given);
        match row {
            Some(row) if error.is_empty() => {
                added.push(row);
                if let Some(note) = note {
                    notes.push(format!("'{}': {note}", pytext::strip(raw)));
                }
            }
            _ => skipped += 1,
        }
    }
    let mut lines = vec![format!("Added {}, skipped {skipped}", added.len())];
    lines.extend(notes);
    (added, lines.join("\n"))
}

/// What a page edit asks the page to do (the model's slot results).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddOutcome {
    /// The slot's answer: an input was added.
    pub added: bool,
    /// The input the page selects (`inputAdded`): the new one, or the one already there.
    pub select: Option<String>,
}

fn uid_text(row: &OscRow) -> String {
    value_str(&row.uid)
}

impl OscDevice {
    /// `find_duplicate(address, settings, skip_uid)`.
    pub fn find_duplicate(
        &self,
        address: &str,
        settings: &Map<String, Value>,
        skip_uid: &str,
    ) -> Option<OscRow> {
        self.with_rows(|rows| find_duplicate(rows, address, settings, skip_uid))
    }

    /// What stops these settings from becoming a new input, "" when nothing does (the Add
    /// window asks it before it closes).
    pub fn new_input_problem(&self, settings: &Map<String, Value>) -> String {
        self.with_rows(|rows| {
            new_input_problem(rows, settings).map_or_else(String::new, |(_, why)| why)
        })
    }

    /// `add_input(settings)`: add one row; (row, "") or (existing row or None, error).
    pub fn add_input(&self, settings: &Map<String, Value>) -> Added {
        self.with_rows(|rows| add_input_in(rows, &self.tracer, settings))
    }

    /// `import_text(text)`: add one input per line.
    pub fn import_text(&self, text: &str) -> (Vec<OscRow>, String) {
        self.with_rows(|rows| import_text_in(rows, &self.tracer, text))
    }

    /// `update_settings(uid, src)`: apply the given settings (and "address", when given) to
    /// one input; keys left out stay as they are. "" or the error.
    pub fn update_settings(&self, uid: &str, src: &Map<String, Value>) -> String {
        self.with_rows(|rows| self.update_settings_in(rows, uid, src))
    }

    fn update_settings_in(
        &self,
        rows: &mut OscRows,
        uid: &str,
        src: &Map<String, Value>,
    ) -> String {
        let Some(row) = rows.by_uid(uid).cloned() else {
            return "That input isn't there anymore.".to_owned();
        };
        let fields = normalize_settings(src);
        let address = match src.get("address") {
            None => row.label.clone(),
            Some(v) => text_or_empty(Some(v)),
        };
        let address = pytext::strip(&address).to_owned();
        let error = osc::check(&address, true);
        if !error.is_empty() {
            return error;
        }
        let mut merged = settings_of(&row);
        merged.extend(fields.clone());
        let mode = merged.get("mode").map(value_str).unwrap_or_default();
        let enc_output = merged.get("enc_output").map(value_str).unwrap_or_default();
        let new_type = type_of_mode(&mode, &enc_output);
        if new_type != row.input_type && self.ports.has_actions(row.input_type, row.input_id) {
            return TYPE_LOCKED.to_owned();
        }
        if find_duplicate(rows, &address, &merged, uid).is_some() {
            return format!("{address} is already in the list.");
        }
        let mut fields = row_fields(&fields, row.deadzone);
        if !is_axis_input(&mode, &enc_output) {
            // Shaping is for axis inputs only.
            fields.shift_remove("invert");
            fields.shift_remove("deadzone");
        } else if let Some(Value::Array(zone)) = fields.get("deadzone") {
            let at = |i: usize| zone.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let error = deadzone_error(at(0), at(1));
            if !error.is_empty() {
                return error;
            }
        }
        let mut done = || -> Result<(), RowError> {
            if address != row.label {
                rows.set_label(uid, &address)?;
            }
            if !fields.is_empty() {
                rows.update(uid, &fields)?;
            }
            Ok(())
        };
        match done() {
            Ok(()) => String::new(),
            Err(error) => error.to_string(),
        }
    }

    /// The model's `createConfiguredInput(settings)`: adds an input with the Add window's
    /// settings. A refusal says `showError`; the input already there is selected; an added
    /// input is named ("Add <address>") and announced.
    pub fn create_configured_input(&self, settings: &Map<String, Value>) -> AddOutcome {
        let (row, error) = self.add_input(settings);
        let Some(row) = row else {
            if !error.is_empty() {
                self.hub.send(
                    Notice::ShowError {
                        message: "Could not add the OSC input.".to_owned(),
                        details: error,
                    },
                    Origin::Rust,
                );
            }
            return AddOutcome::default();
        };
        if !error.is_empty() {
            return AddOutcome {
                added: false,
                select: Some(uid_text(&row)),
            };
        }
        self.announce(&format!("Add {}", row.label));
        AddOutcome {
            added: true,
            select: Some(uid_text(&row)),
        }
    }

    /// The model's `createMappedInput(type, label)`: the address is made when blank
    /// ("/osc/button/3"). Err: a type name the program does not know.
    pub fn create_mapped_input(&self, type_str: &str, label: &str) -> Result<AddOutcome, RowError> {
        let Some(input_type) = to_enum(type_str) else {
            return Err(RowError::new("Invalid type in lookup".to_owned()));
        };
        let mut address = pytext::strip(label).to_owned();
        if address.is_empty() {
            let number = self.with_rows(|rows| {
                let used: Vec<i64> = rows
                    .rows()
                    .iter()
                    .filter(|r| r.input_type == input_type)
                    .map(|r| r.input_id)
                    .collect();
                (1..).find(|n| !used.contains(n)).unwrap_or(1)
            });
            let kind = if input_type == InputType::JoystickAxis {
                "axis"
            } else {
                "button"
            };
            address = format!("/osc/{kind}/{number}");
        }
        let mut given = Map::new();
        given.insert("address".into(), Value::from(address));
        given.insert(
            "mode".into(),
            Value::from(if input_type == InputType::JoystickAxis {
                "axis"
            } else {
                "button"
            }),
        );
        Ok(self.create_configured_input(&given))
    }

    /// The model's `importInputs(text)`: adds one input per line; the answer text, and the
    /// input to select (the last one added). One page Undo step.
    pub fn import_inputs(&self, text: &str) -> (String, Option<String>) {
        let (added, result) = self.import_text(text);
        let Some(last) = added.last() else {
            return (result, None);
        };
        let label = if added.len() == 1 {
            format!("Import {}", added[0].label)
        } else {
            format!("Import {} inputs", added.len())
        };
        self.announce(&label);
        (result, Some(uid_text(last)))
    }

    /// `seen_addresses()`: incoming addresses in the OSC Monitor's recent traffic, newest
    /// first, each once (casefolded duplicates dropped).
    pub fn seen_addresses(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for (direction, address) in self.ports.traffic().into_iter().rev() {
            if direction != "in" {
                continue;
            }
            let folded = pytext::casefold(&address);
            if !address.is_empty() && !seen.contains(&folded) {
                seen.push(folded);
                out.push(address);
            }
        }
        out
    }

    /// `seen_matching(address, seen)`: the seen addresses an input address answers: those a
    /// pattern matches, or the one equal to an exact address (any case). Empty for a blank
    /// or bad address.
    pub fn seen_matching(&self, address: &str, seen: Option<&[String]>) -> Vec<String> {
        let text = pytext::strip(address);
        if text.is_empty() || !osc::check(text, true).is_empty() {
            return Vec::new();
        }
        let owned;
        let seen = match seen {
            Some(list) => list,
            None => {
                owned = self.seen_addresses();
                &owned
            }
        };
        if osc::is_pattern(text) {
            seen.iter()
                .filter(|a| osc::matches(text, a).unwrap_or(false))
                .cloned()
                .collect()
        } else {
            let folded = pytext::casefold(text);
            seen.iter()
                .filter(|a| pytext::casefold(a) == folded)
                .cloned()
                .collect()
        }
    }

    /// `companion_text(row)`: plain text to set up Companion for one input. Err: the file's
    /// server settings could not be read.
    pub fn companion_text(&self, row: &OscRow) -> OscResult<String> {
        let server = self.files.read_server()?;
        let mut address = None;
        let mut note: Vec<String> = Vec::new();
        if row.is_pattern() {
            // Companion sends one exact address per button.
            let found = self.seen_matching(&row.label, None);
            address = Some(
                found
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("<an address matching {}>", row.label)),
            );
            note = vec![String::new(), PATTERN_COMPANION_NOTE.to_owned()];
        }
        let host = text_or_empty(server.get("host"));
        let port = server
            .get("port")
            .map_or_else(|| "None".to_owned(), value_str);
        let mut lines = vec![
            format!("Companion: Generic OSC connection for {}", row.label),
            format!(
                "Target Hostname or IP: {} (127.0.0.1 if Companion runs on this PC)",
                self.companion_host(&host)
            ),
            format!("Target Port: {port}"),
            "Protocol: UDP".to_owned(),
            "Listen for Feedback: on".to_owned(),
            format!("Source Port: {COMPANION_SOURCE_PORT}"),
            String::new(),
            "Key actions:".to_owned(),
        ];
        lines.extend(companion_actions(row, address.as_deref()));
        lines.extend(note);
        Ok(lines.join("\n"))
    }

    /// `_companion_host(bound)`: the address Companion sends to: the server's own address when
    /// it is bound to one, else this PC's first non-loopback IPv4, else 127.0.0.1.
    fn companion_host(&self, bound: &str) -> String {
        if !bound.is_empty() && bound != "0.0.0.0" && bound != "localhost" {
            return bound.to_owned();
        }
        for ip in self.ports.pc_addresses() {
            if ip != "127.0.0.1" && ip != "0.0.0.0" {
                return ip;
            }
        }
        "127.0.0.1".to_owned()
    }
}

/// `f"{value:g}"`.
pub fn fmt_g(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    // Six significant digits; the exponent after rounding picks the form.
    let sci = format!("{value:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let strip = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", strip(mantissa), exp.abs());
    }
    let decimals = usize::try_from(5 - exp).unwrap_or(0);
    strip(&format!("{value:.decimals$}"))
}

/// `companion_actions(row, address)`: the Generic OSC key actions that drive this input
/// (`address`: the one to send, for a pattern input).
pub fn companion_actions(row: &OscRow, address: Option<&str>) -> Vec<String> {
    let addr = address.filter(|a| !a.is_empty()).unwrap_or(&row.label);
    if row.cmd_mode == "data" {
        let mut data = row.data.join(" ");
        if data.is_empty() {
            data = "<values>".to_owned();
        }
        return vec![format!(
            "Press: Send message with multiple arguments {addr} {data}"
        )];
    }
    if row.mode == "axis" {
        let mut span = String::new();
        let _ = write!(span, "{}..{}", fmt_g(row.range_min), fmt_g(row.range_max));
        return vec![format!("Press: Send float {addr} <value {span}>")];
    }
    if row.mode == "encoder" {
        let (right, left) = if row.enc_format == "signed" {
            ("1", "-1")
        } else {
            ("1", "0")
        };
        return vec![
            format!("Rotate right: Send integer {addr} {right}"),
            format!("Rotate left: Send integer {addr} {left}"),
        ];
    }
    if row.trigger == Some(true) {
        return vec![format!("Press: Send message without arguments {addr}")];
    }
    if row.mode == "change" {
        return vec![format!(
            "Press: Send integer {addr} <a value> (fires each time the value differs from the last)"
        )];
    }
    vec![
        format!("Press: Send integer {addr} 1"),
        format!("Release: Send integer {addr} 0"),
    ]
}

#[cfg(test)]
mod tests;
