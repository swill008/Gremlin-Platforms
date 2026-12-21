// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules: the properties the QML reads.

use super::*;

impl Rules {
    // Properties.

    pub fn shape(&self) -> &'static str {
        shape_name(self.shape)
    }

    pub fn gentle(&self) -> &'static str {
        if self.gentle_none {
            "none"
        } else if self.shape == SensitivityShape::Center {
            "center"
        } else {
            gentle_end_name(self.gentle_end)
        }
    }

    pub fn gentle_end(&self) -> &'static str {
        gentle_end_name(self.gentle_end)
    }

    pub fn normal_curvature(&self) -> i64 {
        self.normal.0
    }

    pub fn normal_output(&self) -> i64 {
        self.normal.1
    }

    pub fn precision_curvature(&self) -> i64 {
        self.precision.0
    }

    pub fn precision_output(&self) -> i64 {
        self.precision.1
    }

    pub fn precision_on(&self) -> bool {
        self.precision_on
    }

    pub fn works(&self) -> &'static str {
        self.works.name()
    }

    pub fn button_text(&self) -> String {
        self.button
            .as_ref()
            .map(|b| b.name.clone())
            .unwrap_or_default()
    }

    pub fn button(&self) -> Option<&Button> {
        self.button.as_ref()
    }

    pub fn has_sensitivity(&self) -> bool {
        self.has
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn left_out(&self) -> &[String] {
        &self.left_out
    }

    pub fn live_value(&self) -> f64 {
        self.live
    }

    pub fn precision_live(&self) -> &str {
        &self.precision_live
    }

    pub fn poll_active(&self) -> bool {
        self.poll_active
    }

    pub fn kind(&self, slot: Slot) -> Kind {
        self.kind[slot.index()]
    }

    pub fn advanced(&self, slot: Slot) -> Option<&Advanced> {
        self.advanced[slot.index()].as_ref()
    }

    /// The Output now line's tooltip: "" without Precision mode or a button.
    pub fn precision_tip(&self) -> String {
        if !self.precision_on || self.button.is_none() {
            return String::new();
        }
        let how = if self.works == Works::Switched {
            "toggle"
        } else {
            "hold"
        };
        format!("Precision button: {} ({how})", self.button_text())
    }

    /// The curve's value function, as Run gives it: Axis Sensitivity (Basic) or the Response
    /// Curve's (Advanced).
    pub fn curve_value(&self, slot: Slot, x: f64) -> Result<f64, MathsError> {
        if let Some(data) = self.active(slot) {
            return data.try_value(x);
        }
        let (curvature, output) = match slot {
            Slot::Normal => self.normal,
            Slot::Precision => self.precision,
        };
        Ok(sensitivity(
            x,
            curvature as f64,
            output as f64,
            self.shape,
            self.gentle_end,
        ))
    }

    pub fn graph(&self, slot: Slot) -> Result<Vec<f64>, MathsError> {
        samples(&|x| self.curve_value(slot, x))
    }

    /// Output % at 25/50/75/100 % of the stick for `slot`.
    pub fn stick_table_values(&self, slot: Slot) -> Result<Vec<i64>, MathsError> {
        stick_at(&|x| self.curve_value(slot, x), self.shape)
    }

    pub fn normal_pick(&self) -> String {
        if self.active(Slot::Normal).is_some() {
            String::new()
        } else {
            pick_name(self.normal)
        }
    }

    pub fn precision_pick(&self) -> String {
        if self.active(Slot::Precision).is_some() {
            String::new()
        } else {
            pick_name(self.precision)
        }
    }

    /// Run off and Precision on/off shown: the window's preview.
    pub fn previewing(&self) -> bool {
        !self.running && !self.precision_live.is_empty()
    }

    pub(super) fn live_slot(&self) -> Slot {
        if self.precision_live == "on" {
            Slot::Precision
        } else {
            Slot::Normal
        }
    }

    /// The live value through the curve in use (unsaved values), NaN without a live value.
    pub fn output_now(&self) -> Result<f64, MathsError> {
        if self.live.is_nan() {
            return Ok(f64::NAN);
        }
        self.curve_value(self.live_slot(), self.live)
    }

    /// The Output bar's tooltip; "" without a live value.
    pub fn output_tip(&self) -> Result<String, MathsError> {
        if self.live.is_nan() {
            return Ok(String::new());
        }
        let now = self.curve_value(self.live_slot(), self.live)?;
        if now.is_nan() {
            return Ok(String::new());
        }
        if (now * 100.0).is_infinite() {
            return Err(MathsError::Infinite);
        }
        let mut tip = format!("Output {} %", (now * 100.0).round_ties_even() as i64);
        if !self.precision_live.is_empty() {
            tip += &format!("  \u{b7}  Precision {}", self.precision_live);
        }
        if !self.left_out.is_empty() {
            tip += &format!("  \u{b7}  before {}", self.left_out.join(", "));
        }
        Ok(tip)
    }

    /// `_trace`: one more trace line, in its place among the events.
    pub fn trace_line(&mut self, text: &str) {
        self.trace(text.to_owned());
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// The pane keys a refused write waits on.
    pub fn pane_held(&self) -> &[String] {
        &self.pane_held
    }

    /// `_problem` read live: `item` and `pane` ask the page only where the old program did (Run off:
    /// the axis row; then the held panes).
    pub fn problem_live(
        &self,
        item: &mut dyn FnMut() -> bool,
        pane: &mut dyn FnMut(&[String]) -> bool,
    ) -> &'static str {
        if self.running {
            return RUNNING;
        }
        if !item() {
            return NO_AXIS;
        }
        if !self.pane_held.is_empty() && pane(&self.pane_held) {
            return PANE_OPEN;
        }
        if self.precision_on && self.button.is_none() {
            return NO_BUTTON;
        }
        ""
    }

    /// `_problem`: why Save is off, "" when it can run.
    pub fn problem(&self) -> &'static str {
        if self.running {
            return RUNNING;
        }
        if !self.item_present {
            return NO_AXIS;
        }
        if self.pane_holds_now() {
            return PANE_OPEN;
        }
        if self.precision_on && self.button.is_none() {
            return NO_BUTTON;
        }
        ""
    }

    pub(super) fn pane_holds_now(&self) -> bool {
        !self.pane_held.is_empty() && self.pane_holds
    }

    pub fn can_save(&self) -> bool {
        self.problem().is_empty()
    }

    pub fn save_problem(&self) -> &'static str {
        self.problem()
    }
}
