// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import QtQuick.Controls.Universal as U

import Gremlin.Profile
import Gremlin.Style
import Gremlin.Menus as Menus


Item {
    id: _root

    property LabelValueSelectionModel model
    property alias value: _selection.currentValue
    signal selectionChanged()

    implicitHeight: _content.height
    implicitWidth: _content.implicitWidth

    RowLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(10)

        ComboBox {
            id: _selection
            // Named from the outer box: reachable once the caller names it.
            objectName: _root.objectName.length > 0 ? _root.objectName + "Box" : ""

            Layout.minimumWidth: Style.dp(250)
            Layout.fillWidth: true

            model: _root.model
            textRole: "label"
            valueRole: "value"
            currentIndex: model ? model.currentSelectionIndex : 0
            delegate: OptionDelegate {}

            // A row chosen with the mouse or with Enter counts the same (05 S45, no. 28).
            onActivated: function(index) {
                _root.model.currentValue = valueAt(index)
                _root.selectionChanged()
            }
        }
    }

    // Delegate rendering the selection item using its label but using the
    // associated value for storage
    component OptionDelegate : ItemDelegate {
        id: _option
        noAction: "Only picks this value; the drop-down box itself is set through its name."
        required property int index
        required property string label
        required property string value
        required property string bootstrap
        required property string imageIcon

        width: parent.width
        // The menus' row look (Gremlin.Menus).
        background: Menus.MenuRowBackground {
            hot: _option.hovered || _selection.highlightedIndex === _option.index
            marked: _selection.currentIndex === _option.index
        }
        contentItem: Row {
             Label {
                 text: bootstrap

                 width: bootstrap.length > 0 ? Style.dp(30) : 0
                 verticalAlignment: Text.AlignBottom

                 font.family: Style.iconFont
                 font.pixelSize: Style.dp(20)
             }
             Label {
                text: label
             }
        }
    }

}

