// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's colour picker (07): hue/value square, hue bar, hex field,
// recent and palette swatches, Pick from Map. Part of DialogDeviceMappingEditor.qml;
// opened there as _colorPop. Names it uses (_editorWin and its members) are the editor's.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

Popup {
    id: _colorPop
    parent: _editorWin.contentItem
    width: Style.dp(248)
    height: Style.dp(400)
    modal: false
    focus: true
    // Above an open menu (the Device Mapping Editor's menu stays open while you pick).
    z: 1
    // Pinned with the pin by the title: a click outside does not close it;
    // Esc closes it (and unpins it).
    property bool pinned: false
    // Dragged by its title: it opens where it was left.
    property bool moved: false
    closePolicy: pinned ? Popup.CloseOnEscape : (Popup.CloseOnEscape | Popup.CloseOnPressOutside)
    padding: Style.dp(10)
    property string field: "color"
    // A colour was applied while open: it goes into the recent colours.
    property bool changed: false
    property real hh: 0
    property real ss: 0
    property real vv: 0.12
    readonly property color live: Qt.hsva(hh, ss, vv, 1)
    background: Rectangle {
        color: Style.bgRaised
        border.color: Style.lineStrong
        radius: Style.dp(8)
        // Clicks, the wheel and the pointer on the picker stay on it:
        // nothing under it (the menu, the map) reacts to them.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            onWheel: (w) => { w.accepted = true }
        }
    }

    // Set while hue, saturation and value are set together (opening the
    // picker, a swatch): nothing is pushed half-way.
    property bool _setting: false

    function _setHsv(c) {
        _setting = true
        hh = c.hsvHue < 0 ? 0 : c.hsvHue
        ss = c.hsvSaturation
        vv = c.hsvValue
        _setting = false
    }

    function openField(field, hex, anchorItem) {
        _colorPop.field = field
        changed = false
        // Shows the field's color; applies nothing (it is already set).
        _setHsv(Qt.color(hex && hex.length ? hex : "#18181B"))
        if (moved || (opened && pinned)) {
            // Stays where it was put.
        } else if (anchorItem && parent) {
            var p = anchorItem.mapToItem(parent, 0, anchorItem.height + 4)
            x = Math.max(8, Math.min(parent.width - width - 8, p.x - width + anchorItem.width))
            y = Math.max(8, Math.min(parent.height - height - 8, p.y))
        } else if (parent) {
            x = Math.max(8, (parent.width - width) * 0.5)
            y = Math.max(8, (parent.height - height) * 0.5)
        }
        open()
    }

    function pushLive() {
        if (!visible || _setting)
            return
        var e = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (e) {
            // From hh, ss, vv themselves: the 'live' binding may not have
            // caught up yet inside these change handlers.
            var hex = _editorWin._toHex(Qt.hsva(hh, ss, vv, 1))
            if (field === "printAreaColor")
                e.printAreaColor = hex
            else
                e.applyFieldLive(field, hex)
            changed = true
        }
    }

    // Sets hue, saturation and value together (each 0 to 1; one left out
    // stays), the same push a drag on the colour square or the hue bar makes.
    function setHsv(a) {
        _setting = true
        if (a.hue !== undefined)
            hh = Math.max(0, Math.min(1, Number(a.hue)))
        if (a.saturation !== undefined)
            ss = Math.max(0, Math.min(1, Number(a.saturation)))
        if (a.value !== undefined)
            vv = Math.max(0, Math.min(1, Number(a.value)))
        _setting = false
        pushLive()
    }

    function takeHex(hex) {
        _setHsv(Qt.color(hex))
        pushLive()
    }

    onClosed: {
        if (changed && field === "printAreaColor")
            _opts.set("print-area-color", _editorWin._toHex(live))
        if (changed)
            _hw.noteColour(_editorWin._toHex(live))
        changed = false
        // Pick from Map closes it for a moment: the pin stays.
        if (!_editorWin.eyedropField.length)
            pinned = false
    }

    onHhChanged: pushLive()
    onSsChanged: pushLive()
    onVvChanged: pushLive()

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(8)
        // Title: drag it to move the picker; the pin keeps it open.
        RowLayout {
            Layout.fillWidth: true
            Label {
                Layout.fillWidth: true
                text: "Pick Color"
                color: Style.fg
                font.bold: true
                MouseArea {
                    property string noAction: "Only moves the picker window; its place is not a setting."
                    anchors.fill: parent
                    cursorShape: Qt.SizeAllCursor
                    property point _start
                    property point _origin
                    onPressed: (m) => {
                        _start = mapToItem(_colorPop.parent, m.x, m.y)
                        _origin = Qt.point(_colorPop.x, _colorPop.y)
                    }
                    onPositionChanged: (m) => {
                        if (!pressed)
                            return
                        var p = mapToItem(_colorPop.parent, m.x, m.y)
                        var pw = _colorPop.parent ? _colorPop.parent.width : 0
                        var ph = _colorPop.parent ? _colorPop.parent.height : 0
                        _colorPop.moved = true
                        _colorPop.x = Math.max(0, Math.min(pw - _colorPop.width, _origin.x + p.x - _start.x))
                        _colorPop.y = Math.max(0, Math.min(ph - _colorPop.height, _origin.y + p.y - _start.y))
                    }
                }
            }
            Label {
                font.family: Style.iconFont
                font.pixelSize: Style.dp(14)
                // pin-fill when pinned, pin-angle when not.
                text: _colorPop.pinned ? "\uF4EC" : "\uF4EB"
                color: _colorPop.pinned ? Style.menuAccent : (_pickPinArea.containsMouse ? Style.menuText : Style.menuTextOff)
                MouseArea {
                    property string actionId: "deviceMap.color.pin"
                    id: _pickPinArea
                    anchors.fill: parent
                    anchors.margins: -Style.dp(4)
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: _editorWin.act("color.pin")
                }
                ToolTip.visible: _pickPinArea.containsMouse
                ToolTip.text: _colorPop.pinned ? "Unpin: a click outside closes the picker" : "Pin: keep the picker open"
            }
        }
        Item {
            id: _sv
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(140)
            Rectangle {
                anchors.fill: parent
                radius: Style.dp(4)
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "#FFFFFF" }
                    GradientStop { position: 1; color: Qt.hsva(_colorPop.hh, 1, 1, 1) }
                }
            }
            Rectangle {
                anchors.fill: parent
                radius: Style.dp(4)
                gradient: Gradient {
                    GradientStop { position: 0; color: "#00000000" }
                    GradientStop { position: 1; color: "#FF000000" }
                }
            }
            Rectangle {
                width: Style.dp(12)
                height: Style.dp(12)
                radius: Style.dp(6)
                color: "transparent"
                border.color: "#FFFFFF"
                border.width: Style.dp(2)
                x: _colorPop.ss * _sv.width - Style.dp(6)
                y: (1 - _colorPop.vv) * _sv.height - Style.dp(6)
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: Style.dp(2)
                    radius: Style.dp(4)
                    color: "transparent"
                    border.color: "#111111"
                    border.width: Style.dp(1)
                }
            }
            MouseArea {
                property string actionId: "deviceMap.color.set"
                anchors.fill: parent
                preventStealing: true
                function take(mx, my) {
                    // Both together, then one push (not one half-way).
                    _colorPop._setting = true
                    _colorPop.ss = Math.max(0, Math.min(1, mx / Math.max(1, _sv.width)))
                    _colorPop.vv = Math.max(0, Math.min(1, 1 - my / Math.max(1, _sv.height)))
                    _colorPop._setting = false
                    _colorPop.pushLive()
                }
                onPressed: (m) => take(m.x, m.y)
                onPositionChanged: (m) => { if (pressed) take(m.x, m.y) }
            }
        }
        Item {
            id: _hue
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(16)
            Rectangle {
                anchors.fill: parent
                radius: Style.dp(4)
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "#FF0000" }
                    GradientStop { position: 0.17; color: "#FFFF00" }
                    GradientStop { position: 0.33; color: "#00FF00" }
                    GradientStop { position: 0.50; color: "#00FFFF" }
                    GradientStop { position: 0.67; color: "#0000FF" }
                    GradientStop { position: 0.83; color: "#FF00FF" }
                    GradientStop { position: 1.0; color: "#FF0000" }
                }
            }
            Rectangle {
                width: Style.dp(6)
                height: parent.height + Style.dp(4)
                y: -Style.dp(2)
                x: _colorPop.hh * _hue.width - Style.dp(3)
                radius: Style.dp(2)
                color: "transparent"
                border.color: "#FFFFFF"
                border.width: Style.dp(2)
            }
            MouseArea {
                property string actionId: "deviceMap.color.set"
                anchors.fill: parent
                preventStealing: true
                function take(mx) {
                    _colorPop.hh = Math.max(0, Math.min(1, mx / Math.max(1, _hue.width)))
                }
                onPressed: (m) => take(m.x)
                onPositionChanged: (m) => { if (pressed) take(m.x) }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            Rectangle {
                width: Style.dp(36)
                height: Style.dp(24)
                radius: Style.dp(4)
                color: _colorPop.live
                border.color: Style.lineStrong
            }
            // The color as #RRGGBB; type one (#RGB, with or without #)
            // and press Enter.
            TextField {
                id: _hexField
                objectName: "editorColorHex"
                Layout.fillWidth: true
                text: _editorWin._toHex(_colorPop.live)
                font.family: Style.monoFont
                font.pixelSize: Style.dp(13)
                selectByMouse: true
                validator: RegularExpressionValidator {
                    regularExpression: /#?[0-9A-Fa-f]{0,6}/
                }
                onAccepted: _hexField.take()
                onEditingFinished: _hexField.take()

                function take() {
                    var t = text.trim()
                    if (t.length && t[0] !== "#")
                        t = "#" + t
                    if (/^#([0-9A-Fa-f]{3}|[0-9A-Fa-f]{6})$/.test(t)) {
                        if (t.length === 4)
                            t = "#" + t[1] + t[1] + t[2] + t[2] + t[3] + t[3]
                        _colorPop.takeHex(t.toUpperCase())
                    }
                    // Shows the picked color again (and follows it).
                    text = Qt.binding(() => _editorWin._toHex(_colorPop.live))
                }
            }
        }
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(4)
            Repeater {
                model: ["#18181B", "#3F3F46", "#E4E4E7", "#14532D", "#22C55E", "#BBF7D0", "#1D4ED8", "#7C2D12", "#831843", "#0F766E", "#FBBF24", "#000000", "#FFFFFF", "#7F1D1D"]
                Rectangle {
                    required property string modelData
                    width: Style.dp(16)
                    height: Style.dp(16)
                    radius: Style.dp(3)
                    color: modelData
                    border.color: Style.lineStrong
                    MouseArea {
                        property string actionId: "deviceMap.color.pick"
                        anchors.fill: parent
                        onClicked: _editorWin.act("color.pick", {hex: modelData})
                    }
                }
            }
        }
        // The colours last applied (any device), newest first.
        Label {
            visible: _hw.recentColours.length > 0
            text: "Recent"
            color: Style.fgMuted
            font.pixelSize: Style.dp(11)
        }
        Flow {
            visible: _hw.recentColours.length > 0
            Layout.fillWidth: true
            spacing: Style.dp(4)
            Repeater {
                model: _hw.recentColours
                Rectangle {
                    required property string modelData
                    width: Style.dp(16)
                    height: Style.dp(16)
                    radius: Style.dp(3)
                    color: modelData
                    border.color: Style.lineStrong
                    MouseArea {
                        property string actionId: "deviceMap.color.pick"
                        anchors.fill: parent
                        onClicked: _editorWin.act("color.pick", {hex: modelData})
                    }
                }
            }
        }
        Button {
            actionId: "deviceMap.color.pickFromMap"
            text: "Pick from Map"
            Layout.fillWidth: true
            onClicked: _editorWin.act("color.pickFromMap")
        }
    }
}
