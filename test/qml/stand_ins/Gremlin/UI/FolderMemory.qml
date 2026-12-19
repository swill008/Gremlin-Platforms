// SPDX-License-Identifier: GPL-3.0-only

// A folder memory that remembers nothing (FilePicker.qml's).
import QtQml

QtObject {
    function lastFolder(kind) { return "" }
    function remember(kind, url) {}
    function toLocalPath(url) { return url }
}
