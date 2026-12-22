// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI
import Gremlin.Menus

// The Device Library's left pane: the filter chips, the search box and the list of devices
// and configurations (S3-S10, S43, S46, S50, S74). Its width, and its place beside the
// larger map, are set by the window (SplitView.* on its instance).
Pane {
    required property var _lib
    readonly property alias list: _list
    readonly property alias search: _search
    id: _listPane
    objectName: "libraryListPane"
    padding: Style.dp(12)
    background: Rectangle { color: Style.bgPage }

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(8)

        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(6)
            Repeater {
                model: [["connected", "Connected"], ["not_connected", "Not connected"],
                        ["deleted", "Deleted"]]
                delegate: Rectangle {
                    id: _chip
                    required property var modelData
                    objectName: "libraryFilter_" + modelData[0]
                    readonly property bool on: _lib.lib ? _lib.lib.filters[modelData[0]] === true : true
                    implicitWidth: _chipText.implicitWidth + Style.dp(18)
                    implicitHeight: Style.dp(24)
                    width: implicitWidth
                    height: implicitHeight
                    radius: height / 2
                    color: on ? Style.alpha(Style.accent, 0.12) : Style.clear
                    border.color: on ? Style.accent : Style.line
                    function toggle() { _lib.lib.setFilter(modelData[0], !on) }
                    Label {
                        id: _chipText
                        anchors.centerIn: parent
                        text: (_chip.on ? "✓ " : "") + _chip.modelData[1]
                        font.pixelSize: Style.dp(12)
                        color: _chip.on ? Style.fgStrong : Style.fgMuted
                    }
                    MouseArea {
                        property string actionId: "library.filter." + (_chip.modelData[0] === "not_connected" ? "notConnected" : _chip.modelData[0])
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: _lib.act(actionId)
                    }
                }
            }
        }

        // S5, 01 S141: the shared search box (Ctrl+F, ×, Esc).
        SearchBox {
            id: _search
            objectName: "librarySearch"
            Layout.fillWidth: true
            tagWindow: "library"
            placeholder: "Search names, descriptions, profiles, modes, vJoy…  (Ctrl+F)"
            count: _list.count
            onQueryChanged: if (_lib.lib) _lib.lib.setSearch(query)
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: Style.bgCard
            border.color: Style.line
            radius: Style.dp(4)
            clip: true

            EmptyState {
                objectName: "libraryEmpty"
                anchors.fill: parent
                anchors.margins: Style.dp(12)
                visible: _list.count === 0
                text: _search.query.length ? "Nothing matches the search." : "No devices to show."
            }

            ListView {
                id: _list
                objectName: "libraryList"
                anchors.fill: parent
                anchors.margins: 1
                model: _lib.lib ? _lib.lib.rows : []
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}

                // S6: the internal inputs' heading (D-10-INTERNAL-NAME), under a thin
                // divider after the last device; not clickable.
                section.property: "section"
                section.delegate: Item {
                    required property string section
                    width: ListView.view.width
                    height: section === "builtin" ? Style.dp(30) : 0
                    visible: section === "builtin"
                    Rectangle {
                        objectName: "libraryBuiltInDivider"
                        width: parent.width
                        height: 1
                        color: Style.line
                    }
                    Label {
                        objectName: "libraryBuiltInHeading"
                        anchors.left: parent.left
                        anchors.leftMargin: Style.dp(10)
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: Style.dp(5)
                        text: "INTERNAL INPUTS"
                        font.pixelSize: Style.dp(11)
                        font.letterSpacing: Style.dp(1)
                        color: Style.fgMuted
                    }
                }

                delegate: Rectangle {
                    id: _row
                    required property var modelData
                    required property int index
                    readonly property bool isDev: modelData.kind === "device"
                    // 01 S216: a device row's pieces belong to its device (the Trace tab's
                    // Memory › Windows lines group them by it).
                    readonly property string gremlinDevice: isDev ? (modelData.title || modelData.label || modelData.name || "") : ""
                    // "Autosaved Configurations (N)" (S74): a click opens or closes it.
                    readonly property bool isFold: modelData.kind === "fold"
                    readonly property bool isAutosave: modelData.autosave === true
                    // Selected (one of several too, S50), hovered,
                    // pressed, being changed (S43).
                    readonly property bool isSel: _lib.picked.indexOf(modelData.key) >= 0
                    readonly property bool isBusy: _lib.lib !== null
                        && _lib.lib.busyKeys.indexOf(modelData.key) >= 0
                    objectName: isFold ? "libraryFold_" + modelData.device : "libraryRow_" + modelData.key
                    width: ListView.view.width
                    height: isDev ? Style.dp(58) : Style.dp(44)
                    color: isSel ? Style.bgSelected
                        : _rowMouse.pressed ? Style.alpha(Style.accent, 0.22)
                        : _rowMouse.containsMouse ? Style.bgHover
                        : (isDev ? Style.bgCard : Style.bgWell)

                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Style.line }
                    Rectangle { visible: _row.isSel; width: Style.dp(3); height: parent.height; color: Style.accent }

                    MouseArea {
                        id: _rowMouse
                        // A plain click is library.select (library.toggle on a fold line); Ctrl and Shift
                        // clicks (several rows, S50) stay here, they have no action.
                        property string actionId: _row.isFold ? "library.toggle" : "library.select"
                        anchors.fill: parent
                        hoverEnabled: true
                        // S50: Ctrl-click adds or takes away, Shift-click a range.
                        onClicked: (mouse) => {
                            var key = _row.modelData.key
                            if (_row.isFold) {
                                _lib.act("library.toggle", { row: String(key) })
                                return
                            }
                            var how = (mouse.modifiers & Qt.ControlModifier) ? "toggle"
                                : (mouse.modifiers & Qt.ShiftModifier) ? "range" : ""
                            if (how === "")
                                _lib.act("library.select", { row: String(key) })
                            else
                                _lib.leaveThen(function() { _lib.lib.pick(key, how) })
                        }
                        // S40: a configuration opens Copy; a device opens or closes.
                        onDoubleClicked: {
                            if (_row.isDev || _row.isFold) {
                                _lib.lib.toggleOpen(_row.modelData.key)
                            } else if (!_lib.pageOpen && !_lib.busy) {
                                _lib.lib.select(_row.modelData.key)
                                // An autosaved one is kept or made active, not copied.
                                if (!_lib.builtIn && !_lib.isAutosave)
                                    _lib.openCopy()
                            }
                        }
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Style.dp(_row.isDev ? 8 : _row.isAutosave ? 62 : 38)
                        anchors.rightMargin: Style.dp(12)
                        spacing: Style.dp(8)

                        // The caret (S10).
                        Text {
                            visible: _row.isDev
                            objectName: "libraryCaret_" + _row.modelData.key
                            Layout.preferredWidth: Style.dp(18)
                            text: _row.modelData.hasChildren ? (_row.modelData.open ? "" : "") : ""
                            font.family: Style.iconFont
                            font.pixelSize: Style.dp(13)
                            color: Style.fgSoft
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -Style.dp(6)
                                property string actionId: "library.toggle"
                                enabled: _row.modelData.hasChildren === true
                                onClicked: _lib.act(actionId, { row: String(_row.modelData.key) })
                            }
                        }
                        // A device's small picture, its icon when it has none (S6).
                        DeviceThumb {
                            // In a very narrow list the name needs its room.
                            visible: _row.isDev && _row.width >= Style.dp(230)
                            objectName: "libraryThumb_" + _row.modelData.key
                            source: _row.isDev ? (_row.modelData.photo || "") : ""
                            glyph: _lib._glyphOf(_row.modelData)
                        }
                        // The fold's caret; a clock for an autosaved configuration.
                        Text {
                            visible: _row.isFold || _row.isAutosave
                            Layout.preferredWidth: Style.dp(16)
                            horizontalAlignment: Text.AlignHCenter
                            text: _row.isAutosave ? "\uF293" : _row.modelData.open ? "\uF282" : "\uF285"
                            font.family: Style.iconFont
                            font.pixelSize: Style.dp(13)
                            color: _row.isAutosave ? Style.fgMuted : Style.fgSoft
                        }
                        // A configuration's round mark, filled green on the active one (S74).
                        Rectangle {
                            id: _mark
                            readonly property bool on: _row.modelData.active === true
                            visible: !_row.isDev && !_row.isFold && !_row.isAutosave
                            Layout.leftMargin: Style.dp(2)
                            Layout.rightMargin: Style.dp(2)
                            implicitWidth: Style.dp(12)
                            implicitHeight: Style.dp(12)
                            radius: width / 2
                            color: Style.clear
                            border.width: Math.max(1, Style.dp(1))
                            border.color: on ? Style.okText : Style.fgMuted
                            Rectangle {
                                visible: _mark.on
                                anchors.fill: parent
                                anchors.margins: Style.dp(3)
                                radius: width / 2
                                color: Style.okText
                            }
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0
                            Label {
                                objectName: "libraryRowName_" + _row.modelData.key
                                Layout.fillWidth: true
                                text: _row.modelData.title || _row.modelData.label || _row.modelData.name || ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.bold: _row.isDev
                                // One with no name shows its date, in grey.
                                color: _row.isFold || _row.modelData.unnamed === true ? Style.fgMuted : Style.fgStrong
                            }
                            Label {
                                Layout.fillWidth: true
                                text: (_row.isDev ? _row.modelData.description : _row.modelData.sub) || ""
                                textFormat: Text.PlainText
                                visible: text.length > 0
                                elide: Text.ElideRight
                                font.pixelSize: Style.dp(12)
                                color: Style.fgMuted
                            }
                            // S6: a device's configurations, under its name and description.
                            Label {
                                objectName: "libraryRowCount_" + _row.modelData.key
                                visible: _row.isDev
                                Layout.fillWidth: true
                                text: _row.isDev ? (_row.modelData.countText || "") : ""
                                elide: Text.ElideRight
                                font.pixelSize: Style.dp(11)
                                color: Style.fgMuted
                            }
                        }
                        BusyIndicator {
                            objectName: "libraryRowBusy_" + _row.modelData.key
                            visible: _row.isBusy
                            running: visible
                            Layout.preferredWidth: Style.dp(16)
                            Layout.preferredHeight: Style.dp(16)
                        }
                        Label {
                            visible: text.length > 0
                            text: _row.isFold && _row.modelData.date ? "newest " + _row.modelData.date : ""
                            font.pixelSize: Style.dp(12)
                            color: Style.fgMuted
                        }
                        StatePill {
                            // S6: no Connected / Not connected tag on an internal input.
                            visible: text.length > 0
                            text: _row.isDev ? (_row.modelData.builtIn !== true ? (_row.modelData.stateLabel || "") : "")
                                : _row.modelData.active === true ? "Active" : ""
                            tone: !_row.isDev || _row.modelData.state === "connected" ? "ok"
                                : _row.modelData.state === "deleted" ? "muted" : "soft"
                        }
                    }
                }
            }

            // Right-clicks on the list (S43, S46): a row's menu,
            // or the empty space's. Left clicks pass through.
            MouseArea {
                id: _listMenuArea
                objectName: "libraryListMenuArea"
                property string noAction: "Right-click only opens the row menu, whose items have actions."
                anchors.fill: _list
                acceptedButtons: Qt.RightButton
                onClicked: (mouse) => {
                    var row = _list.itemAt(mouse.x + _list.contentX, mouse.y + _list.contentY)
                    // The internal inputs' heading (S6) and the fold line are nothing to pick.
                    _lib.rightClickAt(row && row.modelData && !row.isFold ? String(row.modelData.key) : "",
                                      _listMenuArea, mouse.x, mouse.y)
                }
            }
        }
    }
}
