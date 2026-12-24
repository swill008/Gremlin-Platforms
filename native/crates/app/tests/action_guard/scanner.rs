// SPDX-License-Identifier: GPL-3.0-only

//! The action guard scanner's own tests (fixtures): each fails on a planted bad case.

use super::*;

fn wrap(inner: &str) -> String {
    format!("import QtQuick\nItem {{\n{inner}\n}}\n")
}

fn why(text: &str) -> Vec<String> {
    scan_qml(&wrap(text))
        .findings
        .into_iter()
        .filter(|f| !f.wide)
        .map(|f| format!("{} {}", f.kind, f.why))
        .collect()
}

/// The findings of the widened coverage (to-do 216) only.
fn wide_why(text: &str) -> Vec<String> {
    scan_qml(&wrap(text))
        .findings
        .into_iter()
        .filter(|f| f.wide)
        .map(|f| f.kind)
        .collect()
}

/// Fails on the old code: no guard existed, so a button with no action passed unseen.
#[test]
fn a_button_with_no_action_is_found_with_its_line() {
    let s = scan_qml(&wrap("Button { text: \"Go\" }"));
    assert_eq!(s.findings.len(), 1);
    assert_eq!(s.findings[0].line, 3);
    assert_eq!(s.findings[0].kind, "Button");
}

#[test]
fn an_action_id_or_a_reasoned_no_action_passes() {
    assert!(why("Button { actionId: \"library.delete\" }").is_empty());
    assert!(why("Button { noAction: \"only shows a tooltip\" }").is_empty());
    assert!(why("ThemedMenuItem { command: \"file.save\" }").is_empty());
    assert!(why("Button { actionId: root.idFor(model) }").is_empty());
}

#[test]
fn a_short_reason_or_an_empty_id_fails() {
    assert_eq!(why("Button { noAction: \"decoration\" }").len(), 1);
    assert_eq!(why("Button { actionId: \"\" }").len(), 1);
}

#[test]
fn a_child_element_does_not_satisfy_its_parent() {
    let f = why(
        "Button {\n Item { property string actionId: \"a.b\"; Button { actionId: \"a.c\" } }\n}",
    );
    assert_eq!(f.len(), 1, "{f:?}");
}

#[test]
fn an_empty_property_declaration_declares_no_action() {
    // an empty declaration names no action (a non-empty one is the inline form, tested below)
    assert_eq!(why("Button { property string actionId: \"\" }").len(), 1);
    assert_eq!(
        why("Button { readonly property string noAction: \"x y z\" }").len(),
        1
    );
}

#[test]
fn a_link_may_declare_its_action_inline() {
    assert!(
        why("Item {\n MouseArea { property string actionId: \"a.b\"; onClicked: x() }\n}")
            .is_empty()
    );
    assert!(why(
        "Item {\n TapHandler { property string noAction: \"only shows a tip\"; onTapped: x() }\n}"
    )
    .is_empty());
    assert_eq!(
        why("Item {\n MouseArea { property string actionId: \"\"; onClicked: x() }\n}").len(),
        1
    );
}

/// Fails on the old code: an inline component's definition was taken for a use and its
/// uses (`Toggle { }`) went unchecked.
#[test]
fn an_inline_component_is_a_definition_and_its_uses_count() {
    let f = why("component Toggle: Button { checkable: true }\nToggle { text: \"A\" }\nToggle { actionId: \"a.b\" }");
    assert_eq!(f, vec!["Toggle no actionId and no noAction".to_owned()]);
    let d = why("component Del: Button { actionId: \"a.del\" }\nDel { }");
    assert!(d.is_empty());
    let g = why("component Grip: MouseArea { onPressed: x() }\nGrip { }");
    assert_eq!(g, vec!["MouseArea no actionId and no noAction".to_owned()]);
}

/// Fails on the old code: rig_menu.js's own helpers were not checked, so a row built with
/// `_pick(...)` and no action id passed unseen.
#[test]
fn a_rig_menu_helper_row_names_its_action() {
    let bad = "var a = [\n  _pick(\"Size\", [1], null, f, g),\n  _tog(\"Bold\", b, r),\n];\nfunction _act(t) {}\n";
    assert_eq!(rig_menu_rows_without_action(bad), vec![2, 3]);
    let good = "_pick(\"Size\", [1], null, f, g, undefined, \"deviceMap.item.set\"); _cmdAct(\"x\", \"X\", r); _named(\"n\", \"N\", r, true, \"\", \"\", _SET)";
    assert!(rig_menu_rows_without_action(good).is_empty());
}

#[test]
fn a_menu_row_built_in_code_names_its_action_or_forwards_options() {
    let t = "var a = MenuModel.action(\"X\", function() { go(1, 2) }, true)\n\
             var b = MenuModel.action(\"Y\", run, true, { actionId: \"w.y\" })\n\
             var c = _M().toggle(\"Z\", on, run, true)\n\
             var d = MenuModel.action(text, run, enabled, opts)\n\
             var e = foo.action(\"Q\", run)\n";
    assert_eq!(menu_rows_without_action(t), vec![1, 3]);
}

#[test]
fn only_a_mouse_area_with_a_click_handler_is_a_link() {
    assert!(why("MouseArea { hoverEnabled: true }").is_empty());
    assert_eq!(why("MouseArea { onClicked: { doIt() } }").len(), 1);
    assert_eq!(why("TapHandler { onTapped: doIt() }").len(), 1);
    assert!(why("MouseArea { actionId: \"home.card.open\"; onClicked: { doIt() } }").is_empty());
    // a handler of a nested element is not the area's
    assert!(why("MouseArea { Button { actionId: \"a.b\"; onClicked: x() } }").is_empty());
}

#[test]
fn a_files_root_element_is_the_definition_not_a_use() {
    let s = scan_qml("import QtQuick.Controls\nButton {\n property string actionId: \"\"\n}\n");
    assert!(s.findings.is_empty());
}

#[test]
fn comments_and_strings_are_not_elements() {
    assert!(why("// Button { }\n/* Switch {\n} */\nProperty { text: \"Button { }\" }").is_empty());
}

#[test]
fn value_controls_are_not_checked() {
    assert!(why("ComboBox { }\nSpinBox { }\nSlider { }\nTextField { }\nTabBar { }").is_empty());
}

/// To-do 216: fields, combo boxes, spin boxes, sliders, wrappers of them, delegates, abstract
/// buttons, the `?` mark and a dialog's stock buttons need an action or a reason; a label, a
/// read-only field, a tab bar and a hover-only area do not. Fails on the old scan (these
/// passed unseen).
#[test]
fn operable_control_kinds_are_checked_by_the_widened_scan() {
    let bare = "ComboBox { }\nTextField { }\nJGTextField { }\nFloatSpinBox { }\nSlider { }\n\
                TooltipComboBox { }\nHelpMark { }\nItemDelegate { }\nAbstractButton { }";
    assert_eq!(wide_why(bare).len(), 9);
    assert!(why(bare).is_empty(), "the original check is unchanged");
    assert!(wide_why("Label { text: \"x\" }\nTabBar { }\nTextField { readOnly: true }").is_empty());
    assert!(wide_why("TextField { actionId: \"a.b\" }").is_empty());
    // S129: a value box is covered by its objectName; an empty one is not
    assert!(
        wide_why("TextField { objectName: \"a_b\" }\nSlider { objectName: n + \"_x\" }").is_empty()
    );
    assert_eq!(wide_why("SpinBox { objectName: \"\" }").len(), 1);
    assert_eq!(wide_why("ItemDelegate { objectName: \"a\" }").len(), 1);
    assert!(wide_why("component Spin: SpinBox { }\nSpin { objectName: \"s\" }").is_empty());
    assert!(wide_why("ComboBox { noAction: \"The page decides the value.\" }").is_empty());
    assert_eq!(wide_why("MouseArea { onPressAndHold: pick() }").len(), 1);
    assert!(wide_why("MouseArea { hoverEnabled: true }").is_empty());
    assert_eq!(
        wide_why("Dialog { standardButtons: Dialog.Ok | Dialog.Cancel }"),
        vec!["standardButtons"]
    );
    assert!(wide_why("Dialog { standardButtons: Dialog.NoButton }").is_empty());
    // an inline component of a field type: its uses are the controls
    assert_eq!(wide_why("component Spin: SpinBox { }\nSpin { }").len(), 1);
}

#[test]
fn qualified_and_delegate_uses_are_found() {
    assert_eq!(why("delegate: Controls.CheckBox { text: \"x\" }").len(), 1);
}

#[test]
fn literal_ids_are_collected_and_pattern_checked() {
    let s = scan_qml(&wrap(
        "Button { actionId: \"bindings.row.clearName\" }\nSwitch { actionId: \"a.\" + n }",
    ));
    assert_eq!(s.ids.len(), 1);
    assert!(id_matches_pattern("library.delete"));
    assert!(id_matches_pattern("deviceMap.insert.rectangle"));
    assert!(!id_matches_pattern("delete"));
    assert!(!id_matches_pattern("Library.delete"));
    assert!(!id_matches_pattern("library.Delete"));
    assert!(!id_matches_pattern("library.delete_all"));
    assert!(!id_matches_pattern("library..delete"));
}

/// Fails on the old scanner: ids passed to a helper (`_plain("a.b", ...)`) were not seen.
#[test]
fn ids_passed_to_a_helper_function_are_collected() {
    let s = scan_qml(&wrap(
        "function _plain(id, text) { return { id: id } }\n\
         function _tab(name) { return _plain(\"a.tab.\" + name, name) }\n\
         property var x: [ _plain(\"library.page.accept\", \"OK\"), _plain(\"library.page.cancel\", \"Cancel\") ]",
    ));
    let ids: Vec<String> = s.ids.into_iter().map(|(_, i)| i).collect();
    assert_eq!(ids, vec!["library.page.accept", "library.page.cancel"]);
}

/// Fails on the old scanner: the `actionId` of a row built in code (`MenuModel.action(..,
/// { actionId: "a.b.c" })`) was not collected.
#[test]
fn ids_in_a_code_options_object_are_collected() {
    let s = scan_qml(&wrap(
        "property var m: MenuModel.action(\"Go\", f, true, { shownOff: true, actionId: \"plugin.x.keybinds.menu.go\" })",
    ));
    let ids: Vec<String> = s.ids.into_iter().map(|(_, i)| i).collect();
    assert!(
        ids.contains(&"plugin.x.keybinds.menu.go".to_owned()),
        "{ids:?}"
    );
}

/// Fails on the old scanner: a custom component's inline `property string actionId: "..."`
/// (the find box) was ignored.
#[test]
fn an_inline_declared_action_id_on_a_custom_component_is_collected() {
    let s = scan_qml(&wrap(
        "SearchBox { objectName: \"x\"\n property string actionId: \"library.bindings.find\" }",
    ));
    let ids: Vec<String> = s.ids.into_iter().map(|(_, i)| i).collect();
    assert_eq!(ids, vec!["library.bindings.find"]);
}

#[test]
fn js_spec_ids_are_collected() {
    let ids =
        js_ids("{ id: \"library.delete\", text: \"Delete\" }\n// id: \"x.y\"\n{ guid: \"a.b\" }");
    assert_eq!(ids, vec!["library.delete".to_owned()]);
}

fn props(files: &[(&str, &str)], rel: &str, text: &str) -> Vec<String> {
    let mut all: Vec<(String, String)> = files
        .iter()
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect();
    all.push((rel.to_owned(), text.to_owned()));
    let reg = Registry::build(&all);
    undeclared_props(&reg, rel, text)
        .into_iter()
        .map(|f| f.why)
        .collect()
}

const STYLED: (&str, &str) = (
    "theme/GremlinStyle/Button.qml",
    "import QtQuick.Templates as T\nT.Button {\n property string actionId: \"\"\n property string noAction: \"\"\n}\n",
);
const HEAD: &str = "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Templates as T\n";

#[test]
fn a_styled_button_has_the_action_properties() {
    let t = format!(
        "{HEAD}Item {{\n Button {{ actionId: \"a.b\" }}\n Button {{ noAction: \"x y z\" }}\n}}\n"
    );
    assert!(props(&[STYLED], "qml/A.qml", &t).is_empty());
}

/// Fails on the old code: nothing checked the type, so `AbstractButton { actionId: ... }`
/// passed and the window failed to load.
#[test]
fn a_plain_abstract_button_or_template_has_none() {
    let t = format!("{HEAD}Item {{\n AbstractButton {{ actionId: \"a.b\" }}\n T.Button {{ noAction: \"x y z\" }}\n Rectangle {{ owner: x }}\n}}\n");
    assert_eq!(
        props(&[STYLED], "qml/A.qml", &t),
        vec![
            "actionId is not a property of AbstractButton".to_owned(),
            "noAction is not a property of T.Button".to_owned(),
            "owner is not a property of Rectangle".to_owned(),
        ]
    );
}

#[test]
fn an_element_may_declare_the_property_itself() {
    let t = format!("{HEAD}Item {{\n MouseArea {{ property string actionId: \"a.b\"; onClicked: x() }}\n AbstractButton {{ property string noAction: \"x y z\" }}\n}}\n");
    assert!(props(&[STYLED], "qml/A.qml", &t).is_empty());
    let u = format!("{HEAD}Item {{\n MouseArea {{ actionId: \"a.b\"; onClicked: x() }}\n}}\n");
    assert_eq!(props(&[STYLED], "qml/A.qml", &u).len(), 1);
}

#[test]
fn a_custom_component_that_declares_it_passes() {
    let bar = (
        "qml/UndoBar.qml",
        "import QtQuick\nRectangle {\n property string undoActionId: \"\"\n}\n",
    );
    // a file built on a styled control inherits its declarations
    let icon = (
        "qml/IconButton.qml",
        "import QtQuick.Controls\nButton {\n icon.source: \"\"\n}\n",
    );
    let compact = (
        "theme/Gremlin/Compact/RoundButton.qml",
        "import QtQuick.Templates as T\nT.RoundButton {\n property string actionId: \"\"\n}\n",
    );
    let t = "import QtQuick\nimport Gremlin.Compact as Compact\nItem {\n UndoBar { undoActionId: \"a.undo\" }\n IconButton { actionId: \"a.b\" }\n Compact.RoundButton { actionId: \"a.c\" }\n UndoBar { redoActionId: \"a.redo\" }\n}\n";
    assert_eq!(
        props(&[STYLED, bar, icon, compact], "qml/A.qml", t),
        vec!["redoActionId is not a property of UndoBar".to_owned()]
    );
    let inline = format!("{HEAD}Item {{\n component Link: AbstractButton {{ property string actionId: \"\" }}\n Link {{ actionId: \"a.b\" }}\n}}\n");
    assert!(props(&[STYLED], "qml/A.qml", &inline).is_empty());
}

#[test]
fn the_pinned_comparison_names_both_directions() {
    let d: BTreeSet<String> = ["a.b", "a.c"].map(String::from).into();
    let p: BTreeSet<String> = ["a.b", "a.gone"].map(String::from).into();
    let (gone, new) = compare(&d, &p);
    assert_eq!(gone, vec!["a.gone".to_owned()]);
    assert_eq!(new, vec!["a.c".to_owned()]);
}

/// Fails on the old check: a Button or CheckBox that declares its action inline
/// (`property string actionId: "a.b"`, the form the id scan reads and the failure text asks for)
/// was reported "no actionId and no noAction", though its id was pinned. An empty inline
/// declaration is still a gap, and the id is pinned.
#[test]
fn a_counted_control_with_an_inline_declared_action_id_passes() {
    for kind in ["Button", "CheckBox"] {
        let text = format!(
            "{kind} {{\n    objectName: \"x\"\n    property string actionId: \"flowEditor.box.ok\"\n    onClicked: go()\n}}"
        );
        assert!(why(&text).is_empty(), "{kind}: {:?}", why(&text));
        let ids: Vec<String> = scan_qml(&wrap(&text))
            .ids
            .into_iter()
            .map(|(_, i)| i)
            .collect();
        assert_eq!(ids, vec!["flowEditor.box.ok"]);
    }
    let empty = "Button { property string actionId: \"\"\n onClicked: go() }";
    assert_eq!(why(empty).len(), 1, "an empty inline declaration is a gap");
}

/// Fails on the old check: a MouseArea of a window (no `noAction` of its own) that declares the
/// reason inline, `property string noAction: "..."` (ActionNode.qml:481), and a Button that
/// does the same, were reported with no action and no reason. The same helper reads the
/// binding and the inline form of `noAction`; a short reason is still a gap.
#[test]
fn an_inline_declared_no_action_reason_passes_on_a_link_and_a_counted_control() {
    let reason = "Each gesture on the chart runs its own declared flowEditor action through act().";
    let mouse = format!(
        "Item {{\n MouseArea {{ property string noAction: \"{reason}\"; onClicked: x() }}\n}}"
    );
    assert!(why(&mouse).is_empty(), "{:?}", why(&mouse));
    let button = format!("Button {{ property string noAction: \"{reason}\"; onClicked: x() }}");
    assert!(why(&button).is_empty(), "{:?}", why(&button));
    let short = "Button { property string noAction: \"too short\"; onClicked: x() }";
    assert_eq!(why(short).len(), 1);
}
