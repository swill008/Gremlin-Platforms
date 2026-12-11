// SPDX-License-Identifier: GPL-3.0-only

//! The rules behind the Options window's small setting rows (01 Options): the UI scale
//! slider, the Windows scaling check box, the input highlight speed and the diagnostic
//! log level. Moved from `gremlin/ui/{ui_scale_option,windows_scale_option,
//! highlight_option,log_option}.py`. The settings themselves live in Python's
//! `Configuration` (the program's live configuration), so reading and writing them, and
//! applying a log level to the loggers, come through an [`OptionBackend`] that Python
//! installs once (`set_option_backend` in `python.rs`). No Qt.

use std::sync::{Arc, Mutex};

/// Smallest UI scale in percent.
pub const SCALE_MIN: i32 = 70;
/// Largest UI scale in percent.
pub const SCALE_MAX: i32 = 200;
/// UI scale when none is saved.
pub const SCALE_DEFAULT: i32 = 100;

/// The input highlight speeds, in the order the row shows them.
pub const SPEEDS: [&str; 3] = ["Slow", "Medium", "Fast"];
/// Highlight speed when none is saved or the saved one is unknown.
pub const SPEED_DEFAULT: &str = "Slow";

/// What the option rows need from the Python side.
pub trait OptionBackend: Send + Sync {
    /// Saved UI scale (`ui_scale_option.saved_scale`).
    fn ui_scale(&self) -> i32;
    /// Saves the UI scale and tells the signal hub (`ui_scale_option.set_scale`).
    fn set_ui_scale(&self, value: i32);
    /// Windows display scaling is on for this run (`windows_scaling_active`).
    fn windows_scaling_active(&self) -> bool;
    /// Saved "ignore Windows scaling" choice (`windows_scale_option.saved_disabled`).
    fn windows_scale_disabled(&self) -> bool;
    /// Saves the "ignore Windows scaling" choice.
    fn set_windows_scale_disabled(&self, value: bool);
    /// Saved highlight speed, one of [`SPEEDS`].
    fn highlight_speed(&self) -> String;
    /// Saves the highlight speed (already one of [`SPEEDS`]).
    fn set_highlight_speed(&self, value: &str);
    /// Saved log level name (`log_level.normalize_level`).
    fn log_level(&self) -> String;
    /// Applies a log level to the loggers and saves it (`log_level.apply_log_level`).
    fn set_log_level(&self, value: &str);
}

static BACKEND: Mutex<Option<Arc<dyn OptionBackend>>> = Mutex::new(None);

/// Installs the Python side (at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn OptionBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before Python installs one.
pub fn backend() -> Option<Arc<dyn OptionBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A scale clamped to the slider's range (Python `clamp_scale`).
pub fn clamp_scale(value: i32) -> i32 {
    value.clamp(SCALE_MIN, SCALE_MAX)
}

/// A highlight speed as one of [`SPEEDS`]: trimmed, title-cased; anything else, and
/// empty, is [`SPEED_DEFAULT`] (Python `normalize_speed`).
pub fn normalize_speed(value: &str) -> &'static str {
    let text = value.trim();
    SPEEDS
        .iter()
        .find(|s| s.eq_ignore_ascii_case(text))
        .copied()
        .unwrap_or(SPEED_DEFAULT)
}

/// The saved UI scale; the default with no backend.
pub fn ui_scale() -> i32 {
    backend().map_or(SCALE_DEFAULT, |b| clamp_scale(b.ui_scale()))
}

/// Saves a UI scale, clamped.
pub fn set_ui_scale(value: i32) {
    if let Some(b) = backend() {
        b.set_ui_scale(clamp_scale(value));
    }
}

/// The slider works only when Windows scaling is off for this run.
pub fn ui_scale_enabled() -> bool {
    backend().is_some_and(|b| !b.windows_scaling_active())
}

/// The saved "ignore Windows scaling" choice.
pub fn windows_scale_disabled() -> bool {
    backend().is_some_and(|b| b.windows_scale_disabled())
}

/// Saves the "ignore Windows scaling" choice.
pub fn set_windows_scale_disabled(value: bool) {
    if let Some(b) = backend() {
        b.set_windows_scale_disabled(value);
    }
}

/// Windows scaling is ignored in this run (read once at start).
pub fn running_disabled() -> bool {
    backend().is_some_and(|b| !b.windows_scaling_active())
}

/// The saved highlight speed.
pub fn highlight_speed() -> String {
    backend().map_or(SPEED_DEFAULT.to_string(), |b| {
        normalize_speed(&b.highlight_speed()).to_string()
    })
}

/// Saves a highlight speed, normalized; nothing is written when it is the saved one.
pub fn set_highlight_speed(value: &str) {
    if let Some(b) = backend() {
        let speed = normalize_speed(value);
        if speed != normalize_speed(&b.highlight_speed()) {
            b.set_highlight_speed(speed);
        }
    }
}

/// The saved log level name; "" with no backend.
pub fn log_level() -> String {
    backend().map_or_else(String::new, |b| b.log_level())
}

/// Applies and saves a log level (Python normalizes the name).
pub fn set_log_level(value: &str) {
    if let Some(b) = backend() {
        b.set_log_level(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::MutexGuard;

    /// The backend is process-wide: tests that install one take turns.
    static TURN: Mutex<()> = Mutex::new(());

    #[derive(Default)]
    struct Fake {
        state: Mutex<State>,
    }

    #[derive(Default)]
    struct State {
        scale: i32,
        scales: Vec<i32>,
        windows_on: bool,
        disabled: bool,
        speed: String,
        speeds: Vec<String>,
        level: String,
        levels: Vec<String>,
    }

    impl OptionBackend for Fake {
        fn ui_scale(&self) -> i32 {
            self.state.lock().unwrap().scale
        }
        fn set_ui_scale(&self, value: i32) {
            let mut s = self.state.lock().unwrap();
            s.scale = value;
            s.scales.push(value);
        }
        fn windows_scaling_active(&self) -> bool {
            self.state.lock().unwrap().windows_on
        }
        fn windows_scale_disabled(&self) -> bool {
            self.state.lock().unwrap().disabled
        }
        fn set_windows_scale_disabled(&self, value: bool) {
            self.state.lock().unwrap().disabled = value;
        }
        fn highlight_speed(&self) -> String {
            self.state.lock().unwrap().speed.clone()
        }
        fn set_highlight_speed(&self, value: &str) {
            let mut s = self.state.lock().unwrap();
            s.speed = value.to_string();
            s.speeds.push(value.to_string());
        }
        fn log_level(&self) -> String {
            self.state.lock().unwrap().level.clone()
        }
        fn set_log_level(&self, value: &str) {
            let mut s = self.state.lock().unwrap();
            s.level = value.to_string();
            s.levels.push(value.to_string());
        }
    }

    fn install() -> (Arc<Fake>, MutexGuard<'static, ()>) {
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let fake = Arc::new(Fake::default());
        fake.state.lock().unwrap().scale = 100;
        fake.state.lock().unwrap().speed = "Slow".into();
        set_backend(fake.clone());
        (fake, turn)
    }

    #[test]
    fn scale_is_clamped_both_ways() {
        let (fake, _turn) = install();
        set_ui_scale(500);
        set_ui_scale(-3);
        set_ui_scale(125);
        assert_eq!(fake.state.lock().unwrap().scales, [200, 70, 125]);
        assert_eq!(ui_scale(), 125);
        fake.state.lock().unwrap().scale = 999;
        assert_eq!(ui_scale(), 200);
    }

    #[test]
    fn scale_slider_follows_windows_scaling() {
        let (fake, _turn) = install();
        fake.state.lock().unwrap().windows_on = true;
        assert!(!ui_scale_enabled());
        assert!(!running_disabled());
        fake.state.lock().unwrap().windows_on = false;
        assert!(ui_scale_enabled());
        assert!(running_disabled());
    }

    #[test]
    fn windows_scale_choice_round_trips() {
        let (_fake, _turn) = install();
        assert!(!windows_scale_disabled());
        set_windows_scale_disabled(true);
        assert!(windows_scale_disabled());
    }

    #[test]
    fn speed_names_are_normalized() {
        assert_eq!(normalize_speed(" fast "), "Fast");
        assert_eq!(normalize_speed("MEDIUM"), "Medium");
        assert_eq!(normalize_speed("turbo"), "Slow");
        assert_eq!(normalize_speed(""), "Slow");
    }

    #[test]
    fn speed_is_written_only_when_it_changes() {
        let (fake, _turn) = install();
        set_highlight_speed("slow");
        assert!(fake.state.lock().unwrap().speeds.is_empty());
        set_highlight_speed("fast");
        set_highlight_speed("nonsense");
        assert_eq!(fake.state.lock().unwrap().speeds, ["Fast", "Slow"]);
        assert_eq!(highlight_speed(), "Slow");
    }

    #[test]
    fn log_level_goes_to_the_backend() {
        let (fake, _turn) = install();
        set_log_level("Error");
        assert_eq!(fake.state.lock().unwrap().levels, ["Error"]);
        assert_eq!(log_level(), "Error");
    }
}
