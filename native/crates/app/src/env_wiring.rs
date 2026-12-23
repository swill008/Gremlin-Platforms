// SPDX-License-Identifier: GPL-3.0-only

//! The start environment over the running program (01 S238): the `environment` facts section
//! (Windows version, administrator, session, graphics cards and drivers, screens, power plan,
//! Efficiency mode, Qt's drawing method) and its record at each start in the capped file shared
//! with the device history (`gremlin_core::start_records`), which `env.changes` reads (13 S141).
//!
//! Always on and never History: one registry-and-Windows read at start, one file write, and a
//! read whenever someone asks (`facts.read`, `facts.keep`).

use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::facts::Facts;
use gremlin_core::start_records;
use serde_json::Value;

/// The facts section's name.
pub(crate) const SECTION: &str = "environment";
/// The facts section the screens come from (13 S142); null while nobody registered it.
const SCREENS: &str = "screens";

/// Registers the `environment` facts section and writes this start's record to `logs_dir`
/// (once, after the screens section is registered, so the record names the screens).
pub(crate) fn wire(facts: &'static Facts, logs_dir: &Path) {
    register(facts);
    record_start(facts, logs_dir, &SystemClock);
}

fn register(facts: &'static Facts) {
    facts.register(SECTION, Arc::new(move || Ok(read_now(facts))));
}

/// The environment read now: the screens section when there is one, Qt's drawing method from
/// the program's own start variables.
fn read_now(facts: &Facts) -> Value {
    gremlin_os_win::environment::read(&qt_drawing(), screens_now(facts)).to_json()
}

/// The facts `screens` section read now without the window titles (also Save Diagnostics'
/// Running now, 01 S254); null while nobody registered it.
pub(crate) fn screens_now(facts: &Facts) -> Value {
    let screens = facts
        .read(Some(SCREENS))
        .ok()
        .and_then(|mut section| section.remove(SCREENS))
        .unwrap_or(Value::Null);
    without_windows(screens)
}

/// The screens with each screen's own fields only: the shown windows' titles that the
/// `screens` section lists on each screen are left out (a window title can hold private text).
fn without_windows(mut screens: Value) -> Value {
    let rows = match &mut screens {
        Value::Array(rows) => Some(rows),
        Value::Object(map) => map.get_mut(SCREENS).and_then(Value::as_array_mut),
        _ => None,
    };
    for row in rows.into_iter().flatten() {
        if let Some(fields) = row.as_object_mut() {
            fields.remove("windows");
        }
    }
    screens
}

/// Writes the environment now as the newest start record. A failed write is a warning in the
/// system log, never a failed start.
fn record_start(facts: &Facts, logs_dir: &Path, clock: &dyn Clock) {
    let environment = read_now(facts);
    let secs = clock
        .now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let time = crate::shell::ctl_calls::iso_utc(secs);
    if let Err(why) = start_records::append_start(logs_dir, &time, &environment, clock) {
        ::log::warn!(target: "system", "The start environment couldn't be recorded: {why}");
    }
}

/// Qt's drawing method as the program was started with it: the graphics backend and the render
/// loop, each `default` when nothing set it, and the software backend when asked for.
pub(crate) fn qt_drawing_text(
    backend: Option<&str>,
    render_loop: Option<&str>,
    quick_backend: Option<&str>,
) -> String {
    let named = |value: Option<&str>| match value {
        Some(text) if !text.trim().is_empty() => text.trim().to_owned(),
        _ => "default".to_owned(),
    };
    let mut text = format!(
        "backend {}, render loop {}",
        named(backend),
        named(render_loop)
    );
    if let Some(quick) = quick_backend.filter(|q| !q.trim().is_empty()) {
        text.push_str(&format!(", quick backend {}", quick.trim()));
    }
    text
}

fn qt_drawing() -> String {
    let var = |name: &str| std::env::var(name).ok();
    qt_drawing_text(
        var("QSG_RHI_BACKEND").as_deref(),
        var("QSG_RENDER_LOOP").as_deref(),
        var("QT_QUICK_BACKEND").as_deref(),
    )
}

#[cfg(test)]
mod tests;
