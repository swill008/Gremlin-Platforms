// SPDX-License-Identifier: GPL-3.0-only
//
// qml/RowLibraryDrop.qml, a binding page row's drop for Action Library items (16 S145, S146,
// S147, S199, S207; contract D 3.8, D-Q3 a), and qml/flow_insert_open.js, the one opener (3.7).
// A real in-window drag (Drag.Internal with the program's own data type under Drag.mimeData; a
// system drag can't be driven offscreen) is dropped over a row of a stand-in tree: the row takes
// an item that fits its input (the tree's libraryItemDropped runs, which a page answers with its
// declared <page>.row.insertItem {row, item}), refuses one that doesn't, and takes none while the
// profile is running. Every case fails on the base: there was no RowLibraryDrop and no opener.
// Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/library_drag.js" as LibraryDrag
import "../../../qml/helpers.js" as Helpers
import "../../../qml/flow_insert_open.js" as FlowInsertOpen

TestCase {
    id: testCase
    name: "RowLibraryDrop"
    when: windowShown
    width: 100
    height: 100

    Component {
        id: harness
        ApplicationWindow {
            id: _win
            width: 500
            height: 300
            visible: true

            property alias tree: _tree
            property alias row: _row
            property alias drop: _drop
            property alias source: _source
            property alias reorder: _reorder
            // What the tree was told: [key, item].
            property var dropped: []
            property var reordered: []

            // The ControlTree's part RowLibraryDrop reads: locked, readOnly, the layout's rowInput
            // by row index, and the signal a page answers with <key>.row.insertItem.
            Item {
                id: _tree
                property bool locked: false
                property bool readOnly: false
                property var layout: QtObject {
                    property var inputs: ["button", "axis"]
                    function rowInput(index) { return inputs[index] || "" }
                }
                signal libraryItemDropped(string key, string item)
                onLibraryItemDropped: (key, item) => _win.dropped = _win.dropped.concat([[key, item]])
            }

            // The row delegate: its key, kind and index, and the row's own reorder drop beside
            // (ControlTree's DropArea, the key of its own drag).
            Rectangle {
                id: _row
                property string rowKind: "parent"
                property string key: "dev:button:1"
                property int index: 0
                readonly property int rowGap: 4
                x: 20
                y: 20
                width: 300
                height: 40
                color: "lightgray"

                DropArea {
                    id: _reorder
                    anchors.fill: parent
                    keys: ["application/x-gremlin-control"]
                    onDropped: (drop) => { drop.accept(Qt.MoveAction); _win.reordered = _win.reordered.concat([1]) }
                }
                RowLibraryDrop {
                    id: _drop
                    row: _row
                    tree: _tree
                }
            }

            // A drag source: the program's own type, in this window.
            Item {
                id: _source
                width: 10
                height: 10
                Drag.dragType: Drag.Internal
                Drag.supportedActions: Qt.CopyAction
            }
        }
    }

    property var win: null
    // What the opener's stand-ins were called with, in order.
    property var order: []

    function init() {
        failOnWarning(/.*/)
        win = createTemporaryObject(harness, testCase)
        verify(win !== null)
        win.requestActivate()
        tryVerify(function() { return win.active })
    }

    function item(fits) {
        return { key: "builtIn:3", name: "Short / long press", kind: "flow", fits: fits }
    }

    // The DragEvent a DropArea hands its handlers for a system drag from another window: the
    // payload under the program's own type (an in-window drag carries no data offscreen, and a
    // system drag can't be driven there, contract D risk 1), accept() recorded.
    function event(row) {
        var text = LibraryDrag.mime(row)[LibraryDrag.MIME]
        return { accepted: true, action: -1, source: null,
                 getDataAsString: function(f) { return f === LibraryDrag.MIME ? text : "" },
                 accept: function(a) { this.action = a } }
    }

    // S145, S207: an item the row's input fits is taken: the area accepts the drag and the drop,
    // and the tree is told the row and the item's key.
    function test_a_row_takes_a_library_item_it_fits() {
        var over = event(item(["button", "hat"]))
        win.drop.over(over)
        verify(over.accepted)
        verify(win.drop._fitting)
        var drop = event(item(["button", "hat"]))
        verify(win.drop.take(drop))
        compare(drop.action, Qt.CopyAction)
        tryVerify(function() { return win.dropped.length === 1 })
        compare(win.dropped[0], ["dev:button:1", "builtIn:3"])
        verify(!win.drop._fitting)
    }

    // S146: an axis item on a button row is refused: the drag is not accepted (the OS draws the
    // no-drop cursor), the drop is not taken, nothing is told.
    function test_a_row_refuses_an_item_it_doesnt_fit() {
        var over = event(item(["axis"]))
        win.drop.over(over)
        verify(!over.accepted)
        verify(!win.drop._fitting)
        var drop = event(item(["axis"]))
        verify(!win.drop.take(drop))
        compare(drop.action, -1)
        // An item that fits nothing is refused, and so is any item on a row whose input is unknown.
        verify(!win.drop.take(event(item([]))))
        win.tree.layout.inputs = [""]
        verify(!win.drop.take(event(item(["button"]))))
        wait(50)
        compare(win.dropped.length, 0)
    }

    // S146 with rowInput's answers (flow_calls.rs row_input: "axis" for an axis row, "button"
    // for a button row): an axis item is taken on the axis row and refused on the button row.
    // A pin of the QML side (the base had it); the bridge's rowInput is pinned in
    // test_row_bridges_source.py and row_input itself in the ui unit tests.
    function test_an_axis_item_fits_an_axis_row_only() {
        var axis = item(["axis"])
        win.row.index = 1
        var over = event(axis)
        win.drop.over(over)
        verify(over.accepted)
        verify(win.drop.take(event(axis)))
        tryVerify(function() { return win.dropped.length === 1 })
        win.row.index = 0
        over = event(axis)
        win.drop.over(over)
        verify(!over.accepted)
        verify(!win.drop.take(event(axis)))
        wait(50)
        compare(win.dropped.length, 1)
    }

    // S147, S199: while the profile is running (the tree is locked) a drop on a row does nothing;
    // a group row and a read-only tree take none either.
    function test_no_drop_while_the_profile_is_running() {
        var fits = item(["button"])
        win.tree.locked = true
        var over = event(fits)
        win.drop.over(over)
        verify(!over.accepted)
        verify(!win.drop.take(event(fits)))
        win.tree.locked = false
        verify(win.drop.take(event(fits)))
        tryVerify(function() { return win.dropped.length === 1 })
        win.row.rowKind = "group"
        verify(!win.drop.take(event(fits)))
        win.row.rowKind = "parent"
        win.tree.readOnly = true
        verify(!win.drop.take(event(fits)))
        wait(50)
        compare(win.dropped.length, 1)
    }

    function letGo() {
        var action = win.source.Drag.drop()
        win.source.Drag.active = false
        return action
    }

    // ControlTree's own reorder drag (the key of its own drag) is untouched: the library area
    // does not take it and the row's own DropArea still does.
    function test_the_rows_own_reorder_drag_still_works() {
        var s = win.source
        s.Drag.keys = ["application/x-gremlin-control"]
        s.x = 100
        s.y = 30
        s.Drag.active = true
        tryVerify(function() { return win.reorder.containsDrag })
        verify(!win.drop.containsDrag)
        compare(letGo(), Qt.MoveAction)
        compare(win.reordered.length, 1)
        compare(win.dropped.length, 0)
    }

    // The payload of a drag that is not a library row is no row: nothing fits.
    function test_a_drag_without_our_payload_fits_nothing() {
        verify(!win.drop.fits(null))
        verify(!win.drop.fits({ hasFormat: function(f) { return false }, getDataAsString: function(f) { return "" } }))
    }

    // 3.7: the one opener opens the editor at the control, then runs the window's own
    // insertLibraryItem, and answers that run's answer ({ran: true, asked} included).
    function test_the_one_opener_opens_then_inserts() {
        var order = testCase.order
        order.length = 0
        var main = createTemporaryObject(openerMain, testCase)
        var editor = createTemporaryObject(openerEditor, testCase)
        Helpers.setMainWindow(main)
        Helpers._openWindows["WindowBindingFlowEditor.qml"] = editor
        var got = FlowInsertOpen.useInFlowEditor("builtIn:3", "dev-guid", "button 1", "Default")
        compare(order, ["open dev-guid|button 1|Default", "insert builtIn:3"])
        compare(got, { ran: true, asked: "Before you insert \"Short / long press\"" })
        // No control: the editor as it was left.
        order.length = 0
        FlowInsertOpen.useInFlowEditor("plain:tempo", "", "", "")
        compare(order, ["open ||", "insert plain:tempo"])
        // A refusal of the open is the answer, and nothing is inserted.
        order.length = 0
        main.refuse = true
        got = FlowInsertOpen.useInFlowEditor("builtIn:3", "dev-guid", "button 1", "Default")
        compare(got.code, "not_ready")
        compare(order, ["open dev-guid|button 1|Default"])
        delete Helpers._openWindows["WindowBindingFlowEditor.qml"]
        Helpers.setMainWindow(null)
    }

    Component {
        id: openerMain
        QtObject {
            property bool refuse: false
            function openBindingFlowEditor(device, control, mode) {
                testCase.order.push("open " + device + "|" + control + "|" + mode)
                return refuse ? { error: "The Binding Flow Editor could not be opened.", code: "not_ready" } : ""
            }
        }
    }

    Component {
        id: openerEditor
        QtObject {
            function insertLibraryItem(item) {
                testCase.order.push("insert " + item)
                return { ran: true, asked: "Before you insert \"Short / long press\"" }
            }
        }
    }
}
