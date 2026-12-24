// SPDX-License-Identifier: GPL-3.0-only
//
// Stand-in for qml/DialogConfigureModule.qml: a window with the properties
// MainWindows.qml sets on Module Setup. Used by tst_module_setup_owner.qml.
import QtQuick

Window {
    property string direction: ""
    property string deviceName: ""
    property string deviceGuid: ""
    property var moduleModel: null
    width: 200
    height: 150
}
