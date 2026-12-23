// SPDX-License-Identifier: GPL-3.0-only

//! The control API's Windows error extract (13 S158; 01 S239): `env.events {since?, limit?}`.
//!
//! It reads on request only: nothing is hooked, kept or timed in between. The read runs on the
//! API's own thread (never the window thread) and may take seconds, so the call `waits` and does
//! not hold the one-call lock. The scrub (user name, computer name, the user's, data and Device
//! Library folders) is built here from what the program gives [`Parts`]; the serial and the
//! reading rules belong to `gremlin_os_win::event_extract`.

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, LONG_TIMEOUT};
use gremlin_os_win::diagnostics::{self, Folder};
use gremlin_os_win::event_extract::{self, iso_time, parse_iso, EventEntry, DAYS, LIMIT};
use gremlin_os_win::privacy_check;
use serde_json::{json, Map, Value};

/// The most days back an answer reaches (a bound on the Event Log query).
const DAYS_MAX: i64 = 30;

/// What the program gives the call.
pub(crate) struct Parts {
    /// The folders whose paths are replaced (the user's folder, the data folder, the Device
    /// Library folder), as for Save Diagnostics.
    pub folders: Vec<Folder>,
}

/// The reading: days back, most entries, the scrub; the tests give a fake log.
type Reader = Arc<
    dyn Fn(u32, usize, &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> + Send + Sync,
>;

/// What the call works through.
struct Env {
    reader: Reader,
    /// Seconds since 1970 now.
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// The user and computer names to replace.
    names: Vec<String>,
    computer: Vec<String>,
    folders: Vec<Folder>,
}

/// Registers `env.events`.
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    register_with(
        api,
        Env {
            reader: Arc::new(|days, limit, scrub| event_extract::read(days, limit, scrub)),
            now: Arc::new(|| {
                gremlin_core::clock::program()
                    .now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
            }),
            names: diagnostics::user_names(
                &std::env::var("USERNAME").unwrap_or_default(),
                &std::env::var("USERPROFILE").unwrap_or_default(),
            ),
            computer: privacy_check::computer_names(),
            folders: parts.folders,
        },
    );
}

fn register_with(api: &ControlApi, env: Env) {
    let env = Arc::new(env);
    api.register(
        "env.events",
        CallSpec::new(
            "The Windows error extract {since?, limit?}: a short fixed list of Windows Event Log \
             entries since `since` (an ISO UTC time; default 7 days back, at most 30): this \
             program's crashes, display driver resets, HID and game devices and the vJoy, \
             HidHide and ViGEmBus services, Windows Update installs, blue screens, and the names \
             and dates of crash dump files. Each is cut to time, source, number, level and a \
             short text, with the user name, computer name, paths and device serials replaced. \
             Read when asked; nothing is kept.",
        )
        .waits()
        .reads()
        .timeout(LONG_TIMEOUT)
        .arg(
            "since",
            Arg::new(ArgType::Str)
                .help("Start time, UTC: YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ (default 7 days back)."),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("The most entries (default 200).")
                .min(1.0)
                .max(200.0),
        ),
        Arc::new(move |args| events(&env, args)),
    );
}

fn events(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let now = (env.now)();
    let since = match args.get("since").and_then(Value::as_str) {
        Some(text) => parse_iso(text).ok_or_else(|| {
            CallError::new(
                format!("since '{text}' is not a UTC time (YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ)."),
                Code::BadArgs,
            )
        })?,
        None => now - i64::from(DAYS) * 86_400,
    };
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(LIMIT, |n| usize::try_from(n).unwrap_or(LIMIT).min(LIMIT));
    let since = since.max(now - DAYS_MAX * 86_400);
    let days = u32::try_from(((now - since).max(0) + 86_399) / 86_400)
        .unwrap_or(1)
        .max(1);
    let scrub = |text: &str| -> String {
        let text = diagnostics::scrub_text(text, &env.names, &env.folders);
        privacy_check::scrub_computer(&text, &env.computer)
    };
    // One more than asked: it tells whether the answer was cut.
    let mut list = (env.reader)(days, limit + 1, &scrub)
        .map_err(|e| CallError::failed(format!("Could not read the Windows event log: {e}")))?;
    let since_text = iso_time(since);
    list.retain(|e| e.time >= since_text);
    let capped = list.len() > limit;
    list.truncate(limit);
    let entries: Vec<Value> = list
        .iter()
        .map(|e| {
            json!({
                "time": e.time,
                "source": e.source,
                "id": e.id,
                "level": e.level,
                "text": e.text,
            })
        })
        .collect();
    Ok(json!({"since": since_text, "entries": entries, "capped": capped}))
}

#[cfg(test)]
mod tests;
