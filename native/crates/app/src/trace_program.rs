// SPDX-License-Identifier: GPL-3.0-only

//! The trace's "Program" snapshot section (LOG; 01 S146-S150, S185):
//! registered at start, before Keep tracing on turns tracing back on, so the snapshot written
//! then carries it. The open profile and the Run are told later ([`set_open_profile`]), once the
//! profile owner and the engine exist; until then the section reads "none open".

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::config::{Config, Value};
use gremlin_core::sync::lock;
use gremlin_core::trace::{DeviceCounts, DeviceKey, Tracer};
use gremlin_ui::trace_window::{program_snapshot, ProgramInfo};

/// What the section asks of the open profile: its file path (`Some("")`: never saved;
/// `None`: none open) and whether a Run is going.
pub(crate) type OpenProfile = Arc<dyn Fn() -> (Option<String>, bool) + Send + Sync>;

/// The ids of the plugged-in joystick devices (the Trace tab's connected list).
pub(crate) type ConnectedDevices = Arc<dyn Fn() -> Vec<DeviceKey> + Send + Sync>;

static OPEN: OnceLock<Mutex<Option<OpenProfile>>> = OnceLock::new();
static CONNECTED: OnceLock<Mutex<Option<ConnectedDevices>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<OpenProfile>> {
    OPEN.get_or_init(Mutex::default)
}

/// Where the section reads the open profile and the Run from, from now on.
pub(crate) fn set_open_profile(source: OpenProfile) {
    *lock(slot()) = Some(source);
}

/// Where the device count reads the plugged-in devices from, from now on. Until it is set no
/// device counts as plugged in.
pub(crate) fn set_connected_devices(source: ConnectedDevices) {
    *lock(CONNECTED.get_or_init(Mutex::default)) = Some(source);
}

/// The one device count of the state snapshot and the Trace tab's status bar (01 S185, S149):
/// devices with trace settings, plugged in and not.
pub(crate) fn device_counts(tracer: &Tracer) -> DeviceCounts {
    // The guard is a statement of its own: the source runs with the slot free.
    let source = lock(CONNECTED.get_or_init(Mutex::default)).clone();
    let connected = source.map(|read| read()).unwrap_or_default();
    tracer.device_counts(&connected)
}

/// The Program section's line about the Trace tab (01 S185): "Selected on the Trace tab: "
/// the device count, then the label every selected row gives itself.
pub(crate) fn selected_line(tracer: &Tracer) -> String {
    let labels = tracer.selected_labels();
    let rows = if labels.is_empty() {
        "no other rows".to_owned()
    } else {
        labels.join(", ")
    };
    format!(
        "Selected on the Trace tab: {}; {rows}",
        device_counts(tracer).text()
    )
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
        let mut lines = program_snapshot(&info);
        // The line about the Trace tab comes from the tracer, which asks every row for its
        // label; the fixed five-row line the window code builds is dropped (gap
        // TRACE-ROW-LIST-FIXED).
        lines.retain(|line| !line.starts_with("Trace rows ticked:"));
        let at = lines
            .iter()
            .position(|line| line.starts_with("Keep tracing on:"))
            .unwrap_or(lines.len());
        lines.insert(at, selected_line(&reader));
        lines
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
        // The setting is read and shown as "on" only for `True`.
        log_when_not_responding: matches!(
            config.value("global", "general", "log-when-not-responding"),
            Ok(Value::Bool(true))
        ),
        // `None` when it can't be read ("not available").
        log_level: match config.value("global", "general", "log-level") {
            Ok(Value::Text(level)) => Some(level),
            _ => None,
        },
        // The Trace tab's rows are not read here: `selected_line` builds that line.
        keep_on: tracer.keep_on(),
        ..ProgramInfo::default()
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
        assert!(!text.contains("Trace rows ticked"), "{text}");
        assert!(
            text.contains(
                "Selected on the Trace tab: 0 plugged in · 0 not plugged in; no other rows"
            ),
            "{text}"
        );
        set_open_profile(Arc::new(|| (Some("C:\\P\\flight.xml".to_owned()), true)));
        let text = tracer.snapshot_text();
        assert!(text.contains("Profile: flight.xml, running"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 01 S185 (3): the snapshot's device count has both kinds, from the devices that have trace
    /// settings: one plugged in, one not. The old line counted every saved device as "device(s)"
    /// while the status bar counted plugged-in ones only.
    #[test]
    fn the_selected_line_counts_plugged_and_unplugged_devices() {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let tracer = Tracer::new(clock, None);
        tracer.set_device(5, true);
        tracer.set_oos(6, true);
        tracer.set_window(true);
        tracer.set_row(gremlin_core::trace::Row::Path, true);
        set_connected_devices(Arc::new(|| vec![5]));
        assert_eq!(
            selected_line(&tracer),
            "Selected on the Trace tab: 1 plugged in · 1 not plugged in; \
             Out-of-step check (1), Window, Path"
        );
        assert_eq!(
            device_counts(&tracer),
            DeviceCounts {
                plugged: 1,
                unplugged: 1
            }
        );
    }
}
