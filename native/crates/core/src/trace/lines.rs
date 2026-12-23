// SPDX-License-Identifier: GPL-3.0-only

//! The trace lines: the taps the program calls (RAW, WIRING, OUTPUT, OSC, WINDOW, ...) and
//! the ring the Trace tab reads.

use super::*;

impl Tracer {
    // --- lines ---

    /// A line of the trace for an event ("Profile started", ...).
    pub fn event(&self, text: &str) {
        if !self.enabled() {
            return;
        }
        self.state().event(text);
        if text == "Profile stopped"
            || text.starts_with("Profile started")
            || text.starts_with("Profile restarted")
        {
            // Run state is part of the Program section; the hint says which while the line is
            // followed by the snapshot (the Stop line is written before the Run has let go).
            self.inner.run_hint.store(
                if text == "Profile stopped" { 1 } else { 2 },
                Ordering::SeqCst,
            );
            let _reset = RunHintReset(&self.inner.run_hint);
            self.snapshot_changed("Program");
        }
    }

    /// `Some(true)` while a Profile started/restarted line is followed by
    /// the snapshot, `Some(false)` after Profile stopped, else none. For the Program section's
    /// provider (the Run has not let go yet when the Stop line is written).
    pub fn run_hint(&self) -> Option<bool> {
        match self.inner.run_hint.load(Ordering::SeqCst) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }

    /// The value as received from the driver; axes rate limited. `raw_value` is the
    /// uncalibrated value, shown as `raw R  calibrated V`. `label` builds the control
    /// column and runs only for a selected control.
    pub fn raw(
        &self,
        device: DeviceKey,
        kind: Kind,
        index: u32,
        value: &Value,
        raw_value: Option<&str>,
        label: impl FnOnce() -> String,
    ) {
        if !self.enabled() {
            return;
        }
        let key = (device, kind, index);
        let now = {
            let mut s = self.state();
            if !s.ticked(device, kind, index) {
                return;
            }
            if let Value::Axis(v) = value {
                let t = s.clock.now();
                s.last_raw.insert(key, (*v, t));
            }
            s.clock.monotonic()
        };
        // The label is the caller's code: called with the state lock free.
        let control = label();
        let mut s = self.state();
        let mut detail = value_text(kind, value, raw_value);
        if kind == Kind::Axis {
            // An axis with no line yet writes at once, whatever the clock reads (a monotonic
            // clock starts near zero: its first interval is no earlier line).
            let recent = s
                .axis_last
                .get(&key)
                .is_some_and(|last| now.saturating_sub(*last) < s.axis_interval);
            if recent {
                let count = s.axis_pending.get(&key).map_or(1, |p| p.4 + 1);
                s.axis_pending
                    .insert(key, (control, RAW.to_owned(), detail, now, count));
                s.schedule_flush();
                return;
            }
            let pending = s.axis_pending.remove(&key);
            s.axis_last.insert(key, now);
            if let Some(p) = pending.filter(|p| p.4 > 1) {
                detail.push_str(&format!("  ({} values between)", p.4 - 1));
            }
        }
        s.add(RAW, &control, &detail, false, None);
    }

    /// A WIRING line for a selected control.
    pub fn wiring(
        &self,
        device: DeviceKey,
        kind: Kind,
        index: u32,
        text: &str,
        label: impl FnOnce() -> String,
    ) {
        if !self.enabled() {
            return;
        }
        if self.ticked(device, kind, index) {
            // The label is the caller's code: called with the state lock free.
            let control = label();
            self.state().add(WIRING, &control, text, false, None);
        }
    }

    /// An output write and its result; logged only for a selected current input (or an OSC
    /// input with the Inputs area selected). `"written"` also records the value for the
    /// out-of-step watch. `name` is the output's name (see [`output_name`]); `label` is the
    /// current input's control column.
    pub fn output(&self, w: &OutputWrite<'_>, label: impl FnOnce() -> String) {
        let OutputWrite {
            vjoy_id,
            kind,
            index,
            value,
            name,
            result,
        } = *w;
        if !self.enabled() {
            return;
        }
        if result == "written" {
            // Any int or float is recorded, a button's bool included; a hat's
            // direction is neither.
            let number = match value {
                Value::Axis(v) => Some(*v),
                Value::Button(on) => Some(f64::from(u8::from(*on))),
                Value::Text(_) => None,
            };
            if let Some(v) = number {
                let mut s = self.state();
                let t = s.clock.now();
                s.last_written.insert((vjoy_id, kind, index), (v, t));
            }
        }
        let Some(cur) = current_input() else { return };
        let head = result.split(' ').next().unwrap_or("").trim_end_matches(':');
        let point = if matches!(head, "blocked" | "missing") {
            BLOCKED
        } else {
            OUTPUT
        };
        let shown = match (kind, value) {
            (Kind::Axis, Value::Axis(v)) => format!("{v:+.3}"),
            (_, Value::Axis(v)) => v.to_string(),
            (_, Value::Button(b)) => if *b { "True" } else { "False" }.to_owned(),
            (_, Value::Text(t)) => t.clone(),
        };
        let key = format!("vjoy {vjoy_id} {} {index}", kind.key());
        let detail = format!("vJoy {vjoy_id} {name} = {shown} · {result}");
        let control = self.input_label(cur, label);
        self.state().input_add(cur, point, &key, &detail, control);
    }

    /// An OUTPUT line for a write that is not a vJoy one (the mouse): logged only for a selected
    /// current input (or an OSC input with the Inputs area selected), like [`Tracer::output`].
    /// `key` names the output for the OSC rate limit; `label` builds the current input's
    /// control column.
    pub fn output_text(&self, key: &str, detail: &str, label: impl FnOnce() -> String) {
        if !self.enabled() {
            return;
        }
        let Some(cur) = current_input() else { return };
        let control = self.input_label(cur, label);
        self.state().input_add(cur, OUTPUT, key, detail, control);
    }

    /// An Xbox pad write (06 S86, 09 S166): `<pad> <control> = value · result`, an OUTPUT
    /// line, or BLOCKED when it was not sent (`blocked (...)`), for a selected current input
    /// (or an OSC input with the Inputs area selected), like [`Tracer::output`].
    pub fn xbox_output(
        &self,
        pad: &str,
        control: &str,
        shown: &str,
        result: &str,
        label: impl FnOnce() -> String,
    ) {
        if !self.enabled() {
            return;
        }
        let Some(cur) = current_input() else { return };
        let point = if result.starts_with("blocked") {
            BLOCKED
        } else {
            OUTPUT
        };
        let key = format!("xbox {pad} {control}");
        let detail = format!("{pad} {control} = {shown} · {result}");
        let column = self.input_label(cur, label);
        self.state().input_add(cur, point, &key, &detail, column);
    }

    /// The current input's control column when it is selected: `label()` is the caller's code,
    /// so it runs with the state lock free.
    pub(super) fn input_label(
        &self,
        cur: InputKey,
        label: impl FnOnce() -> String,
    ) -> Option<String> {
        self.ticked(cur.0, cur.1, cur.2).then(label)
    }

    /// A held vJoy reset by the keep-alive (06 S54): one OUTPUT line.
    pub fn vjoy_keep_alive(&self, vjoy_id: u32, idle_s: f64) {
        if !self.enabled() {
            return;
        }
        self.state().add(
            OUTPUT,
            &format!("vjoy {vjoy_id}"),
            &format!(
                "vJoy {vjoy_id} keep-alive reset (idle {} s)",
                idle_s.round()
            ),
            false,
            None,
        );
    }

    /// A Map to Mouse output (06 S86): one line per change, for a selected current input.
    pub fn mouse(&self, text: &str, label: impl FnOnce() -> String) {
        self.current_output("mouse", text, label);
    }

    /// A change an action reports (a Condition's branch, 05 S160), for a selected current input.
    pub fn action(&self, text: &str, label: impl FnOnce() -> String) {
        self.current_output("action", text, label);
    }

    pub(super) fn current_output(&self, key: &str, text: &str, label: impl FnOnce() -> String) {
        if !self.enabled() {
            return;
        }
        let Some(cur) = current_input() else { return };
        let control = self.input_label(cur, label);
        self.state().input_add(cur, OUTPUT, key, text, control);
    }

    pub fn last_written(&self, vjoy_id: u32, kind: Kind, index: u32) -> Option<(f64, SystemTime)> {
        self.state()
            .last_written
            .get(&(vjoy_id, kind, index))
            .copied()
    }

    pub fn last_raw(&self, device: DeviceKey, kind: Kind, index: u32) -> Option<(f64, SystemTime)> {
        self.state().last_raw.get(&(device, kind, index)).copied()
    }

    /// These vJoy devices were put at rest when released (06 S17): rest is what was last
    /// written, so the out-of-step watch compares with it.
    pub fn rested(&self, vjoy_ids: &[u32]) {
        let mut s = self.state();
        let now = s.clock.now();
        for (key, value) in &mut s.last_written {
            if vjoy_ids.contains(&key.0) {
                *value = (0.0, now);
            }
        }
    }

    /// A HIDHIDE line (control "HidHide"); a warning raises the notice.
    pub fn hidhide(&self, text: &str, warning: bool) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        s.add(HIDHIDE, "HidHide", text, warning, None);
        if warning {
            s.notice = format!("HidHide: {text}");
        }
    }

    /// One OSC line for an area; nothing unless tracing is on and the area is selected.
    /// `rate`: a per-message line, limited per key with "(N messages between)". `blocked`
    /// (an expected refusal or drop) with a key: never capped, rate-limited per key and
    /// text. `warning` (an error) with a key: the same (area, key, text) at most
    /// [`REPEAT_LIMIT`] times, then one note.
    pub fn osc(&self, area: OscArea, text: &str, opts: OscOpts<'_>) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if !s.osc_on(area) {
            return;
        }
        let point = if opts.blocked { BLOCKED } else { OSC };
        let control = format!("OSC {}", area.name());
        let mut detail = text.to_owned();
        if let (true, Some(key)) = (opts.warning, opts.key) {
            let rkey = (area.key().to_owned(), key.to_owned(), detail.clone());
            if s.osc_repeat.len() >= MAX_KEYS && !s.osc_repeat.contains_key(&rkey) {
                s.osc_repeat.clear();
            }
            let count = s.osc_repeat.get(&rkey).copied().unwrap_or(0) + 1;
            if count > REPEAT_LIMIT + 1 {
                return;
            }
            s.osc_repeat.insert(rkey, count);
            if count == REPEAT_LIMIT + 1 {
                s.add(
                    point,
                    &control,
                    &format!("{detail}  {OSC_REPEAT_NOTE}"),
                    true,
                    None,
                );
                return;
            }
        } else if opts.rate || (opts.blocked && opts.key.is_some()) {
            // A refusal: per key and reason (another reason shows at once).
            let name = match (opts.blocked, opts.key) {
                (true, key) => format!("blocked:{}:{detail}", key.unwrap_or("None")),
                (false, None) => String::new(),
                (false, Some(key)) => key.to_owned(),
            };
            let okey = (area.key().to_owned(), name);
            match s.rate_limited(okey, point, &control, &detail) {
                Some(limited) => detail = limited,
                None => return,
            }
        }
        s.add(point, &control, &detail, opts.warning, None);
        if opts.warning {
            s.notice = format!("{control}: {text}");
        }
    }

    /// Clears the OSC rate, repeat and limited-log counts (Run start; tracing on).
    pub fn osc_reset(&self) {
        self.state().osc_reset();
    }

    /// The text to log for a repeated system/user log line, at most [`REPEAT_LIMIT`] times
    /// per (logger, key) per Run, then once with a note; None: do not log it. Counts are
    /// cleared by [`osc_reset`](Self::osc_reset).
    pub fn log_limited(&self, logger: &str, key: &str, text: &str) -> Option<String> {
        let mut s = self.state();
        let ckey = (logger.to_owned(), key.to_owned());
        if s.log_counts.len() >= MAX_KEYS && !s.log_counts.contains_key(&ckey) {
            s.log_counts.clear();
        }
        let count = s.log_counts.get(&ckey).copied().unwrap_or(0) + 1;
        if count > REPEAT_LIMIT + 1 {
            return None;
        }
        s.log_counts.insert(ckey, count);
        Some(if count == REPEAT_LIMIT + 1 {
            format!("{text}  {LOG_REPEAT_NOTE}")
        } else {
            text.to_owned()
        })
    }

    /// One SCREEN SAVER line (control "Screen Saver Mode") while tracing is on and the row
    /// is selected. With `ring` the line also goes to the recent ring, whatever the tick.
    pub fn screen_saver(&self, text: &str, ring: bool, t: Option<SystemTime>) {
        if ring {
            self.recent("Screen Saver Mode", text, t);
        }
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if s.screen_saver_on {
            s.add(SCREEN_SAVER, "Screen Saver Mode", text, false, t);
        }
    }

    /// One WINDOW line while tracing is on and Window is selected.
    pub fn window(&self, control: &str, text: &str) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if s.window_on {
            s.add(WINDOW, control, text, false, None);
        }
    }

    /// One TIMING line while tracing is on and Timing is selected.
    pub fn timing(&self, text: &str, warning: bool) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        if s.timing_on {
            s.add(TIMING, "Timing", text, warning, None);
        }
    }

    /// MEMORY lines (the Memory row, `trace_memory`), written together while Tracing is on.
    pub(crate) fn add_memory_lines(&self, rows: &[crate::trace_memory::MemoryRow]) {
        if rows.is_empty() || !self.enabled() {
            return;
        }
        let mut s = self.state();
        for (control, detail, warning) in rows {
            s.add(MEMORY, control, detail, *warning, None);
        }
    }

    /// The newest `max` MEMORY lines in the ring, oldest first (`perf.memory`, Save
    /// Diagnostics).
    pub fn memory_lines(&self, max: usize) -> Vec<Line> {
        let s = self.state();
        let mut out: Vec<Line> = s
            .lines
            .iter()
            .rev()
            .filter(|l| l.point == MEMORY)
            .take(max)
            .cloned()
            .collect();
        out.reverse();
        out
    }

    /// Keeps one line in the recent ring (last [`RECENT_MAX`]), always, whatever Tracing
    /// says; writes no file. `t` is when the line happened, when written later.
    pub fn recent(&self, control: &str, text: &str, t: Option<SystemTime>) {
        let mut s = self.state();
        let t = t.unwrap_or_else(|| s.clock.now());
        let line = format!(
            "{}  {}  {text}",
            s.stamp(t),
            if control.is_empty() { "-" } else { control }
        );
        if s.recent.len() == RECENT_MAX {
            s.recent.pop_front();
        }
        s.recent.push_back(line);
    }

    /// The recent ring, oldest first, as `HH:MM:SS.mmm  control  text`.
    pub fn recent_lines(&self) -> Vec<String> {
        self.state().recent.iter().cloned().collect()
    }

    /// A warning line; it raises the notice at the top of the tab.
    pub fn warn(&self, point: &str, control: &str, text: &str) {
        if !self.enabled() {
            return;
        }
        let mut s = self.state();
        s.add(point, control, text, true, None);
        s.notice = if control.is_empty() {
            text.to_owned()
        } else {
            format!("{control}: {text}")
        };
    }

    pub fn notice(&self) -> String {
        self.state().notice.clone()
    }

    pub fn clear_notice(&self) {
        let mut s = self.state();
        s.notice.clear();
        s.version += 1;
    }

    // --- view ---

    /// The ring the Trace tab reads, oldest first (at most [`MAX_LINES`]).
    pub fn lines(&self) -> Vec<Line> {
        self.state().lines.iter().cloned().collect()
    }

    /// The ring's lines numbered after `after` (control API `trace.read`), oldest first, at
    /// most `limit` of them. Each is `(n, line)` with `n` the running number (the first line
    /// ever added is 1; a Clear View does not renumber). Returns `(lines, next, first)`: `next`
    /// is the number to pass as `after` to read on, `first` the oldest number still in the ring
    /// (0 when it is empty); `first > after + 1` means lines were lost to the ring or a clear.
    #[cfg(test)]
    pub fn lines_since(&self, after: u64, limit: usize) -> (Vec<(u64, Line)>, u64, u64) {
        self.lines_since_where(after, limit, &|_| true)
    }

    /// [`lines_since`](Self::lines_since) keeping only the lines `keep` says yes to (the Trace
    /// tab's Show and Find filters). `limit` counts the kept lines; `next` moves past every
    /// line looked at, so a quiet filter does not look at the same lines again.
    pub fn lines_since_where(
        &self,
        after: u64,
        limit: usize,
        keep: &dyn Fn(&Line) -> bool,
    ) -> (Vec<(u64, Line)>, u64, u64) {
        let s = self.state();
        let held = s.lines.len() as u64;
        let first_n = s.added - held + 1;
        let skip = after.saturating_add(1).saturating_sub(first_n).min(held);
        let mut rows: Vec<(u64, Line)> = Vec::new();
        let mut next = None;
        for (i, line) in s
            .lines
            .iter()
            .enumerate()
            .skip(usize::try_from(skip).unwrap_or(usize::MAX))
        {
            let n = first_n + i as u64;
            if keep(line) {
                if rows.len() >= limit {
                    break;
                }
                rows.push((n, line.clone()));
            }
            next = Some(n);
        }
        // Nothing looked at: everything up to `added` is read or gone.
        let next = next.unwrap_or(s.added);
        (rows, next, if held == 0 { 0 } else { first_n })
    }

    /// The running number of the last line ever added (0: none yet).
    pub fn added(&self) -> u64 {
        self.state().added
    }

    /// Changes whenever a line is added or the view is cleared.
    pub fn version(&self) -> u64 {
        self.state().version
    }

    /// Empties the ring only; the file is untouched.
    pub fn clear_view(&self) {
        let mut s = self.state();
        s.lines.clear();
        s.version += 1;
    }
}
