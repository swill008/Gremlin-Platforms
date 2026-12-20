// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI
import QtQuick.Window
import Gremlin.Menus

Item {
    id: _root
    implicitHeight: _row.implicitHeight
    implicitWidth: Style.dp(420)


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionWindowsScale" : ""
    readonly property var _runs: ({
        "options.windowsScale.ignore": function(a) {
            if (!_model)
                return
            _before = _model.disabled
            _model.setDisabled(!!a.on)
            _box.checked = !!a.on
            if (!!a.on !== _model.runningDisabled)
                _restartAsk.choose(
                    "Restart Required",
                    "The program reads this setting when it starts. "
                    + "Choose Restart to use it now, Later to use it "
                    + "next time, or Cancel to undo the change.",
                    "Restart",
                    "Later"
                )
        }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    function _act(id, args) {
        if (_own !== "")
            Commands.runOwn(_own, id, args || {})
        else
            _runs[id](args || {})
    }
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.windowsScale.ignore", text: "Ignore Windows display scaling",
                  args: [{ name: "on", type: "bool", required: true,
                           about: "True to ignore the Windows display scaling." }],
                  checked: function() { return _model ? _model.disabled : false },
                  run: _runs["options.windowsScale.ignore"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // The Rust WindowsScaleModel (Gremlin.Backend); it lives as long as this row.
    readonly property WindowsScaleModel _model: WindowsScaleModel {}

    // Saved value before the last click, restored by Cancel.
    property bool _before: false

    RowLayout {
        id: _row
        anchors.fill: parent
        spacing: Style.dp(8)

        CheckBox {
            id: _box
            actionId: "options.windowsScale.ignore"
            text: "Ignore Windows display scaling"
            checked: _model ? _model.disabled : false
            onClicked: _root._act("options.windowsScale.ignore", { on: checked })
        }
    }

    DismissibleDialog {
        id: _restartAsk
        confirmColor: Style.danger

        onConfirmed: {
            if (!backend)
                return
            // Close Options so a save question on the main window is in front.
            var win = _root.Window.window
            backend.requestRestart()
            if (win)
                win.close()
        }
        onCancelled: {
            _model.setDisabled(_before)
            _box.checked = _before
        }
    }
}
