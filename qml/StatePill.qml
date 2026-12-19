// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// A small outlined tag with one or two words in it: Connected, Active, Changed, Not linked.

import QtQuick
import QtQuick.Controls

import Gremlin.Style

Rectangle {
    id: _pill

    property string text: ""
    // "ok" (green), "warn" (amber), "danger" (red), "muted" or "soft" (grey).
    property string tone: "soft"

    implicitWidth: _text.implicitWidth + Style.dp(14)
    implicitHeight: Style.dp(20)
    radius: height / 2
    color: Style.clear
    border.color: _text.color

    Label {
        id: _text
        anchors.centerIn: parent
        text: _pill.text
        font.pixelSize: Style.dp(11)
        color: _pill.tone === "ok" ? Style.okText
            : _pill.tone === "warn" ? Style.warn
            : _pill.tone === "danger" ? Style.dangerText
            : _pill.tone === "muted" ? Style.fgMuted : Style.fgSoft
    }
}
