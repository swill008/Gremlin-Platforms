// SPDX-License-Identifier: GPL-3.0-only

//! The time away, the wake text and the device events the listener thread noted. Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    /// The time away's base and record as they are under the lock; the counts are read after
    /// it is released (`away_counts`; Python `_away_now`, "not under _keep_lock",
    /// `gremlin/screen_saver_mode.py` line 2834).
    pub(super) fn away_held(i: &Inner) -> Option<(AwayBase, Option<Arc<dyn PowerOffWait>>)> {
        i.last_away.clone()
    }

    pub(super) fn away_counts(
        held: Option<(AwayBase, Option<Arc<dyn PowerOffWait>>)>,
    ) -> Option<LastAway> {
        let ((off_s, wakes, start, end), record) = held?;
        let (devices_off, devices_back) = record_counts(record.as_ref());
        Some(LastAway {
            off_s,
            wakes,
            start,
            end,
            devices_off,
            devices_back,
        })
    }

    pub(super) fn output_source(&self, maker: &str, number: u32) -> String {
        if maker == MAKER_VJOY && number > 0 {
            if self.output.held_vjoy_ids().contains(&number) {
                return format!("vJoy {number} (Gremlin's own output)");
            }
            return format!("vJoy {number} (game controller, not held by Gremlin)");
        }
        if maker == MAKER_VIGEM {
            if !self.output.plugged_xbox_pads().is_empty() {
                return "Xbox pad (Gremlin's own output)".into();
            }
            return "Xbox pad (game controller, not made by Gremlin)".into();
        }
        String::new()
    }

    /// ": last input <name> (<kind>) N s before, counted|not counted; last vJoy/Xbox write
    /// <age>" for a wake noted at wall time `at` (S42).
    pub(super) fn wake_text(
        &self,
        i: &mut Inner,
        cause: Option<(Option<u64>, String, bool, f64)>,
        at: SystemTime,
    ) -> String {
        let mut parts: Vec<String> = Vec::new();
        match cause {
            Some((handle, kind, counted, before)) => {
                let handle = handle.unwrap_or(0);
                let mut source = if kind == SEEN_OWN {
                    "Gremlin's own input".to_owned()
                } else if kind == RESET_PROGRAM {
                    "input sent by a program".to_owned()
                } else if handle != 0 {
                    let (maker, number) = self.device_output(i, handle);
                    self.output_source(&maker, number)
                } else {
                    String::new()
                };
                if source.is_empty() {
                    let part = if handle != 0 {
                        self.device_part(i, handle)
                    } else {
                        String::new()
                    };
                    let mut name = if handle != 0 {
                        self.device_name(i, handle)
                    } else {
                        String::new()
                    };
                    if name.is_empty() {
                        name = "a device".into();
                    }
                    source = if part.is_empty() {
                        format!("{name} ({kind})")
                    } else {
                        format!("{name} ({kind}, {part})")
                    };
                }
                parts.push(format!(
                    "last input {source} {before:.1} s before, {}",
                    if counted { "counted" } else { "not counted" }
                ));
            }
            None => parts.push("no input seen before it".into()),
        }
        match self.output.last_write_age_s() {
            None => parts.push("no vJoy/Xbox write yet".into()),
            Some(age) => {
                let since = self
                    .clock
                    .now()
                    .duration_since(at)
                    .map_or(0.0, |d| d.as_secs_f64());
                let age = (age - since.max(0.0)).max(0.0);
                parts.push(format!("last vJoy/Xbox write {} ago", age_text(age)));
            }
        }
        format!(": {}", parts.join("; "))
    }

    /// Traces what the listener thread noted and hands device events to the listeners
    /// (main thread; the listener calls run after the lock is let go).
    pub(super) fn drain_events(&self, i: &mut Inner) {
        while let Some((ev, at)) = i.events.pop_front() {
            match ev {
                Ev::Trace(text) => self.line(&text, true, Some(at)),
                Ev::Resend(n, cause) => {
                    let wake = self.wake_text(i, cause, at);
                    self.line(
                        &format!("keep off: Windows turned the displays back on, power off sent again (#{n}){wake}"),
                        true,
                        Some(at),
                    );
                }
                Ev::Wait => self.line(
                    &format!(
                        "keep off: Windows turned the displays back on within {} s of the last \
                         power off: sent again when the gap ends",
                        fmt_g(POWER_OFF_GAP_S)
                    ),
                    true,
                    Some(at),
                ),
                Ev::Failed(n, text) => {
                    log::warn!(target: "system", "Screen Saver Mode: keep off power off #{n} failed ({text})");
                    self.line(
                        &format!("keep off: power off #{n} failed ({text})"),
                        true,
                        Some(at),
                    );
                }
            }
        }
        for e in self.input.take_events() {
            match e.event {
                "activity" => {
                    if let Some(l) = i.activity_listener.clone() {
                        let physical = e.physical.clone();
                        i.deferred.push(Box::new(move || l(&physical)));
                    }
                }
                "not_counted" => {
                    let name = self.device_name(i, e.handle);
                    let name = if name.is_empty() {
                        "a device".into()
                    } else {
                        name
                    };
                    self.line(
                        &format!("not counted: {name} ({}) is not ticked", e.kind),
                        false,
                        None,
                    );
                }
                _ => {
                    let name = self.device_name(i, e.handle);
                    let name = if name.is_empty() {
                        "a device".into()
                    } else {
                        name
                    };
                    self.line(&format!("press: {name} ({})", e.kind), false, None);
                    if let Some(l) = i.press_listener.clone() {
                        let (physical, kind) = (e.physical.clone(), e.kind.clone());
                        i.deferred.push(Box::new(move || l(&physical, &kind)));
                    }
                }
            }
        }
    }
}
