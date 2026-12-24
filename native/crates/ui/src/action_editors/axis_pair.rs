// SPDX-License-Identifier: GPL-3.0-only

//! The axis half of Merge Axis and Dual Axis Deadzone (`AxisView` and the two models' axis
//! properties): the QML view of each axis and setting an axis. Each new Merge Axis or Dual
//! Axis Deadzone is its own box (16 S16): there is no switching to another instance. The
//! label, operation and dead zone limits are `simple.rs`.

use super::{Effect, Outcome};

/// An input as the action keeps it (`AxisRef`) and as QML shows it (`InputIdentifier`):
/// device GUID, input type and id; None until chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AxisId {
    pub device_guid: Option<String>,
    pub input_type: Option<String>,
    pub input_id: Option<i64>,
}

/// The two axes of one action and the QML views of them.
pub struct AxisPairEditor {
    axes: [AxisId; 2],
    views: [AxisId; 2],
    out: Vec<Effect>,
}

impl AxisPairEditor {
    pub fn new(axes: [AxisId; 2]) -> Self {
        AxisPairEditor {
            axes,
            views: [AxisId::default(), AxisId::default()],
            out: Vec::new(),
        }
    }

    /// The editor with the QML views as they are now (the view objects outlive each call).
    pub fn with_views(axes: [AxisId; 2], views: [AxisId; 2]) -> Self {
        AxisPairEditor {
            axes,
            views,
            out: Vec::new(),
        }
    }

    /// The action's axis `idx` (1 or 2).
    pub fn axis(&self, idx: usize) -> &AxisId {
        &self.axes[idx - 1]
    }

    /// The QML view of axis `idx`.
    pub fn view(&self, idx: usize) -> &AxisId {
        &self.views[idx - 1]
    }

    /// Reading `firstAxis` / `secondAxis` (`AxisView.show`): the one view object is brought
    /// up to the axis; its own `changed` goes out only when its fields differed.
    pub fn show(&mut self, idx: usize) -> Outcome<AxisId> {
        self.out.clear();
        let axis = self.axes[idx - 1].clone();
        if self.views[idx - 1] != axis {
            self.views[idx - 1] = axis;
            self.out.push(Effect::Signal(if idx == 1 {
                "axis1View.changed"
            } else {
                "axis2View.changed"
            }));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result: Ok(self.views[idx - 1].clone()),
        }
    }

    /// `firstAxis = value` / `secondAxis = value`: a copy of the page's input goes into the
    /// action when it differs from the one there.
    pub fn set_axis(&mut self, idx: usize, value: AxisId) -> Outcome {
        self.out.clear();
        if value != self.axes[idx - 1] {
            self.axes[idx - 1] = value;
            // The data's axis is an `EditNoted` attribute set to a different value.
            self.out.push(Effect::EditNoted);
            self.out.push(Effect::ActionsChanged);
            self.out.push(Effect::Signal("modelChanged"));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result: Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
