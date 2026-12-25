// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// The details of the selected Action Library item (16 S162-S166, S172), the left side of
// WindowActionLibrary.qml: the name (renamed in place in the one Rename box, 01 S135), the facts
// line, a Plain action's lines and its box with its points (S166), the sections with How it
// flows always there for a flow (LibraryFlowChart), and the buttons, each running its declared
// action (greyed with its reason, 13 S121). For an item of Mine or Imported the description is
// edited in place under What it does, as the Device Library does (10 S78). Every word is the
// element's details_json; nothing selected shows nothing.
Item {
    id: _pane
    objectName: "actionLibraryDetails"

    // The window's ActionLibrary element.
    property var lib: null
    // function(actionId, args): the window runs one of its declared actions.
    property var run: null
    // The selected row of the list ({key, origin, ...}) or null.
    property var row: null

    readonly property var details: {
        try {
            return JSON.parse(String(lib ? lib.detailsJson : "{}")) || {}
        } catch (e) {
            return {}
        }
    }
    readonly property string key: String(details.key || "")
    readonly property bool editable: !!row && (row.origin === "mine" || row.origin === "imported")
    readonly property alias renameField: _rename
    readonly property alias descriptionField: _description
    // Edit Description… asked for the field: it shows even while the description is empty.
    property bool describing: false
    onKeyChanged: describing = false

    // Rename… (F2): the Rename box on the name (16 S172).
    function openRename() {
        _rename.name = String(_pane.details.name || "")
        _rename.start()
    }

    // Edit Description…: the cursor in the description, ready to type (16 S172).
    function openDescription() {
        describing = true
        _description.forceActiveFocus()
        _description.cursorPosition = _description.length
    }

    function _sectionText(s) {
        return s.chart ? "" : String(s.text || "")
    }

    ScrollView {
        id: _scroll
        anchors.fill: parent
        visible: _pane.key.length > 0
        contentWidth: availableWidth

        ColumnLayout {
            width: _scroll.availableWidth - Style.dp(18)
            x: Style.dp(10)
            spacing: Style.dp(8)

            Item {
                Layout.fillWidth: true
                implicitHeight: Math.max(_name.implicitHeight, _rename.implicitHeight)
                Label {
                    id: _name
                    objectName: "actionLibraryName"
                    visible: !_rename.open
                    width: parent.width
                    text: String(_pane.details.name || "")
                    elide: Text.ElideRight
                    font.pixelSize: Style.libraryDetailsName
                    font.bold: true
                    color: Style.fg
                }
                RenameField {
                    id: _rename
                    objectName: "actionLibraryRename"
                    width: parent.width
                    maximumLength: 40
                    onRenamed: (newName) => {
                        if (typeof _pane.run === "function")
                            _pane.run("actionLibrary.rename", { row: _pane.key, name: newName })
                    }
                }
            }

            Label {
                objectName: "actionLibraryFacts"
                visible: text.length > 0
                Layout.fillWidth: true
                text: String(_pane.details.facts || "")
                wrapMode: Text.Wrap
                font.pixelSize: Style.libraryDetailsText
                color: Style.fgMuted
            }

            // A Plain action (16 S166): its heading, what it does, what it fits, its points.
            Repeater {
                model: _pane.details.lines || []
                delegate: Label {
                    required property var modelData
                    required property int index
                    objectName: "actionLibraryLine"
                    Layout.fillWidth: true
                    text: String(modelData)
                    wrapMode: Text.Wrap
                    font.pixelSize: Style.libraryDetailsText
                    font.bold: index === 0
                    color: Style.fg
                }
            }
            LibraryFlowChart {
                objectName: "actionLibraryPlainBox"
                visible: !!_pane.details.plainBox
                Layout.fillWidth: true
                plainBox: _pane.details.plainBox || null
            }

            // What it does: the description of an item of Mine or Imported, edited in place.
            Label {
                visible: _pane.editable && _descriptionBox.visible
                text: "What it does"
                font.pixelSize: Style.libraryDetailsHeading
                font.bold: true
                color: Style.fg
            }
            ScrollView {
                id: _descriptionBox
                visible: _pane.editable && (_pane.describing || _description.text.length > 0
                                            || _description.activeFocus)
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                Layout.preferredHeight: Style.dp(70)
                contentWidth: availableWidth
                TextArea {
                    id: _description
                    objectName: "actionLibraryDescription"
                    property string actionId: "actionLibrary.describe"
                    wrapMode: TextEdit.Wrap
                    rightPadding: Style.dp(18)
                    placeholderText: "Add a description"
                    // Which item the text is for, and the text as it was read: a change is kept
                    // for that item even when the selection moves first.
                    property string forKey: ""
                    property string loaded: ""
                    function load() {
                        forKey = _pane.key
                        loaded = _pane.editable ? _pane._whatItDoes() : ""
                        text = loaded
                    }
                    function commit() {
                        if (forKey.length && text !== loaded && typeof _pane.run === "function") {
                            loaded = text
                            _pane.run("actionLibrary.describe", { row: forKey, description: text })
                        }
                    }
                    onEditingFinished: commit()
                    Connections {
                        target: _pane
                        function onDetailsChanged() {
                            if (_pane.key !== _description.forKey) {
                                _description.commit()
                                _description.load()
                            } else if (!_description.activeFocus) {
                                _description.load()
                            }
                        }
                    }
                    Component.onCompleted: load()
                }
            }

            // The sections (16 S162): What it does of Mine and Imported is the field above.
            Repeater {
                model: _pane.details.sections || []
                delegate: ColumnLayout {
                    required property var modelData
                    required property int index
                    objectName: "actionLibrarySection"
                    visible: !(_pane.editable && modelData.title === "What it does")
                    Layout.fillWidth: true
                    // More room above the section that follows the diagram (gripe G5).
                    Layout.topMargin: index > 0 && !!(_pane.details.sections || [])[index - 1].chart
                                      ? Style.libraryDetailsGap : 0
                    spacing: Style.dp(4)
                    Label {
                        objectName: "actionLibrarySectionTitle"
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: String(modelData.title)
                        font.pixelSize: Style.libraryDetailsHeading
                        font.bold: true
                        color: Style.fg
                    }
                    Label {
                        objectName: "actionLibrarySectionText"
                        visible: !modelData.chart
                        Layout.fillWidth: true
                        text: _pane._sectionText(modelData)
                        wrapMode: Text.Wrap
                        font.pixelSize: Style.libraryDetailsText
                        color: Style.fg
                    }
                    LibraryFlowChart {
                        objectName: "actionLibraryFlowChart"
                        visible: !!modelData.chart
                        Layout.fillWidth: true
                        // The diagram fills the details' width in its own shape (gripe G5).
                        fillWidth: true
                        textPx: Style.libraryDetailsText
                        chart: modelData.chart ? (_pane.details.chart || null) : null
                    }
                }
            }

            // The buttons (16 S164): greyed with their reason.
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(8)
                Repeater {
                    model: _pane.details.buttons || []
                    delegate: Item {
                        id: _cell
                        required property var modelData
                        width: _button.width
                        height: _button.implicitHeight
                        Button {
                            id: _button
                            width: Math.min(implicitWidth, _pane.width - Style.dp(24))
                            objectName: "actionLibraryButton:" + _cell.modelData.actionId
                            actionId: String(_cell.modelData.actionId)
                            text: String(_cell.modelData.text)
                            enabled: _cell.modelData.enabled !== false
                            onClicked: {
                                if (typeof _pane.run === "function")
                                    _pane.run(actionId, { row: _pane.key })
                            }
                        }
                        HoverHandler { id: _hover }
                        ToolTip.visible: _hover.hovered && !_button.enabled
                                         && String(_cell.modelData.reason || "").length > 0
                        ToolTip.text: String(_cell.modelData.reason || "")
                    }
                }
            }

            // The last refusal (13 S121), in the rules' words.
            Label {
                objectName: "actionLibraryRefusal"
                visible: text.length > 0
                Layout.fillWidth: true
                text: _pane.lib ? String(_pane.lib.refusal || "") : ""
                wrapMode: Text.Wrap
                font.pixelSize: Style.libraryDetailsText
                color: Style.danger
            }
        }
    }

    // The description as the details give it: the text of What it does.
    function _whatItDoes() {
        var list = _pane.details.sections || []
        for (var i = 0; i < list.length; i++) {
            if (list[i].title === "What it does")
                return String(list[i].text || "")
        }
        return ""
    }
}
