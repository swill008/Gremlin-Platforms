// SPDX-License-Identifier: GPL-3.0-only
//
// The Mine heading takes the selected boxes dragged off the Binding Flow Editor's chart
// (FlowSelectionDrag, 16 S205; D-DRAG left part 5): in the Action Library window's list
// (qml/ActionLibraryList.qml, `actionLibraryMineDrop`) and in the editor's docked panel
// (qml/FlowLibraryPanel.qml, LIBPANEL's `flowLibraryMineDrop`). Only a group whose JSON says
// `takesBoxes` (Mine) takes them; the drop runs the editor's declared flowEditor.flow.save with
// no name (Save as Flow opens, Name filled). Another heading, and a drag of a library row (the
// other drag type), are not taken. The drags are Qt's own in this window (a system drag can't
// be driven offscreen, contract D risk 1). Such a drag carries no data, so the window's own drop,
// which reads the selection first, is a hand check (D-DRAG left's list); the panel's runs here.
// The window's cases fail on the base: its list had no Mine drop and its group lines no
// takesBoxes. Any QML warning fails the case.
import QtQuick
import QtQuick.Controls
import QtTest
import Gremlin.Style
import "../../../qml"
import "../../../qml/library_drag.js" as LibraryDrag
import "../../../qml/helpers.js" as Helpers

TestCase {
    id: testCase
    name: "LibraryMineDrop"
    when: windowShown
    width: 100
    height: 100

    function _flow(name, key, origin) {
        return { name: name, tag: "", heading: "", what_it_does: name + ", described. More.", enabled: true,
                 key: key, kind: "flow", fits: ["button"], first: name + ", described.", levelTag: "Simple",
                 origin: origin, description: name + ", described. More.", level: "simple",
                 boxes: 2, openEnds: 1, readOnly: origin === "builtIn" }
    }

    function _groups() {
        return [
            { key: "builtIn", title: "Built-in flows (1)", open: true, takesBoxes: false,
              rows: [_flow("Toggle on press", "builtIn:0", "builtIn")] },
            { key: "mine", title: "Mine (1)", open: true, takesBoxes: true,
              rows: [_flow("My curve", "file:My curve.gflow", "mine")] }
        ]
    }

    // The Action Library window's list, with the window's act and the editor window it finds.
    Component {
        id: windowHarness
        ApplicationWindow {
            id: _w
            width: 400
            height: 300
            visible: true
            property alias list: _list
            property alias source: _source
            property var calls: []
            ActionLibraryList {
                id: _list
                anchors.fill: parent
                listData: ({ groups: testCase._groups(), selected: "" })
                act: function(id, args, kind) { _w.calls.push([id, args, kind]); return "" }
                lib: QtObject { function toggleGroup(key) {} }
            }
            Item {
                id: _source
                width: 10
                height: 10
                Drag.dragType: Drag.Internal
                Drag.supportedActions: Qt.CopyAction
            }
        }
    }

    // The Binding Flow Editor window as the list finds it (Helpers.windowOf): its act records.
    Component {
        id: editorStandIn
        QtObject {
            property var calls: []
            function act(id, args, source) { calls.push([id, args, source]); return "" }
        }
    }

    // The editor's docked panel, inside a stand-in editor window (as tst_flow_library_panel).
    Component {
        id: panelHarness
        ApplicationWindow {
            id: _win
            width: 400
            height: 600
            visible: true
            property var calls: []
            property alias panel: _panel
            property alias source: _psource
            property var editor: QtObject {
                property string libraryJson: ""
                property bool running: false
                property string saveFlowReason: ""
                function libraryView(show, level) { return "" }
            }
            property var makeFlows: QtObject {
                property var files: QtObject { function importFiles(urls) {} }
            }
            function act(id, args) { calls.push({ id: id, args: args }); return "" }
            FlowLibraryPanel {
                id: _panel
                anchors.fill: parent
            }
            Item {
                id: _psource
                width: 10
                height: 10
                Drag.dragType: Drag.Internal
                Drag.supportedActions: Qt.CopyAction
            }
        }
    }

    property var editor: null

    function init() {
        failOnWarning(/.*/)
    }

    function cleanup() {
        delete Helpers._openWindows["WindowBindingFlowEditor.qml"]
    }

    function makeWindow() {
        var w = createTemporaryObject(windowHarness, testCase)
        verify(w !== null)
        editor = createTemporaryObject(editorStandIn, testCase)
        Helpers._openWindows["WindowBindingFlowEditor.qml"] = editor
        waitForRendering(w.contentItem)
        return w
    }

    function makePanel() {
        var w = createTemporaryObject(panelHarness, testCase)
        verify(w !== null)
        w.editor.libraryJson = JSON.stringify({
            find: "", show: "all", level: "any", fits: { text: "Fits: any control", on: false },
            control_input: "", groups: _groups()
        })
        waitForRendering(w.contentItem)
        return w
    }

    // The list item of the group heading with this text, in a list (ListView) of `lines`.
    function heading(view, text) {
        for (var i = 0; i < view.count; i++) {
            if (view.model[i].kind === "group" && view.model[i].text === text) {
                view.positionViewAtIndex(i, ListView.Contain)
                waitForRendering(view)
                return view.itemAtIndex(i)
            }
        }
        return null
    }

    // A drag of `keys` (and the selection's ids under SELECTION_MIME) moved over `item`'s middle.
    function dragOver(w, source, item, keys) {
        var p = item.mapToItem(w.contentItem, item.width / 2, item.height / 2)
        source.Drag.keys = keys
        source.Drag.mimeData = LibraryDrag.selectionMime(["b1", "b2"])
        source.x = p.x
        source.y = p.y
        source.Drag.active = true
    }

    function letGo(source) {
        var action = source.Drag.drop()
        source.Drag.active = false
        return action
    }

    // ---- the Action Library window's list --------------------------------------------------

    // Mine's heading line carries takesBoxes and its area takes the selection's drag type; the
    // Built-in heading's area is off.
    function test_the_window_mine_heading_takes_the_selection_drag_type() {
        var w = makeWindow()
        var groups = w.list.lines.filter(function(l) { return l.kind === "group" })
        compare(groups.map(function(l) { return [l.key, l.takesBoxes] }), [["builtIn", false], ["mine", true]])
        var mine = findChild(heading(w.list.view, "Mine (1)"), "actionLibraryMineDrop")
        verify(mine !== null)
        verify(mine.enabled)
        compare(mine.keys, [LibraryDrag.SELECTION_MIME])
        var builtIn = findChild(heading(w.list.view, "Built-in flows (1)"), "actionLibraryMineDrop")
        verify(builtIn !== null)
        verify(!builtIn.enabled)
    }

    // A drag on the Built-in heading, and a library row's drag on Mine, are not taken: nothing runs.
    function test_the_window_takes_no_other_heading_or_drag_type() {
        var w = makeWindow()
        var builtIn = heading(w.list.view, "Built-in flows (1)")
        dragOver(w, w.source, builtIn, [LibraryDrag.SELECTION_MIME])
        verify(!findChild(builtIn, "actionLibraryMineDrop").containsDrag)
        compare(letGo(w.source), Qt.IgnoreAction)
        var mine = heading(w.list.view, "Mine (1)")
        dragOver(w, w.source, mine, [LibraryDrag.MIME])
        verify(!findChild(mine, "actionLibraryMineDrop").containsDrag)
        compare(letGo(w.source), Qt.IgnoreAction)
        wait(50)
        compare(editor.calls.length, 0)
        compare(w.calls.length, 0)
    }

    // ---- the editor's docked panel (LIBPANEL's _mineDrop) ----------------------------------

    function test_the_panel_mine_heading_takes_the_selection_drag_type() {
        var w = makePanel()
        var view = findChild(w.contentItem, "flowLibraryList")
        var mine = findChild(heading(view, "Mine (1)"), "flowLibraryMineDrop")
        verify(mine !== null)
        verify(mine.enabled)
        compare(mine.keys, [LibraryDrag.SELECTION_MIME])
        verify(!findChild(heading(view, "Built-in flows (1)"), "flowLibraryMineDrop").enabled)
    }

    // The selection dropped on Mine runs flow.save with no name, once.
    function test_the_panel_selection_drop_on_mine_runs_flow_save() {
        var w = makePanel()
        var view = findChild(w.contentItem, "flowLibraryList")
        var mine = heading(view, "Mine (1)")
        dragOver(w, w.source, mine, [LibraryDrag.SELECTION_MIME])
        tryVerify(function() { return findChild(mine, "flowLibraryMineDrop").containsDrag })
        letGo(w.source)
        tryVerify(function() { return w.calls.length === 1 })
        compare(w.calls[0], { id: "flow.save", args: {} })
    }

    function test_the_panel_takes_no_other_heading_or_drag_type() {
        var w = makePanel()
        var view = findChild(w.contentItem, "flowLibraryList")
        var builtIn = heading(view, "Built-in flows (1)")
        dragOver(w, w.source, builtIn, [LibraryDrag.SELECTION_MIME])
        verify(!findChild(builtIn, "flowLibraryMineDrop").containsDrag)
        compare(letGo(w.source), Qt.IgnoreAction)
        var mine = heading(view, "Mine (1)")
        dragOver(w, w.source, mine, [LibraryDrag.MIME])
        verify(!findChild(mine, "flowLibraryMineDrop").containsDrag)
        compare(letGo(w.source), Qt.IgnoreAction)
        wait(50)
        compare(w.calls.length, 0)
    }
}
