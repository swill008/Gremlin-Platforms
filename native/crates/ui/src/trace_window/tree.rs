// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's left list (01 S146): the devices, plugged in first and then those not
//! plugged in that still have trace settings, each with its Out-of-step check and, when
//! opened, its axes, buttons and hats; then the HidHide, Screen Saver Mode and Window rows,
//! the OSC row and its areas, Timing, Response Times, Memory and Qt categories with their
//! parts, and last the rows of 01 S225.
//!
//! Every row declares itself: its key (what a click passes and an action may name, 13 S124),
//! the name an action finds it by (a stick's rows carry the stick's name), a short shown name
//! and its notes as a tool tip. The one device count (`DeviceCounts`) is the status bar's
//! and the state snapshot's (S149 (2), S185 (3)).

use std::collections::HashSet;

use gremlin_core::trace::Row;

use super::{
    check, Device, ModelOp, Ticks, TraceEnv, MEMORY_PARTS, OSC_AREAS, QT_CATEGORIES, RESPONSE_PARTS,
};

/// The Out-of-step row's declared name: shown as "Out-of-step check", the note in its tip.
const OOS_NAME: &str = "Out-of-step check (stick vs vJoy, every 1 s)";

/// The devices with trace settings: plugged in, and listed while not plugged in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeviceCounts {
    pub plugged: usize,
    pub unplugged: usize,
}

impl DeviceCounts {
    /// "1 plugged in · 2 not plugged in" (the snapshot's words).
    pub fn text(&self) -> String {
        self.words(&|n| n.to_string())
    }

    /// The same with the numbers in bold (the status bar).
    pub fn bold(&self) -> String {
        self.words(&|n| format!("<b>{n}</b>"))
    }

    fn words(&self, number: &dyn Fn(usize) -> String) -> String {
        format!(
            "{} plugged in · {} not plugged in",
            number(self.plugged),
            number(self.unplugged)
        )
    }
}

/// Which devices count, by the one rule: a plugged-in device with any control selected, and
/// every device listed while not plugged in (it is listed because it still has settings).
pub fn device_counts(devices: &[Device], selected: &dyn Fn(&Device) -> bool) -> DeviceCounts {
    let mut counts = DeviceCounts::default();
    for dev in devices {
        if !dev.connected {
            counts.unplugged += 1;
        } else if selected(dev) {
            counts.plugged += 1;
        }
    }
    counts
}

/// A declared name split for the list: "HidHide (calls, changes)" shows "HidHide" with
/// "Calls, changes" as its tip (01 S146 (4)).
pub fn short_name(full: &str) -> (String, String) {
    match full.split_once(" (") {
        Some((short, rest)) if rest.ends_with(')') => {
            let note = &rest[..rest.len() - 1];
            let mut chars = note.chars();
            let tip = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            (short.to_string(), tip)
        }
        _ => (full.to_string(), String::new()),
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    pub kind: String,
    /// The shown name.
    pub text: String,
    pub target: String,
    pub check: i32,
    pub count: String,
    pub expanded: bool,
    pub device: String,
    pub control: String,
    pub index: i32,
    /// What a click passes and an action may name; "" for a heading or a line.
    pub key: String,
    /// The name an action finds the row by: a control and an Out-of-step check carry their
    /// stick's name ("<device> / <control>"), a Qt category "Qt categories / <name>".
    pub name: String,
    /// The tool tip: a heading's notes, what a row is for, or when a device was last seen.
    pub tip: String,
    /// A device not plugged in that still has trace settings (shown greyed with a chip).
    pub unplugged: bool,
    /// A device that opens to its controls.
    pub expandable: bool,
}

impl TreeRow {
    pub(crate) fn new(kind: &str) -> TreeRow {
        TreeRow {
            kind: kind.into(),
            text: String::new(),
            target: String::new(),
            check: 0,
            count: String::new(),
            expanded: false,
            device: String::new(),
            control: String::new(),
            index: 0,
            key: String::new(),
            name: String::new(),
            tip: String::new(),
            unplugged: false,
            expandable: false,
        }
    }

    /// A row with one tick: its key, its shown name and the notes of its declared name.
    fn flag(kind: &str, key: &str, full: &str, on: bool) -> TreeRow {
        let (text, tip) = short_name(full);
        let mut row = TreeRow::new(kind);
        row.key = key.into();
        row.name = text.clone();
        row.text = text;
        row.tip = tip;
        row.check = if on { 2 } else { 0 };
        row
    }

    fn same(&self, other: &TreeRow) -> bool {
        (
            &self.kind,
            &self.device,
            &self.control,
            self.index,
            &self.text,
        ) == (
            &other.kind,
            &other.device,
            &other.control,
            other.index,
            &other.text,
        )
    }
}

/// The list's rows, which devices are open, and the counts the status bar shows.
#[derive(Default)]
pub struct TraceTree {
    rows: Vec<TreeRow>,
    open: HashSet<String>,
    counts: DeviceCounts,
    controls: i32,
}

/// What one build gives: the rows, the device counts and the controls selected.
struct Built {
    rows: Vec<TreeRow>,
    counts: DeviceCounts,
    controls: i32,
}

/// What the tip says beside a heading's own description: "<what it is for> (<notes>)".
fn described(what: &str, notes: &str) -> String {
    if notes.is_empty() {
        what.to_string()
    } else {
        format!("{what} ({})", notes.to_lowercase())
    }
}

impl TraceTree {
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    pub fn counts(&self) -> DeviceCounts {
        self.counts
    }

    pub fn controls(&self) -> i32 {
        self.controls
    }

    /// The row with that key.
    pub fn row(&self, key: &str) -> Option<&TreeRow> {
        self.rows.iter().find(|r| !r.key.is_empty() && r.key == key)
    }

    pub fn toggle_open(&mut self, device: &str, env: &dyn TraceEnv, ops: &mut Vec<ModelOp>) {
        if !self.open.remove(device) {
            self.open.insert(device.to_string());
        }
        self.rebuild(env, ops);
    }

    /// Ticks of a device that are about real controls (a plugged-in device's own range).
    fn selected(dev: &Device, ticks: &Ticks) -> i64 {
        let known = dev.connected || !dev.axes.is_empty() || dev.buttons > 0 || dev.hats > 0;
        if !known {
            return (ticks.axis.len() + ticks.button.len() + ticks.hat.len()) as i64;
        }
        dev.axes
            .iter()
            .filter(|a| ticks.axis.contains(&a.0))
            .count() as i64
            + ticks
                .button
                .iter()
                .filter(|b| (1..=dev.buttons).contains(b))
                .count() as i64
            + ticks
                .hat
                .iter()
                .filter(|h| (1..=dev.hats).contains(h))
                .count() as i64
    }

    fn build(&self, env: &dyn TraceEnv) -> Built {
        let mut rows: Vec<TreeRow> = Vec::new();
        let mut controls = 0;
        // Plugged in first, then those not plugged in (each part in the owner's order). A
        // device not plugged in leaves the list once every setting is cleared (S146 (3)).
        let mut devices: Vec<Device> = env
            .connected_devices()
            .into_iter()
            .filter(|d| {
                d.connected || {
                    let t = env.device_ticks(&d.uid);
                    t.all
                        || !t.axis.is_empty()
                        || !t.button.is_empty()
                        || !t.hat.is_empty()
                        || env.oos_ticked(&d.uid)
                }
            })
            .collect();
        devices.sort_by_key(|d| !d.connected);
        let counts = device_counts(&devices, &|d| {
            let t = env.device_ticks(&d.uid);
            t.all || Self::selected(d, &t) > 0
        });
        for dev in &devices {
            let ticks = env.device_ticks(&dev.uid);
            let total = dev.axes.len() as i64 + i64::from(dev.buttons) + i64::from(dev.hats);
            let n = if ticks.all && total > 0 {
                total
            } else {
                Self::selected(dev, &ticks)
            };
            let empty = total == 0;
            if dev.connected && (ticks.all || n > 0) {
                controls += n as i32;
            }
            let opened = self.open.contains(&dev.uid) && !empty;
            let mut row = TreeRow::new("device");
            row.text = dev.name.clone();
            row.name = dev.name.clone();
            row.key = format!("device:{}", dev.uid);
            row.device = dev.uid.clone();
            row.expanded = opened;
            row.expandable = !empty;
            row.unplugged = !dev.connected;
            row.check = if ticks.all {
                2
            } else if empty {
                i32::from(n > 0)
            } else {
                check(n, total)
            };
            row.count = if !empty {
                format!("{n} of {total}")
            } else if ticks.all && !dev.connected {
                "all".into()
            } else if n > 0 {
                format!("{n} selected")
            } else {
                String::new()
            };
            if !dev.connected {
                row.tip = match &dev.last_seen {
                    Some(seen) => format!(
                        "Not plugged in. Last seen {seen}. Clear its checkboxes to remove it \
                         from the list."
                    ),
                    None => {
                        "Not plugged in. Clear its checkboxes to remove it from the list.".into()
                    }
                };
            }
            rows.push(row);
            if empty && dev.connected {
                continue;
            }
            let (oos_text, oos_tip) = short_name(OOS_NAME);
            let mut oos = TreeRow::new("oos");
            oos.device = dev.uid.clone();
            oos.key = format!("oos:{}", dev.uid);
            oos.name = format!("{} / {oos_text}", dev.name);
            oos.text = oos_text;
            oos.tip = oos_tip;
            oos.unplugged = !dev.connected;
            oos.check = if env.oos_ticked(&dev.uid) { 2 } else { 0 };
            rows.push(oos);
            if !opened {
                continue;
            }
            let goes = env.targets(&dev.uid);
            let control = |kind: &str, index: i32, text: String| -> TreeRow {
                let mut row = TreeRow::new("control");
                row.device = dev.uid.clone();
                row.control = kind.into();
                row.index = index;
                row.key = format!("control:{}:{kind}:{index}", dev.uid);
                row.name = format!("{} / {text}", dev.name);
                row.text = text;
                row.unplugged = !dev.connected;
                row.target = goes
                    .get(&(kind.to_string(), index))
                    .cloned()
                    .unwrap_or_default();
                row.check = if ticks.all || ticks.of(kind).contains(&index) {
                    2
                } else {
                    0
                };
                row
            };
            let header = |text: &str| -> TreeRow {
                let mut row = TreeRow::new("header");
                row.text = text.into();
                row.device = dev.uid.clone();
                row
            };
            if !dev.axes.is_empty() {
                rows.push(header("Axes"));
                rows.extend(dev.axes.iter().map(|a| control("axis", a.0, a.1.clone())));
            }
            if dev.buttons > 0 || dev.hats > 0 {
                rows.push(header("Buttons and hats"));
                rows.extend((1..=dev.buttons).map(|b| control("button", b, format!("Button {b}"))));
                rows.extend((1..=dev.hats).map(|h| control("hat", h, format!("Hat {h}"))));
            }
        }
        rows.push(TreeRow::new("sep"));
        rows.push(TreeRow::flag(
            "hidhide",
            "hidhide",
            "HidHide (calls, changes, sticks not hidden)",
            env.hidhide_ticked(),
        ));
        rows.push(TreeRow::flag(
            "screen-saver",
            "screen-saver-mode",
            "Screen Saver Mode (listening, countdown, holds, scans)",
            env.screen_saver_ticked(),
        ));
        rows.push(TreeRow::flag(
            "window",
            "window",
            "Window (shown, hidden, tray, pages, display and sleep)",
            env.window_ticked(),
        ));
        Self::counted_group(
            &mut rows,
            ("osc", "osc", "OSC", "osc-area"),
            "",
            &OSC_AREAS,
            &env.osc_ticked(),
        );
        let mut timing = TreeRow::flag(
            "timing",
            "timing",
            "Timing (waits, actions, end to end, stalls)",
            env.timing_ticked(),
        );
        timing.tip = described("How fast your sticks' inputs are handled", &timing.tip);
        rows.push(timing);
        Self::counted_group(
            &mut rows,
            (
                "response",
                "response-times",
                "Response Times",
                "response-part",
            ),
            "How long windows, maps and files take to open",
            &RESPONSE_PARTS,
            &env.response_ticked(),
        );
        Self::counted_group(
            &mut rows,
            ("memory", "memory", "Memory", "memory-part"),
            "What the program's memory does at each window, page and tray change",
            &MEMORY_PARTS,
            &env.memory_ticked(),
        );
        Self::counted_group(
            &mut rows,
            (
                "qt-categories",
                "qt-categories",
                "Qt categories",
                "qt-category",
            ),
            if env.qt_rules_outside() {
                "QT_LOGGING_RULES is set outside the program and overrides these ticks"
            } else {
                "Qt's own memory and speed lines, written to qt.log"
            },
            &QT_CATEGORIES,
            &env.qt_categories_ticked(),
        );
        let ticked = env.rows_ticked();
        for row in Row::ALL {
            let mut tick = TreeRow::flag(
                "trace-row",
                row.key(),
                row.name(),
                ticked.iter().any(|key| key == row.key()),
            );
            tick.control = row.key().into();
            rows.push(tick);
        }
        Built {
            rows,
            counts,
            controls,
        }
    }

    /// A parent row "N of M" followed by its part rows (OSC, Response Times, Memory, Qt
    /// categories). A part's key is "<parent key>/<part key>"; a Qt category's name carries
    /// its parent's ("Qt categories / Memory": the Memory row has that name).
    fn counted_group(
        rows: &mut Vec<TreeRow>,
        (kind, key, text, part_kind): (&str, &str, &str, &str),
        tip: &str,
        parts: &[(&str, &str)],
        ticked: &[String],
    ) {
        let total = parts.len() as i64;
        let mut parent = TreeRow::flag(kind, key, text, false);
        parent.tip = tip.into();
        parent.check = check(ticked.len() as i64, total);
        parent.count = format!("{} of {total}", ticked.len());
        rows.push(parent);
        for (part, full) in parts {
            let mut row = TreeRow::flag(
                part_kind,
                &format!("{key}/{part}"),
                full,
                ticked.iter().any(|t| t == part),
            );
            row.control = (*part).into();
            if part_kind == "qt-category" {
                row.name = format!("{text} / {}", row.text);
            }
            rows.push(row);
        }
    }

    /// Builds the rows again and tells the list what changed: rows the same at both ends
    /// stay, the middle is replaced.
    pub fn rebuild(&mut self, env: &dyn TraceEnv, ops: &mut Vec<ModelOp>) {
        let built = self.build(env);
        self.take(built, ops);
    }

    /// Builds the rows again and tells the list only when something on it changed (the
    /// trace's change hook, which fires for every setting, 01 S146 (2)).
    pub fn rebuild_if_changed(&mut self, env: &dyn TraceEnv, ops: &mut Vec<ModelOp>) {
        let built = self.build(env);
        if built.rows != self.rows || built.counts != self.counts {
            self.take(built, ops);
        }
    }

    fn take(&mut self, built: Built, ops: &mut Vec<ModelOp>) {
        let new = built.rows;
        self.counts = built.counts;
        self.controls = built.controls;
        let old = std::mem::take(&mut self.rows);
        let shorter = old.len().min(new.len());
        let mut head = 0;
        while head < shorter && old[head].same(&new[head]) {
            head += 1;
        }
        let mut tail = 0;
        while tail < shorter - head && old[old.len() - 1 - tail].same(&new[new.len() - 1 - tail]) {
            tail += 1;
        }
        let old_mid = old.len() - head - tail;
        let new_mid = new.len() - head - tail;
        if old_mid == new_mid {
            // Same rows, other ticks.
            let last = new.len().checked_sub(1);
            self.rows = new;
            if let Some(last) = last {
                ops.push(ModelOp::DataChanged { first: 0, last });
            }
            return;
        }
        if old_mid > 0 {
            ops.push(ModelOp::Remove {
                first: head,
                last: head + old_mid - 1,
            });
        }
        if new_mid > 0 {
            ops.push(ModelOp::Insert {
                first: head,
                last: head + new_mid - 1,
            });
        }
        let last = new.len().saturating_sub(1);
        self.rows = new;
        ops.push(ModelOp::DataChanged { first: 0, last });
    }
}
