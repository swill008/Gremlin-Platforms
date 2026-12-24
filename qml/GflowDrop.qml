// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Files dropped from Explorer on the Binding Flow Editor's panel or the Action Library window
// are imported (16 S187, S206). Any file is accepted and handed to `host.importFiles(urls)`
// (a FlowFileBoxes): the store decides which are flows, so the drop, the Open box and the
// control API share one check, and a file that is not `.gflow` is named with "Only .gflow
// files can be added here." The drop never checks an extension itself.
// Placed by the panel and by the Library window; owned by group C.
//
//   GflowDrop { anchors.fill: parent; host: _win.makeFlows.files }

import QtQuick

DropArea {
    id: _root
    objectName: "gflowDrop"

    // A FlowFileBoxes (importFiles(urls)).
    property var host: null

    onEntered: (drag) => { drag.accepted = drag.hasUrls && _root.host !== null }
    onDropped: (drop) => {
        if (!drop.hasUrls || !_root.host)
            return
        drop.accept()
        var urls = []
        for (var i = 0; i < drop.urls.length; i++)
            urls.push(drop.urls[i])
        _root.host.importFiles(urls)
    }
}
