// SPDX-License-Identifier: GPL-3.0-only

//! Registers the trace settings with the program's configuration.

use super::*;

pub(super) fn register_keep_on(config: &Config) -> crate::Result<()> {
    config.register(
        "global",
        "trace",
        CFG_KEEP_ON,
        PropertyType::Bool,
        Setting::Bool(false),
        "Keep tracing on after a restart.",
        serde_json::Map::new(),
        false,
    )
}

/// Registers every trace setting (at start, before `purge_unused`):
/// always, a saved value too, as `purge_unused` drops what isn't registered.
pub fn register_options(config: &Config) -> crate::Result<()> {
    let none = serde_json::Map::new;
    let range = |low: Json, high: Json| {
        let mut map = serde_json::Map::new();
        map.insert("min".to_owned(), low);
        map.insert("max".to_owned(), high);
        map
    };
    let text = |name: &str, initial: &str, description: &str| {
        config.register(
            CFG_SECTION,
            CFG_GROUP,
            name,
            PropertyType::String,
            Setting::Text(initial.to_owned()),
            description,
            none(),
            false,
        )
    };
    text(CFG_TICKS, "{}", "Trace: ticked controls per device.")?;
    text(CFG_OOS, "[]", "Trace: devices with the out-of-step check.")?;
    text(CFG_HIDHIDE, "", "Trace: HidHide row ticked (on or empty).")?;
    text(
        CFG_SCREEN_SAVER,
        "",
        "Trace: Screen Saver Mode row ticked (on or empty).",
    )?;
    text(CFG_OSC, "[]", "Trace: ticked OSC areas.")?;
    text(CFG_WINDOW, "", "Trace: Window row ticked (on or empty).")?;
    text(CFG_TIMING, "", "Trace: Timing row ticked (on or empty).")?;
    text(CFG_RESPONSE, "[]", "Trace: ticked Response Times parts.")?;
    text(CFG_MEMORY, "[]", "Trace: ticked Memory parts.")?;
    text(CFG_QT_CATEGORIES, "[]", "Trace: ticked Qt categories.")?;
    text(
        CFG_ROWS,
        "[]",
        "Trace: ticked rows (API, Redraws, Path, User actions, System, Plugin activity, Files).",
    )?;
    config.register(
        CFG_SECTION,
        CFG_GROUP,
        CFG_MAX_MB,
        PropertyType::Int,
        Setting::Int(i64::from(MAX_MB_CHOICES[0])),
        "Trace: trace.log max size in MB.",
        range(json!(MAX_MB_RANGE.0), json!(MAX_MB_RANGE.1)),
        false,
    )?;
    config.register(
        CFG_SECTION,
        CFG_GROUP,
        CFG_AXIS_RATE,
        PropertyType::Float,
        Setting::Float(AXIS_RATE_DEFAULT),
        "Trace: axis lines per second.",
        range(json!(AXIS_RATE_RANGE.0), json!(AXIS_RATE_RANGE.1)),
        false,
    )?;
    register_keep_on(config)
}
