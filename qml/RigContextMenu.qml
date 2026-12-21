// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Menus as Menus

// The right-click menu: the program's shared one (Gremlin.Menus), fed
// by rig_menu.js. Rows that cannot be used now are greyed, not hidden.
// Split out of VkbRigEditor.qml (to-do 224); the editor keeps the id `_menu`.
Menus.ContextMenu {
    id: _menu
    property var ed: null
    build: ed.menuModel
    hideUnavailable: false
    // Stays open while you work and can be dragged by its title; a click
    // outside it closes it.
    stayOpen: true
    // Favourites (07 S137): the block at the top and the ☆ on rows.
    favouritesEnabled: true
    favouriteIds: ed.favourites
    onFavouriteToggled: function(cmd) { ed.favouriteToggled(cmd) }
    onFavouriteRemoved: function(cmd) { ed.favouriteRemoved(cmd) }

    Connections {
        target: ed
        // Checks and labels follow every change while the menu is open.
        function onTickChanged() {
            if (_menu.opened)
                _menu.refresh()
        }
    }
}
