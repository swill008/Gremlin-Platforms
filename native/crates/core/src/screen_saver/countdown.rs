// SPDX-License-Identifier: GPL-3.0-only

//! The countdown: the Windows waits, the problems and the hold. Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    // ----- countdown

    pub(super) fn windows_waits(&self) -> (String, i64, i64) {
        let (mut path, mut saver) = (String::new(), 0);
        match self.api.screen_saver_path() {
            Ok(p) => {
                path = p;
                if !path.is_empty() {
                    match self.api.screen_saver_wait_s() {
                        Ok(w) => saver = w.max(0),
                        Err(e) => self.wait_failed("screen saver wait", &e),
                    }
                }
            }
            Err(e) => self.wait_failed("screen saver wait", &e),
        }
        let off = match self.api.display_off_wait_s() {
            Ok(w) => w.max(0),
            Err(e) => {
                self.wait_failed("display-off time", &e);
                0
            }
        };
        (path, saver, off)
    }

    pub(super) fn wait_failed(&self, what: &str, error: &str) {
        log::error!(target: "system", "Screen Saver Mode: reading the {what} failed: {error}");
        self.trace(&format!("reading Windows' {what} failed (see the log)"));
    }

    /// Each timer's wait, Windows' read each time the countdown starts (S5).
    pub(super) fn read_waits(&self, i: &mut Inner) {
        let (path, saver, off) = self.windows_waits();
        let s = &i.settings;
        let p = &mut i.period;
        p.screen_saver = path;
        p.saver.windows_wait_s = saver;
        p.off.windows_wait_s = off;
        p.saver.wait_s = if typed(s.screen_saver_wait_s) > 0 {
            s.screen_saver_wait_s
        } else {
            saver
        };
        p.off.wait_s = if typed(s.power_off_wait_s) > 0 {
            s.power_off_wait_s
        } else {
            off
        };
    }

    pub(super) fn trace_countdown(&self, i: &Inner) {
        let row = |on: bool, typed_s: i64, t: &Timer| {
            if !on {
                return "off".to_owned();
            }
            let source = if typed(typed_s) > 0 {
                "typed"
            } else {
                "from Windows"
            };
            format!(
                "{} ({source}; Windows {})",
                wait_text(t.wait_s),
                wait_text(t.windows_wait_s)
            )
        };
        let s = &i.settings;
        self.trace(&format!(
            "countdown started: screen saver {}, power off displays {}",
            row(s.screen_saver_on, s.screen_saver_wait_s, &i.period.saver),
            row(s.power_off_on, s.power_off_wait_s, &i.period.off),
        ));
    }

    pub(super) fn new_period(&self, i: &mut Inner, input_at: f64, start: f64, quiet: bool) {
        i.period = Period {
            input_at,
            start,
            ..Period::default()
        };
        self.read_waits(i);
        if !quiet {
            self.trace_countdown(i);
        }
    }

    /// (both timers, screen saver row, power off row).
    pub(super) fn problems(&self, i: &Inner) -> (String, String, String) {
        let both = if !i.listening || !self.listener.listening() {
            PROBLEM_NOT_LISTENING
        } else {
            ""
        };
        let p = &i.period;
        let (saver, off) = row_problems(&p.screen_saver, p.saver.wait_s, p.off.wait_s);
        (both.into(), saver, off)
    }

    pub(super) fn note_problems(&self, i: &mut Inner, now: (String, String, String)) {
        let old = std::mem::replace(&mut i.last_problems, now.clone());
        let pairs = [
            ("", old.0, now.0),
            ("screen saver ", old.1, now.1),
            ("power off displays ", old.2, now.2),
        ];
        for (name, before, after) in pairs {
            if before != after {
                if after.is_empty() {
                    self.trace(&format!("{name}problem cleared"));
                } else {
                    self.trace(&format!("{name}problem: {after}"));
                }
            }
        }
    }

    /// Order of the holds: locked, no wake device, full screen, game controller, display flag.
    pub(super) fn hold(&self, i: &mut Inner) -> &'static str {
        if self.api.locked() {
            return HOLD_LOCKED;
        }
        if i.wake.as_ref().is_some_and(HashSet::is_empty) {
            return HOLD_NO_WAKE_DEVICE;
        }
        if i.settings.hold_fullscreen
            && self.api.fullscreen_busy()
            && !self.screen_saver_running()
            && !self.api.foreground_is_own()
        {
            // A screen saver in front is not a full-screen program.
            return HOLD_FULLSCREEN;
        }
        i.controller_device.clear();
        if i.settings.hold_controller {
            if let Some(t) = &self.tracker {
                let (used, name) = t.in_use();
                if used {
                    i.controller_device = name;
                    return HOLD_CONTROLLER;
                }
            }
        }
        if self.api.display_required() {
            return HOLD_DISPLAY_REQUEST;
        }
        ""
    }
}
