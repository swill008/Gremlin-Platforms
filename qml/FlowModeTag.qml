// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "flow_cull.js" as Cull

// A control box's mode tag on the Binding Flow Editor's chart (16 S69, S74;
// D-16-NO-BANDS): a small pill with the mode's name, its bottom TAG_GAP above
// the box it names (flow_cull.js TAG_H, TAG_GAP). The words are chart_json's
// `tag`, which Rust gives only when the profile has two or more modes; with ""
// nothing is drawn. Every control box (FlowBox.qml) and inherited chip
// (FlowInheritedChip.qml) carries one: the one owner of how a tag looks.
Rectangle {
    id: _tag
    objectName: "flowModeTag"

    // chart_json's `tag`: the mode's name, or "".
    property string text: ""

    visible: text !== ""
    y: -Cull.TAG_H - Cull.TAG_GAP
    width: _words.implicitWidth + 14
    height: Cull.TAG_H
    radius: height / 2
    color: Style.infoFill
    border.color: Style.accent

    Text {
        renderType: Text.QtRendering
        id: _words
        objectName: "flowModeTagText"
        anchors.centerIn: parent
        text: _tag.text
        color: Style.fgStrong
        font.bold: true
        font.pixelSize: 10
    }
}
