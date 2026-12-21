// SPDX-License-Identifier: GPL-3.0-only

//! Home's view options: compact view, show disconnected, the split mode and ratio, the divider.

use super::*;

impl Home {
    /// `compactView`.
    pub fn compact_view(&self, st: &dyn Status) -> bool {
        truthy(&st.value(CFG_COMPACT))
    }

    /// `setCompactView`.
    pub fn set_compact_view(&mut self, st: &dyn Status, compact: bool) {
        if compact == self.compact_view(st) {
            return;
        }
        let label = if compact {
            "Compact View On"
        } else {
            "Compact View Off"
        };
        self.step(st, label, false, None, |_| {
            st.write(CFG_COMPACT, Value::Bool(compact));
        });
        self.fx(Effect::PanesChanged);
    }

    /// `showDisconnected`.
    pub fn show_disconnected(&self, st: &dyn Status) -> bool {
        show_disconnected(st)
    }

    /// `setShowDisconnected`: the Home band's tick box. The cards of devices that are not
    /// plugged in come or go with a reload; their places in the order and in stacks stay
    /// (03 S81, S96). One Home Undo step, like Compact view (03 S136).
    pub fn set_show_disconnected(&mut self, st: &dyn Status, on: bool) {
        if on == show_disconnected(st) {
            return;
        }
        let label = if on {
            "Show Disconnected On"
        } else {
            "Show Disconnected Off"
        };
        self.step(st, label, false, None, |_| {
            st.write(CFG_SHOW_DISCONNECTED, Value::Bool(on));
        });
        self.fx(Effect::Reload);
    }

    /// `splitMode`: none, vertical or horizontal.
    pub fn split_mode(&self, st: &dyn Status) -> String {
        let raw = text_or_empty(&st.value(CFG_SPLIT));
        let raw = pytext::lower(if raw.is_empty() { "none" } else { &raw });
        match raw.as_str() {
            "none" | "vertical" | "horizontal" => raw,
            _ => "none".to_string(),
        }
    }

    /// `setSplitMode`.
    pub fn set_split_mode(&mut self, st: &dyn Status, mode: &str) {
        let lowered = pytext::lower(if mode.is_empty() { "none" } else { mode });
        let name = match lowered.as_str() {
            "none" | "vertical" | "horizontal" => lowered,
            _ => "none".to_string(),
        };
        if name == self.split_mode(st) {
            return;
        }
        let shown = match name.as_str() {
            "vertical" => "Side by side",
            "horizontal" => "Stacked",
            _ => "Single list",
        };
        let label = format!("Layout: {shown}");
        self.step(st, &label, false, None, |_| {
            st.write(CFG_SPLIT, Value::String(name.clone()));
        });
        self.fx(Effect::PanesChanged);
    }

    /// `splitRatio`: the Home divider within 0.2 to 0.8; a value saved the old way is the
    /// starting point.
    pub fn split_ratio(&self, st: &dyn Status) -> f64 {
        let old = match st.value(CFG_SPLIT_RATIO) {
            v if !truthy(&v) => 0.5,
            Value::Number(n) => n.as_f64().unwrap_or(0.5),
            Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.5),
            _ => 0.5,
        };
        st.split_ratio(old).clamp(0.2, 0.8)
    }

    /// `setSplitRatio`.
    pub fn set_split_ratio(&mut self, st: &dyn Status, ratio: f64) {
        let value = ratio.clamp(0.2, 0.8);
        if (value - self.split_ratio(st)).abs() < 0.001 {
            return;
        }
        if st.save_split(value).is_err() {
            return;
        }
        self.fx(Effect::PanesChanged);
    }

    /// `_ratio_now`: the divider's place as a step keeps it (`round(x, 4)`).
    pub(super) fn ratio_now(&self, st: &dyn Status) -> f64 {
        format!("{:.4}", self.split_ratio(st))
            .parse()
            .unwrap_or_default()
    }

    /// `beginDivider`.
    pub fn begin_divider(&mut self, st: &dyn Status) {
        let mut before = Map::new();
        before.insert("ratio".into(), json!(self.ratio_now(st)));
        self.divider_before = Some(before);
    }

    /// `endDivider`: one step from where the divider was picked up.
    pub fn end_divider(&mut self, st: &dyn Status, ratio: f64) {
        let before = self.divider_before.take();
        self.set_split_ratio(st, ratio);
        if let Some(before) = before {
            let mut after = Map::new();
            after.insert("ratio".into(), json!(self.ratio_now(st)));
            self.push_step("Move Divider", &before, &after);
        }
    }
}
