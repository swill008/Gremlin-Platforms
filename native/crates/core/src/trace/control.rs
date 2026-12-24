// SPDX-License-Identifier: GPL-3.0-only

//! The tracer's start-up and on/off switch: construction, the clock and offset, the
//! change hooks, and the state snapshot.

use super::*;

impl Tracer {
    /// A tracer whose file is `dir/trace.log` (none: memory only).
    pub fn new(clock: Arc<dyn Clock>, dir: Option<PathBuf>) -> Self {
        let inner = Arc::new_cyclic(|me| Inner {
            enabled: AtomicBool::new(false),
            timing_flag: AtomicBool::new(false),
            timing: crate::trace_timing::Timing::default(),
            response: Response::new(Arc::clone(&clock)),
            memory_flag: AtomicBool::new(false),
            memory: crate::trace_memory::Memory::default(),
            rows_flag: AtomicU8::new(0),
            run_hint: AtomicU8::new(0),
            state: Mutex::new(State {
                clock,
                offset: None,
                me: me.clone(),
                dir,
                since: None,
                ticks: HashMap::new(),
                oos: HashSet::new(),
                hidhide_on: false,
                screen_saver_on: false,
                window_on: false,
                timing_on: false,
                response_parts: BTreeSet::new(),
                memory_parts: BTreeSet::new(),
                qt_categories: BTreeSet::new(),
                rows: BTreeSet::new(),
                qt_rules_outside: false,
                osc_areas: BTreeSet::new(),
                osc_device: OSC_DEVICE,
                lines: VecDeque::new(),
                version: 0,
                added: 0,
                notice: String::new(),
                recent: VecDeque::new(),
                last_date: None,
                axis_rate: AXIS_RATE_DEFAULT,
                axis_interval: AXIS_INTERVAL,
                axis_last: HashMap::new(),
                axis_pending: HashMap::new(),
                flush_timer: None,
                osc_last: HashMap::new(),
                osc_pending: HashMap::new(),
                osc_repeat: HashMap::new(),
                log_counts: HashMap::new(),
                last_raw: HashMap::new(),
                last_written: HashMap::new(),
                file: None,
                facts: Arc::default(),
                threads: crate::threads::global(),
                config_slot: Arc::default(),
                config: None,
                unread: BTreeSet::new(),
                hooks: Vec::new(),
                closing_hooks: Vec::new(),
                providers: Vec::new(),
            }),
        });
        Self { inner }
    }

    /// Stamps in this fixed offset instead of local time (tests, or a caller that read it).
    #[must_use]
    pub fn with_offset(self, offset: UtcOffset) -> Self {
        self.state().offset = Some(offset);
        self
    }

    pub(super) fn state(&self) -> std::sync::MutexGuard<'_, State> {
        lock(&self.inner.state)
    }

    /// The clock the tracer stamps with (timers of the probes and the watch run on it).
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.state().clock.clone()
    }

    /// `HH:MM:SS.mmm` of `t` in the tracer's time zone.
    pub fn stamp_text(&self, t: SystemTime) -> String {
        self.state().stamp(t)
    }

    /// Today's date, `YYYY-MM-DD`, in the tracer's time zone.
    pub fn day_text(&self) -> String {
        let s = self.state();
        s.day(s.clock.now())
    }

    /// Tracing is on (one atomic load: the fast path of every tap).
    pub fn enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Acquire)
    }

    pub fn since(&self) -> Option<SystemTime> {
        self.state().since
    }

    /// Runs the change hooks: something the Trace tab shows changed outside the tracer (a
    /// device's last-seen time was read), so the open tab builds its list again.
    pub fn notify_changed(&self) {
        self.run_hooks();
    }

    pub(super) fn run_hooks(&self) {
        let hooks = self.state().hooks.clone();
        for hook in hooks {
            hook();
        }
    }

    /// `callback()` runs after every change of the trace's settings: tracing on or off, and
    /// every setter (device and control selections, Out-of-step, every row, the numbers and
    /// Keep tracing on; 01 S146 (2), 13 S87). It runs on the caller's thread.
    pub fn on_change(&self, callback: impl Fn() + Send + Sync + 'static) {
        self.state().hooks.push(Arc::new(callback));
    }

    /// A hook run just before Tracing goes off, while it is still on (a last line can be
    /// written, e.g. the closing TIMING summary).
    #[cfg(test)]
    pub fn on_closing(&self, callback: impl Fn() + Send + Sync + 'static) {
        self.state().closing_hooks.push(Arc::new(callback));
    }

    /// Turns tracing on or off (never saved). Writes an EVENT line, the state snapshot on
    /// turning on, and runs the on_change hooks.
    pub fn set_enabled(&self, on: bool) {
        if !on && self.enabled() {
            self.timing_flush();
            let hooks = self.state().closing_hooks.clone();
            for hook in hooks {
                hook();
            }
        }
        {
            let mut s = self.state();
            if on == self.enabled() {
                return;
            }
            if on {
                s.open_file();
                s.osc_reset();
                s.since = Some(s.clock.now());
                self.inner.enabled.store(true, Ordering::Release);
                s.last_date = None; // "Tracing on" starts with a date line
                s.event("Tracing on");
            } else {
                s.flush_pending(true);
                s.event("Tracing off");
                self.inner.enabled.store(false, Ordering::Release);
                s.since = None;
                s.cancel_flush();
            }
        }
        if on {
            self.write_snapshot("tracing on");
        }
        self.timing_sync();
        self.response_sync();
        self.memory_sync();
        self.rows_sync();
        self.run_hooks();
    }

    // --- state snapshot (01 S146-S150) ---

    /// A section of the state snapshot: `provider()` returns its lines. A section
    /// registered again replaces the earlier provider.
    pub fn register_snapshot(
        &self,
        section: &str,
        provider: impl Fn() -> Vec<String> + Send + Sync + 'static,
    ) {
        let mut s = self.state();
        let provider: Provider = Arc::new(provider);
        match s.providers.iter_mut().find(|(name, _)| name == section) {
            Some(slot) => slot.1 = provider,
            None => s.providers.push((section.to_owned(), provider)),
        }
    }

    /// One section's lines; a missing or panicking provider reads `<section>: not available`.
    /// Called with the state lock free: a provider may take its owner's lock or call the
    /// tracer (the Screen Saver Mode provider did both: a self-deadlock, 2026-12-13).
    pub(super) fn section_lines(section: &str, provider: Option<&Provider>) -> Vec<String> {
        let Some(provider) = provider else {
            return vec![format!("{section}: not available")];
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| provider()))
            .unwrap_or_else(|_| vec![format!("{section}: not available")])
    }

    /// The `State (<reason>)` line and every section's lines, as one block (S185): each
    /// section's provider is called first (lock free), then the header and all the lines are
    /// added in one hold of the lock, so no other line lands inside the block (a line a
    /// provider writes itself comes before it). Nothing is written when tracing went off
    /// while the providers ran.
    pub(super) fn write_section_lines(&self, reason: &str, sections: &[String]) {
        if !self.enabled() {
            return;
        }
        let providers = self.state().providers_of(sections);
        let lines: Vec<String> = providers
            .into_iter()
            .flat_map(|(section, provider)| Self::section_lines(&section, provider.as_ref()))
            .collect();
        let mut s = self.state();
        if !self.enabled() {
            return;
        }
        s.add(EVENT, STATE, &format!("State ({reason})"), false, None);
        for line in lines {
            s.add(EVENT, STATE, &line, false, None);
        }
    }

    /// `State (<reason>)` and every section's lines (only while tracing is on).
    pub fn write_snapshot(&self, reason: &str) {
        let sections: Vec<String> = {
            let s = self.state();
            s.providers.iter().map(|(n, _)| n.clone()).collect()
        };
        self.write_section_lines(reason, &sections);
    }

    /// A section's state changed: its lines are written again.
    pub fn snapshot_changed(&self, section: &str) {
        let known = self.state().providers.iter().any(|(n, _)| n == section);
        if known {
            self.write_section_lines(&format!("{section} changed"), &[section.to_owned()]);
        }
    }

    /// Every section's lines, one per line (Save Diagnostics' state.txt).
    pub fn snapshot_text(&self) -> String {
        let providers = {
            let s = self.state();
            let sections: Vec<String> = s.providers.iter().map(|(n, _)| n.clone()).collect();
            s.providers_of(&sections)
        };
        let mut out = String::new();
        for (section, provider) in providers {
            for line in Self::section_lines(&section, provider.as_ref()) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }
}
