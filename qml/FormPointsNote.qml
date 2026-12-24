// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// The one line under a container form's settings that says where its connection points
// are (05 S191, 16 S129): the point words are the form's own words, and the connections
// themselves are made on the chart. It wraps, and takes the room the form gives it, so a
// long line never widens the form.
Label {
    // The sentence, e.g. "Short press and Long press are this box's two connection
    // points: connect them on the chart."
    property string line: ""

    objectName: "formPointsNote"
    Layout.fillWidth: true
    text: line
    wrapMode: Text.Wrap
    color: Style.fgMuted
}
