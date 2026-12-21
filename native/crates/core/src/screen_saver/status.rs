// SPDX-License-Identifier: GPL-3.0-only

//! The status the control API reports. Part of [`ScreenSaverMode`].

use super::*;

impl ScreenSaverMode {
    // ----- status

    pub(super) fn off_windows_waits(&self, i: &mut Inner) -> (String, i64, i64) {
        let now = self.mono();
        if let Some((at, path, saver, off)) = &i.off_read {
            if now - at < OFF_READ_S {
                return (path.clone(), *saver, *off);
            }
        }
        let (path, saver, off) = self.windows_waits();
        i.off_read = Some((now, path.clone(), saver, off));
        (path, saver, off)
    }

    pub(super) fn off_status(&self, i: &mut Inner) -> Status {
        let (path, saver_windows, off_windows) = self.off_windows_waits(i);
        let s = i.settings.clone();
        let saver_wait = if typed(s.screen_saver_wait_s) > 0 {
            s.screen_saver_wait_s
        } else {
            saver_windows
        };
        let off_wait = if typed(s.power_off_wait_s) > 0 {
            s.power_off_wait_s
        } else {
            off_windows
        };
        let (saver_problem, off_problem) = row_problems(&path, saver_wait, off_wait);
        Status {
            wake_count: i.wakes,
            last_away: None,
            enabled: s.enabled,
            saver_wait_s: saver_wait,
            saver_windows_wait_s: saver_windows,
            saver_from_windows: typed(s.screen_saver_wait_s) == 0,
            saver_problem,
            off_wait_s: off_wait,
            off_windows_wait_s: off_windows,
            off_from_windows: typed(s.power_off_wait_s) == 0,
            off_problem,
            wakes: i.wakes,
            ..Status::default()
        }
    }

    pub(super) fn update_status(
        &self,
        i: &mut Inner,
        now: Option<f64>,
        hold: &str,
        problems: Option<(String, String, String)>,
    ) {
        if !i.running {
            i.status_live = false;
            return;
        }
        let now = now.unwrap_or_else(|| self.mono());
        let (both, saver_problem, off_problem) = problems.unwrap_or_else(|| self.problems(i));
        let windows_idle = self.api.windows_idle_s();
        let start = i.period.start;
        let remaining = |t: &Timer, on: bool, row: &str| -> f64 {
            if !hold.is_empty() || !both.is_empty() || !row.is_empty() || !on || t.fired {
                return 0.0;
            }
            (t.wait_s as f64 - (now - start)).max(0.0)
        };
        let (reset_by, reset_kind) = self.reset_source(i);
        let per_min = self.input.program_input_per_min(now);
        let s = &i.settings;
        let p = &i.period;
        i.status = Status {
            enabled: true,
            listening: self.listener.listening(),
            idle_s: (now - p.input_at).max(0.0),
            windows_idle_s: windows_idle,
            saver_wait_s: p.saver.wait_s,
            saver_windows_wait_s: p.saver.windows_wait_s,
            saver_from_windows: typed(s.screen_saver_wait_s) == 0,
            saver_fired: p.saver.fired,
            saver_remaining_s: remaining(&p.saver, s.screen_saver_on, &saver_problem),
            saver_problem: saver_problem.clone(),
            off_wait_s: p.off.wait_s,
            off_windows_wait_s: p.off.windows_wait_s,
            off_from_windows: typed(s.power_off_wait_s) == 0,
            off_fired: p.off.fired,
            off_remaining_s: remaining(&p.off, s.power_off_on, &off_problem),
            off_problem: off_problem.clone(),
            keeping_off: i.keeping_off,
            wakes: i.wakes,
            wake_count: i.wakes,
            waiting_for_devices: false,
            last_away: None,
            hold: hold.into(),
            hold_program: if hold == HOLD_FULLSCREEN {
                i.hold_program.clone()
            } else {
                String::new()
            },
            hold_device: if hold == HOLD_CONTROLLER {
                i.hold_device.clone()
            } else {
                String::new()
            },
            problem: both.clone(),
            last_reset_age_s: if reset_kind.is_empty() {
                0.0
            } else {
                (now - self.input.last_input()).max(0.0)
            },
            last_reset_by: reset_by,
            last_reset_kind: reset_kind,
            program_input_per_min: per_min,
        };
        i.status_live = true;
    }

    /// The hold as of the last tick and who it is for (the full-screen program or the game
    /// controller's name); ("", "") while off.
    pub fn hold_now(&self) -> (String, String) {
        self.with(|i| {
            if !i.running {
                return (String::new(), String::new());
            }
            if i.last_hold == HOLD_CONTROLLER {
                return (i.last_hold.clone(), i.hold_device.clone());
            }
            (i.last_hold.clone(), i.hold_program.clone())
        })
    }

    /// The status as of the last tick (cheap; the UI polls it). While off it carries
    /// Windows' waits for both timers.
    pub fn status(&self) -> Status {
        let (mut st, held) = self.with(|i| {
            let held = Self::away_held(i);
            if !i.running || !i.status_live {
                return (self.off_status(i), held);
            }
            let mut st = i.status.clone();
            st.keeping_off = i.keeping_off;
            st.wakes = i.wakes;
            st.waiting_for_devices = i.power_wait.is_some();
            st.wake_count = st.wakes;
            (st, held)
        });
        st.last_away = Self::away_counts(held);
        st
    }
}
