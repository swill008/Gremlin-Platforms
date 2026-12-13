// SPDX-License-Identifier: GPL-3.0-only

//! The trace's "Program" snapshot section (J3 LOG; Python `gremlin/ui/trace_model.py`
//! `_program_snapshot` and its `trace.register_snapshot("Program", ..)`, 01 S146-S150, S185):
//! registered at start, before Keep tracing on turns tracing back on, so the snapshot written
//! then carries it. The open profile and the Run are told later ([`set_open_profile`]), once the
//! profile owner and the engine exist; until then the section reads "none open".

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::config::{Config, Value};
use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use gremlin_ui::trace_window::{program_snapshot, ProgramInfo};

/// What the section asks of the open profile: its file path (`Some("")`: never saved;
/// `None`: none open) and whether a Run is going.
pub(crate) type OpenProfile = Arc<dyn Fn() -> (Option<String>, bool) + Send + Sync>;

static OPEN: OnceLock<Mutex<Option<OpenProfile>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<OpenProfile>> {
    OPEN.get_or_init(Mutex::default)
}

/// Where the section reads the open profile and the Run from, from now on.
pub(crate) fn set_open_profile(source: OpenProfile) {
    *lock(slot()) = Some(source);
}

/// `version.json`'s `commit` ("" when unreadable).
pub(crate) fn build_of(root: &Path) -> String {
    std::fs::read(root.join("version.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("commit").and_then(|c| c.as_str()).map(str::to_owned))
        .unwrap_or_default()
}

/// `trace.register_snapshot("Program", _program_snapshot)`.
pub(crate) fn register(tracer: &Tracer, config: Arc<Config>, version: String, build: String) {
    let reader = tracer.clone();
    tracer.register_snapshot("Program", move || {
        let info = info_of(&reader, &config, &version, &build);
        program_snapshot(&info)
    });
}

fn info_of(tracer: &Tracer, config: &Config, version: &str, build: &str) -> ProgramInfo {
    let source = lock(slot()).clone();
    let (profile_path, profile_running) = source.map_or((None, false), |read| read());
    ProgramInfo {
        version: version.to_owned(),
        build: build.to_owned(),
        profile_path,
        run_hint: tracer.run_hint(),
        profile_running,
        // Python read the setting and showed "on" only for `True`.
        log_when_not_responding: matches!(
            config.value("global", "general", "log-when-not-responding"),
            Ok(Value::Bool(true))
        ),
        // `None` when it can't be read ("not available").
        log_level: match config.value("global", "general", "log-level") {
            Ok(Value::Text(level)) => Some(level),
            _ => None,
        },
        ticked_devices: tracer.ticked_devices().len(),
        hidhide: tracer.hidhide_ticked(),
        screen_saver: tracer.screen_saver_ticked(),
        window: tracer.window_ticked(),
        timing: tracer.timing_ticked(),
        osc: tracer
            .osc_ticked()
            .into_iter()
            .map(|area| area.key().to_owned())
            .collect(),
        keep_on: tracer.keep_on(),
    }
}

#[cfg(test)]
mod tests {
    use gremlin_core::clock::{Clock, SystemClock};

    use super::*;

    /// 01 S146: the registered section is the Program lines; the open profile is read
    /// each time. The old program registered no "Program" section (it read
    /// "Program: not available" in every snapshot).
    #[test]
    fn the_registered_section_reads_the_program_and_the_open_profile() {
        let dir =
            std::env::temp_dir().join(format!("gremlin-trace-program-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = Arc::new(Config::open(
            dir.join("configuration.json"),
            Arc::new(gremlin_core::clock::VirtualClock::starting_now()),
        ));
        let here = dir.display().to_string();
        gremlin_core::settings_registry::register_with(&config, &here, &here).unwrap();
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let tracer = Tracer::new(clock, None);
        register(&tracer, config, "1.2.3".to_owned(), "abc123".to_owned());
        let text = tracer.snapshot_text();
        assert!(
            text.contains("Program: version 1.2.3, build abc123"),
            "{text}"
        );
        assert!(text.contains("Keep tracing on: off"), "{text}");
        set_open_profile(Arc::new(|| (Some("C:\\P\\flight.xml".to_owned()), true)));
        let text = tracer.snapshot_text();
        assert!(text.contains("Profile: flight.xml, running"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
