// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The View dropdown at the top of the Binding Flow Editor's Setup panel (16 S62; the user,
// 2026-12-25, 89 a-99 a, picture V1): the label View and a box showing the view shown; open, it
// lists the Overview first, a divider, then the views opened, in the order opened, each with
// a × (the Overview has none: it can't be closed). A row switches to its view (`view.switch`),
// a × closes it (`view.close`); both are the window's declared actions, so a click and the
// control API take one path (R2). The list is the editor's `viewsJson`:
// {current, serial, views: [{id, kind, name, closable}]}. Part of FlowSetupPanel.qml.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

RowLayout {
    id: _picker
    objectName: "flowViews"

    // The window (WindowBindingFlowEditor.qml): its `editor` and `act`.
    property var win: null

    readonly property var data_: {
        try {
            return JSON.parse(String(_picker.win.editor.viewsJson || "{}")) || {}
        } catch (e) {
            return {}
        }
    }
    readonly property var views: data_.views || []
    // The editor's viewsJson as this item's text: what window.read gives for the view list (the
    // current view, its zoom and pan, the open views and the serial; 13 S42, 16 S391).
    readonly property string text: _picker.win ? String(_picker.win.editor.viewsJson || "") : ""
    // The names the dropdown holds, in its order (what a reader of the window sees).
    readonly property var names: views.map(function(v) { return String(v.name) })
    readonly property string current: String(data_.current || "overview")
    readonly property string currentName: {
        for (var i = 0; i < views.length; i++) {
            if (views[i].id === current)
                return String(views[i].name)
        }
        return "Overview"
    }

    // The list's popup, for what reads or drives the window.
    readonly property alias popup: _pop
    function open() { _pop.open() }
    function close() { _pop.close() }
    function _switch(id) {
        _pop.close()
        if (id !== current)
            win.act("view.switch", { view: id })
    }
    function _closeView(id) {
        _pop.close()
        win.act("view.close", { view: id })
    }

    spacing: Style.dp(6)

    Label {
        text: "View"
        font.pixelSize: Style.dp(12)
        color: Style.fgSoft
    }

    Rectangle {
        id: _box
        objectName: "flowViewBox"
        property string actionId: "flowEditor.view.switch"
        Layout.fillWidth: true
        implicitHeight: Style.dp(28)
        color: _boxArea.containsMouse ? Style.bgHover : Style.bgWell
        border.width: Style.dp(1)
        border.color: _pop.opened ? Style.lineStrong : Style.line
        radius: Style.dp(3)

        Label {
            objectName: "flowViewCurrent"
            anchors.left: parent.left
            anchors.leftMargin: Style.dp(8)
            anchors.verticalCenter: parent.verticalCenter
            // Up to the chevron, 4 apart: a long name is cut there.
            width: Math.min(implicitWidth, _chevron.x - Style.dp(12))
            text: _picker.currentName
            elide: Text.ElideRight
            font.pixelSize: Style.dp(12)
            color: Style.fg
        }
        Label {
            id: _chevron
            anchors.right: parent.right
            anchors.rightMargin: Style.dp(8)
            anchors.verticalCenter: parent.verticalCenter
            font.family: Style.iconFont
            font.pixelSize: Style.dp(11)
            color: Style.fgMuted
            text: "\uF282"
        }
        MouseArea {
            id: _boxArea
            property string noAction: "Only opens the list of views; each row of it has its own action."
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: _pop.opened ? _pop.close() : _pop.open()
        }

        Popup {
            id: _pop
            objectName: "flowViewPopup"
            y: _box.height + Style.dp(2)
            width: _box.width
            padding: Style.dp(2)
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            background: Rectangle {
                color: Style.bgRaised
                border.color: Style.lineStrong
                radius: Style.dp(4)
            }
            contentItem: Column {
                spacing: 0
                Repeater {
                    model: _picker.views
                    Column {
                        id: _entry
                        required property var modelData
                        required property int index
                        width: _pop.availableWidth
                        // A divider between the Overview and the views opened.
                        Rectangle {
                            visible: _entry.index === 1
                            width: parent.width
                            height: visible ? Style.dp(1) : 0
                            color: Style.line
                        }
                        Rectangle {
                            id: _item
                            objectName: "flowViewRow:" + _entry.modelData.id
                            readonly property bool shown: _entry.modelData.id === _picker.current
                            width: parent.width
                            height: Style.dp(26)
                            color: _itemArea.containsMouse ? Style.bgHover : Style.clear
                            radius: Style.dp(3)
                            Label {
                                anchors.left: parent.left
                                anchors.leftMargin: Style.dp(6)
                                anchors.verticalCenter: parent.verticalCenter
                                text: _item.shown ? "\u2713" : ""
                                font.pixelSize: Style.dp(12)
                                color: Style.fg
                            }
                            Label {
                                objectName: "flowViewName"
                                anchors.left: parent.left
                                anchors.leftMargin: Style.dp(26)
                                anchors.verticalCenter: parent.verticalCenter
                                // Up to the x (or the row's end), 4 apart: a long name is cut there.
                                width: Math.min(implicitWidth,
                                                (_x.visible ? _x.x : parent.width) - Style.dp(30))
                                text: String(_entry.modelData.name)
                                elide: Text.ElideRight
                                font.pixelSize: Style.dp(12)
                                color: Style.fg
                            }
                            MouseArea {
                                id: _itemArea
                                property string actionId: "flowEditor.view.switch"
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: _picker._switch(String(_entry.modelData.id))
                            }
                            // × on a view that can be closed (the Overview has none).
                            Label {
                                id: _x
                                objectName: "flowViewClose:" + _entry.modelData.id
                                visible: !!_entry.modelData.closable
                                anchors.right: parent.right
                                anchors.rightMargin: Style.dp(8)
                                anchors.verticalCenter: parent.verticalCenter
                                text: "\u00D7"
                                font.pixelSize: Style.dp(14)
                                color: _xArea.containsMouse ? Style.fg : Style.fgMuted
                                MouseArea {
                                    id: _xArea
                                    property string actionId: "flowEditor.view.close"
                                    anchors.fill: parent
                                    anchors.margins: -Style.dp(5)
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _picker._closeView(String(_entry.modelData.id))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
