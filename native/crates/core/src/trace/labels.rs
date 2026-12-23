// SPDX-License-Identifier: GPL-3.0-only

//! What is selected on the Trace tab, in words: every row asks its own part for its label
//! (01 S185, no fixed list of rows), and the one device count the state snapshot and the status
//! bar share (01 S149, S185): devices with trace settings, plugged in and not.

use super::*;

/// The devices that have trace settings, split by whether they are plugged in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceCounts {
    pub plugged: usize,
    pub unplugged: usize,
}

impl DeviceCounts {
    /// "N plugged in · M not plugged in" (the status bar's and the snapshot's words).
    pub fn text(self) -> String {
        self.words(&|n| n.to_string())
    }

    /// The same words with each number as `number` writes it (the status bar's bold numbers):
    /// the one wording, whatever the markup.
    pub fn words(self, number: &dyn Fn(usize) -> String) -> String {
        format!(
            "{} plugged in · {} not plugged in",
            number(self.plugged),
            number(self.unplugged)
        )
    }
}

impl Tracer {
    /// Every device that has trace settings: a selected control or the Out-of-step check
    /// (so a device leaves this list only when every setting of it is cleared, 01 S146).
    pub fn settings_devices(&self) -> Vec<DeviceKey> {
        let s = self.state();
        let mut out: Vec<DeviceKey> = s
            .ticks
            .iter()
            .filter(|(_, row)| row.any())
            .map(|(id, _)| *id)
            .chain(s.oos.iter().copied())
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// How many devices with trace settings are plugged in (`connected` lists the plugged-in
    /// ones) and how many are not.
    pub fn device_counts(&self, connected: &[DeviceKey]) -> DeviceCounts {
        let devices = self.settings_devices();
        let plugged = devices.iter().filter(|d| connected.contains(d)).count();
        DeviceCounts {
            plugged,
            unplugged: devices.len() - plugged,
        }
    }

    /// The label of every selected row that is not a device, in the Trace tab's order: each
    /// part of the tracer names its own ([`Row::name`], [`OscArea::name`] and so on), so a new
    /// row or part shows up here with no list to edit.
    pub fn selected_labels(&self) -> Vec<String> {
        let s = self.state();
        let mut out = Vec::new();
        if !s.oos.is_empty() {
            out.push(format!("Out-of-step check ({})", s.oos.len()));
        }
        for (on, label) in [
            (s.hidhide_on, "HidHide"),
            (s.screen_saver_on, "Screen Saver Mode"),
            (s.window_on, "Window"),
            (s.timing_on, "Timing"),
        ] {
            if on {
                out.push(label.to_owned());
            }
        }
        out.extend(
            OscArea::ALL
                .iter()
                .filter(|a| s.osc_areas.contains(a))
                .map(|a| format!("OSC {}", a.name())),
        );
        out.extend(
            ResponsePart::ALL
                .iter()
                .filter(|p| s.response_parts.contains(p))
                .map(|p| format!("Response Times: {}", p.name())),
        );
        out.extend(
            MemoryPart::ALL
                .iter()
                .filter(|p| s.memory_parts.contains(p))
                .map(|p| format!("Memory: {}", p.name())),
        );
        out.extend(
            QtCategory::ALL
                .iter()
                .filter(|c| s.qt_categories.contains(c))
                .map(|c| format!("Qt categories: {}", c.name())),
        );
        out.extend(
            Row::ALL
                .iter()
                .filter(|r| s.rows.contains(r))
                .map(|r| r.name().to_owned()),
        );
        out
    }
}
