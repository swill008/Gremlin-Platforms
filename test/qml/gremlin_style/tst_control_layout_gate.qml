// SPDX-License-Identifier: GPL-3.0-only
//
// 05 (Device Bindings layout gate), 01 S206, 13 S121: while the page model says why its layout
// can't be changed (layoutOffReason: no known device is shown), every layout control of the
// list pages is greyed with that sentence: the declared actions (enabled false, the reason,
// and action.run answering {ran: false, reason} without reaching the model) and the rows of the
// page menu (greyed, shown, the sentence as their tip). With no reason nothing is greyed and
// the actions run.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus
import "../../../qml"
import "../../../qml/control_menu.js" as ControlMenu

TestCase {
    id: testCase
    name: "ControlLayoutGate"
    when: windowShown
    width: 100
    height: 100

    readonly property string why: "Plug in a device to change its layout."
    readonly property var layoutIds: [
        "bindings.row.move", "bindings.group.move", "bindings.row.groupAs",
        "bindings.row.moveToGroup", "bindings.group.add", "bindings.group.rename",
        "bindings.group.moveUp", "bindings.group.moveDown", "bindings.group.delete",
        "bindings.order.bySystem", "bindings.order.byName", "bindings.order.groupNames",
        "bindings.row.rename", "bindings.row.clearName"
    ]

    Component {
        id: harness
        ApplicationWindow {
            id: _page
            width: 200
            height: 100
            visible: true
            title: "Gate page"
            property bool editorLocked: false
            property bool displayOpen: false
            property string _menuKey: "dev:button:1"
            property string _menuTitle: "Button 1"
            property string _menuUser: ""
            property string _menuGroup: ""
            property string _groupName: "Left"
            property bool _menuOnRow: false
            property bool _menuOnGroup: false
            property var _picked: []
            property var calls: []
            property string _actions: Commands.openWindow(_page, "gate")
            property string _actionOwner: ""
            function _renameRow() { }
            function _renameGroup() { }
            function _groupAs(n) { }
            function _askDeleteGroup(n) { }
            function _askClearName(k, t, u) { }

            property QtObject layout: QtObject {
                property string layoutOffReason: ""
                property bool canUndo: false
                property bool canRedo: false
                property var groups: [{ name: "g1", title: "Left" }]
                function addGroup(n) { _page.calls = _page.calls.concat(["addGroup " + n]) }
                function renameGroup(a, b) { _page.calls = _page.calls.concat(["renameGroup"]) }
                function moveGroupUp(n) { _page.calls = _page.calls.concat(["up"]) }
                function moveGroupDown(n) { _page.calls = _page.calls.concat(["down"]) }
                function moveSelected(n) { _page.calls = _page.calls.concat(["move"]) }
                function sortBySystem() { _page.calls = _page.calls.concat(["sortSystem"]) }
                function sortByName() { _page.calls = _page.calls.concat(["sortName"]) }
                function sortGroupNames() { _page.calls = _page.calls.concat(["sortGroups"]) }
            }
            property QtObject tree: QtObject {
                property var picked: []
                property string firstPickedKey: ""
                function _rowOf(key) { return 0 }
                function rowTitles(kinds) { return ["Button 1"] }
                function rowNamed(name, kinds) {
                    return { key: String(name), title: "Button 1", userName: "",
                             groupName: String(name) }
                }
                function rowsNamed(name, kinds) { return [rowNamed(name, kinds)] }
                function select(k, add) { }
                function moveLater(kind, from, to, where) { }
            }

            Component.onCompleted: {
                var specs = ControlMenu.standardActions(_page, "bindings",
                                                        { layout: layout, tree: tree })
                _actionOwner = ControlMenu.declare(_page, "bindings", specs)
            }
        }
    }

    function cleanup() {
        var left = Commands.windowKeys()
        for (var i = 0; i < left.length; i++)
            Commands.closeWindow(left[i].token)
    }

    function recordOf(id) {
        var list = Commands.listActions("Gate page", "").actions
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === id)
                return list[i]
        }
        return null
    }

    function itemsOf(menu) {
        var all = menu.quick.slice()
        for (var i = 0; i < menu.sections.length; i++)
            all = all.concat(menu.sections[i].items)
        return all
    }

    function itemNamed(menu, text) {
        var all = itemsOf(menu)
        for (var i = 0; i < all.length; i++) {
            if (all[i].text === text)
                return all[i]
        }
        return null
    }

    function menuOf(page) {
        return ControlMenu.standardMenu(page, { layout: page.layout, kind: "bindings",
            actionKey: "bindings", pageTitle: "Device Bindings", manyNoun: "inputs" })
    }

    function test_actions_are_off_with_the_reason() {
        var page = createTemporaryObject(harness, testCase)
        page.layout.layoutOffReason = why
        for (var i = 0; i < layoutIds.length; i++) {
            var r = recordOf(layoutIds[i])
            verify(r !== null, layoutIds[i])
            compare(r.enabled, false, layoutIds[i])
            compare(r.reason, why, layoutIds[i])
        }
        // Not a layout step: still on.
        compare(recordOf("bindings.undo").reason === why, false)
        page.layout.layoutOffReason = ""
        for (var j = 0; j < layoutIds.length; j++)
            compare(recordOf(layoutIds[j]).enabled, true, layoutIds[j])
    }

    function test_a_refused_run_says_why_and_reaches_nothing() {
        var page = createTemporaryObject(harness, testCase)
        page.layout.layoutOffReason = why
        var asked = [
            ["bindings.group.add", { name: "Panel" }],
            ["bindings.group.rename", { group: "Left", name: "Right" }],
            ["bindings.row.moveToGroup", { row: "Button 1", group: "Left" }],
            ["bindings.row.rename", { row: "Button 1", name: "Fire" }],
            ["bindings.row.clearName", { row: "Button 1" }],
            ["bindings.order.byName", {}],
            ["bindings.order.bySystem", {}],
            ["bindings.order.groupNames", {}]
        ]
        for (var i = 0; i < asked.length; i++) {
            var got = Commands.runAction("Gate page", asked[i][0], asked[i][1], false)
            compare(got.ran, false, asked[i][0])
            compare(got.reason, why, asked[i][0])
        }
        compare(page.calls.length, 0)
        // With a device shown the same call runs.
        page.layout.layoutOffReason = ""
        compare(Commands.runAction("Gate page", "bindings.group.add", { name: "Panel" }, false).ran, true)
        compare(page.calls, ["addGroup Panel"])
    }

    function test_the_menu_rows_are_greyed_with_the_reason() {
        var page = createTemporaryObject(harness, testCase)
        page._menuOnRow = true
        page._picked = ["dev:button:1"]
        page.layout.layoutOffReason = why
        var row = menuOf(page)
        var names = ["Group as", "Move to Left", "New Group", "By System Name", "By Your Name",
                     "Group Names A to Z"]
        for (var i = 0; i < names.length; i++) {
            var it = itemNamed(row, names[i])
            verify(it !== null, names[i])
            compare(it.enabled, false, names[i])
            compare(it.shownOff, true, names[i])
            compare(it.tip, why, names[i])
        }
        page._menuOnRow = false
        page._menuOnGroup = true
        var group = menuOf(page)
        names = ["Rename Group", "Move Group Up", "Move Group Down", "Delete Group"]
        for (var j = 0; j < names.length; j++) {
            var g = itemNamed(group, names[j])
            verify(g !== null, names[j])
            compare(g.enabled, false, names[j])
            compare(g.tip, why, names[j])
        }
        // A device shown: nothing greyed, no tip.
        page.layout.layoutOffReason = ""
        var open = menuOf(page)
        for (var k = 0; k < names.length; k++) {
            var o = itemNamed(open, names[k])
            compare(o.enabled, true, names[k])
            compare(o.tip, "", names[k])
        }
        compare(itemNamed(open, "New Group").enabled, true)
    }

    // Rename and Clear Name are layout steps of the page too (05, 01 S206): greyed in the row
    // menu with the sentence, and the rename that names a row reaches no model while off.
    function test_rename_and_clear_name_follow_the_layout_gate() {
        var page = createTemporaryObject(harness, testCase)
        page._menuOnRow = true
        page._picked = ["dev:button:1"]
        page._menuUser = "Fire"
        page.layout.layoutOffReason = why
        var row = menuOf(page)
        var names = ["Rename", "Clear Name"]
        for (var i = 0; i < names.length; i++) {
            var it = itemNamed(row, names[i])
            verify(it !== null, names[i])
            compare(it.enabled, false, names[i])
            compare(it.shownOff, true, names[i])
            compare(it.tip, why, names[i])
        }
        page.layout.layoutOffReason = ""
        var open = menuOf(page)
        for (var j = 0; j < names.length; j++) {
            compare(itemNamed(open, names[j]).enabled, true, names[j])
            compare(itemNamed(open, names[j]).tip, "", names[j])
        }
    }

    Component {
        id: treeHarness
        ApplicationWindow {
            id: _win
            width: 400
            height: 200
            visible: true
            property alias tree: _tree
            property alias model: _model
            ListModel {
                id: _model
                property string layoutOffReason: ""
                ListElement { rowKind: "parent"; key: "dev:button:1"; title: "Button 1"
                              subtitle: ""; parentKey: ""; groupKey: ""; groupName: ""
                              systemName: "Button 1"; userName: ""; childCount: 0 }
            }
            ControlTree {
                id: _tree
                anchors.fill: parent
                layout: _model
                actionPrefix: "bindings"
            }
        }
    }

    // The drag grip and the drop area are off while the layout is, the grip is dimmed and
    // says why through DisabledReason; with a device shown they are on again.
    function test_the_grip_and_the_drop_area_are_greyed_with_the_sentence() {
        var win = createTemporaryObject(treeHarness, testCase)
        var grip = null
        tryVerify(function() {
            grip = findChild(win.tree, "rowGrip")
            return grip !== null
        })
        // A handler is no child item: it is found in the grip box's data.
        var reason = null
        for (var d = 0; d < grip.data.length; d++) {
            if (grip.data[d].objectName === "rowGripReason")
                reason = grip.data[d]
        }
        verify(reason !== null)
        compare(win.tree.layoutOn, true)
        compare(grip.opacity, 1)
        compare(reason.reason, "")
        win.model.layoutOffReason = why
        compare(win.tree.layoutOn, false)
        compare(win.tree.layoutOffReason, why)
        compare(reason.reason, why)
        compare(reason.target.enabled, false)
        verify(grip.opacity < 1)
        win.model.layoutOffReason = ""
        compare(reason.reason, "")
        compare(reason.target.enabled, true)
        compare(grip.opacity, 1)
    }

    // The first item under `item` whose type (its C++ class name) starts with `type`, for an
    // item with no objectName.
    function itemOfType(item, type) {
        var kids = item.children || []
        for (var i = 0; i < kids.length; i++) {
            if (String(kids[i]).indexOf(type) === 0)
                return kids[i]
            var found = itemOfType(kids[i], type)
            if (found !== null)
                return found
        }
        return null
    }

    // The row's drop area takes no drop while the layout is off, and takes drops again with a
    // device shown (CHECK-PF3-GATE should-fix 2). It is found by its type: ControlTree.qml
    // gives it no objectName.
    function test_the_drop_area_is_off_while_the_layout_is() {
        var win = createTemporaryObject(treeHarness, testCase)
        var drop = null
        tryVerify(function() {
            drop = itemOfType(win.tree, "QQuickDropArea")
            return drop !== null
        })
        compare(win.tree.layoutOn, true)
        compare(drop.enabled, true)
        win.model.layoutOffReason = why
        compare(win.tree.layoutOn, false)
        compare(drop.enabled, false)
        win.model.layoutOffReason = ""
        compare(drop.enabled, true)
    }

    function test_a_model_without_the_property_greys_nothing() {
        var page = createTemporaryObject(harness, testCase)
        compare(ControlMenu.layoutOff(page.layout), "")
        compare(ControlMenu.layoutOff(null), "")
        compare(ControlMenu.layoutOff({}), "")
        page.layout.layoutOffReason = why
        compare(ControlMenu.layoutOff(page.layout), why)
    }
}
