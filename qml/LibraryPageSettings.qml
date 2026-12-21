// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style
import Gremlin.Menus

// Device Library Settings (10 S36-S37), as a page of the Library window: how many autosaves
// are kept per stick, what Copy and Swap tick by default, and the library folder.
// Autosaves are always on (D-10-STREAMLINE).
Item {
    id: _page
    objectName: "libraryPage_settings"

    required property var lib
    property bool active: false
    property string title: "Device Library Settings"
    property string crumb: ""
    property string mainText: "OK"
    property bool mainDanger: false
    readonly property bool mainEnabled: !!lib && !lib.busy
    property bool dirty: false
    signal done()

    // No {} here: a literal is a binding, and openFor() assigns it
    // (qt.qml.binding.removal). Set in Component.onCompleted; bindings read it guarded.
    property var parts: null
    property string folder: ""
    property string startFolder: ""

    // d is ignored: these are the Library's own settings.
    function openFor(d) {
        if (!lib)
            return
        dirty = false
        var s = lib.settings()
        _keep.value = s.keep || 10
        var p = {}
        for (var i = 0; i < lib.partList.length; i++)
            p[lib.partList[i].key] = (s.default_parts || []).indexOf(lib.partList[i].key) >= 0
        parts = p
        folder = s.folder || ""
        startFolder = folder
    }
    function accept() {
        var chosen = []
        for (var i = 0; i < lib.partList.length; i++)
            if (parts[lib.partList[i].key])
                chosen.push(lib.partList[i].key)
        var values = { keep: _keep.value, default_parts: chosen }
        if (folder !== startFolder)
            values.folder = folder
        lib.setSettings(values)
    }

    // 01 S143: opens in the last folder chosen here (else the Library's).
    FilePicker {
        id: _folderDlg
        objectName: "librarySettingsFolderPicker"
        kind: "other"
        mode: "folder"
        title: "Choose the Library Folder"
        folder: _page.folder.length ? "file:///" + _page.folder.replace(/\\/g, "/") : ""
        onPicked: (selected) => {
            var url = String(selected)
            _page.folder = decodeURIComponent(url.replace(/^file:\/{3}/, "")).replace(/\//g, "\\")
            _page.dirty = true
        }
    }

    ScrollView {
        anchors.fill: parent
        // The scroll bar stands beside the content, in sight while there is more below.
        rightPadding: Style.dp(14)
        contentWidth: availableWidth
        ScrollBar.vertical.policy: contentHeight > availableHeight ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
        clip: true

        ColumnLayout {
            width: parent.width
            spacing: Style.dp(8)

            // The words go under the number in a narrow pane.
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(10)
                Label { height: _keep.height; verticalAlignment: Text.AlignVCenter; text: "Keep the newest"; color: Style.fg }
                SpinBox {
                    id: _keep
                    objectName: "librarySettingsKeep"
                    from: 1
                    to: 100
                    editable: true
                    onValueModified: _page.dirty = true
                }
                Label { height: _keep.height; verticalAlignment: Text.AlignVCenter; text: "autosaved configurations per stick"; color: Style.fg }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "Configurations you saved, renamed or described are never removed."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }

            SectionHeading { text: "Copy and Swap tick by default"; Layout.fillWidth: true; Layout.topMargin: Style.dp(6) }
            Flow {
                Layout.fillWidth: true
                spacing: Style.dp(12)
                Repeater {
                    model: _page.lib ? _page.lib.partList : []
                    delegate: CheckBox {
                        property string actionId: "library.page.part"
                        required property var modelData
                        objectName: "librarySettingsPart_" + modelData.key
                        text: modelData.label
                        checked: (_page.parts || {})[modelData.key] === true
                        onToggled: Window.window.act(actionId, { part: modelData.label, checked: checked })
                    }
                }
            }

            SectionHeading { text: "Library folder"; Layout.fillWidth: true; Layout.topMargin: Style.dp(6) }
            RowLayout {
                Layout.fillWidth: true
                TextField {
                    objectName: "librarySettingsFolder"
                    Layout.fillWidth: true
                    readOnly: true
                    text: _page.folder
                }
                Button {
                    actionId: "library.settings.moveFolder"
                    text: "Move…"
                    onClicked: Commands.runOwn(_page._owner, actionId, {})
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                visible: _page.folder !== _page.startFolder
                text: "The Library moves to this folder when you press OK."
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }

    // library.page.part (the window declares it): a default Copy and Swap tick.
    function setPart(key, on) {
        var p = Object.assign({}, parts)
        p[key] = on
        parts = p
        dirty = true
        return {}
    }

    // The page's own action (13 S119), taken away when the page unloads.
    property string _owner: ""
    Component.onCompleted: {
        var token = Window.window && Window.window._actions ? Window.window._actions : ""
        if (token.length) {
            _owner = token + "/settings"
            Commands.defineActions(_owner, [{
                id: "library.settings.moveFolder", text: "Move…", args: [],
                enabled: function() { return true }, reason: function() { return "" },
                run: function() { _folderDlg.open(); return {} } }])
        }
        parts = {}
    }
    Component.onDestruction: if (_owner.length) Commands.removeOwner(_owner)
}
