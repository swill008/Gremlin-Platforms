// SPDX-License-Identifier: GPL-3.0-only

//! The trace file and the saved settings: the folder, the size limit, the axis rate, Keep On,
//! and the pending-line flush.

use super::options::register_keep_on;
use super::state::older_path;
use super::*;

impl Tracer {
    // --- the file ---

    /// The folder of trace.log, for a tracer made without one; false if it has one.
    pub(super) fn take_folder(&self, dir: PathBuf) -> bool {
        let mut state = self.state();
        if state.dir.is_some() {
            return false;
        }
        state.dir = Some(dir);
        if self.enabled() {
            state.open_file();
        }
        true
    }

    pub fn file_path(&self) -> Option<PathBuf> {
        self.state().dir.as_ref().map(|d| d.join(FILE_NAME))
    }

    pub fn file_size(&self) -> u64 {
        self.file_path()
            .and_then(|p| std::fs::metadata(p).ok())
            .map_or(0, |m| m.len())
    }

    pub fn max_mb(&self) -> u32 {
        u32::try_from(self.state().max_bytes / (1024 * 1024)).unwrap_or(MAX_MB_CHOICES[0])
    }

    /// Sets the max size (1 to 1000 MB, whole numbers), applied at once: a file already
    /// over it rolls over at the next line. Returns "" or why it was refused.
    pub fn set_max_mb(&self, mb: f64) -> &'static str {
        let (low, high) = MAX_MB_RANGE;
        if !mb.is_finite() || mb.fract() != 0.0 || mb < f64::from(low) || mb > f64::from(high) {
            return MAX_MB_TEXT;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bytes = mb as u64 * 1024 * 1024;
        #[allow(clippy::cast_possible_truncation)]
        self.save_value(CFG_MAX_MB, Setting::Int(mb as i64));
        self.state().max_bytes = bytes;
        ""
    }

    /// Axis lines per second per axis.
    pub fn axis_rate(&self) -> f64 {
        self.state().axis_rate
    }

    /// Sets the Axis lines rate (0.1 to 50 per second, decimals too), applied at once.
    /// Returns "" or why it was refused.
    pub fn set_axis_rate(&self, rate: f64) -> &'static str {
        let (low, high) = AXIS_RATE_RANGE;
        if !rate.is_finite() || rate < low || rate > high {
            return AXIS_RATE_TEXT;
        }
        let rate = (rate * 1000.0).round() / 1000.0;
        self.save_value(CFG_AXIS_RATE, Setting::Float(rate));
        let mut s = self.state();
        s.axis_rate = rate;
        s.axis_interval = Duration::from_secs_f64(1.0 / rate);
        ""
    }

    // --- the settings ---

    /// Hands the tracer the settings it keeps its ticks in: registers the `debug/trace/*`
    /// options (and `global/trace/keep-on`), then reads the saved ticks, out-of-step devices,
    /// rows (Memory, Qt categories and the seven of `rows` too), max size and axis rate. From
    /// now on every tick, row, size and rate change is saved. Call it after the settings are
    /// loaded and before `purge_unused`.
    pub fn attach_config(&self, config: Arc<Config>) {
        if let Err(e) = register_options(&config) {
            log::error!(target: "system", "Could not read the trace ticks: {e}");
        }
        let text = |name: &str| match config.value(CFG_SECTION, CFG_GROUP, name) {
            Ok(Setting::Text(t)) => t,
            _ => String::new(),
        };
        let or = |t: String, empty: &str| if t.is_empty() { empty.to_owned() } else { t };
        let valid = |t: &str| serde_json::from_str::<Json>(t).is_ok();
        // A saved text that is not JSON stops the read there; what came before stays
        // (the read gives up at the first bad entry and keeps what it had gathered).
        'read: {
            let ticks = or(text(CFG_TICKS), "{}");
            if !valid(&ticks) {
                log::error!(target: "system", "Could not read the trace ticks");
                break 'read;
            }
            self.load_ticks_json(&ticks);
            let oos = or(text(CFG_OOS), "[]");
            if !valid(&oos) {
                log::error!(target: "system", "Could not read the trace ticks");
                break 'read;
            }
            self.load_oos_json(&oos);
            {
                let mut s = self.state();
                s.hidhide_on = text(CFG_HIDHIDE) == "on";
                s.screen_saver_on = text(CFG_SCREEN_SAVER) == "on";
                s.window_on = text(CFG_WINDOW) == "on";
                s.timing_on = text(CFG_TIMING) == "on";
            }
            let response = or(text(CFG_RESPONSE), "[]");
            self.state().response_parts = match serde_json::from_str::<Json>(&response) {
                Ok(Json::Array(rows)) => rows
                    .iter()
                    .filter_map(Json::as_str)
                    .filter_map(ResponsePart::from_key)
                    .collect(),
                _ => BTreeSet::new(),
            };
            self.response_sync();
            let keys = |name: &str| -> Vec<String> {
                match serde_json::from_str::<Json>(&or(text(name), "[]")) {
                    Ok(Json::Array(rows)) => rows
                        .iter()
                        .filter_map(Json::as_str)
                        .map(str::to_owned)
                        .collect(),
                    _ => Vec::new(),
                }
            };
            {
                let memory = keys(CFG_MEMORY);
                let qt = keys(CFG_QT_CATEGORIES);
                let rows = keys(CFG_ROWS);
                let mut s = self.state();
                s.memory_parts = memory
                    .iter()
                    .map(String::as_str)
                    .filter_map(MemoryPart::from_key)
                    .collect();
                s.qt_categories = qt
                    .iter()
                    .map(String::as_str)
                    .filter_map(QtCategory::from_key)
                    .collect();
                s.rows = rows
                    .iter()
                    .map(String::as_str)
                    .filter_map(Row::from_key)
                    .collect();
            }
            self.memory_sync();
            self.rows_sync();
            let osc = or(text(CFG_OSC), "[]");
            match serde_json::from_str::<Json>(&osc) {
                Ok(Json::Array(rows)) => {
                    self.state().osc_areas = rows
                        .iter()
                        .filter_map(Json::as_str)
                        .filter_map(OscArea::from_key)
                        .collect();
                }
                Ok(_) => self.state().osc_areas = BTreeSet::new(),
                Err(_) => log::error!(target: "system", "Could not read the trace ticks"),
            }
        }
        // The max size and the axis rate: a saved value out of range is the first choice.
        let number = |name: &str| match config.value(CFG_SECTION, CFG_GROUP, name) {
            Ok(Setting::Int(i)) => Some(i as f64),
            Ok(Setting::Float(f)) if f.is_finite() => Some(f),
            _ => None,
        };
        {
            let mut s = self.state();
            let (low, high) = MAX_MB_RANGE;
            let mb = number(CFG_MAX_MB)
                .filter(|v| v.fract() == 0.0 && *v >= f64::from(low) && *v <= f64::from(high))
                .map_or(MAX_MB_CHOICES[0], |v| v as u32);
            s.max_bytes = u64::from(mb) * 1024 * 1024;
            let (low, high) = AXIS_RATE_RANGE;
            let rate = number(CFG_AXIS_RATE)
                .filter(|v| *v >= low && *v <= high)
                .unwrap_or(AXIS_RATE_DEFAULT);
            s.axis_rate = rate;
            s.axis_interval = Duration::from_secs_f64(1.0 / rate);
            s.config = Some(config);
        }
    }

    /// The ticks, the out-of-step devices and the rows go to the settings.
    pub(super) fn persist(&self) {
        let Some(config) = self.state().config.clone() else {
            return;
        };
        let (hidhide, saver, window, timing, response, osc, memory, qt, rows) = {
            let s = self.state();
            let on = |b: bool| if b { "on" } else { "" }.to_owned();
            (
                on(s.hidhide_on),
                on(s.screen_saver_on),
                on(s.window_on),
                on(s.timing_on),
                python_json_dumps_sorted(&Json::Array(
                    ResponsePart::ALL
                        .iter()
                        .filter(|p| s.response_parts.contains(p))
                        .map(|p| json!(p.key()))
                        .collect(),
                )),
                python_json_dumps_sorted(&Json::Array(
                    OscArea::ALL
                        .iter()
                        .filter(|a| s.osc_areas.contains(a))
                        .map(|a| json!(a.key()))
                        .collect(),
                )),
                python_json_dumps_sorted(&Json::Array(
                    MemoryPart::ALL
                        .iter()
                        .filter(|p| s.memory_parts.contains(p))
                        .map(|p| json!(p.key()))
                        .collect(),
                )),
                python_json_dumps_sorted(&Json::Array(
                    QtCategory::ALL
                        .iter()
                        .filter(|c| s.qt_categories.contains(c))
                        .map(|c| json!(c.key()))
                        .collect(),
                )),
                python_json_dumps_sorted(&Json::Array(
                    Row::ALL
                        .iter()
                        .filter(|r| s.rows.contains(r))
                        .map(|r| json!(r.key()))
                        .collect(),
                )),
            )
        };
        let result = [
            (CFG_TICKS, self.ticks_json()),
            (CFG_OOS, self.oos_json()),
            (CFG_HIDHIDE, hidhide),
            (CFG_SCREEN_SAVER, saver),
            (CFG_WINDOW, window),
            (CFG_TIMING, timing),
            (CFG_RESPONSE, response),
            (CFG_OSC, osc),
            (CFG_MEMORY, memory),
            (CFG_QT_CATEGORIES, qt),
            (CFG_ROWS, rows),
        ]
        .into_iter()
        .try_for_each(|(name, text)| config.set(CFG_SECTION, CFG_GROUP, name, Setting::Text(text)));
        if let Err(e) = result {
            log::error!(target: "system", "Could not save the trace ticks: {e}");
        }
    }

    /// One setting, a failure is logged.
    pub(super) fn save_value(&self, name: &str, value: Setting) {
        let Some(config) = self.state().config.clone() else {
            return;
        };
        if let Err(e) = config.set(CFG_SECTION, CFG_GROUP, name, value) {
            log::error!(target: "system", "Could not save the trace {name}: {e}");
        }
    }

    /// Keep tracing on after a restart (`global/trace/keep-on`, off at first).
    pub fn keep_on(&self) -> bool {
        let Some(config) = self.state().config.clone() else {
            return false;
        };
        register_keep_on(&config).is_ok()
            && matches!(
                config.value("global", "trace", CFG_KEEP_ON),
                Ok(Setting::Bool(true))
            )
    }

    /// Saves Keep tracing on and writes the Program section again.
    pub fn set_keep_on(&self, on: bool) {
        // Own statement: an `if let` head would keep the Tracer lock for the whole body
        // (edition 2021), and `config.set` runs the `on_change` hook (LOCK-AUDIT item 2).
        let config = self.state().config.clone();
        if let Some(config) = config {
            let result = register_keep_on(&config)
                .and_then(|()| config.set("global", "trace", CFG_KEEP_ON, Setting::Bool(on)));
            if let Err(e) = result {
                log::error!(target: "system", "Could not save Keep tracing on: {e}");
            }
        }
        self.snapshot_changed("Program");
    }

    /// At start: with Keep tracing on, tracing and the ticked rows come back (the rows are
    /// saved); tracing turning on writes the snapshot. With tracing already on, the snapshot is
    /// written (reason "start").
    pub fn restore_at_start(&self) {
        if self.enabled() {
            self.write_snapshot("start");
        } else if self.keep_on() {
            self.set_enabled(true);
        }
    }

    /// Empties trace.log, deletes trace.log.1 and clears the view. Works while tracing is
    /// on (the next line starts at the top of the empty file). Err: the file and why
    /// (nothing else changes then).
    pub fn clear_file(&self) -> Result<(), String> {
        {
            let mut s = self.state();
            let Some(dir) = s.dir.clone() else {
                return Ok(());
            };
            let path = dir.join(FILE_NAME);
            let older = older_path(&path);
            if let Some(state) = s.file.as_mut() {
                state.file = None;
                state.size = 0;
            }
            if path.exists() {
                File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            match std::fs::remove_file(&older) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", older.display())),
            }
            s.lines.clear();
            s.version += 1;
        }
        self.event("Trace file cleared");
        Ok(())
    }

    /// Writes the pending axis and OSC lines now (the flush timer's job; for tests and Stop).
    pub fn flush(&self, still: bool) {
        self.state().flush_pending(still);
    }
}
