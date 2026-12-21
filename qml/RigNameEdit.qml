// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style
import "rig_chips.js" as RigChips

// The box a chip's name, a text box or a table cell is typed into on the
// device map. Split out of VkbRigEditor.qml (to-do 224); the editor keeps the
// id `_nameEdit`, which rig_chips.js, rig_tables.js and rig_text.js use.
// Names, text boxes and table cells: Enter keeps what was typed,
// Shift+Enter starts a new line (a chip's name has two rows at most).
TextEdit {
    id: _nameEdit
    property var ed: null
    z: 12
    visible: ed.showChrome && ed.renameId.length > 0
    x: {
        ed.anyTick
        var n = ed.nodeAt(ed.renameId)
        var mem = (ed.renameMember >= 0 && n && n.members) ? n.members[ed.renameMember] : null
        return ed.chipScreenRect(n, mem).x
    }
    y: {
        ed.anyTick
        var n = ed.nodeAt(ed.renameId)
        var mem = (ed.renameMember >= 0 && n && n.members) ? n.members[ed.renameMember] : null
        return ed.chipScreenRect(n, mem).y
    }
    width: {
        ed.anyTick
        var n = ed.nodeAt(ed.renameId)
        var mem = (ed.renameMember >= 0 && n && n.members) ? n.members[ed.renameMember] : null
        return Math.max(Style.dp(48), ed.chipScreenRect(n, mem).width)
    }
    height: {
        ed.anyTick
        var n = ed.nodeAt(ed.renameId)
        var mem = (ed.renameMember >= 0 && n && n.members) ? n.members[ed.renameMember] : null
        return Math.max(18, ed.chipScreenRect(n, mem).height, contentHeight + topPadding + bottomPadding)
    }
    transformOrigin: Item.Center
    rotation: {
        ed.anyTick
        var n = ed.nodeAt(ed.renameId)
        return (n && ed.isText(n) && n.rot) ? n.rot : 0
    }
    text: ed.renameDraft
    color: "#E4E4E7"
    font.pixelSize: {
        var n = ed.nodeAt(ed.renameId)
        var mem = (ed.renameMember >= 0 && n && n.members) ? n.members[ed.renameMember] : null
        return ed.styleVal(n, mem, "fontSize", 10)
    }
    horizontalAlignment: TextEdit.AlignHCenter
    verticalAlignment: TextEdit.AlignVCenter
    selectByMouse: true
    clip: true
    wrapMode: TextEdit.NoWrap
    leftPadding: Style.dp(4)
    rightPadding: Style.dp(4)
    topPadding: Style.dp(2)
    bottomPadding: Style.dp(2)
    onTextChanged: ed.renameDraft = text
    Keys.onReturnPressed: (event) => _nameEdit.newLineOrKeep(event)
    Keys.onEnterPressed: (event) => _nameEdit.newLineOrKeep(event)
    function newLineOrKeep(event) {
        event.accepted = true
        if (!(event.modifiers & Qt.ShiftModifier)) {
            ed.commitRename()
            return
        }
        var n = ed.nodeAt(ed.renameId)
        var chip = n && !ed.isText(n) && !ed.isTable(n)
        if (chip && text.split("\n").length >= RigChips.CHIP_ROWS)
            return
        remove(selectionStart, selectionEnd)
        insert(cursorPosition, "\n")
    }
    Keys.onEscapePressed: (event) => {
        ed.cancelRename()
        event.accepted = true
    }
    Rectangle {
        anchors.fill: parent
        z: -1
        radius: Style.dp(4)
        color: "#18181B"
        border.color: "#38BDF8"
        border.width: Style.dp(2)
    }
}
