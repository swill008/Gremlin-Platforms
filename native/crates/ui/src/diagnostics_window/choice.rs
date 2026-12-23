// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics dialog's choices (01 S212, S213; picture 20): the tick list of parts
//! with a size each, the total of the ticked parts, and the "Trace for N minutes first, then
//! save" countdown. No Qt. The parts and their sizes come from the diagnostics writer
//! (`os_win::diagnostics::part_sizes`) through [`crate::diagnostics_window::DiagnosticsBackend`];
//! the tracer sits behind [`TraceControl`] so the rules run against a fake.

use std::sync::Arc;

use serde_json::json;

/// Minutes the trace-first box shows the first time (01 S213).
pub const DEFAULT_MINUTES: u32 = 2;
/// The largest number of minutes the box accepts.
pub const MAX_MINUTES: u32 = 30;

/// Parts whose size is a guess, shown as "about 1 MB": the screenshots are not taken, and the
/// Windows Event Log is not read (01 S239), until the zip is written.
const ESTIMATED: &[&str] = &["screenshots", "windows-errors"];

const KB: u64 = 1024;
const MB: u64 = 1024 * 1024;

/// One tick of the list: its id (as `DiagPart.id`), its label, whether it is ticked and its
/// size in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    pub id: String,
    pub label: String,
    pub ticked: bool,
    pub bytes: u64,
}

/// "12 KB", "2.4 MB"; "about 1 MB" for an estimated part.
pub fn size_text(id: &str, bytes: u64) -> String {
    if ESTIMATED.contains(&id) {
        let text = if bytes >= MB / 2 {
            format!("{} MB", ((bytes + MB / 2) / MB).max(1))
        } else {
            format!("{} KB", bytes.div_ceil(KB).max(1))
        };
        return format!("about {text}");
    }
    bytes_text(bytes)
}

fn bytes_text(bytes: u64) -> String {
    let kb = bytes.div_ceil(KB);
    if kb < 1024 {
        format!("{kb} KB")
    } else {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    }
}

/// What the tracer gives the dialog (the Trace tab's ticks and the on/off switch).
pub trait TraceControl: Send + Sync {
    /// Tracing is on now.
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    /// Devices ticked on the Trace tab (device id texts).
    fn ticked_devices(&self) -> Vec<String>;
    /// Every device the Trace tab can tick.
    fn all_devices(&self) -> Vec<String>;
    fn tick_device(&self, id: &str, on: bool);
}

/// Tracing turned on for the countdown; puts everything back as it was on [`restore`].
struct TraceRun {
    control: Arc<dyn TraceControl>,
    was_enabled: bool,
    added: Vec<String>,
    remaining_s: u32,
    done: bool,
}

impl TraceRun {
    fn start(control: &Arc<dyn TraceControl>, minutes: u32) -> TraceRun {
        let was_enabled = control.enabled();
        let mut added = Vec::new();
        // Nothing ticked on the Trace tab: every device, for now only.
        if control.ticked_devices().is_empty() {
            for id in control.all_devices() {
                control.tick_device(&id, true);
                added.push(id);
            }
        }
        control.set_enabled(true);
        TraceRun {
            control: control.clone(),
            was_enabled,
            added,
            remaining_s: minutes * 60,
            done: false,
        }
    }

    fn restore(&mut self) {
        if self.done {
            return;
        }
        self.done = true;
        for id in std::mem::take(&mut self.added) {
            self.control.tick_device(&id, false);
        }
        if !self.was_enabled {
            self.control.set_enabled(false);
        }
    }
}

impl Drop for TraceRun {
    fn drop(&mut self) {
        // The dialog went away mid-countdown: tracing goes back as it was.
        self.restore();
    }
}

/// The dialog's state: ticks, the trace-first box and the countdown.
pub struct Choice {
    parts: Vec<PartInfo>,
    /// The sizes are known (they are worked out off the window's thread and arrive later).
    sized: bool,
    trace_first: bool,
    minutes: u32,
    run: Option<TraceRun>,
    pending: String,
}

impl Choice {
    pub fn new(parts: Vec<PartInfo>) -> Choice {
        Choice {
            parts,
            sized: true,
            trace_first: false,
            minutes: DEFAULT_MINUTES,
            run: None,
            pending: String::new(),
        }
    }

    /// The list before its sizes are known: each size shows "..." until [`Choice::set_sizes`].
    pub fn unsized_parts(parts: Vec<PartInfo>) -> Choice {
        Choice {
            sized: false,
            ..Choice::new(parts)
        }
    }

    /// The sizes that arrived, as (part id, bytes); an id that is not in the list is ignored.
    pub fn set_sizes(&mut self, sizes: &[(String, u64)]) {
        for (id, bytes) in sizes {
            if let Some(part) = self.parts.iter_mut().find(|p| &p.id == id) {
                part.bytes = *bytes;
            }
        }
        self.sized = true;
    }

    pub fn parts(&self) -> &[PartInfo] {
        &self.parts
    }

    /// Ids of the ticked parts, in list order.
    pub fn ticked_ids(&self) -> Vec<String> {
        self.parts
            .iter()
            .filter(|p| p.ticked)
            .map(|p| p.id.clone())
            .collect()
    }

    /// Ticks or unticks a part; false for an id that is not in the list.
    pub fn set_ticked(&mut self, id: &str, on: bool) -> bool {
        match self.parts.iter_mut().find(|p| p.id == id) {
            Some(part) => {
                part.ticked = on;
                true
            }
            None => false,
        }
    }

    pub fn trace_first(&self) -> bool {
        self.trace_first
    }

    pub fn set_trace_first(&mut self, on: bool) {
        self.trace_first = on;
    }

    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    /// The minutes box: whole minutes 1 to [`MAX_MINUTES`]; text that is not a number (or
    /// 0) leaves the number as it was. Returns the number now held.
    pub fn set_minutes(&mut self, text: &str) -> u32 {
        if let Ok(n) = text.trim().parse::<u32>() {
            if n >= 1 {
                self.minutes = n.min(MAX_MINUTES);
            }
        }
        self.minutes
    }

    /// Bytes of the ticked parts only.
    pub fn total_bytes(&self) -> u64 {
        self.parts
            .iter()
            .filter(|p| p.ticked)
            .map(|p| p.bytes)
            .sum()
    }

    /// "About 3.9 MB": the ticked parts only (picture 20).
    pub fn total_text(&self) -> String {
        if self.ticked_ids().is_empty() {
            return "Nothing ticked".into();
        }
        if !self.sized {
            return "About ...".into();
        }
        format!("About {}", bytes_text(self.total_bytes()))
    }

    /// Save… works with at least one part ticked and no countdown running.
    pub fn can_save(&self) -> bool {
        !self.ticked_ids().is_empty() && self.run.is_none()
    }

    /// The list for QML: `[{id, label, ticked, size}]`.
    pub fn parts_json(&self) -> String {
        let rows: Vec<_> = self
            .parts
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "label": p.label,
                    "ticked": p.ticked,
                    "size": if self.sized { size_text(&p.id, p.bytes) } else { "...".to_owned() },
                })
            })
            .collect();
        serde_json::Value::Array(rows).to_string()
    }

    /// A countdown is running.
    pub fn counting(&self) -> bool {
        self.run.is_some()
    }

    /// "Tracing: 1:59 left. Do the steps now." while counting, else "".
    pub fn countdown_text(&self) -> String {
        match &self.run {
            Some(run) => format!(
                "Tracing: {}:{:02} left. Do the steps now.",
                run.remaining_s / 60,
                run.remaining_s % 60
            ),
            None => String::new(),
        }
    }

    /// Starts tracing and the countdown for `dest` (the file the person chose). No-op while
    /// one runs.
    pub fn begin_countdown(&mut self, control: &Arc<dyn TraceControl>, dest: &str) {
        if self.run.is_some() {
            return;
        }
        self.run = Some(TraceRun::start(control, self.minutes));
        self.pending = dest.to_string();
    }

    /// One second passed. `Some(dest)` when the countdown reached zero: collect the zip
    /// now, then call [`Choice::end_countdown`].
    pub fn tick(&mut self) -> Option<String> {
        let run = self.run.as_mut()?;
        run.remaining_s = run.remaining_s.saturating_sub(1);
        (run.remaining_s == 0).then(|| self.pending.clone())
    }

    /// Stops the countdown (end or Close) and puts tracing back as it was.
    pub fn end_countdown(&mut self) {
        self.run = None; // Drop restores the tracer
        self.pending.clear();
    }
}
