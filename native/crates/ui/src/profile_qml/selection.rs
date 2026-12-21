// SPDX-License-Identifier: GPL-3.0-only

//! `LabelValueSelectionModel`: the label/value lists behind `LabelValueComboBox` (action
//! editors' pick lists), and `reuse_or_replace_selection_model` (upstream 66bb2477): the
//! list already shown is kept when its entries are the same, so a list read twice is the
//! same model. From the old profile code.

use super::Out;

const SELECTION: Out = Out::Signal("selectionChanged");

/// The entries and the selection of one list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    labels: Vec<String>,
    values: Vec<String>,
    bootstrap: Vec<String>,
    icons: Vec<String>,
    current: usize,
}

impl Selection {
    /// A list; as many labels as values (the old program asserts it; the extra ones are cut here).
    pub fn new(
        labels: Vec<String>,
        values: Vec<String>,
        bootstrap: Vec<String>,
        icons: Vec<String>,
    ) -> Self {
        debug_assert_eq!(labels.len(), values.len());
        let n = labels.len().min(values.len());
        let (mut labels, mut values) = (labels, values);
        labels.truncate(n);
        values.truncate(n);
        Self {
            labels,
            values,
            bootstrap,
            icons,
            current: 0,
        }
    }

    pub fn row_count(&self) -> usize {
        self.labels.len()
    }

    /// The roles of a row: (`label`, `value`, `bootstrap`, `imageIcon`); the last two are ""
    /// past the end of their lists.
    pub fn row(&self, row: usize) -> Option<(&str, &str, &str, &str)> {
        Some((
            self.labels.get(row)?,
            self.values.get(row)?,
            self.bootstrap.get(row).map_or("", String::as_str),
            self.icons.get(row).map_or("", String::as_str),
        ))
    }

    /// `currentValue` ("" for an empty list: the old program raised `IndexError`).
    pub fn current_value(&self) -> String {
        self.values.get(self.current).cloned().unwrap_or_default()
    }

    /// `currentSelectionIndex`.
    pub fn current_index(&self) -> i32 {
        i32::try_from(self.current).unwrap_or(0)
    }

    /// The `currentValue` setter: a value it doesn't list is logged and ignored.
    pub fn set_current_value(&mut self, value: &str) -> Vec<Out> {
        match self.values.iter().position(|v| v == value) {
            Some(index) if index != self.current => {
                self.current = index;
                vec![SELECTION]
            }
            Some(_) => Vec::new(),
            None => {
                log::error!("LabelValueSelectionModel: Attempting to set invalid value {value}");
                Vec::new()
            }
        }
    }

    /// Whether the list holds these entries (labels, values, bootstrap icons).
    pub fn same_entries(&self, labels: &[String], values: &[String], bootstrap: &[String]) -> bool {
        self.labels == labels && self.values == values && self.bootstrap == bootstrap
    }
}

/// What `reuse_or_replace_selection_model` decided.
#[derive(Debug, Clone, PartialEq)]
pub enum Reuse {
    /// The current list holds the same entries: keep it.
    Keep,
    /// A new list (the caller schedules the old one for deletion), its selection kept when
    /// the new entries have the selected value.
    Replace(Selection),
}

/// `reuse_or_replace_selection_model(current, labels, values, parent, bootstrap)`.
pub fn reuse_or_replace(
    current: Option<&Selection>,
    labels: Vec<String>,
    values: Vec<String>,
    bootstrap: Vec<String>,
) -> Reuse {
    if let Some(cur) = current {
        if cur.same_entries(&labels, &values, &bootstrap) {
            return Reuse::Keep;
        }
    }
    let mut made = Selection::new(labels, values, bootstrap, Vec::new());
    if let Some(cur) = current {
        if let Some(selected) = cur.values.get(cur.current) {
            if let Some(at) = made.values.iter().position(|v| v == selected) {
                made.current = at;
            }
        }
    }
    Reuse::Replace(made)
}

#[cfg(test)]
mod tests {
    /// 28: a row chosen with Enter must count like a click. The combo box's `activated`
    /// covers both; the old delegate had only `onClicked`, which Enter never reaches.
    #[test]
    fn the_combo_box_takes_a_row_chosen_with_the_keyboard() {
        let qml = include_str!("../../../../../qml/LabelValueComboBox.qml");
        assert!(qml.contains("onActivated: function(index)"));
        assert!(qml.contains("valueAt(index)"));
        assert!(!qml.contains("onClicked"));
    }

    /// 117: after the X or Y box sends a number to the point, both boxes show the point's
    /// real value again, so a refused number does not stay. The old handlers only sent.
    #[test]
    fn the_response_curve_boxes_show_the_real_value_after_an_edit() {
        let qml =
            include_str!("../../../../../action_plugins/response_curve/ResponseCurveAction.qml");
        assert_eq!(qml.matches("_coordX.showValue(_real.x)").count(), 2);
        assert_eq!(qml.matches("_coordY.showValue(_real.y)").count(), 2);
        let spin = include_str!("../../../../../theme/Gremlin/Base/FloatSpinBox.qml");
        assert!(spin.contains("function showValue(number)"));
    }
}
