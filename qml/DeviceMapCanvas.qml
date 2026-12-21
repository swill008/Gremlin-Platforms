// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's map area (07): the device map card, its banners and the
// empty-window text. Part of DialogDeviceMappingEditor.qml (_mapHost); names it uses
// are the editor's.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

Item {
    id: _mapHost
    // For the editor: its own code reaches these by these names.
    property alias bgBanner: _bgBanner
    property alias cardComp: _cardComp
    property alias cardLoader: _cardLoader
    Layout.fillWidth: true
    Layout.fillHeight: true
    // Room between the map (its rulers) and the side panels.
    Layout.margins: Style.dp(10)

    JGText {
        anchors.centerIn: parent
        visible: !targetName.length
        text: "Choose a device from the File menu to see its map here."
        opacity: 0.65
    }

    // Background mode's banner (07 S114, S115): over the map,
    // never printed (the renderer draws from the editor).
    Rectangle {
        id: _bgBanner
        objectName: "dmeBgBanner"
        visible: _editorWin.bgMode
        z: 50
        anchors.top: parent.top
        anchors.topMargin: Style.dp(6)
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width - Style.dp(20), _bgBannerCol.implicitWidth + Style.dp(24))
        height: _bgBannerCol.implicitHeight + Style.dp(12)
        radius: Style.dp(6)
        color: Style.infoFillDeep
        border.color: Style.info
        ColumnLayout {
            id: _bgBannerCol
            anchors.centerIn: parent
            width: parent.width - Style.dp(24)
            spacing: Style.dp(2)
            RowLayout {
                spacing: Style.dp(8)
                Label {
                    objectName: "dmeBgBannerText"
                    text: "Editing the background —"
                    color: Style.fgStrong
                    font.pixelSize: Style.dp(12)
                }
                Button {
                    actionId: "deviceMap.background.done"
                    objectName: "dmeBgDone"
                    text: "Done"
                    font.pixelSize: Style.dp(11)
                    onClicked: _editorWin.act("background.done")
                }
                CheckBox {
                    noAction: "Only sets the Show foreground faintly option value."
                    objectName: "dmeFgFaintTick"
                    text: "Show foreground faintly"
                    font.pixelSize: Style.dp(11)
                    checked: _opts.values["bm-fg-faint"] !== false
                    onToggled: {
                        _opts.set("bm-fg-faint", checked)
                        checked = Qt.binding(() => _opts.values["bm-fg-faint"] !== false)
                    }
                }
            }
            Label {
                objectName: "dmeBgHint"
                visible: _editorWin.bgHintNow
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: "Your chips are shown faintly. Use Move to Foreground to bring an item forward."
                color: Style.fg
                font.pixelSize: Style.dp(11)
            }
        }
    }


    Component {
        id: _cardComp
        DeviceMapCard {
            id: _card
            anchors.fill: parent
            deviceGuid: parent.dGuid
            title: _editorWin.displayName(parent.dGuid, parent.dName)
            pairLabel: parent.dPair
            editing: _editorWin.editing
            editorNodes: _editorWin.editing ? _editorWin.workNodes : _editorWin.liveNodes
            photoOverride: _editorWin.photoOverride
            onChipRowsChanged: _editorWin.deferReservoir()
            // Reset Shape gives a picture back its own proportions (07 S154).
            function giveAspectFn() {
                if (editorItem)
                    editorItem.imageAspectFn = function(rel) { return _hw.imageAspect(rel) }
            }
            onEditorItemChanged: giveAspectFn()
            Connections {
                target: _card.editorItem
                function onSelectedChanged() { _editorWin.deferSelected() }
                function onTickChanged() { _editorWin.resTick++ }
                function onChipMenuRequested(x, y) { _editorWin.openChipMenu(x, y) }
                function onFindNotPlaced(label, kind, hwId) { _editorWin.findInPool(label, kind, hwId) }
                function onEditPlaneChanged() { _editorWin.planeChanged() }
                function onShowFgFaintChanged() { _editorWin.keepPlaneView("bm-fg-faint") }
                function onBgViewHiddenChanged() { _editorWin.keepPlaneView("bm-bg-hidden") }
                function onBgViewOpacityChanged() { _editorWin.keepPlaneView("bm-bg-opacity") }
                function onSaveStyleRequested(kind, fieldsJson) { _editorWin.askStyleName(kind, fieldsJson) }
                function onRulerGuidesEdited() { _editorWin.guidesFromEditor() }
                function onOverlayImportRequested() { _overlayDialog.open() }
                function onChoosePictureRequested(nodeId) { _choosePictureDialog.pick(nodeId) }
                function onPastePictureRequested() { _editorWin.pastePicture() }
                function onColorPickRequested(field, hex) { _editorWin.openColorField(field, hex, null) }
                function onDrawToolChanged() { _editorWin.resTick++ }
                function onHistoryChanged() {
                    _editorWin.statusActed(false)
                    _editorWin.noteHistoryForFit()
                    _editorWin.deferHistory()
                }
                function onNodesChanged() { _editorWin.deferHistory() }
                function onMapPressed() {
                    _editorWin.statusActed(true)
                    _chipsSide.foldIfUnpinned()
                    _layersSide.foldIfUnpinned()
                }
                function onPrintAreaEdited(drawn) {
                    _editorWin.printArea = _card.editorItem.printArea
                    if (drawn)
                        _editorWin.setPrintAreaShown(true)
                    _editorWin.persistUi()
                    _editorWin.noteEditStep()
                }
                function onSeededChanged() { _editorWin.noteSeeded() }
            }
            // The right-click menu's additions (07 S136).
            Connections {
                target: _card.editorItem
                ignoreUnknownSignals: true
                function onShowInLayersRequested(id) { _editorWin.showInLayers(id) }
                function onPropertiesRequested() { _editorWin.showProperties() }
                function onFavouriteToggled(id) { _editorWin.toggleFavourite(id) }
                function onFavouriteRemoved(id) { _editorWin.removeFavourite(id) }
            }
            Component.onCompleted: {
                _cardLoader.item = _card
                giveAspectFn()
            }
            // A newer card may already be in use: only this one's own.
            Component.onDestruction: {
                if (_cardLoader.item === _card) {
                    _cardLoader.item = null
                    _editorWin.faceLive = false
                }
            }
        }
    }

    // The device's map: made again only when another device is
    // chosen (cardKey), not when devices come and go.
    Repeater {
        model: _editorWin.cardKey.length ? [_editorWin.cardKey] : []
        Loader {
            id: _slot
            anchors.fill: parent
            // This card's own device only: a card about to go must not work
            // the next device's chips out.
            property string dGuid: {
                var row = _editorWin.targetRow
                if (_editorWin.targetGuid + "|" + _editorWin.targetName !== modelData)
                    return ""
                return row && _editorWin.isTarget(row.guid, row.name) ? row.guid : _editorWin.targetGuid
            }
            property string dName: _editorWin.targetRow ? _editorWin.targetRow.name : _editorWin.targetName
            property string dPair: _editorWin.targetRow ? _editorWin.targetRow.pairLabel : ""
            sourceComponent: _editorWin.cardSource()
            // A card that fails to load ends its step too: none is left open.
            onStatusChanged: if (status === Loader.Error) _hw.responseEnd("card.create")
            onLoaded: {
                _hw.responseEnd("card.create")
                _cardLoader.item = item
                _editorWin.faceLive = true
                _editorWin.deferFace()
                _editorWin.carryCopy(item)
            }
        }
    }

    // A device with no module and no stick: its map is covered (Export
    // still draws it), and comes back by itself when the stick does.
    Rectangle {
        anchors.fill: parent
        visible: _editorWin.targetName.length > 0 && !_editorWin.mapShown
        z: 44
        color: Style.background
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            onWheel: (w) => { w.accepted = true }
        }
        JGText {
            anchors.centerIn: parent
            text: "Connect " + _editorWin.targetName + " to see its device map."
            opacity: 0.65
        }
    }

    // The stick isn't plugged in: its map can be edited all the same, and
    // an edit stays on screen when it is unplugged (07 S5, S8).
    NotConnectedNote {
        z: 45
        anchors.top: parent.top
        anchors.topMargin: Style.dp(8)
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width - Style.dp(32), implicitWidth)
        shown: _editorWin.notConnected
    }

    // Drop picture files anywhere on the map to add them as layers.
    DropArea {
        id: _pictureDrop
        anchors.fill: parent
        z: 40
        enabled: !!_editorWin._ed()
        keys: ["text/uri-list"]
        onEntered: (drag) => {
            drag.accepted = drag.hasUrls && _hw.hasPictureFiles(drag.urls)
        }
        onDropped: (drop) => {
            if (!drop.hasUrls)
                return
            if (_editorWin.dropPictures(drop.urls, drop.x, drop.y, _pictureDrop))
                drop.accept(Qt.CopyAction)
        }
        Rectangle {
            anchors.fill: parent
            visible: _pictureDrop.containsDrag
            color: "transparent"
            border.width: 3
            border.color: Style.info
            radius: 6
        }
    }

    QtObject {
        id: _cardLoader
        property var item: null
    }

    // The print area's frame: View > Show Print Area (07 S135).
    Binding {
        target: _editorWin._ed()
        property: "printAreaShown"
        // Only while editing (07 S86).
        value: _editorWin.printAreaOn && _editorWin.editing
        when: !!_editorWin._ed()
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: _editorWin._ed()
        property: "canPastePicture"
        value: _hw.clipboardHasImage
        when: !!_editorWin._ed()
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: _editorWin._ed()
        property: "clipboardSerial"
        value: _hw.clipboardSerial
        when: !!_editorWin._ed()
        restoreMode: Binding.RestoreNone
    }
    MouseArea {
        property string actionId: "deviceMap.chip.add"
        anchors.fill: parent
        z: 40
        visible: poolDrag
        hoverEnabled: true
        preventStealing: true
        acceptedButtons: Qt.LeftButton
        onPositionChanged: (m) => {
            poolX = m.x
            poolY = m.y
        }
        onReleased: (m) => dropPool(m.x, m.y)
        onCanceled: poolDrag = false
    }
}
