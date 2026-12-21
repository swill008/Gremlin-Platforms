// Hardware (15 S23', gripe list 2 items 5 and 12): one line per device the keybinds use, with how
// many commands use it and a drop-down of the user's own devices. The drop-down starts at the
// device's default: your own keybinds default to the device itself; imported keybinds to your
// matching device, else Nothing. Pick another and every command that uses the device moves to it,
// button for button; Nothing leaves those commands empty. A keyboard, a mouse or a vJoy device
// needs no change, so its line shows a note instead of a drop-down.
//
//   HardwareSection { devices: [...]; myDevices: [...]; own: false; picks: ({})
//                     onSwapChosen: (key, swap) => ...; onResetToDefault: ...; onApply: ... }
//
// devices   [{key, name, commands, kind, perArea, target, default, isDefault}]
//           (plugin `hardware`: `target` is the current choice, `default` what Reset gives)
// myDevices [{guid, name, vid, pid, plugged}]                                   (bridge `devices`)
// own       true for your own keybinds: shows Reset to Default and Apply (nothing is written until
//           Apply); false for imported keybinds: each choice is kept at once for Make Active.
// picks     {key: swap} the unsaved choices of own keybinds (owned by the window, passed in).
// swapChosen(key, swap): swap is {guid, name} for one of mine or {empty: true} for nothing.
// resetToDefault(): the window clears its picks. apply(): the window plans and writes.
//
// The vJoy order (15 S19, folded in 2026-12-20): each "vJoy (Elite's vJoy N)" line also says
// "is vJoy device M", with its Confirmed mark, Check and the help mark; the notes of a Check sit
// under the lines. The window passes:
//   vjoyOrder    [{eliteIndex, vjoy, confirmed}] (the plugin's vjoy_order devices)
//   orderCheck   {index, text, picks} or null: the Check reply being shown (index = place in vjoyOrder)
//   orderWarnings [string]: "Elite's vJoy 1 was matched to ..." lines
//   checkEnabled false while the profile runs
// checkRequested(index, eliteIndex): the window runs its Check (act "order.check" with the row).
// useVjoyChosen(vjoy): the window runs act "order.useVjoy".

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    id: _root
    objectName: "eliteHardware"

    property var devices: []
    property var myDevices: []
    property bool own: false
    property var picks: ({})
    // What plugin.vjoyFeeds gave (15 S47), or null; the vJoy choices then say which sticks feed
    // them (S49). Without it they show only the number.
    property var feeds: null
    readonly property bool feedsKnown: !!feeds
    // The line Show in Hardware points at (-1: none), and where a line sits in this section.
    property int highlightRow: -1
    property var vjoyOrder: []
    property var orderCheck: null
    property var orderWarnings: []
    property bool checkEnabled: true
    signal checkRequested(int index, int eliteIndex)
    signal useVjoyChosen(int vjoy)

    // The place in vjoyOrder of a line named "vJoy (Elite's vJoy N)", else -1.
    function orderIndexOf(line) {
        if (!line || line.kind !== "vjoy")
            return -1
        var m = /Elite's vJoy (\d+)/.exec(line.name || "")
        if (!m)
            return -1
        var order = vjoyOrder || []
        for (var i = 0; i < order.length; i++)
            if (order[i].eliteIndex + 1 === parseInt(m[1]))
                return i
        return -1
    }
    function rowY(index) {
        var it = _rows.itemAt(index)
        return it ? it.mapToItem(_root, 0, 0).y : 0
    }
    signal swapChosen(string key, var swap)
    signal resetToDefault()
    signal apply()

    visible: !!devices && devices.length > 0
    spacing: Style.dp(8)

    function _noSwap(kind) {
        return kind === "keyboard" || kind === "mouse" || kind === "vjoy"
    }

    function _note(kind) {
        return kind === "keyboard" ? qsTr("A keyboard needs no change.")
            : kind === "mouse" ? qsTr("A mouse needs no change.")
            : qsTr("vJoy stays vJoy.")
    }

    function _sameSwapByGuidOrName(a, b) {
        if (!a || !b)
            return !a && !b
        if (a.empty || b.empty)
            return !!a.empty && !!b.empty
        return a.guid && b.guid ? a.guid === b.guid : a.name === b.name
    }

    // vJoy numbers: a vJoy device's own id, else its place among the vJoy devices (1, 2, 3...).
    function _vjoyNumber(dev, ordinal) {
        return dev.vjoyId > 0 ? dev.vjoyId : ordinal
    }

    // {vJoy number: [stick names]} from feeds.outputs (each output: vjoy, feeds[{deviceName}]).
    function _feedsByNumber() {
        var out = ({})
        var outputs = (feeds && feeds.outputs) ? Array.prototype.slice.call(feeds.outputs) : []
        for (var i = 0; i < outputs.length; i++) {
            var list = out[outputs[i].vjoy] || (out[outputs[i].vjoy] = [])
            var fs = Array.prototype.slice.call(outputs[i].feeds || [])
            for (var j = 0; j < fs.length; j++)
                if (list.indexOf(fs[j].deviceName) < 0) list.push(fs[j].deviceName)
        }
        return out
    }

    // How a vJoy choice reads (S49): "vJoy 1 \u2190 your A, B", "vJoy 3 (nothing feeds it in your
    // profile)", or just "vJoy 1" when the feeds aren't known.
    function vjoyText(number, feeds) {
        var head = qsTr("vJoy %1").arg(number)
        if (!feedsKnown)
            return head
        if (!feeds || feeds.length === 0)
            return head + " " + qsTr("(nothing feeds it in your profile)")
        return head + " \u2190 " + qsTr("your %1").arg(feeds.join(", "))
    }

    // The drop-down's choices for one line: Nothing, my devices, and the line's own default when
    // it isn't among them (a stick that isn't plugged in is still shown, as not plugged in).
    function choicesFor(line) {
        var out = [{ text: qsTr("Nothing: leave these empty"), swap: { empty: true } }]
        var mine = myDevices || []
        var byNumber = _feedsByNumber()
        var ordinal = 0
        for (var i = 0; i < mine.length; i++) {
            var label = mine[i].name
            if (mine[i].isVjoy) {
                ordinal += 1
                var n = _vjoyNumber(mine[i], ordinal)
                label = vjoyText(n, byNumber[n])
            }
            out.push({ text: label + (mine[i].plugged === false ? qsTr(" (not plugged in)") : ""),
                       swap: { guid: mine[i].guid, name: mine[i].name } })
        }
        var d = line.default
        if (d && !d.empty) {
            var found = false
            for (var k = 0; k < out.length; k++) {
                if (_sameSwapByGuidOrName(out[k].swap, d)) {
                    found = true
                    break
                }
            }
            if (!found)
                out.push({ text: (d.name || line.name) + qsTr(" (not plugged in)"), swap: d })
        }
        return out
    }

    // What the line shows now: an unsaved pick, else the plugin's target, else the default (own);
    // the kept choice (imported).
    function currentSwap(line) {
        var picked = picks ? picks[line.key] : undefined
        if (picked !== undefined)
            return picked
        if (own)
            return line.target || line.default || null
        return line.target || line.default || null
    }

    function _indexOf(line) {
        var cur = currentSwap(line)
        if (!cur)
            return -1
        var c = choicesFor(line)
        for (var i = 0; i < c.length; i++) {
            if (_sameSwapByGuidOrName(c[i].swap, cur))
                return i
        }
        return -1
    }

    // Own keybinds: something to apply (a pick that differs from what is there now).
    readonly property bool dirty: {
        if (!own || !picks || !devices)
            return false
        for (var i = 0; i < devices.length; i++) {
            var l = devices[i]
            var p = picks[l.key]
            if (p !== undefined && !_sameSwapByGuidOrName(p, l.target || l.default))
                return true
        }
        return false
    }

    // Something differs from the defaults: an unsaved pick or a device already moved.
    readonly property bool offDefault: {
        if (!own)
            return false
        if (dirty)
            return true
        for (var i = 0; i < (devices || []).length; i++) {
            if (devices[i].isDefault === false)
                return true
        }
        return false
    }

    SectionHeading {
        Layout.fillWidth: true
        text: qsTr("Hardware")
        help: qsTr("The devices these keybinds use. Each line's drop-down starts with the device itself (or your matching device for imported keybinds). Pick another and every command that uses it moves to it, button for button. Choose Nothing to leave those commands empty.")
    }

    Repeater {
        id: _rows
        model: _root.devices
        // An Item, not a layout: the highlight is anchored behind the line, which a layout
        // would refuse (it manages its children's place).
        delegate: Item {
            id: _line
            required property var modelData
            required property int index
            objectName: "eliteHardwareRow_" + index
            readonly property int orderIdx: _root.orderIndexOf(modelData)
            Layout.fillWidth: true
            implicitHeight: _flow.height
            Rectangle {
                anchors.fill: parent
                anchors.margins: -Style.dp(4)
                z: -1
                visible: _root.highlightRow === _line.index
                color: Style.bgSelected
            }
            // One line: name, count, arrow, note or drop-down, then the vJoy order controls. A
            // window too narrow for all of it wraps the order controls to a second line.
            Flow {
                id: _flow
                anchors.left: parent.left
                anchors.right: parent.right
                height: childrenRect.height
                spacing: Style.dp(12)

                Label {
                    width: Style.dp(260)
                    text: _line.modelData.name
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.bold: true
                    color: Style.fgStrong
                    height: _box.implicitHeight
                    verticalAlignment: Text.AlignVCenter
                }
                Label {
                    width: Style.dp(110)
                    text: _line.modelData.commands === 1 ? qsTr("1 command")
                        : qsTr("%1 commands").arg(_line.modelData.commands)
                    color: Style.fgMuted
                    height: _box.implicitHeight
                    verticalAlignment: Text.AlignVCenter
                }
                Label {
                    text: "\u2192"
                    color: Style.fgMuted
                    height: _box.implicitHeight
                    verticalAlignment: Text.AlignVCenter
                }
                Label {
                    visible: _root._noSwap(_line.modelData.kind)
                    width: visible ? Style.dp(290) : 0
                    text: _root._note(_line.modelData.kind)
                    color: Style.fgMuted
                    elide: Text.ElideRight
                    height: _box.implicitHeight
                    verticalAlignment: Text.AlignVCenter
                }
                ComboBox {
                    id: _box
                    objectName: "eliteHardwareSwap_" + _line.index
                    visible: !_root._noSwap(_line.modelData.kind)
                    width: visible ? Style.dp(300) : 0
                    readonly property var _choices: _root.choicesFor(_line.modelData)
                    model: _choices.map(c => c.text)
                    currentIndex: _root._indexOf(_line.modelData)
                    displayText: currentIndex < 0 ? qsTr("Choose one of yours") : currentText
                    onActivated: (i) => _root.swapChosen(_line.modelData.key, _choices[i].swap)
                }
                RowLayout {
                    visible: _line.orderIdx >= 0
                    spacing: Style.dp(12)
                    Label {
                        color: Style.fg
                        text: _line.orderIdx < 0 ? ""
                            : qsTr("is vJoy device %1").arg(_root.vjoyOrder[_line.orderIdx].vjoy)
                    }
                    StatePill {
                        text: _line.orderIdx >= 0 && _root.vjoyOrder[_line.orderIdx].confirmed
                            ? qsTr("Confirmed") : qsTr("Not confirmed")
                        tone: _line.orderIdx >= 0 && _root.vjoyOrder[_line.orderIdx].confirmed ? "ok" : "warn"
                    }
                    Button {
                        objectName: "eliteCheck_" + _line.orderIdx
                        actionId: "plugin.eliteDangerous.order.check"
                        text: qsTr("Check")
                        enabled: _root.checkEnabled
                        onClicked: _root.checkRequested(_line.orderIdx,
                            _root.vjoyOrder[_line.orderIdx].eliteIndex)
                    }
                    HelpMark {
                        noAction: "Only shows its help text; nothing to run"
                        text: qsTr("Move a control that sends to this vJoy device. Gremlin checks it matches the order Elite expects.")
                    }
                }
            }
        }
    }

    LibraryWarnings {
        objectName: "eliteVjoyWarnings"
        Layout.fillWidth: true
        title: qsTr("Check your vJoy devices")
        lines: _root.orderWarnings || []
    }

    // The notes of a Check, under the lines (yellow), with the choices when it sends elsewhere.
    RowLayout {
        visible: !!_root.orderCheck
        Layout.fillWidth: true
        spacing: Style.dp(10)
        Label {
            objectName: "eliteCheckResult"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Style.warn
            text: _root.orderCheck ? _root.orderCheck.text : ""
        }
        Repeater {
            model: _root.orderCheck ? _root.orderCheck.picks : []
            delegate: Button {
                required property var modelData
                objectName: "eliteUseVjoy_" + modelData
                actionId: "plugin.eliteDangerous.order.useVjoy"
                text: qsTr("Use vJoy device %1").arg(modelData)
                onClicked: _root.useVjoyChosen(modelData)
            }
        }
    }

    RowLayout {
        visible: _root.own
        Layout.fillWidth: true
        spacing: Style.dp(10)
        Item { Layout.fillWidth: true }
        Button {
            objectName: "eliteHardwareReset"
            actionId: "plugin.eliteDangerous.hardware.reset"
            text: qsTr("Reset to Default")
            enabled: _root.offDefault
            onClicked: _root.resetToDefault()
        }
        Button {
            objectName: "eliteHardwareApply"
            actionId: "plugin.eliteDangerous.hardware.apply"
            text: qsTr("Apply")
            highlighted: true
            enabled: _root.dirty
            onClicked: _root.apply()
        }
    }
}
