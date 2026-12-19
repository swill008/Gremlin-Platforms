// SPDX-License-Identifier: GPL-3.0-only

pragma Singleton

import QtQml

QtObject {
    readonly property Component _folders: Component { FolderMemory {} }
    function create(name, owner) {
        return name === "FolderMemory" ? _folders.createObject(owner) : null
    }
}
