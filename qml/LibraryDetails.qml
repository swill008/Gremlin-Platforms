// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Library's right-hand pane for what is selected (10 S78-S80): its picture, name,
// description and dates, the tabs (Overview, Bindings, Device Map, Compare) and the buttons.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ColumnLayout {
    id: _pane
    objectName: "libraryDetails"

    required property var lib
    // Shown, with no page over it: only then is anything read.
    property bool active: false
    // One row is selected (several share only the delete button, S50).
    property bool single: true
    property alias buttons: _buttons.items
    // The picture's stand-in, as on the device's row.
    property string glyph: ""
    property alias moreButtons: _buttons.moreItems

    // A button, a card's link ("compare" is the pane's own).
    signal chosen(string id)

    readonly property var details: lib ? lib.details : ({})
    readonly property string key: details.key || ""
    readonly property bool isDevice: details.kind === "device"
    readonly property bool isSetup: details.kind === "setup"
    readonly property bool narrow: width < Style.dp(600)
    readonly property bool renaming: _nameField.open
    // The map has the whole window (Open Larger).
    readonly property bool large: wantsLarge && tab === "map" && single
    property bool wantsLarge: false
    // A low window gives the other tabs the room: only the name stays above them.
    readonly property bool brief: single && tab !== "overview" && height < Style.dp(narrow ? 640 : 520)

    // | Tabs

    property string tab: "overview"
    // Compare: on a configuration; on the active one only while it has edits (S78).
    readonly property bool canCompare: isSetup && (details.active !== true || details.edited === true)
    onCanCompareChanged: if (!canCompare && tab === "compare") tab = "overview"

    // | What it holds: read again when another item is shown or the Library's data was

    property var contents: null
    property int _ticket: 0
    readonly property int revision: lib ? (lib.revision || 0) : 0
    // The item and the revision asked for last.
    property string _read: ""

    onActiveChanged: Qt.callLater(_reload)
    onSingleChanged: Qt.callLater(_reload)
    onRevisionChanged: Qt.callLater(_reload)
    onKeyChanged: {
        wantsLarge = false
        // Another item's contents never show under this one's name.
        _ticket = 0
        contents = null
        Qt.callLater(_reload)
    }
    Component.onCompleted: Qt.callLater(_reload)

    function _reload() {
        var wanted = key + "\n" + revision
        if (!active || !single || !lib || !key.length || _read === wanted)
            return
        _read = wanted
        _ticket = lib.contents(key)
        _compare.reload()
    }
    Connections {
        target: _pane.lib
        function onResult(res) {
            if (res.op !== "contents" || res.ticket !== _pane._ticket)
                return
            // Read again with nothing new: the tabs stay as they are.
            var got = JSON.parse(JSON.stringify(res))
            delete got.ticket
            // Nothing set up on the device isn't a fault: said plainly, not in red.
            if (!got.ok && _pane.isDevice && _pane.details.hasCurrent !== true)
                got = { ok: true, nothing: _pane.details.emptyText || "Nothing is set up on it yet." }
            if (JSON.stringify(got) !== JSON.stringify(_pane.contents))
                _pane.contents = got
        }
    }

    // | Rename and the description, both in place

    property string _renameKey: ""
    function startRename() {
        _renameKey = key
        _nameField.name = details.name || ""
        _nameField.start()
    }
    function editDescription() {
        if (brief)
            tab = "overview"
        _description.forceActiveFocus()
        _description.cursorPosition = _description.text.length
    }

    spacing: Style.dp(10)

    Label {
        objectName: "libraryCrumb"
        visible: !_pane.large
        Layout.fillWidth: true
        text: _pane.details.crumb || ""
        textFormat: Text.PlainText
        elide: Text.ElideMiddle
        font.pixelSize: Style.dp(12)
        color: Style.fgMuted
    }

    // | The head

    RowLayout {
        visible: !_pane.large
        Layout.fillWidth: true
        spacing: Style.dp(16)

        Rectangle {
            visible: !_pane.brief && _pane.width >= Style.dp(330)
            Layout.preferredWidth: _pane.narrow ? Style.dp(96) : Style.dp(156)
            Layout.preferredHeight: Layout.preferredWidth
            Layout.alignment: Qt.AlignTop
            color: Style.bgWell
            border.color: Style.line
            Image {
                id: _picture
                objectName: "libraryPhoto"
                anchors.fill: parent
                anchors.margins: 1
                source: _pane.details.photo || ""
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                sourceSize.width: Style.dp(312)
                sourceSize.height: Style.dp(312)
            }
            Text {
                objectName: "libraryPhotoPlaceholder"
                anchors.centerIn: parent
                visible: _picture.status !== Image.Ready && _picture.status !== Image.Loading
                text: _pane.glyph
                font.family: Style.iconFont
                font.pixelSize: Style.dp(34)
                color: Style.fgMuted
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: Style.dp(6)

            RowLayout {
                Layout.fillWidth: true
                spacing: Style.dp(8)
                Label {
                    id: _name
                    objectName: "libraryName"
                    visible: !_pane.renaming
                    Layout.fillWidth: true
                    text: (_pane.isSetup ? _pane.details.title : _pane.details.name) || ""
                    textFormat: Text.PlainText
                    font.pixelSize: Style.dp(19)
                    font.bold: true
                    color: Style.fgStrong
                    elide: Text.ElideRight
                    HoverHandler { id: _nameHover }
                    ToolTip.visible: _nameHover.hovered && _name.truncated
                    ToolTip.text: _name.text
                }
                RenameField {
                    id: _nameField
                    objectName: "libraryNameField"
                    Layout.fillWidth: true
                    font.pixelSize: Style.dp(18)
                    // A configuration's name has up to 40 characters (S73).
                    maximumLength: _pane.isSetup ? 40 : 32767
                    mayBeEmpty: _pane.isSetup
                    // A refusal comes back as the model's result and shows in the message line.
                    onRenamed: (newName) => {
                        if (_pane._renameKey.length)
                            _pane.lib.rename(_pane._renameKey, newName)
                    }
                }
                StatePill {
                    objectName: "libraryState"
                    // S6: no Connected / Not connected tag on an internal input.
                    visible: text.length > 0 && !_pane.renaming
                    text: _pane.isDevice && _pane.details.builtIn !== true ? (_pane.details.stateLabel || "")
                        : _pane.isSetup && _pane.details.active === true ? "Active" : ""
                    tone: _pane.isSetup || _pane.details.state === "connected" ? "ok"
                        : _pane.details.state === "deleted" ? "muted" : "soft"
                }
                ToolButton {
                    objectName: "libraryRenameButton"
                    actionId: "library.rename"
                    visible: !_pane.renaming && _pane.single
                    text: "\uF4CB"
                    font.family: Style.iconFont
                    padding: Style.dp(4)
                    implicitWidth: Style.dp(32)
                    enabled: !!_pane.lib && !_pane.lib.busy
                    ToolTip.visible: hovered
                    ToolTip.text: "Rename (F2)"
                    onClicked: Window.window.act(actionId)
                }
            }

            // Edited in place (S78); a long one scrolls in its box.
            ScrollView {
                visible: !_pane.brief
                ScrollBar.vertical.policy: _description.implicitHeight > height
                    ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
                Layout.fillWidth: true
                // Not the text's own width: a wide text must not set the pane's width.
                Layout.preferredWidth: 0
                Layout.preferredHeight: Style.dp(_pane.narrow ? 56 : 70)
                contentWidth: availableWidth
                TextArea {
                    id: _description
                    objectName: "libraryDescription"
                    wrapMode: TextEdit.Wrap
                    // Beside the scroll bar, not under it.
                    rightPadding: Style.dp(18)
                    placeholderText: "Add a description"
                    // Which item the text is for, and the text as it was read: a change is
                    // kept for that item even when the selection moves first.
                    property string forKey: ""
                    property string loaded: ""
                    function load() {
                        forKey = _pane.key
                        loaded = _pane.details.description || ""
                        text = loaded
                    }
                    function commit() {
                        if (forKey.length && text !== loaded) {
                            loaded = text
                            _pane.lib.describe(forKey, text)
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

            Label {
                objectName: _pane.isDevice ? "libraryDeviceInputs" : "libraryMadeBy"
                visible: !_pane.brief && text.length > 0
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: (_pane.isDevice ? _pane.details.inputs : _pane.details.madeText) || ""
                color: Style.fgSoft
            }
            Label {
                objectName: _pane.isDevice ? "libraryDeviceSeen" : "libraryDates"
                visible: !_pane.brief && text.length > 0
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                // The Connected tag says it for a stick that's here.
                text: _pane.isDevice
                      ? (_pane.details.lastSeen && _pane.details.connected !== true
                         ? "Last seen " + _pane.details.lastSeen : "")
                      : (_pane.details.datesText || "")
                color: Style.fgSoft
            }
        }
    }

    // | The tabs

    Item {
        visible: _pane.single
        Layout.fillWidth: true
        implicitHeight: Style.dp(34)
        clip: true

        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: Style.line
        }
        RowLayout {
            // As wide as the words. The tabs never get shorter than their whole label
            // (bold included); a narrow pane takes the room out of the padding.
            width: implicitWidth
            height: parent.height
            spacing: Style.dp(_pane.narrow ? 2 : 8)
            Repeater {
                model: [["overview", "Overview"], ["bindings", "Bindings"], ["map", "Device Map"], ["compare", "Compare"]]
                delegate: AbstractButton {
                    id: _tab
                    required property var modelData
                    objectName: "libraryTab_" + modelData[0]
                    property string actionId: "library.tab." + modelData[0]
                    visible: modelData[0] !== "compare" || _pane.canCompare
                    checked: _pane.tab === modelData[0]
                    text: modelData[1]
                    focusPolicy: Qt.StrongFocus
                    leftPadding: Style.dp(_pane.narrow ? 5 : 10)
                    rightPadding: Style.dp(_pane.narrow ? 5 : 10)
                    // Measured in bold, so choosing a tab never changes its width.
                    implicitWidth: _ruler.implicitWidth + leftPadding + rightPadding
                    Layout.minimumWidth: implicitWidth
                    Layout.fillHeight: true
                    Label {
                        id: _ruler
                        visible: false
                        text: _tab.text
                        font.bold: true
                    }
                    contentItem: Label {
                        text: _tab.text
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                        font.bold: _tab.checked
                        color: _tab.checked || _tab.down ? Style.fgStrong : _tab.hovered ? Style.fg : Style.fgMuted
                    }
                    background: Item {
                        Rectangle {
                            anchors.bottom: parent.bottom
                            width: parent.width
                            height: Style.dp(3)
                            visible: _tab.checked || _tab.visualFocus
                            color: _tab.checked ? Style.accent : Style.fgMuted
                        }
                    }
                    onClicked: Window.window.act(actionId)
                }
            }
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true

        LibraryOverview {
            anchors.fill: parent
            visible: _pane.single && _pane.tab === "overview"
            details: _pane.details
            contents: _pane.contents
            narrow: _pane.narrow
            onLinkClicked: (what) => {
                if (what === "compare")
                    Window.window.act("library.tab.compare")
                else
                    _pane.chosen(what)
            }
        }
        LibraryBindings {
            id: _bindings
            anchors.fill: parent
            visible: _pane.single && _pane.tab === "bindings"
            contents: _pane.contents
            narrow: _pane.narrow
            footnote: _pane.isSetup && _pane.details.active !== true
                ? "To look only. Make it active to edit its bindings in Device Bindings."
                : "To look only. You can edit them in Device Bindings."
        }
        // Made only while it shows: a map redraws with every live input.
        Loader {
            anchors.fill: parent
            active: _pane.single && _pane.tab === "map"
            sourceComponent: LibraryMap {
                lib: _pane.lib
                active: _pane.active
                key: _pane.key
                revision: _pane.revision
                contents: _pane.contents
                narrow: _pane.narrow
                large: _pane.large
                onSizeClicked: _pane.wantsLarge = !_pane.wantsLarge
            }
        }
        LibraryCompare {
            id: _compare
            anchors.fill: parent
            visible: _pane.single && _pane.tab === "compare"
            active: visible && _pane.active
            lib: _pane.lib
            details: _pane.details
            narrow: _pane.narrow
        }
    }

    // library.compare.onlyDifferent and library.bindings.find (the window declares them).
    function setOnlyDifferent(on) { _compare.setOnlyDifferent(on) }
    function setFind(text) { _bindings.setFind(text) }

    // | The buttons

    Rectangle {
        Layout.fillWidth: true
        implicitHeight: 1
        color: Style.line
    }
    LibraryButtons {
        id: _buttons
        Layout.fillWidth: true
        onChosen: (id) => _pane.chosen(id)
    }
}
