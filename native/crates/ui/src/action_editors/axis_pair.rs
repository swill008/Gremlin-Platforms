// SPDX-License-Identifier: GPL-3.0-only

//! The axis half of Merge Axis and Dual Axis Deadzone (`gremlin/ui/axis_pair_view.py`,
//! `AxisView`, `switch_instance`, and the two models' axis properties): the QML view of each
//! axis, setting an axis, and switching to another instance of the action. The label,
//! operation and dead zone limits are `simple.rs`.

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

    /// `switch_instance(model, uuid_str, axes)`: shows another instance in this one's place.
    /// `same` is whether `uuid_str` is this action's id (nothing happens); `used_elsewhere`
    /// is `library.used_elsewhere(data, item)`; `here` is the edited input as an axis.
    pub fn switch_instance(
        &mut self,
        uuid_str: &str,
        same: bool,
        used_elsewhere: bool,
        here: &AxisId,
        sequence_index: i64,
    ) -> Outcome {
        self.out.clear();
        if !same {
            self.out
                .push(Effect::Backend("library.used_elsewhere", String::new()));
            // This input comes off the instance left behind, unless another input uses it.
            if !used_elsewhere {
                for axis in &mut self.axes {
                    if axis == here {
                        // An axis already empty set to empty again is not an edit.
                        if *axis != AxisId::default() {
                            self.out.push(Effect::EditNoted);
                        }
                        *axis = AxisId::default();
                    }
                }
            }
            self.out
                .push(Effect::Backend("library.get_action", uuid_str.to_owned()));
            self.out
                .push(Effect::Backend("library.adopt", String::new()));
            self.out.push(Effect::Backend(
                "binding.append_action",
                sequence_index.to_string(),
            ));
            self.out.push(Effect::Backend(
                "binding.remove_action",
                sequence_index.to_string(),
            ));
            self.out
                .push(Effect::Backend("binding.rootActionChanged", String::new()));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result: Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
