// SPDX-License-Identifier: GPL-3.0-only

//! J2 backend of the Options window's small setting rows (01 Options; the UI scale slider,
//! the Windows scaling check box, the highlight speed and the diagnostic log level):
//! [`RustOptionBackend`] is [`OptionBackend`] over the settings owner and the notice hub, as
//! `gremlin/ui/{ui_scale_option,windows_scale_option,highlight_option,log_option}.py` did
//! through `rust_install._OptionBackend`. Replaces that class once the app installs it
//! (J3).
//!
//! What the Python modules also did and where it went:
//! - registering the settings (`register`, `ensure_registered`) is J1-F's option registry;
//!   the backend reads and writes registered settings, and a write to a missing one is
//!   logged as `GremlinError`, as `Configuration.set` raised;
//! - applying a log level to the loggers is the [`LogLevelApplier`] port (J1-F: `log_feed`
//!   and the system log);
//! - History's Restore of the scale and the level calls [`RustOptionBackend::put_back_ui_scale`]
//!   and [`RustOptionBackend::put_back_log_level`] (`register_apply_now` in Python).

use std::sync::Arc;

use gremlin_core::config::Value;
use gremlin_core::error::GremlinError;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::py_repr::value_str;
use gremlin_core::pyfloat::python_float;
#[cfg(test)]
use gremlin_core::pyfloat::python_int;
use gremlin_core::pytext;

use crate::diagnostics_window::normalize_level;
use crate::facade::python_exception;
use crate::option_models::{
    clamp_scale, normalize_speed, OptionBackend, SCALE_DEFAULT, SPEED_DEFAULT,
};

const SCALE_KEY: (&str, &str, &str) = ("ui", "general", "ui-scale");
const WINDOWS_KEY: (&str, &str, &str) = ("ui", "general", "disable-windows-scaling");
const SPEED_KEY: (&str, &str, &str) = ("ui", "general", "input-highlight-speed");
const LEVEL_KEY: (&str, &str, &str) = ("global", "general", "log-level");
/// `gremlin.log_level.DEFAULT_LEVEL`.
const LEVEL_DEFAULT: &str = "Warning";

/// Applies a log level to the program's loggers (`gremlin.log_level.apply_log_level`, after
/// the name is normalised): Off keeps errors in the system log, the other logs follow the
/// level, and the Live feed's own catcher keeps catching everything. J1-F's.
pub trait LogLevelApplier: Send + Sync {
    /// `level` is one of Off, ALL, Info, Warning, Error.
    fn apply(&self, level: &str);
}

/// The real applier: `core::log_feed::LiveFeed` holds the loggers' levels and the feed
/// (J2W5-FEED-OWNER).
impl LogLevelApplier for gremlin_core::log_feed::LiveFeed {
    fn apply(&self, level: &str) {
        self.apply_level(level);
    }
}

/// Reads one environment variable (`os.environ.get`).
pub type EnvReader = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The Options rows' backend over the owners.
pub struct RustOptionBackend {
    config: Arc<dyn ConfigOwner>,
    notices: Arc<dyn NoticeHub>,
    log: Arc<dyn LogLevelApplier>,
    /// Makes every live option model read its setting again (`options_changed`).
    refresh: Arc<dyn Fn() + Send + Sync>,
    env: EnvReader,
}

/// Python truth of a setting value.
fn falsy(value: &Value) -> bool {
    match value {
        Value::Text(t) | Value::Path(t) => t.is_empty(),
        Value::Int(i) => *i == 0,
        Value::Float(f) => *f == 0.0,
        Value::Bool(b) => !*b,
        Value::Hat(_) => false,
        Value::Json(j) => match j {
            serde_json::Value::Null => true,
            serde_json::Value::String(s) => s.is_empty(),
            serde_json::Value::Array(a) => a.is_empty(),
            serde_json::Value::Object(o) => o.is_empty(),
            serde_json::Value::Bool(b) => !*b,
            serde_json::Value::Number(n) => n.as_f64() == Some(0.0),
        },
    }
}

/// `str(value)` of a setting value.
fn text_of(value: &Value) -> String {
    match value {
        Value::Text(t) | Value::Path(t) => t.clone(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => gremlin_core::py_repr::float_repr(*f),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        // `str(HatDirection.North)`: the enum member's name.
        Value::Hat(h) => format!("HatDirection.{h:?}"),
        Value::Json(j) => value_str(j),
    }
}

/// `int(round(float(value)))` with Python's errors read as `None` (`clamp_scale`'s except).
fn scale_number(value: &Value) -> Option<i64> {
    let number = match value {
        Value::Int(i) => return Some(*i),
        Value::Bool(b) => return Some(i64::from(*b)),
        Value::Float(f) => *f,
        Value::Text(t) => python_float(t)?,
        _ => return None,
    };
    if !number.is_finite() || number.abs() > 9.0e15 {
        return None;
    }
    Some(number.round_ties_even() as i64)
}

impl RustOptionBackend {
    /// `refresh` is `option_models_model::options_changed` in the program.
    pub fn new(
        config: Arc<dyn ConfigOwner>,
        notices: Arc<dyn NoticeHub>,
        log: Arc<dyn LogLevelApplier>,
        refresh: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            config,
            notices,
            log,
            refresh,
            env: Box::new(|name| std::env::var(name).ok()),
        }
    }

    /// Reads environment variables through `env` (tests).
    #[must_use]
    pub fn with_env(mut self, env: EnvReader) -> Self {
        self.env = env;
        self
    }

    /// Makes the models read the settings again when the UI scale changes anywhere
    /// (`signal.uiScaleChanged.connect(options_changed)`, the main thread).
    pub fn subscribe(&self) -> SubscriptionId {
        let refresh = Arc::clone(&self.refresh);
        self.notices.subscribe(
            Topic::UiScaleChanged,
            Delivery::Auto,
            Arc::new(move |_| refresh()),
        )
    }

    /// The saved value of `key`, `None` when it is not stored.
    fn saved(&self, key: (&str, &str, &str)) -> Option<Value> {
        let (s, g, n) = key;
        if !self.config.exists(s, g, n) {
            return None;
        }
        self.config.value(s, g, n).ok()
    }

    /// Writes `value` to `key`; a refusal is logged like a slot that raised. True when written.
    fn write(&self, slot: &str, key: (&str, &str, &str), value: Value) -> bool {
        match self.config.set(key.0, key.1, key.2, value) {
            Ok(()) => true,
            Err(error) => {
                log_raised(slot, &error);
                false
            }
        }
    }

    fn saved_scale(&self) -> i32 {
        self.saved(SCALE_KEY).map_or(SCALE_DEFAULT, |v| {
            clamp_scale(
                scale_number(&v)
                    .map_or(i64::from(SCALE_DEFAULT), |n| n.clamp(-1_000_000, 1_000_000))
                    as i32,
            )
        })
    }

    fn saved_disabled(&self) -> bool {
        self.saved(WINDOWS_KEY).is_some_and(|raw| {
            matches!(
                pytext::lower(pytext::strip(&text_of(&raw))).as_str(),
                "1" | "true" | "yes"
            )
        })
    }

    fn saved_speed(&self) -> String {
        self.saved(SPEED_KEY).map_or_else(
            || SPEED_DEFAULT.to_owned(),
            |v| {
                let text = if falsy(&v) {
                    SPEED_DEFAULT.to_owned()
                } else {
                    text_of(&v)
                };
                normalize_speed(&text).to_owned()
            },
        )
    }

    fn saved_level(&self) -> String {
        self.saved(LEVEL_KEY).map_or_else(
            || LEVEL_DEFAULT.to_owned(),
            |v| normalize_level((!falsy(&v)).then(|| text_of(&v)).as_deref()),
        )
    }

    /// History's Restore of the UI scale (`ui_scale_option._put_back`): false when the
    /// saved text is not a whole number.
    #[cfg(test)]
    pub fn put_back_ui_scale(&self, value: &str) -> bool {
        let Some(scale) = python_int(value) else {
            return false;
        };
        self.set_ui_scale(scale.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32);
        true
    }

    /// History's Restore of the log level (`log_option._put_back`).
    #[cfg(test)]
    pub fn put_back_log_level(&self, value: &str) -> bool {
        self.set_log_level(value);
        true
    }
}

/// `ERROR: Options: <slot> raised: <Type>: <text>` (RUST-H8-SLOT-RAISE).
fn log_raised(slot: &str, error: &GremlinError) {
    log::error!(
        "Options: {slot} raised: {}: {error}",
        python_exception(error).1
    );
}

impl OptionBackend for RustOptionBackend {
    fn ui_scale(&self) -> i32 {
        self.saved_scale()
    }

    /// `ui_scale_option.set_scale`: saved when it differs or nothing is saved, then
    /// `uiScaleChanged`. A refused write sends nothing, as the raise ended the function.
    fn set_ui_scale(&self, value: i32) {
        let scale = clamp_scale(value);
        if (scale != self.saved_scale()
            || !self.config.exists(SCALE_KEY.0, SCALE_KEY.1, SCALE_KEY.2))
            && !self.write("set_ui_scale", SCALE_KEY, Value::Int(i64::from(scale)))
        {
            return;
        }
        self.notices
            .send(Notice::Plain(Topic::UiScaleChanged), Origin::Rust);
    }

    fn windows_scaling_active(&self) -> bool {
        (self.env)("QT_ENABLE_HIGHDPI_SCALING").as_deref() != Some("0")
    }

    fn windows_scale_disabled(&self) -> bool {
        self.saved_disabled()
    }

    fn set_windows_scale_disabled(&self, value: bool) {
        if value != self.saved_disabled()
            || !self
                .config
                .exists(WINDOWS_KEY.0, WINDOWS_KEY.1, WINDOWS_KEY.2)
        {
            self.write(
                "set_windows_scale_disabled",
                WINDOWS_KEY,
                Value::Bool(value),
            );
        }
    }

    fn highlight_speed(&self) -> String {
        self.saved_speed()
    }

    fn set_highlight_speed(&self, value: &str) {
        let speed = normalize_speed(value);
        if speed != self.saved_speed() {
            self.write(
                "set_highlight_speed",
                SPEED_KEY,
                Value::Text(speed.to_owned()),
            );
        }
    }

    fn log_level(&self) -> String {
        self.saved_level()
    }

    /// `log_option.set_level`: saves the level when it differs from the saved one, applies
    /// it (the red debug frame reads the saved level), then tells every level model (Options and the Live Log Reader).
    fn set_log_level(&self, value: &str) {
        let level = normalize_level(Some(value));
        let current = self
            .saved(LEVEL_KEY)
            .map(|v| normalize_level((!falsy(&v)).then(|| text_of(&v)).as_deref()))
            .unwrap_or_default();
        let saved =
            level == current || self.write("set_log_level", LEVEL_KEY, Value::Text(level.clone()));
        // After the save, not before: applying tells the red debug frame, which reads the
        // saved level (gripe 44).
        self.log.apply(&level);
        if !saved {
            return;
        }
        (self.refresh)();
    }
}

/// The program's wiring: installs `backend` as the rows' backend and subscribes it to the UI
/// scale notice. `refresh` of the backend is [`refresh_models`].
#[cfg(feature = "qt_base")]
pub fn install(backend: &Arc<RustOptionBackend>) -> SubscriptionId {
    crate::option_models::set_backend(backend.clone());
    backend.subscribe()
}

/// `options_changed`: every live option model reads its setting again.
#[cfg(feature = "qt_base")]
pub fn refresh_models() -> Arc<dyn Fn() + Send + Sync> {
    Arc::new(crate::option_models_model::options_changed)
}

#[cfg(test)]
mod tests;
