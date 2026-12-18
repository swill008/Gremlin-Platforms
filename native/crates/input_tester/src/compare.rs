// SPDX-License-Identifier: GPL-3.0-only

//! Seen devices against Gremlin-Platforms' `expected.json` (Python `gremlin/input_tester/compare.py`,
//! contract items 3-5, 7). The words are the Python tester's, character for character.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::devices::{Kind, SeenDevice, VJOY_PID, VJOY_VID};
use crate::pytext::{casefold, int_or_zero, norm_name, py_str, to_int, truthy};
use crate::timefmt::{self, LocalMicros};

pub const EXPECTED_NAME: &str = "expected.json";

pub const PLAIN_LINE: &str = "To compare against what Gremlin-Platforms expects, open this window from Tools › Viewers › Input Tester… in Gremlin-Platforms.";
pub const STEAM_LINE: &str = "Steam is running and can see your sticks, so Steam Input may pass them to other programs. Add steam.exe to HidHide's Block list, or turn off Steam Input for your game.";

pub const SECTION_STICKS: &str = "YOUR CONTROLLERS";
pub const SECTION_VJOY: &str = "GREMLIN-PLATFORMS' VIRTUAL JOYSTICKS (vJoy)";
pub const SECTION_XBOX: &str = "XBOX CONTROLLERS";
pub const SECTION_ORDER: [&str; 3] = [SECTION_STICKS, SECTION_VJOY, SECTION_XBOX];

pub const PASS_HEAD: &str = "✓ Pass: programs see only what they should";
pub const FAIL_HEAD: &str = "✗ Problem:";

pub const TAG_HIDDEN: &str = "Hidden from programs";
pub const TAG_VISIBLE: &str = "Programs can see it";
pub const TAG_UNUSED: &str = "Programs can see it · not in use";
pub const TAG_BAD: &str = "Programs can see it: should be hidden";
pub const TAG_MISSING: &str = "Programs can't see it: should be shown";
pub const TAG_UNKNOWN: &str = "Not set up in Gremlin-Platforms";

pub const DETAIL_HIDDEN: &str = "Hidden from programs, so there's nothing to show.";
pub const DETAIL_MISSING: &str = "Programs can't see this device, but they should.";
pub const DETAIL_NOT_SEEN: &str = "This window can't see it.";

pub const SHOULD_HIDDEN: &str = "Should be: hidden from programs";
pub const SHOULD_VISIBLE: &str = "Should be: seen by programs";

pub const HINT_BAD: &str = "Tick it on Gremlin-Platforms' HidHide page, then press Restart tester.";
pub const HINT_MISSING: &str =
    "Check it's plugged in and that Gremlin-Platforms' output for it is on.";

/// One row of the device list.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// `stick`, `vjoy`, `xbox` or `other`.
    pub kind: &'static str,
    pub name: String,
    /// `hidden`, `visible` or "" for none; `None` when expected.json said `null`
    /// (result.json then writes `null`).
    pub expect: Option<String>,
    pub seen: bool,
    /// `ok`, `bad`, `missing`, `unknown` or "".
    pub verdict: &'static str,
    /// The seen device's key, else `exp:<kind>:<n>`.
    pub key: String,
    pub section: &'static str,
    pub windows_name: String,
    pub in_gremlin: String,
    pub ids: String,
    pub used: bool,
    pub device: Option<SeenDevice>,
    pub feeds: String,
}

impl Row {
    fn expects(&self, word: &str) -> bool {
        self.expect.as_deref() == Some(word)
    }

    pub fn tag(&self) -> &'static str {
        match self.verdict {
            "bad" => TAG_BAD,
            "missing" => TAG_MISSING,
            "unknown" => TAG_UNKNOWN,
            "ok" => {
                if self.expects("hidden") {
                    TAG_HIDDEN
                } else if self.used {
                    TAG_VISIBLE
                } else {
                    TAG_UNUSED
                }
            }
            _ => "",
        }
    }

    /// The line in place of live values when this window doesn't see it.
    pub fn detail(&self) -> &'static str {
        if self.seen {
            return "";
        }
        if self.verdict == "ok" && self.expects("hidden") {
            return DETAIL_HIDDEN;
        }
        if self.verdict == "missing" {
            return DETAIL_MISSING;
        }
        DETAIL_NOT_SEEN
    }

    pub fn should_be(&self) -> &'static str {
        match self.expect.as_deref() {
            Some("hidden") => SHOULD_HIDDEN,
            Some("visible") => SHOULD_VISIBLE,
            _ => "",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.verdict {
            "bad" => HINT_BAD,
            "missing" => HINT_MISSING,
            _ => "",
        }
    }
}

/// The overall result.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    /// `pass`, `fail` or `none`.
    pub verdict: &'static str,
    pub summary: String,
    pub rows: Vec<Row>,
    pub steam_running: bool,
    pub steam_on_list: bool,
    pub steam_warning: &'static str,
    pub context: String,
}

impl Verdict {
    /// Nothing compared yet (Python `Verdict("none", "", [])`).
    pub fn none() -> Self {
        Self {
            verdict: "none",
            summary: String::new(),
            rows: Vec::new(),
            steam_running: false,
            steam_on_list: false,
            steam_warning: "",
            context: PLAIN_LINE.to_owned(),
        }
    }
}

/// `expected.json`'s path under the data folder.
pub fn expected_path(gremlin_dir: &Path) -> PathBuf {
    gremlin_dir.join("tester").join(EXPECTED_NAME)
}

/// `(expected.json, "")` or `(None, why it can't be used)`; `(None, "")` when there is
/// no file. The shape is checked here so [`compare`] never meets a value of the wrong
/// type (a hand edit or a damaged write).
pub fn read_expected(path: &Path) -> (Option<Map<String, Value>>, String) {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (None, String::new()),
        Err(e) => return (None, truncate(&e.to_string())),
    };
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => return (None, truncate(&e.to_string())),
    };
    let data: Value = match serde_json::from_str(&text) {
        Ok(data) => data,
        Err(e) => return (None, truncate(&e.to_string())),
    };
    let problem = shape_problem(&data);
    if problem.is_empty() {
        match data {
            Value::Object(map) => (Some(map), String::new()),
            _ => (None, "not a JSON object".to_owned()),
        }
    } else {
        (None, problem)
    }
}

fn truncate(text: &str) -> String {
    let text = if text.is_empty() { "error" } else { text };
    text.chars().take(200).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Want {
    Str,
    Int,
    ListOfStr,
}

fn bad_value(value: Option<&Value>, want: Want) -> bool {
    let Some(value) = value else {
        return false;
    };
    match (value, want) {
        (Value::Null, _) => false,
        (Value::Bool(_), Want::Int) => true,
        (v, Want::Int) => to_int(v).is_none(),
        (Value::Array(items), Want::ListOfStr) => !items.iter().all(Value::is_string),
        (_, Want::ListOfStr) => true,
        (v, Want::Str) => !v.is_string(),
    }
}

type Fields = &'static [(&'static str, Want)];

const STICK_FIELDS: Fields = &[
    ("expect", Want::Str),
    ("windows_name", Want::Str),
    ("name", Want::Str),
    ("guid", Want::Str),
    ("vid", Want::Int),
    ("pid", Want::Int),
    ("instance_ids", Want::ListOfStr),
    ("feeds", Want::ListOfStr),
];
const VJOY_FIELDS: Fields = &[
    ("expect", Want::Str),
    ("guid", Want::Str),
    ("fed_by", Want::ListOfStr),
];
const XBOX_FIELDS: Fields = &[
    ("expect", Want::Str),
    ("pad", Want::Int),
    ("xinput", Want::Int),
];

/// Why the parsed file can't be compared with, or "".
fn shape_problem(data: &Value) -> String {
    let Some(root) = data.as_object() else {
        return "not a JSON object".to_owned();
    };
    if let Some(hidhide) = root.get("hidhide").filter(|v| !v.is_null()) {
        let Some(hidhide) = hidhide.as_object() else {
            return "hidhide is not an object".to_owned();
        };
        if bad_value(hidhide.get("apps"), Want::ListOfStr) {
            return "hidhide.apps is not a list of text".to_owned();
        }
        if bad_value(hidhide.get("mode"), Want::Str) {
            return "hidhide.mode is not text".to_owned();
        }
    }
    for (section, fields) in [
        ("sticks", STICK_FIELDS),
        ("vjoy", VJOY_FIELDS),
        ("xbox", XBOX_FIELDS),
    ] {
        let Some(entries) = root.get(section).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(entries) = entries.as_array() else {
            return format!("{section} is not a list");
        };
        for (n, entry) in entries.iter().enumerate() {
            let Some(entry) = entry.as_object() else {
                return format!("{section}[{n}] is not an object");
            };
            for (key, want) in fields {
                if bad_value(entry.get(*key), *want) {
                    return format!("{section}[{n}].{key} has the wrong type");
                }
            }
            // A missing pad number falls back to its position; null doesn't.
            if section == "xbox" && entry.get("pad").is_some_and(Value::is_null) {
                return format!("{section}[{n}].pad has the wrong type");
            }
        }
    }
    String::new()
}

fn ids(device: &SeenDevice) -> String {
    let mut parts = Vec::new();
    if device.vid != 0 || device.pid != 0 {
        parts.push(format!("VID {:04X} · PID {:04X}", device.vid, device.pid));
    }
    if !device.guid.is_empty() {
        parts.push(device.guid.clone());
    }
    if device.pad != 0 {
        parts.push(format!("XInput pad {}", device.pad));
    }
    parts.join(" · ")
}

/// Removes and returns the seen device that is this one: by its HID instance path
/// first; else by GUID, else VID/PID + name, but never a device whose own path says it's
/// another (twins share a name, and DirectInput may give one twin the other's GUID in
/// this process).
fn take(
    pool: &mut Vec<SeenDevice>,
    guid: &str,
    vid: i64,
    pid: i64,
    name: &str,
    instance_ids: &[String],
) -> Option<SeenDevice> {
    let paths: Vec<String> = instance_ids
        .iter()
        .filter(|i| !i.is_empty())
        .map(|i| i.to_uppercase())
        .collect();
    let other = |device: &SeenDevice| {
        !paths.is_empty() && !device.instance_id.is_empty() && !paths.contains(&device.instance_id)
    };
    if !paths.is_empty() {
        if let Some(at) = pool
            .iter()
            .position(|d| !d.instance_id.is_empty() && paths.contains(&d.instance_id))
        {
            return Some(pool.remove(at));
        }
    }
    if !guid.is_empty() {
        let wanted = crate::devices::normalise_guid(guid);
        if let Some(at) = pool
            .iter()
            .position(|d| !d.guid.is_empty() && d.guid == wanted && !other(d))
        {
            return Some(pool.remove(at));
        }
    }
    if vid != 0 || pid != 0 {
        let wanted_name = norm_name(name);
        if let Some(at) = pool.iter().position(|d| {
            i64::from(d.vid) == vid
                && i64::from(d.pid) == pid
                && norm_name(&d.name) == wanted_name
                && !other(d)
        }) {
            return Some(pool.remove(at));
        }
    }
    None
}

/// `expect == ""` (e.g. an Xbox pad that isn't plugged in): no verdict.
fn verdict_for(expect: &str, seen: bool) -> &'static str {
    if expect.is_empty() {
        ""
    } else if expect == "hidden" {
        if seen {
            "bad"
        } else {
            "ok"
        }
    } else if seen {
        "ok"
    } else {
        "missing"
    }
}

/// An entry's `expect` as Python `.get("expect", "visible")` gives it: the text, `None`
/// for `null`, the default when absent.
fn expect_of(entry: &Map<String, Value>) -> Option<String> {
    match entry.get("expect") {
        None => Some("visible".to_owned()),
        Some(Value::Null) => None,
        Some(v) => Some(py_str(v)),
    }
}

fn app_basename(app: &str) -> String {
    let after = app.rsplit(['\\', '/']).next().unwrap_or(app);
    casefold(after)
}

fn apps_have(apps: &[Value], file_name: &str) -> bool {
    apps.iter()
        .any(|app| app_basename(&py_str(app)) == file_name)
}

fn hidhide_of(expected: Option<&Map<String, Value>>) -> Option<&Map<String, Value>> {
    expected
        .and_then(|e| e.get("hidhide"))
        .filter(|v| truthy(v))
        .and_then(Value::as_object)
}

fn hidhide_mode(hidhide: &Map<String, Value>) -> String {
    casefold(
        &hidhide
            .get("mode")
            .map_or_else(|| "block".to_owned(), py_str),
    )
}

fn flag(map: &Map<String, Value>, key: &str) -> bool {
    map.get(key).is_some_and(truthy)
}

/// `(steam is running, steam.exe is on the list, amber warning or "")`.
pub fn steam_state(
    expected: Option<&Map<String, Value>>,
    running: bool,
) -> (bool, bool, &'static str) {
    let hidhide = hidhide_of(expected);
    let apps: Vec<Value> = hidhide
        .and_then(|h| h.get("apps"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let on_list = apps_have(&apps, "steam.exe");
    let (Some(_), true, Some(hidhide)) = (expected, running, hidhide) else {
        return (running, on_list, "");
    };
    if !(flag(hidhide, "present") && flag(hidhide, "cloak")) {
        return (running, on_list, "");
    }
    let mode = hidhide_mode(hidhide);
    let sees = (mode == "block" && !on_list) || (mode == "allow" && on_list);
    (running, on_list, if sees { STEAM_LINE } else { "" })
}

const TESTS: &str = "This window tests what a blocked program sees. ";

/// The blue line: what this window shows and why (TW3).
pub fn context_line(
    expected: Option<&Map<String, Value>>,
    offset_at_utc: &dyn Fn(i64) -> i64,
) -> String {
    let Some(expected) = expected else {
        return PLAIN_LINE.to_owned();
    };
    let written = expected.get("written").map_or_else(String::new, py_str);
    let stamp = match timefmt::parse_iso(&written, offset_at_utc) {
        Some(t) => timefmt::hm(t),
        None if written.is_empty() => "unknown".to_owned(),
        None => written.clone(),
    };
    let tail = format!(" (Gremlin-Platforms' list from {stamp})");
    let hidhide = hidhide_of(Some(expected));
    let Some(hidhide) = hidhide.filter(|h| flag(h, "present")) else {
        return format!("HidHide isn't installed, so nothing is hidden from programs.{tail}");
    };
    if !flag(hidhide, "cloak") {
        return format!("HidHide is off, so nothing is hidden from programs.{tail}");
    }
    let mode = hidhide_mode(hidhide);
    let on_list = flag(hidhide, "tester_on_list");
    if mode == "allow" {
        if on_list {
            return format!(
                "This window is on HidHide's Allow list, so it sees your hidden sticks too.{tail}"
            );
        }
        return format!(
            "{TESTS}It isn't on HidHide's list, so in Allow mode your hidden sticks shouldn't show up here.{tail}"
        );
    }
    if on_list {
        return format!(
            "{TESTS}It's on HidHide's Block list, so your hidden sticks shouldn't show up here.{tail}"
        );
    }
    format!(
        "This window isn't on HidHide's Block list, so it sees your hidden sticks too. Add it to the list on Gremlin-Platforms' HidHide page to test like a blocked program.{tail}"
    )
}

/// `(kind, section)` for a device Gremlin-Platforms didn't list.
fn section_for(device: &SeenDevice) -> (&'static str, &'static str) {
    if device.kind == Kind::XInput {
        ("xbox", SECTION_XBOX)
    } else if device.is_vjoy() {
        ("vjoy", SECTION_VJOY)
    } else {
        ("other", SECTION_STICKS)
    }
}

/// Rows grouped under their headings, in heading order (stable).
fn by_section(rows: &mut [Row]) {
    rows.sort_by_key(|r| {
        SECTION_ORDER
            .iter()
            .position(|s| *s == r.section)
            .unwrap_or(SECTION_ORDER.len())
    });
}

fn plain_rows(seen: &[SeenDevice]) -> Vec<Row> {
    let mut rows: Vec<Row> = seen
        .iter()
        .map(|device| {
            let (kind, section) = section_for(device);
            Row {
                kind,
                name: device.name.clone(),
                expect: Some(String::new()),
                seen: true,
                verdict: "",
                key: device.key.clone(),
                section,
                windows_name: device.name.clone(),
                in_gremlin: String::new(),
                ids: ids(device),
                used: true,
                device: Some(device.clone()),
                feeds: String::new(),
            }
        })
        .collect();
    by_section(&mut rows);
    rows
}

fn strings_of(value: Option<&Value>) -> Vec<String> {
    value
        .filter(|v| truthy(v))
        .and_then(Value::as_array)
        .map(|items| items.iter().map(py_str).collect())
        .unwrap_or_default()
}

/// Python `entry.get(key, default)` as text (`str()` of whatever is there).
fn text_or(entry: &Map<String, Value>, key: &str, default: &str) -> String {
    entry.get(key).map_or_else(|| default.to_owned(), py_str)
}

fn entries<'a>(expected: &'a Map<String, Value>, section: &str) -> Vec<&'a Map<String, Value>> {
    expected
        .get(section)
        .filter(|v| truthy(v))
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_object).collect())
        .unwrap_or_default()
}

/// Verdict per row and overall. `expected` `None`: plain tester, no verdicts.
pub fn compare(
    expected: Option<&Map<String, Value>>,
    seen: &[SeenDevice],
    steam: bool,
    offset_at_utc: &dyn Fn(i64) -> i64,
) -> Verdict {
    let (steam_running, steam_on_list, steam_warning) = steam_state(expected, steam);
    let Some(expected) = expected else {
        return Verdict {
            verdict: "none",
            summary: String::new(),
            rows: plain_rows(seen),
            steam_running,
            steam_on_list,
            steam_warning: "",
            context: PLAIN_LINE.to_owned(),
        };
    };

    let mut pool: Vec<SeenDevice> = seen
        .iter()
        .filter(|d| d.kind == Kind::DirectInput)
        .cloned()
        .collect();
    let mut pads: Vec<SeenDevice> = seen
        .iter()
        .filter(|d| d.kind == Kind::XInput)
        .cloned()
        .collect();
    let mut rows: Vec<Row> = Vec::new();

    for (n, stick) in entries(expected, "sticks").into_iter().enumerate() {
        let expect = expect_of(stick);
        let windows_name = text_or(stick, "windows_name", "");
        let name = text_or(stick, "name", "");
        let vid = int_or_zero(stick.get("vid"));
        let pid = int_or_zero(stick.get("pid"));
        let guid = stick.get("guid").map_or_else(String::new, |g| {
            if truthy(g) {
                py_str(g)
            } else {
                String::new()
            }
        });
        let device = take(
            &mut pool,
            &guid,
            vid,
            pid,
            &windows_name,
            &strings_of(stick.get("instance_ids")),
        );
        let feeds = strings_of(stick.get("feeds")).join(", ");
        let seen_it = device.is_some();
        let ids_text = match &device {
            Some(d) => ids(d),
            None => format!(
                "VID {vid:04X} · PID {pid:04X} · {}",
                text_or(stick, "guid", "")
            )
            .trim_end_matches([' ', '·'])
            .to_owned(),
        };
        let row_name = match stick.get("name") {
            Some(v) if truthy(v) => py_str(v),
            _ => windows_name.clone(),
        };
        let expect_text = expect.clone().unwrap_or_default();
        rows.push(Row {
            kind: "stick",
            name: row_name,
            expect,
            seen: seen_it,
            verdict: verdict_for(&expect_text, seen_it),
            key: device
                .as_ref()
                .map_or_else(|| format!("exp:stick:{n}"), |d| d.key.clone()),
            section: SECTION_STICKS,
            windows_name,
            in_gremlin: if feeds.is_empty() {
                name
            } else {
                format!("{name} · feeds {feeds}")
            },
            ids: ids_text,
            used: true,
            device,
            feeds,
        });
    }

    for (n, vj) in entries(expected, "vjoy").into_iter().enumerate() {
        let expect = expect_of(vj);
        let guid = vj.get("guid").map_or_else(String::new, |g| {
            if truthy(g) {
                py_str(g)
            } else {
                String::new()
            }
        });
        let device = take(
            &mut pool,
            &guid,
            i64::from(VJOY_VID),
            i64::from(VJOY_PID),
            "vJoy Device",
            &[],
        );
        let fed_by = strings_of(vj.get("fed_by")).join(", ");
        let id_text = vj.get("id").map_or_else(|| (n + 1).to_string(), py_str);
        let seen_it = device.is_some();
        let expect_text = expect.clone().unwrap_or_default();
        rows.push(Row {
            kind: "vjoy",
            name: format!("vJoy Device {id_text}"),
            expect,
            seen: seen_it,
            verdict: verdict_for(&expect_text, seen_it),
            key: device
                .as_ref()
                .map_or_else(|| format!("exp:vjoy:{n}"), |d| d.key.clone()),
            section: SECTION_VJOY,
            windows_name: device
                .as_ref()
                .map_or_else(|| "vJoy Device".to_owned(), |d| d.name.clone()),
            in_gremlin: if vj.get("unplugged").is_some_and(truthy) {
                "The stick that drives it isn't plugged in".to_owned()
            } else if fed_by.is_empty() {
                "No profile sends to it".to_owned()
            } else {
                format!(
                    "vJoy {} output module · driven from {fed_by}",
                    vj.get("id").map_or_else(|| "None".to_owned(), py_str)
                )
            },
            ids: match &device {
                Some(d) => ids(d),
                None => text_or(vj, "guid", ""),
            },
            used: vj.get("used").is_none_or(truthy),
            device,
            feeds: String::new(),
        });
    }

    for (n, pad) in entries(expected, "xbox").into_iter().enumerate() {
        let number = match pad.get("pad") {
            Some(v) => to_int(v).unwrap_or(0),
            None => n as i64 + 1,
        };
        // Matched by the real XInput slot, never by Gremlin-Platforms' pad number: a real pad in
        // another slot must not pass for this one. No slot known yet: no verdict (S122).
        let xinput = pad.get("xinput").filter(|v| !v.is_null());
        let expect = match xinput {
            Some(_) => expect_of(pad),
            None => Some(String::new()),
        };
        let device = xinput.and_then(to_int).and_then(|slot| {
            pads.iter()
                .position(|d| i64::from(d.pad) == slot)
                .map(|at| pads.remove(at))
        });
        let seen_it = device.is_some();
        let expect_text = expect.clone().unwrap_or_default();
        rows.push(Row {
            kind: "xbox",
            name: format!("Xbox pad {number}"),
            expect,
            seen: seen_it,
            verdict: verdict_for(&expect_text, seen_it),
            key: device
                .as_ref()
                .map_or_else(|| format!("exp:xbox:{n}"), |d| d.key.clone()),
            section: SECTION_XBOX,
            windows_name: String::new(),
            in_gremlin: "Gremlin-Platforms' Xbox output (ViGEm)".to_owned(),
            ids: match xinput {
                Some(v) => format!("XInput pad {}", py_str(v)),
                None => "XInput pad not known yet".to_owned(),
            },
            used: true,
            device,
            feeds: String::new(),
        });
    }

    for device in pool.into_iter().chain(pads) {
        let (_kind, section) = section_for(&device);
        rows.push(Row {
            kind: "other",
            name: device.name.clone(),
            expect: Some(String::new()),
            seen: true,
            verdict: "unknown",
            key: device.key.clone(),
            section,
            windows_name: device.name.clone(),
            in_gremlin: "not part of Gremlin-Platforms' setup".to_owned(),
            ids: ids(&device),
            used: true,
            device: Some(device),
            feeds: String::new(),
        });
    }

    by_section(&mut rows);
    let failing = rows
        .iter()
        .any(|r| r.verdict == "bad" || r.verdict == "missing");
    let summary = summarise(&rows);
    Verdict {
        verdict: if failing { "fail" } else { "pass" },
        summary,
        rows,
        steam_running,
        steam_on_list,
        steam_warning,
        context: context_line(Some(expected), offset_at_utc),
    }
}

fn count(n: usize, kind: &str) -> String {
    let (one, many) = match kind {
        "stick" => ("stick", "sticks"),
        "vjoy" => ("vJoy device", "vJoy devices"),
        "xbox" => ("Xbox controller", "Xbox controllers"),
        _ => ("device", "devices"),
    };
    format!("{n} {}", if n == 1 { one } else { many })
}

fn counted(rows: &[Row], verdict: &str) -> String {
    let parts: Vec<String> = ["stick", "vjoy", "xbox"]
        .iter()
        .filter_map(|kind| {
            let n = rows
                .iter()
                .filter(|r| r.kind == *kind && r.verdict == verdict)
                .count();
            (n > 0).then(|| count(n, kind))
        })
        .collect();
    match parts.len() {
        0 => String::new(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

/// Fail: what's wrong in plain words (TW2); pass: "N hidden · M shown" (the top line adds
/// the brackets, TW1).
pub fn summarise(rows: &[Row]) -> String {
    let mut parts = Vec::new();
    let bad = counted(rows, "bad");
    if !bad.is_empty() {
        parts.push(format!("programs can see {bad} that should be hidden"));
    }
    let missing = counted(rows, "missing");
    if !missing.is_empty() {
        parts.push(format!("programs can't see {missing} that should be shown"));
    }
    if !parts.is_empty() {
        return parts.join("; ");
    }
    let hidden = rows
        .iter()
        .filter(|r| r.verdict == "ok" && r.expects("hidden"))
        .count();
    let shown = rows
        .iter()
        .filter(|r| r.verdict == "ok" && !r.expects("hidden"))
        .count();
    format!("{hidden} hidden · {shown} shown")
}

/// The verdict line as one sentence (TW1, TW2); "" with no comparison.
pub fn top_line(verdict: &Verdict) -> String {
    match verdict.verdict {
        "pass" => format!("{PASS_HEAD} ({})", verdict.summary),
        "fail" => format!("{FAIL_HEAD} {}", verdict.summary),
        _ => String::new(),
    }
}

/// Copy result: verdict + every row as plain text (contract item 8).
pub fn result_text(verdict: &Verdict, context: Option<&str>) -> String {
    let head = top_line(verdict);
    let head = if head.is_empty() {
        "No comparison".to_owned()
    } else {
        head
    };
    let mut lines = vec![format!("Gremlin-Platforms Input Tester: {head}")];
    lines.push(context.unwrap_or(&verdict.context).to_owned());
    if !verdict.steam_warning.is_empty() {
        lines.push(verdict.steam_warning.to_owned());
    }
    let mut section = None;
    for row in &verdict.rows {
        if section != Some(row.section) {
            section = Some(row.section);
            lines.push(String::new());
            lines.push(row.section.to_owned());
        }
        let mark = match row.verdict {
            "ok" => "✓",
            "bad" | "missing" => "✗",
            "unknown" => "?",
            _ => "-",
        };
        let tag = if row.tag().is_empty() {
            String::new()
        } else {
            format!(" — {}", row.tag())
        };
        let ids = if row.ids.is_empty() {
            String::new()
        } else {
            format!(" ({})", row.ids)
        };
        lines.push(format!("  {mark} {}{tag}{ids}", row.name));
        if !row.hint().is_empty() {
            lines.push(format!("      {}", row.hint()));
        }
    }
    lines.join("\n") + "\n"
}

pub const STALE_WHATS: [&str; 4] = ["program list", "cloak", "hidden devices", "mode"];

/// `(what, "HH:MM:SS")` when Gremlin-Platforms changed HidHide after this tester started
/// (addendum 2026-10-10 item 3), else `None`. HidHide checks a device only when it's
/// opened, so what this process sees may be out of date.
pub fn stale_since(
    expected: Option<&Map<String, Value>>,
    started_at: LocalMicros,
    offset_at_utc: &dyn Fn(i64) -> i64,
) -> Option<(String, String)> {
    let expected = expected.filter(|e| !e.is_empty())?;
    let raw = expected.get("hidhide_changed_at").filter(|v| truthy(v))?;
    let changed = timefmt::parse_iso(&py_str(raw), offset_at_utc)?;
    if changed <= started_at {
        return None;
    }
    let what = expected
        .get("hidhide_change")
        .filter(|v| truthy(v))
        .map(py_str)
        .unwrap_or_default();
    let what = if STALE_WHATS.contains(&what.as_str()) {
        what
    } else {
        "settings".to_owned()
    };
    Some((what, timefmt::hms(changed)))
}

#[cfg(test)]
mod tests;
