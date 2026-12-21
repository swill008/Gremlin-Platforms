// SPDX-License-Identifier: GPL-3.0-only

//! Tests: loading QML text with the profile models in an off-screen engine.

use super::*;

/// Tests: loads QML text in a new engine on the off-screen application (refused on any
/// other platform), with the objects at `objects` as context properties, and answers its
/// root's `result`.
#[cfg(test)]
pub fn qml_check(qml: &str, objects: &[(&str, usize)]) -> String {
    let qml = with_style_properties(qml);
    let mut names = cxx_qt_lib::QStringList::default();
    let mut list = QList::<QVariant>::default();
    for (name, address) in objects {
        names.append(QString::from(*name));
        list.append(qobject::profile_object_variant(*address));
    }
    qobject::profile_qml_check(&QString::from(qml.as_str()), &names, &list).to_string()
}

/// The controls the program's style (`theme/GremlinStyle`) gives properties of its own
/// (`actionId`, `noAction`, 13 S119/S127), with their style files.
#[cfg(test)]
const STYLE_CONTROLS: [(&str, &str); 9] = [
    (
        "Button",
        include_str!("../../../../../theme/GremlinStyle/Button.qml"),
    ),
    (
        "CheckBox",
        include_str!("../../../../../theme/GremlinStyle/CheckBox.qml"),
    ),
    (
        "ItemDelegate",
        include_str!("../../../../../theme/GremlinStyle/ItemDelegate.qml"),
    ),
    (
        "MenuItem",
        include_str!("../../../../../theme/GremlinStyle/MenuItem.qml"),
    ),
    (
        "RadioButton",
        include_str!("../../../../../theme/GremlinStyle/RadioButton.qml"),
    ),
    (
        "RoundButton",
        include_str!("../../../../../theme/GremlinStyle/RoundButton.qml"),
    ),
    (
        "Switch",
        include_str!("../../../../../theme/GremlinStyle/Switch.qml"),
    ),
    (
        "TabButton",
        include_str!("../../../../../theme/GremlinStyle/TabButton.qml"),
    ),
    (
        "ToolButton",
        include_str!("../../../../../theme/GremlinStyle/ToolButton.qml"),
    ),
];

/// Test QML loads the stock controls (no style, no `Gremlin.Style`), which lack the
/// properties the program's style adds. When the text imports `QtQuick.Controls`, this
/// shadows each styled control with an inline component of the stock one carrying the
/// style file's own top-level `property` lines, so window text that sets them loads as in
/// the program. Text with no such import, no plain root line or its own stand-ins is kept.
#[cfg(test)]
fn with_style_properties(qml: &str) -> String {
    const STOCK: &str = "QcStock";
    if !qml.lines().any(|l| l.trim() == "import QtQuick.Controls")
        || qml.contains(&format!("as {STOCK}"))
        || STYLE_CONTROLS
            .iter()
            .any(|(name, _)| qml.contains(&format!("component {name}:")))
    {
        return qml.to_owned();
    }
    // The root object's line: the first at column 0 that opens a type, e.g. `Item {`.
    let mut at = 0;
    let mut root_end = None;
    for line in qml.split_inclusive('\n') {
        let t = line.trim_end();
        if t.starts_with(|c: char| c.is_ascii_uppercase()) && t.ends_with('{') {
            root_end = Some(at + line.len());
            break;
        }
        at += line.len();
    }
    let Some(root_end) = root_end else {
        return qml.to_owned();
    };
    let mut stand_ins = String::new();
    for (name, file) in STYLE_CONTROLS {
        let props: Vec<&str> = file
            .lines()
            .filter(|l| l.starts_with("    property "))
            .map(str::trim)
            .collect();
        stand_ins.push_str(&format!(
            "    component {name}: {STOCK}.{name} {{ {} }}\n",
            props.join("; ")
        ));
    }
    let mut out = String::with_capacity(qml.len() + stand_ins.len() + 40);
    out.push_str(&format!("import QtQuick.Controls as {STOCK}\n"));
    out.push_str(&qml[..root_end]);
    if !qml[..root_end].ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&stand_ins);
    out.push_str(&qml[root_end..]);
    out
}
