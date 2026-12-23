// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt.labs.qmlmodels

import Gremlin.Base
import Gremlin.Backend
import "helpers.js" as Helpers
import Gremlin.Style

// One group of settings in an Options window: a small heading over a card
// of rows (OptionEntryCard). With filterText set (the search box), only the
// rows whose group title, name or description it finds (SearchRule) show, and a group
// with none hides.
ColumnLayout {
    id: _group

    required property int index
    required property string groupName
    required property ConfigEntryModel entryModel
    // A line under the card ("" for none; 01 S248, the Logs page).
    required property string groupNote
    property string filterText: ""

    spacing: Style.dp(4)
    visible: firstMatch >= 0

    readonly property SearchRule _rule: SearchRule {}

    // The objectName of an entry's value box: its group and its name (letters, digits, _).
    function entryKey(entryName) {
        return ("configEntry_" + groupName + "_" + entryName).replace(/[^A-Za-z0-9_]+/g, "")
    }

    // UserRole + 3 description, + 5 name (ConfigEntryModel).
    function matches(row) {
        if (!filterText.trim().length)
            return true
        var ix = entryModel.index(row, 0)
        var name = String(entryModel.data(ix, Qt.UserRole + 5) || "")
        var text = String(entryModel.data(ix, Qt.UserRole + 3) || "")
        // The group's title counts too: "Tempo" finds Tempo's "Duration".
        // Not "Other", which only gathers what has no group: "other" showed
        // every row in it.
        var title = groupName === "Other" ? "" : groupName
        return _rule.finds(filterText, title + " " + name + " " + text)
    }

    // The first row that shows (it has no divider above it), or -1.
    readonly property int firstMatch: {
        filterText
        for (var i = 0; i < (entryModel ? entryModel.rowCount() : 0); i++) {
            if (matches(i))
                return i
        }
        return -1
    }

    Label {
        // A page with one group may leave it untitled.
        visible: groupName.length > 0
        Layout.topMargin: Style.dp(14)
        // Display groups are already titled ("vJoy" keeps its capital J); stored
        // ones, all lower case ("labels"), are not.
        text: /^[a-z]/.test(groupName) && groupName === groupName.toLowerCase() ? Helpers.capitalize(groupName) : groupName
        color: Style.fgMuted
        font.pixelSize: Style.dp(12)
    }

    Rectangle {
        Layout.fillWidth: true
        // Untitled: a gap above the card stands in for the heading.
        Layout.topMargin: groupName.length > 0 ? 0 : Style.dp(16)
        implicitHeight: _rows.implicitHeight
        radius: Style.dp(6)
        color: Style.bgCard
        border.color: Style.line
        border.width: Style.dp(1)

        ColumnLayout {
            id: _rows
            width: parent.width
            spacing: 0

            Repeater {
                model: _group.entryModel

                delegate: _entryDelegateChooser
            }
        }
    }

    Label {
        objectName: "configGroupNote"
        visible: _group.groupNote.length > 0
        Layout.fillWidth: true
        Layout.topMargin: Style.dp(2)
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        text: _group.groupNote
        color: Style.fgMuted
        font.pixelSize: Style.dp(12)
    }

    DelegateChooser {
        id: _entryDelegateChooser
        role: "data_type"

        DelegateChoice {
            roleValue: "bool"

            OptionEntryCard {
                Layout.fillWidth: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch

                title: name
                explanation: name === "Input highlighting"
                    ? "Press a control on your device to select that input in the program."
                    : description

                RowLayout {
                    spacing: Style.dp(8)

                    OptionHighlightSpeed {
                        visible: name === "Input highlighting"
                        Layout.preferredWidth: visible ? Style.dp(252) : 0
                        Layout.minimumWidth: visible ? Style.dp(180) : 0
                    }

                    Switch {
                        noAction: "Only sets the option's on or off value."
                        Layout.alignment: Qt.AlignRight

                        checked: model.value

                        onToggled: () => { model.value = checked }
                    }
                }
            }
        }
        DelegateChoice {
            roleValue: "float"

            OptionEntryCard {
                Layout.fillWidth: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch

                title: name
                explanation: description

                FloatSpinBox {
                    objectName: _group.entryKey(name)
                    Layout.alignment: Qt.AlignRight

                    value: model.value
                    minValue: properties.min
                    maxValue: properties.max

                    onValueModified: (newValue) => { model.value = newValue }
                }
            }
        }
        DelegateChoice {
            roleValue: "int"

            OptionEntryCard {
                Layout.fillWidth: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch

                title: name
                explanation: description

                JGSpinBox {
                    objectName: _group.entryKey(name)
                    Layout.alignment: Qt.AlignRight

                    value: model.value
                    from: properties.min
                    to: properties.max

                    onValueModified: () => { model.value = value }
                }
            }
        }
        DelegateChoice {
            roleValue: "path"

            OptionEntryCard {
                Layout.fillWidth: true
                wide: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch
                // Greyed out while the setting has no effect (02 S90a:
                // Default profile only with "Load the default profile").
                enabled: model.enabled !== false

                title: name
                explanation: description

                function _folderRoot() {
                    var raw = String(model.value || "")
                    if (!raw || raw === ".")
                        return String(properties["default_path"] || "")
                    return raw
                }

                function _child(folderName) {
                    var root = _folderRoot()
                    if (!root)
                        return folderName
                    var slash = root.indexOf("/") >= 0 && root.indexOf("\\") < 0 ? "/" : "\\"
                    if (root.endsWith("/") || root.endsWith("\\"))
                        return root + folderName
                    return root + slash + folderName
                }

                // Pickers are titled by what they do (glossary N20, D15):
                // "Choose Logs Folder".
                function _pickerTitle() {
                    var words = String(name || (properties["is_folder"] ? "folder" : "file"))
                        .split(" ")
                        .map(function(w) { return w.length ? w[0].toUpperCase() + w.slice(1) : w })
                    return "Choose " + words.join(" ")
                }

                function _folderUrl(path) {
                    var text = String(path || "").replace(/\\/g, "/")
                    if (!text || text === ".")
                        return ""
                    if (text.startsWith("//"))
                        return "file:" + text
                    return "file:///" + text
                }

                RowLayout {
                    JGTextField {
                        id: _pathVariable

                        Layout.fillWidth: true
                        text: model.value
                        readOnly: true
                    }
                    Button {
                        noAction: "Only opens the chooser; the chosen path is the value."
                        text: "Select"
                        // 01 S143: the shared chooser, in the last folder
                        // used (else the setting's own folder).
                        onClicked: () => {
                            _pathPicker.folder = properties["is_folder"]
                                ? _folderUrl(_folderRoot()) : ""
                            _pathPicker.open()
                        }
                    }
                    Button {
                        noAction: "Only sets the path value back to its default."
                        visible: properties["allow_reset"] === true
                        text: "Reset"
                        onClicked: () => {
                            // The field follows model.value; writing its text would
                            // break that binding.
                            model.value = String(properties["default_path"] || "")
                        }
                    }
                }

                FilePicker {
                    id: _pathPicker
                    objectName: "optionPathPicker"
                    // The Logs folder and rows with a picker_kind (Default
                    // profile: "profile") have their own memory; every other
                    // setting shares "other".
                    kind: properties["picker_kind"]
                        ? String(properties["picker_kind"])
                        : String(name).toLowerCase() === "logs folder" ? "log" : "other"
                    mode: properties["is_folder"] ? "folder" : "open"
                    nameFilters: properties["picker_kind"] === "profile"
                        ? ["Profile files (*.xml)"] : []
                    title: _pickerTitle()
                    onPicked: (selected) => {
                        model.value = _pathPicker.localPath(selected)
                    }
                }
            }
        }
        DelegateChoice {
            roleValue: "string"

            OptionEntryCard {
                Layout.fillWidth: true
                wide: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch

                title: name
                explanation: description

                JGTextField {
                    id: _stringField
                    objectName: _group.entryKey(name)
                    Layout.alignment: Qt.AlignRight
                    Layout.fillWidth: true

                    text: model.value

                    // Saved when the field is left or Enter is pressed (or
                    // the window closes), not on every keystroke.
                    function commit() {
                        if (model && text !== model.value)
                            model.value = text
                    }
                    onEditingFinished: commit()
                    Component.onDestruction: commit()

                    PointerTip {
                        text: parent.text
                    }
                }
            }
        }
        DelegateChoice {
            roleValue: "selection"

            OptionEntryCard {
                Layout.fillWidth: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch

                title: name
                explanation: description

                ComboBox {
                    objectName: _group.entryKey(name)
                    Layout.alignment: Qt.AlignRight

                    model: properties.valid_options

                    implicitContentWidthPolicy: ComboBox.WidestText

                    Component.onCompleted: () => { currentIndex = find(value) }
                    onActivated: () => { value = currentValue }
                }
            }
        }
        DelegateChoice {
            roleValue: "meta_option"

            OptionEntryCard {
                Layout.fillWidth: true
                wide: true
                visible: _group.matches(index)
                divider: index > _group.firstMatch

                title: name
                explanation: description

                DynamicItemLoader {
                    Layout.alignment: Qt.AlignRight
                    Layout.fillWidth: true

                    qmlPath: model.value

                    onLoadError: (err) => {
                        console.warn("Meta option load error:", err)
                    }
                }
            }
        }
    }

}
