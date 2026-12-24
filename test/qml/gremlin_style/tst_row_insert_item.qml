// SPDX-License-Identifier: GPL-3.0-only
//
// qml/control_menu.js, a list page's declared <page>.row.insertItem {row, item} (13 S164; 16
// S134, S145, S207; contract D-Q4 a, risk 8) and ControlMenu.dropItem, the run a page answers
// its tree's libraryItemDropped with (RowLibraryDrop). An item that is exactly a kind's tag is
// the stage 1 Insert (the layout's insertItem); anything else is an Action Library item: the
// one opener (flow_insert_open.js) opens the Binding Flow Editor at the row's control in the
// page's mode and inserts it, and the editor's answer is the run's. While the profile runs
// neither runs. Every case but the first (a pin of the stage 1 path) fails on the base:
// insertItem passed any item to the layout as a kind and there was no dropItem or isKindTag.
// Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Menus
import "../../../qml"
import "../../../qml/control_menu.js" as ControlMenu
import "../../../qml/helpers.js" as Helpers

TestCase {
    id: testCase
    name: "RowInsertItem"
    when: windowShown
    width: 100
    height: 100

    // What the stand-ins were called with, in order.
    property var calls: []

    Component {
        id: harness
        ApplicationWindow {
            id: _page
            width: 200
            height: 100
            visible: true
            title: "Insert page"
            property bool editorLocked: false
            property var _picked: []
            property string _actions: Commands.openWindow(_page, "insertPage")
            property string _actionOwner: ""

            // The layout model's row calls the run reads: insertItem (the stage 1 path) and
            // editInFlow (the row's device, control and the page's mode).
            property QtObject layout: QtObject {
                property string layoutOffReason: ""
                property bool canUndo: false
                property bool canRedo: false
                property var groups: []
                property string refusal: ""
                function insertItem(row, tag) {
                    testCase.calls.push("insertItem " + row + " " + tag)
                    return refusal
                }
                function editInFlow(row) {
                    return JSON.stringify({ device: "dev-guid", control: "button 3", mode: "Combat" })
                }
            }
            property QtObject tree: QtObject {
                property var picked: []
                property string firstPickedKey: ""
                function _rowOf(key) { return key === "parent:button:3" ? 2 : -1 }
                function rowTitles(kinds) { return ["Button 3"] }
                function rowNamed(name, kinds) {
                    return { key: "parent:button:3", title: "Button 3", userName: "", groupName: "" }
                }
                function rowsNamed(name, kinds) { return [rowNamed(name, kinds)] }
                function select(k, add) { }
                function moveLater(kind, from, to, where) { }
            }

            // The tree's signal, answered as the four pages answer it.
            signal libraryItemDropped(string key, string item)
            onLibraryItemDropped: (key, item) => ControlMenu.dropItem(_page, "bindings", key, item)

            Component.onCompleted: {
                var specs = ControlMenu.standardActions(_page, "bindings", { layout: layout, tree: tree })
                _actionOwner = ControlMenu.declare(_page, "bindings", specs)
            }
        }
    }

    Component {
        id: openerMain
        QtObject {
            function openBindingFlowEditor(device, control, mode) {
                testCase.calls.push("open " + device + "|" + control + "|" + mode)
                return ""
            }
        }
    }

    Component {
        id: openerEditor
        QtObject {
            function insertLibraryItem(item) {
                testCase.calls.push("insert " + item)
                return { ran: true, asked: "Before you insert \"Short / long press\"" }
            }
        }
    }

    property var page: null

    function init() {
        failOnWarning(/.*/)
        calls = []
        page = createTemporaryObject(harness, testCase)
        verify(page !== null)
        Helpers.setMainWindow(createTemporaryObject(openerMain, testCase))
        Helpers._openWindows["WindowBindingFlowEditor.qml"] = createTemporaryObject(openerEditor, testCase)
    }

    function cleanup() {
        delete Helpers._openWindows["WindowBindingFlowEditor.qml"]
        Helpers.setMainWindow(null)
        var left = Commands.windowKeys()
        for (var i = 0; i < left.length; i++)
            Commands.closeWindow(left[i].token)
    }

    // D-Q4 a: a kind's exact tag is the stage 1 Insert on the row; the editor is not opened.
    function test_a_kinds_tag_is_the_stage_1_insert() {
        var got = Commands.runAction("Insert page", "bindings.row.insertItem",
                                     { row: "Button 3", item: "map-to-vjoy" }, false)
        compare(got.ran, true)
        compare(testCase.calls, ["insertItem 2 map-to-vjoy"])
        // The layout's refusal is the run's.
        page.layout.refusal = "A Map to vJoy box needs a vJoy output."
        got = Commands.runAction("Insert page", "bindings.row.insertItem",
                                 { row: "Button 3", item: "map-to-vjoy" }, false)
        compare(got.ran, false)
        compare(got.reason, "A Map to vJoy box needs a vJoy output.")
    }

    // 13 S164, S207: anything else is a library item: the editor opens at the row's control in
    // the page's mode, the item is inserted there, and the editor's answer is the run's.
    function test_a_library_item_opens_the_editor_and_inserts_it() {
        var got = ControlMenu.dropItem(page, "bindings", "parent:button:3", "builtIn:3")
        compare(testCase.calls, ["open dev-guid|button 3|Combat", "insert builtIn:3"])
        compare(got, { ran: true, asked: "Before you insert \"Short / long press\"" })
        // A shown name and a Plain row's key are library items too, not tags.
        testCase.calls = []
        Commands.runAction("Insert page", "bindings.row.insertItem",
                           { row: "Button 3", item: "Short / long press" }, false)
        Commands.runAction("Insert page", "bindings.row.insertItem",
                           { row: "Button 3", item: "plain:tempo" }, false)
        compare(testCase.calls, ["open dev-guid|button 3|Combat", "insert Short / long press",
                                 "open dev-guid|button 3|Combat", "insert plain:tempo"])
    }

    // Risk 8: the tag check comes first: an item spelled exactly as a tag (a library flow named
    // "tempo") is the stage 1 Insert.
    function test_the_tag_check_comes_first() {
        ControlMenu.dropItem(page, "bindings", "parent:button:3", "tempo")
        compare(testCase.calls, ["insertItem 2 tempo"])
        verify(ControlMenu.isKindTag("response-curve", page))
        verify(!ControlMenu.isKindTag("Tempo", page))
        verify(!ControlMenu.isKindTag("plain:tempo", page))
    }

    // S145, S207: the tree's libraryItemDropped runs the page's declared row.insertItem with the
    // row's key and the item.
    function test_a_row_drop_runs_the_pages_insert() {
        page.libraryItemDropped("parent:button:3", "builtIn:3")
        compare(testCase.calls, ["open dev-guid|button 3|Combat", "insert builtIn:3"])
        testCase.calls = []
        page.libraryItemDropped("parent:button:3", "tempo")
        compare(testCase.calls, ["insertItem 2 tempo"])
    }

    // S147, S199: while the profile runs the action is off ("The profile is running.") for a
    // tag and a library item alike, and a drop reaches nothing.
    function test_nothing_runs_while_the_profile_is_running() {
        page.editorLocked = true
        var got = Commands.runAction("Insert page", "bindings.row.insertItem",
                                     { row: "Button 3", item: "builtIn:3" }, false)
        compare(got.ran, false)
        compare(got.reason, "The profile is running.")
        got = Commands.runAction("Insert page", "bindings.row.insertItem",
                                 { row: "Button 3", item: "tempo" }, false)
        compare(got.ran, false)
        page.libraryItemDropped("parent:button:3", "builtIn:3")
        compare(testCase.calls, [])
    }
}
