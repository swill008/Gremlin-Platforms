// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

import Gremlin.Style
import "search_text.js" as SearchText

// A one-line label with the matched letters lit (01 S159): dark letters on
// the find colour, as in Help. The colour behind them is drawn here, because
// the text formats that can be cut short ("…") have none.
Label {
    id: _label

    property string plain: ""
    // [start, end) pairs, as the search model gives them.
    property var spans: []
    readonly property var lit: SearchText.tidy(plain, spans)

    textFormat: lit.length ? Text.StyledText : Text.PlainText
    text: lit.length ? SearchText.inked(plain, lit, String(Style.ink)) : plain
    elide: Text.ElideRight

    FontMetrics { id: _metrics; font: _label.font }

    Repeater {
        model: _label.lit
        delegate: Rectangle {
            required property var modelData
            required property int index
            objectName: "lit:" + index
            readonly property real end: _metrics.advanceWidth(_label.plain.substring(0, modelData[1]))
            z: -1
            x: _metrics.advanceWidth(_label.plain.substring(0, modelData[0]))
            width: Math.max(0, Math.min(end, _label.contentWidth) - x)
            height: _label.contentHeight
            color: Style.findMatch
        }
    }
}
