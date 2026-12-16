// SPDX-License-Identifier: GPL-3.0-only

//! What a Run start and stop write to the logs (J3 LOG; Python `gremlin/code_runner.py`
//! `_Marks`, `_profile_name`, `CodeRunner.start` / `stop`, 06 S190, 01 S184): the slow-step
//! line, the profile's shown name and the trace and system log lines named there.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::trace::Tracer;

/// A Run start or stop this slow is written to system.log (`SLOW_RUN_MS`).
pub(super) const SLOW_RUN: Duration = Duration::from_millis(300);
/// The level of the "Profile started / stopped" system log lines (gripe 51): Warning, the
/// default Diagnostic logs level, so they are in system.log with nothing changed.
pub(super) const START_STOP_LEVEL: log::Level = log::Level::Warn;
/// Only steps at least this long are named (`_STEP_MS`).
const STEP: Duration = Duration::from_millis(5);

/// Times the steps of a Run start or stop (01 S184). `mark(name)` closes the step that began
/// at the previous mark. Never fails.
pub(super) struct Marks {
    clock: Arc<dyn Clock>,
    first: Duration,
    last: Duration,
    steps: Vec<(&'static str, Duration)>,
}

impl Marks {
    pub(super) fn new(clock: Arc<dyn Clock>) -> Self {
        let now = clock.monotonic();
        Self {
            clock,
            first: now,
            last: now,
            steps: Vec::new(),
        }
    }

    pub(super) fn mark(&mut self, name: &'static str) {
        let now = self.clock.monotonic();
        self.steps.push((name, now.saturating_sub(self.last)));
        self.last = now;
    }

    /// "Run <what> took N ms: <step> X ms, ..." (steps of 5 ms or more, largest first) when the
    /// whole took [`SLOW_RUN`] or more, else none.
    pub(super) fn text(&self, what: &str) -> Option<String> {
        let total = self.clock.monotonic().saturating_sub(self.first);
        if total < SLOW_RUN {
            return None;
        }
        let mut slow: Vec<_> = self.steps.iter().filter(|(_, d)| *d >= STEP).collect();
        slow.sort_by_key(|(_, d)| std::cmp::Reverse(*d));
        let mut text = format!("Run {what} took {} ms", total.as_millis());
        if !slow.is_empty() {
            let list: Vec<String> = slow
                .iter()
                .map(|(name, d)| format!("{name} {} ms", d.as_millis()))
                .collect();
            text.push_str(": ");
            text.push_str(&list.join(", "));
        }
        Some(text)
    }

    /// One system.log line (INFO) and a TIMING trace line (while Timing tracing is on) when
    /// the whole was slow.
    pub(super) fn report(&self, what: &str, tracer: &Tracer) {
        if let Some(text) = self.text(what) {
            log::info!(target: "system", "{text}");
            tracer.timing(&text, false);
        }
    }
}

/// The profile's name as the user sees it (its file name), for the log (`_profile_name`).
pub(super) fn profile_name(path: &str) -> String {
    let stem = std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if path.is_empty() || path == "." || stem.is_empty() {
        "Untitled".to_owned()
    } else {
        stem
    }
}

/// Python `CodeRunner.start`'s trace line after a successful start.
pub(super) fn started_event(restarting: bool, mode: &str) -> String {
    format!(
        "Profile {} (mode {mode})",
        if restarting { "restarted" } else { "started" }
    )
}

#[cfg(test)]
mod tests {
    use gremlin_core::clock::VirtualClock;

    use super::*;

    fn clock() -> Arc<VirtualClock> {
        Arc::new(VirtualClock::starting_now())
    }

    /// 01 S184: nothing under 300 ms; over it the slow steps, largest first, small ones left
    /// out.
    #[test]
    fn marks_name_the_slow_steps_largest_first_only_when_slow() {
        let c = clock();
        let mut m = Marks::new(c.clone());
        c.step(Duration::from_millis(100));
        m.mark("a");
        assert_eq!(m.text("start"), None, "100 ms is not slow");
        c.step(Duration::from_millis(3));
        m.mark("tiny");
        c.step(Duration::from_millis(250));
        m.mark("big");
        assert_eq!(
            m.text("start").as_deref(),
            Some("Run start took 353 ms: big 250 ms, a 100 ms")
        );
    }

    /// 51: the default Diagnostic logs level is Warning; a start or stop line written below it
    /// never reaches system.log. Old code wrote them at Info.
    #[test]
    fn start_and_stop_lines_pass_the_default_log_level() {
        assert!(START_STOP_LEVEL <= log::Level::Warn);
    }

    #[test]
    fn profile_name_is_the_file_stem_or_untitled() {
        assert_eq!(profile_name("C:\\Profiles\\flight.xml"), "flight");
        assert_eq!(profile_name(""), "Untitled");
        assert_eq!(profile_name("."), "Untitled");
    }

    #[test]
    fn started_event_says_restarted_for_a_restart() {
        assert_eq!(
            started_event(false, "Default"),
            "Profile started (mode Default)"
        );
        assert_eq!(
            started_event(true, "Combat"),
            "Profile restarted (mode Combat)"
        );
    }
}
