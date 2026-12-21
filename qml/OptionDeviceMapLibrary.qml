// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Device Map Options → Library: the saved styles and layout templates, to
// rename or delete. They are made in the Device Mapping Editor itself.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm
import QtQuick.Window
import Gremlin.Menus
import "window_actions.js" as WindowActions

Item {
    id: _library

    implicitHeight: _content.implicitHeight
    implicitWidth: Style.dp(420)

    // Made by ModelFactory, freed with this page (memory-qml-factory.md).
    // The Rust DeviceMapOptions (Gremlin.Backend); it lives as long as this item.
    readonly property DeviceMapOptions _opts: DeviceMapOptions {}
    readonly property HardwareProfile _hw: HardwareProfile {}

    property var templateList: _hw.templates()
    property string renaming: ""

    readonly property var _kindNames: ({ chip: "Chip", shape: "Shape", line: "Line", text: "Text" })


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionDeviceMapLibrary" : ""
    readonly property var _runs: ({
        "options.style.rename": function(a) { _library.renaming = _library._styleKey(a.row) },
        "options.style.delete": function(a) {
            var s = _library._style(a.row)
            Confirm.ask(_library, {
                title: "Delete saved style \u201c" + s.name + "\u201d?",
                text: "Anything that uses this style keeps its look.",
                undoable: false,
                action: "Delete Style",
                onAccept: function() { _opts.deleteStyle(s.name, s.kind) }
            })
        },
        "options.template.rename": function(a) { _library.renaming = "template:" + a.row },
        "options.template.delete": function(a) {
            var name = _library._template(a.row).name
            Confirm.ask(_library, {
                title: "Delete template \u201c" + name + "\u201d?",
                text: "Layouts you already made from it don't change.",
                undoable: false,
                action: "Delete Template",
                onAccept: function() {
                    _hw.deleteTemplate(name)
                    _library.refreshTemplates()
                }
            })
        }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.style.rename", text: "Rename Style",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The style's shown name.", choices: function() { return _library._styleNames() } }],
                  enabled: function(a) { return !!_library._style(a.row) },
                  reason: function(a) { return "No style called " + a.row + "." },
                  run: _runs["options.style.rename"] },
                { id: "options.style.delete", text: "Delete Style",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The style's shown name.", choices: function() { return _library._styleNames() } }],
                  enabled: function(a) { return !!_library._style(a.row) },
                  reason: function(a) { return "No style called " + a.row + "." },
                  destructive: true, undoable: false,
                  run: _runs["options.style.delete"] },
                { id: "options.template.rename", text: "Rename Template",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The template's shown name.", choices: function() { return _library._templateNames() } }],
                  enabled: function(a) { return !!_library._template(a.row) },
                  reason: function(a) { return "No template called " + a.row + "." },
                  run: _runs["options.template.rename"] },
                { id: "options.template.delete", text: "Delete Template",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The template's shown name.", choices: function() { return _library._templateNames() } }],
                  enabled: function(a) { return !!_library._template(a.row) },
                  reason: function(a) { return "No template called " + a.row + "." },
                  destructive: true, undoable: false,
                  run: _runs["options.template.delete"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // The saved style or template with this shown name (any case), or null.
    function _style(name) {
        var n = String(name || "").toLowerCase()
        var all = _opts.styles
        for (var i = 0; i < all.length; i++)
            if (String(all[i].name).toLowerCase() === n)
                return all[i]
        return null
    }
    function _styleKey(name) {
        var s = _style(name)
        return s ? "style:" + s.kind + ":" + s.name : ""
    }
    function _template(name) {
        var n = String(name || "").toLowerCase()
        for (var i = 0; i < templateList.length; i++)
            if (String(templateList[i].name).toLowerCase() === n)
                return templateList[i]
        return null
    }
    function _styleNames() { return _opts.styles.map((s) => s.name) }
    function _templateNames() { return templateList.map((t) => t.name) }

    function refreshTemplates() {
        templateList = _hw.templates()
    }

    ColumnLayout {
        id: _content
        width: parent.width
        spacing: Style.dp(4)

        SectionHeading {
            objectName: "stylesHeading"
            Layout.fillWidth: true
            text: "Styles"
        }
        EmptyState {
            objectName: "stylesEmpty"
            visible: _opts.styles.length === 0
            Layout.fillWidth: true
            text: "No saved styles yet. To make one, right-click a chip, shape, line or text box in the Device Mapping Editor and choose Saved styles › Save this style."
        }
        Repeater {
            model: _opts.styles
            RowLayout {
                id: _styleRow
                required property var modelData
                readonly property string key: "style:" + modelData.kind + ":" + modelData.name
                Layout.fillWidth: true
                spacing: Style.dp(6)
                Label {
                    text: _library._kindNames[modelData.kind] || modelData.kind
                    color: Style.fgMuted
                    Layout.preferredWidth: Style.dp(48)
                }
                // The shared Rename box (01 S135): Enter or a click away
                // saves once, Esc cancels.
                RenameField {
                    Layout.fillWidth: true
                    name: modelData.name
                    open: _library.renaming === _styleRow.key
                    // Saved after the edit ends: the save rebuilds this row.
                    property string _newName: ""
                    onRenamed: (newName) => _newName = newName
                    onEnded: {
                        _library.renaming = ""
                        open = Qt.binding(() => _library.renaming === _styleRow.key)
                        var to = _newName
                        _newName = ""
                        if (to.length)
                            _opts.renameStyle(modelData.name, modelData.kind, to)
                    }
                }
                Label {
                    visible: _library.renaming !== parent.key
                    Layout.fillWidth: true
                    text: modelData.name
                    color: Style.fg
                    elide: Text.ElideRight
                }
                Button {
                    actionId: "options.style.rename"
                    text: "Rename"
                    onClicked: WindowActions.act(_library._own, _library._runs, "options.style.rename", { row: modelData.name })
                }
                DangerButton {
                    objectName: "styleDelete"
                    actionId: "options.style.delete"
                    text: "Delete"
                    onClicked: WindowActions.act(_library._own, _library._runs, "options.style.delete", { row: modelData.name })
                }
            }
        }

        SectionHeading {
            objectName: "templatesHeading"
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(8)
            text: "Templates"
        }
        EmptyState {
            objectName: "templatesEmpty"
            visible: _library.templateList.length === 0
            Layout.fillWidth: true
            text: "None yet. In the Device Mapping Editor: File › Templates › Save Layout as Template…. Export and import are there too."
        }
        Repeater {
            model: _library.templateList
            RowLayout {
                id: _templateRow
                required property var modelData
                readonly property string key: "template:" + modelData.name
                Layout.fillWidth: true
                spacing: Style.dp(6)
                // As the style rename.
                RenameField {
                    Layout.fillWidth: true
                    name: modelData.name
                    open: _library.renaming === _templateRow.key
                    onRenamed: (newName) => {
                        if (!_hw.renameTemplate(modelData.name, newName)) {
                            _failNotice.announce(false, _hw.templateExists(newName)
                                ? "A template called " + newName + " already exists. Pick a different name."
                                : (backend ? backend.lastWriteFailure() : "The file couldn't be saved. Your changes are still open, so you can try again."))
                            _failNotice.titleText = "Couldn't Rename"
                        }
                    }
                    onEnded: {
                        _library.renaming = ""
                        open = Qt.binding(() => _library.renaming === _templateRow.key)
                        _library.refreshTemplates()
                    }
                }
                Label {
                    visible: _library.renaming !== parent.key
                    Layout.fillWidth: true
                    text: modelData.name + "  ·  " + modelData.count + (modelData.count === 1 ? " item" : " items")
                    color: Style.fg
                    elide: Text.ElideRight
                }
                Button {
                    actionId: "options.template.rename"
                    text: "Rename"
                    onClicked: WindowActions.act(_library._own, _library._runs, "options.template.rename", { row: modelData.name })
                }
                DangerButton {
                    objectName: "templateDelete"
                    actionId: "options.template.delete"
                    text: "Delete"
                    onClicked: WindowActions.act(_library._own, _library._runs, "options.template.delete", { row: modelData.name })
                }
            }
        }
    }

    DismissibleDialog {
        id: _failNotice
    }
}
