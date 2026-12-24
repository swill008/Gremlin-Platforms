// SPDX-License-Identifier: GPL-3.0-only

//! The trace file and the saved settings: the folder, the size limit, the axis rate, Keep On,
//! and the pending-line flush.

use super::options::register_keep_on;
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

    /// trace.log's path, at once: it never waits for the writer, so the window's thread may ask
    /// (the control API's `trace.status` and `trace.controls` run there). Lines queued just
    /// before may not be on disk yet: a reader of the file calls [`Tracer::file_sync`] first.
    pub fn file_path(&self) -> Option<PathBuf> {
        self.state().dir.as_ref().map(|d| d.join(FILE_NAME))
    }

    /// Waits (bounded) until the writer has every queued line on disk, for a reader that must
    /// see every line written before it asked (Save Diagnostics' zip on its worker, the control
    /// API's `log` of the trace on the control thread). Never on the window's thread. The state
    /// lock is not held while waiting.
    pub fn file_sync(&self) {
        // A cheap handle clone: the wait must not hold the state lock.
        let writer = self.state().file.clone();
        if let Some(writer) = writer {
            writer.flush();
        }
    }

    #[cfg(test)]
    pub(super) fn rotations(&self) -> u64 {
        self.state()
            .file
            .as_ref()
            .map_or(0, file_io::Writer::rotations)
    }

    /// Starts the writer and the file reads on `threads` instead of the program's list (tests:
    /// a quit of their own). Before tracing is on.
    #[cfg(test)]
    pub(super) fn with_threads(self, threads: &'static crate::threads::Registry) -> Self {
        self.state().threads = threads;
        self
    }

    /// The writer's queue (tests: hold the writer so lines stay queued).
    #[cfg(test)]
    pub(super) fn file_queue(&self) -> Option<Arc<file_io::Queue>> {
        self.state().file.as_ref().map(file_io::Writer::queue)
    }

    /// trace.log's size as the writer last saw it ([`Tracer::file_facts`]): no wait and no disk
    /// access, so the window's thread may ask. After [`Tracer::file_sync`] it counts every line.
    pub fn file_size(&self) -> u64 {
        self.file_facts().size
    }

    /// The numbers the Trace tab shows of trace.log and trace.log.1, as last read: no disk
    /// access on the caller's thread (they are read again in the background after a call: by
    /// the writer, or before tracing was first on by a metadata read that opens neither file,
    /// 01 S149). Before the file has a folder: all empty.
    pub fn file_facts(&self) -> FileFacts {
        let (path, facts, now, threads) = {
            let s = self.state();
            if let Some(writer) = s.file.as_ref().filter(|w| w.running()) {
                return writer.facts();
            }
            let Some(dir) = s.dir.as_ref() else {
                return FileFacts::default();
            };
            (
                dir.join(FILE_NAME),
                Arc::clone(&s.facts),
                s.clock.monotonic(),
                s.threads,
            )
        };
        facts.read_later(path, now, threads);
        facts.get()
    }

    /// trace.log's size before it rolls over, in MB: the option `logs/trace-max-mb`
    /// (01 S248; the settings' own key `global/logs/trace-max-mb`), read each time; the
    /// option's default (`log_file::limits::TRACE_MAX_MB`) when it is not registered yet or
    /// holds something out of range.
    pub fn max_mb(&self) -> u32 {
        self.state().max_mb()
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
        {
            let mut s = self.state();
            s.axis_rate = rate;
            s.axis_interval = Duration::from_secs_f64(1.0 / rate);
        }
        self.run_hooks();
        ""
    }

    // --- the settings ---

    /// Hands the tracer the settings it keeps its ticks in: registers the `debug/trace/*`
    /// options (and `global/trace/keep-on`), then reads the saved ticks, out-of-step devices,
    /// rows (Memory, Qt categories and the seven of `rows` too) and axis rate. From
    /// now on every tick, row and rate change is saved. Call it after the settings are
    /// loaded and before `purge_unused`.
    pub fn attach_config(&self, config: Arc<Config>) {
        if let Err(e) = register_options(&config) {
            log::error!(target: "system", "Could not read the trace selections: {e}");
        }
        let text = |name: &str| match config.value(CFG_SECTION, CFG_GROUP, name) {
            Ok(Setting::Text(t)) => t,
            _ => String::new(),
        };
        let or = |t: String, empty: &str| if t.is_empty() { empty.to_owned() } else { t };
        // A saved text that is not JSON is skipped and logged, one row at a time; every good
        // row is read. A skipped row is not saved again (its saved text stays as it was), so
        // the defaults never overwrite rows that were not read.
        let mut unread: BTreeSet<&'static str> = BTreeSet::new();
        let mut good = |name: &'static str, empty: &str| -> Option<Json> {
            match serde_json::from_str::<Json>(&or(text(name), empty)) {
                Ok(json) => Some(json),
                Err(_) => {
                    log::error!(target: "system", "Could not read the trace selection {name}");
                    unread.insert(name);
                    None
                }
            }
        };
        let ticks = good(CFG_TICKS, "{}").map(|_| or(text(CFG_TICKS), "{}"));
        let oos = good(CFG_OOS, "[]").map(|_| or(text(CFG_OOS), "[]"));
        let response = good(CFG_RESPONSE, "[]");
        let memory = good(CFG_MEMORY, "[]");
        let qt = good(CFG_QT_CATEGORIES, "[]");
        let rows = good(CFG_ROWS, "[]");
        let osc = good(CFG_OSC, "[]");
        let keys = |json: Option<Json>| -> Vec<String> {
            match json {
                Some(Json::Array(rows)) => rows
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect(),
                _ => Vec::new(),
            }
        };
        if let Some(ticks) = ticks {
            self.load_ticks_json(&ticks);
        }
        if let Some(oos) = oos {
            self.load_oos_json(&oos);
        }
        {
            let mut s = self.state();
            s.hidhide_on = text(CFG_HIDHIDE) == "on";
            s.screen_saver_on = text(CFG_SCREEN_SAVER) == "on";
            s.window_on = text(CFG_WINDOW) == "on";
            s.timing_on = text(CFG_TIMING) == "on";
        }
        let response = keys(response);
        let memory = keys(memory);
        let qt = keys(qt);
        let rows = keys(rows);
        let osc = keys(osc);
        {
            let mut s = self.state();
            s.response_parts = response
                .iter()
                .map(String::as_str)
                .filter_map(ResponsePart::from_key)
                .collect();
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
            s.osc_areas = osc
                .iter()
                .map(String::as_str)
                .filter_map(OscArea::from_key)
                .collect();
        }
        self.response_sync();
        self.memory_sync();
        self.rows_sync();
        // The axis rate: a saved value out of range is the first choice.
        let number = |name: &str| match config.value(CFG_SECTION, CFG_GROUP, name) {
            Ok(Setting::Int(i)) => Some(i as f64),
            Ok(Setting::Float(f)) if f.is_finite() => Some(f),
            _ => None,
        };
        {
            let mut s = self.state();
            let (low, high) = AXIS_RATE_RANGE;
            let rate = number(CFG_AXIS_RATE)
                .filter(|v| *v >= low && *v <= high)
                .unwrap_or(AXIS_RATE_DEFAULT);
            s.axis_rate = rate;
            s.axis_interval = Duration::from_secs_f64(1.0 / rate);
            *lock(&s.config_slot) = Some(Arc::clone(&config));
            s.config = Some(config);
            s.unread = unread;
        }
    }

    /// The ticks, the out-of-step devices and the rows go to the settings.
    pub(super) fn persist(&self) {
        let (config, unread) = {
            let s = self.state();
            (s.config.clone(), s.unread.clone())
        };
        let Some(config) = config else {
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
        .filter(|(name, _)| !unread.contains(name))
        .try_for_each(|(name, text)| config.set(CFG_SECTION, CFG_GROUP, name, Setting::Text(text)));
        if let Err(e) = result {
            log::error!(target: "system", "Could not save the trace selections: {e}");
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
        self.run_hooks();
    }

    /// At start: with Keep tracing on, tracing and the selected rows come back (the rows are
    /// saved); tracing turning on writes the snapshot. With tracing already on, the snapshot is
    /// written (reason "start").
    pub fn restore_at_start(&self) {
        if self.enabled() {
            self.write_snapshot("start");
        } else if self.keep_on() {
            self.set_enabled(true);
        }
    }

    /// Clear Log: empties trace.log in place and clears the view; every older copy is left
    /// alone (01 S149, S249). Works while tracing is on (the lines traced before the click are
    /// written first, the next line starts the empty file with its date line). Returns at once, so
    /// the window's thread may call it even while a slow disk keeps the queue full: the
    /// writer (or, before tracing was first on, a short thread of its own) empties the file,
    /// then the view is cleared, the EVENT line "Trace file cleared" written and `done` called
    /// there with `Ok`; with Err (the file and why) nothing else changes.
    pub fn clear_file_then(&self, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let (dir, writer, facts, threads) = {
            let s = self.state();
            (
                s.dir.clone(),
                s.file.clone(),
                Arc::clone(&s.facts),
                s.threads,
            )
        };
        let Some(dir) = dir else {
            done(Ok(()));
            return;
        };
        let me = Arc::downgrade(&self.inner);
        let finish: file_io::Reply = Box::new(move |result| {
            if let (Ok(()), Some(inner)) = (&result, me.upgrade()) {
                let tracer = Tracer { inner };
                {
                    let mut s = tracer.state();
                    s.lines.clear();
                    s.version += 1;
                }
                tracer.event("Trace file cleared");
            }
            done(result);
        });
        match writer.filter(file_io::Writer::running) {
            Some(writer) => writer.clear_then(finish),
            None => file_io::clear_alone(dir.join(FILE_NAME), facts, threads, finish),
        }
    }

    /// [`Tracer::clear_file_then`] for a caller on a worker (the Log Files window's Empty):
    /// waits up to 5 s for the result.
    pub fn clear_file(&self) -> Result<(), String> {
        let (done, wait) = std::sync::mpsc::sync_channel(1);
        self.clear_file_then(move |result| {
            let _ = done.send(result);
        });
        wait.recv_timeout(file_io::WAIT)
            .unwrap_or_else(|_| Err("the trace file writer did not answer".to_owned()))
    }

    /// Writes the pending axis and OSC lines now (the flush timer's job; for tests and Stop).
    pub fn flush(&self, still: bool) {
        self.state().flush_pending(still);
    }
}
