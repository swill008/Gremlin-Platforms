// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the setters (the QML's slots) and the Basic / Advanced
//! switch.

use super::*;

impl Rules {
    // Setters (the QML's slots).

    pub fn set_shape(&mut self, value: &str) {
        let Some(shape) = parse_shape(value) else {
            return;
        };
        if shape != self.shape {
            self.commit_step();
            if shape == SensitivityShape::OneEnd && !self.gentle_none {
                self.gentle_end = GentleEnd::Start;
            }
            self.shape = shape;
            self.trace(format!("Control style: {value}"));
            self.edit();
            self.commit_step();
        }
    }

    pub fn set_gentle(&mut self, value: &str) {
        let allowed: &[&str] = if self.shape == SensitivityShape::Center {
            &["none", "center"]
        } else {
            &["none", "start", "end"]
        };
        if !allowed.contains(&value) || value == self.gentle() {
            return;
        }
        self.commit_step();
        if value == "none" {
            self.gentle_none = true;
            if self.active(Slot::Normal).is_none() {
                self.normal = (0, self.normal.1);
            }
            if self.active(Slot::Precision).is_none() {
                self.precision = (0, self.precision.1);
            }
        } else {
            self.gentle_none = false;
            if value != "center" {
                if let Some(end) = parse_gentle_end(value) {
                    self.gentle_end = end;
                }
            }
        }
        self.trace(format!("Gentle at: {value}"));
        self.edit();
        self.commit_step();
    }

    pub fn set_gentle_end(&mut self, value: &str) {
        let Some(end) = parse_gentle_end(value) else {
            return;
        };
        if end != self.gentle_end {
            self.commit_step();
            self.gentle_end = end;
            self.trace(format!("Gentle at: {value}"));
            self.edit();
            self.commit_step();
        }
    }

    pub fn set_normal_curvature(&mut self, value: i64) {
        self.normal = (clamp_curvature(value as f64), self.normal.1);
        self.edit();
    }

    pub fn set_normal_output(&mut self, value: i64) {
        self.normal = (self.normal.0, clamp_output_range(value as f64));
        self.edit();
    }

    pub fn set_precision_curvature(&mut self, value: i64) {
        self.precision = (clamp_curvature(value as f64), self.precision.1);
        self.edit();
    }

    pub fn set_precision_output(&mut self, value: i64) {
        self.precision = (self.precision.0, clamp_output_range(value as f64));
        self.edit();
    }

    pub fn set_precision_on(&mut self, value: bool) {
        if value != self.precision_on {
            self.commit_step();
            self.precision_on = value;
            self.trace(format!(
                "Precision mode: {}",
                if value { "on" } else { "off" }
            ));
            self.edit();
            self.sync_poll();
            self.commit_step();
        }
    }

    pub fn set_works(&mut self, value: &str) {
        let Some(works) = Works::parse(value) else {
            return;
        };
        if works != self.works {
            self.commit_step();
            self.works = works;
            self.trace(format!("Precision works: {value}"));
            self.preview_switched = false;
            self.edit();
            self.sync_poll();
            self.commit_step();
        }
    }

    /// `quickPick`: fills in the values of the curve it sits by.
    pub fn quick_pick(&mut self, curve: &str, name: &str) {
        let wanted = pytext::lower(pytext::strip(name));
        let Some(&(_, curvature, output)) = QUICK_PICKS.iter().find(|p| p.0 == wanted) else {
            return;
        };
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        self.commit_step();
        match slot {
            Slot::Precision => self.precision = (curvature, output),
            Slot::Normal => self.normal = (curvature, output),
        }
        self.trace(format!("{curve} quick pick: {name}"));
        self.edit();
        self.commit_step();
    }

    /// `_take`: sets the precision button from a press (the capture itself ends in the model).
    pub fn take_button(&mut self, button: Button) {
        self.commit_step();
        self.button = Some(button);
        self.preview_switched = false;
        self.edit();
        self.sync_poll();
        self.commit_step();
    }

    // Basic / Advanced.

    /// `setKind`. False for a name that is not a curve or a kind.
    pub fn set_kind(&mut self, curve: &str, kind: &str) -> bool {
        let (Some(slot), Some(kind)) = (Slot::parse(curve), Kind::parse(kind)) else {
            return false;
        };
        if kind == self.kind[slot.index()] {
            return true;
        }
        self.commit_step();
        self.kind[slot.index()] = kind;
        if kind == Kind::Advanced && self.advanced[slot.index()].is_none() {
            let (curvature, output) = match slot {
                Slot::Normal => self.normal,
                Slot::Precision => self.precision,
            };
            let (points, slopes) = basic_to_bezier(self.shape, self.gentle_end, curvature, output);
            if let Some(flat) = bezier_through(&points, &slopes) {
                let id = self.new_id();
                if let Some(data) = Advanced::new(id, DEFAULT_DEADZONE, "CubicBezierSpline", flat) {
                    self.set_advanced(slot, data);
                }
            }
        }
        self.trace(format!(
            "{curve} curve: {}",
            if kind == Kind::Advanced {
                "Advanced"
            } else {
                "Basic"
            }
        ));
        self.edit();
        self.commit_step();
        true
    }

    pub(super) fn set_advanced(&mut self, slot: Slot, data: Advanced) {
        self.drop_editor(slot);
        self.seen[slot.index()] = Some(data.fingerprint());
        self.advanced[slot.index()] = Some(data);
        self.editor_event(EditorEvent::New(slot));
    }

    pub(super) fn drop_editor(&mut self, slot: Slot) {
        if self.advanced[slot.index()].is_some() {
            self.editor_event(EditorEvent::Drop(slot));
        }
    }

    pub(super) fn drop_editors(&mut self) {
        for slot in Slot::ALL {
            self.drop_editor(slot);
        }
    }

    /// `_on_curve_edited`: an edit in an Advanced editor hands the changed curve back; a
    /// change that leaves the fingerprint as it was (the editor's size, a point selected)
    /// is not an edit.
    pub fn curve_edited(&mut self, curve: &str, data: Advanced) {
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        if self.advanced[slot.index()].is_none() {
            return;
        }
        let now = data.fingerprint();
        self.advanced[slot.index()] = Some(data);
        if self.seen[slot.index()].as_deref() == Some(now.as_str()) {
            return;
        }
        self.seen[slot.index()] = Some(now);
        self.edit();
    }

    /// The faint other curve for each Advanced editor (`_feed_editors`): the other curve's
    /// 101 points when Precision mode is on.
    pub fn extra_curve(&self, slot: Slot) -> Result<Option<ExtraCurve>, MathsError> {
        if !self.precision_on {
            return Ok(None);
        }
        let other = slot.other();
        let last = (GRAPH_SAMPLES - 1) as f64;
        let values = self.graph(other)?;
        let points = values
            .iter()
            .enumerate()
            .map(|(i, y)| (-1.0 + 2.0 * (i as f64) / last, *y))
            .collect();
        let color = match other {
            Slot::Normal => NORMAL_COLOR,
            Slot::Precision => PRECISION_COLOR,
        };
        Ok(Some((points, color)))
    }

    /// `_feed_live`: the slot whose editor shows the filled dot.
    pub fn in_use(&self) -> Slot {
        self.live_slot()
    }
}
