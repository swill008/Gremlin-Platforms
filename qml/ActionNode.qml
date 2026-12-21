// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Profile
import Gremlin.Menus
import Gremlin.Style
import "helpers.js" as Helpers
import "action_kinds.js" as ActionKinds


Item {
    id: _root

    property QtObject action
    property QtObject parentAction
    property string containerName
    property int itemSpacing : Style.dp(10)
    property bool compactMode: false
    property var inputItemModel
    // Containers (Tempo, Chain, Condition...) don't pass it on: a nested node
    // takes the enclosing node's, so editors like Map to Mouse know the input.
    property var inputBinding: _enclosingBinding()

    function _enclosingBinding() {
        for (var p = parent; p; p = p.parent) {
            if (p.inputBinding !== undefined)
                return p.inputBinding
        }
        return null
    }

    Component.onCompleted: ActionKinds.attach(_root, "node", [
        ActionKinds.press("editor.node.set.expanded", "Show or hide this action's editor",
            function(n, a) { n.setExpanded(a.value === undefined ? !n.expanded : !!a.value) },
            { args: [{ name: "value", type: "bool", required: false,
                       about: "Shown or hidden; leave it out to flip it." }],
              checked: function(n) { return n.expanded } }),
        ActionKinds.press("editor.node.remove", "Remove this action",
            function(n, a) { n.removeThis() },
            { enabled: function(n) { return n.canRemove() },
              reason: function(n) { return "This action cannot be removed here." } }),
        ActionKinds.press("editor.node.add.sibling", "Add action",
            function(n, a) { n.addSibling(a.kind) },
            { args: [{ name: "kind", type: "choice", required: true,
                       about: "The action to add, at the end of the list this one is in.",
                       choices: function(n) { return n.siblingKinds() } }],
              enabled: function(n) { return n.siblingKinds().length > 0 },
              reason: function(n) { return "No action can be added here." } }),
        ActionKinds.press("editor.node.move", "Move this action",
            function(n, a) { n.moveAfter(a.after) },
            { args: [{ name: "after", type: "string", required: true,
                       about: "The action it goes after (its label or name), in the same list." }] }),
        ActionKinds.press("editor.node.set.activateOnPress", "Activate on press",
            function(n, a) { n.setActivation("press", a.value) },
            { args: [{ name: "value", type: "bool", required: false,
                       about: "On or off; leave it out to flip the setting." }],
              checked: function(n) { return !!n.action.activateOnPress },
              enabled: function(n) { return n.activationShown() },
              reason: function(n) { return "This action's activation cannot be changed." } }),
        ActionKinds.press("editor.node.set.activateOnRelease", "Activate on release",
            function(n, a) { n.setActivation("release", a.value) },
            { args: [{ name: "value", type: "bool", required: false,
                       about: "On or off; leave it out to flip the setting." }],
              checked: function(n) { return !!n.action.activateOnRelease },
              enabled: function(n) { return n.activationShown() },
              reason: function(n) { return "This action's activation cannot be changed." } }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "node")


    // ---- The action's declared actions (editor.node.*) ----
    // The fold button's state is the backend's, so "expanded" is a property here.
    readonly property bool expanded: _foldButton.checked

    function setExpanded(v) {
        if (!(backend && _root.action))
            return
        _foldButton.checked = v
        backend.setIsActionExpanded(_root.action.id, _root.action.sequenceIndex, v)
    }

    function canRemove() {
        return !!(_root.compactMode && _root.inputItemModel && _root.inputBinding)
            || !!(parentAction && _root.action)
    }

    function removeThis() {
        if (_root.compactMode && _root.inputItemModel && _root.inputBinding)
            _root.inputItemModel.deleteActionSequnce(_root.inputBinding)
        else if (parentAction && _root.action)
            parentAction.removeAction(_root.action.sequenceIndex)
    }

    function siblingKinds() {
        return (parentAction && parentAction.compatibleActions) ? parentAction.compatibleActions : []
    }

    function addSibling(kind) {
        if (parentAction)
            parentAction.appendAction(kind, _root.containerName || "children")
    }

    // Puts this action after another in the same list (a drag's drop).
    function moveAfter(otherName) {
        var want = String(otherName).toLowerCase()
        var other = null
        for (var p = parent; p && !other; p = p.parent) {
            for (var i = 0; p.children && i < p.children.length; i++) {
                var c = p.children[i]
                if (c !== _root && c.action && c.moveAfter && c.action.rootActionId === _root.action.rootActionId
                        && String(c.action.actionLabel || c.action.name).toLowerCase() === want) {
                    other = c
                    break
                }
            }
        }
        if (!other)
            throw new Error("No action called '" + otherName + "' beside this one.")
        other.action.dropAction(String(_root.action.sequenceIndex), other.action.sequenceIndex, "append")
    }

    function activationShown() {
        return !!(_root.action && _root.action.actionBehavior === "button"
            && _root.action.canChangeActivation)
    }

    function setActivation(which, v) {
        if (which === "press")
            _trigger.pressChecked = v === undefined ? !_trigger.pressChecked : !!v
        else
            _trigger.releaseChecked = v === undefined ? !_trigger.releaseChecked : !!v
    }

    implicitHeight: _content.height

    Connections {
        target: action

        function onActionChanged()
        {
        }
    }

    function loadDynamicItem()
    {
        if (!_root.action) {
            return
        }
        let component = Qt.createComponent(
            Qt.resolvedUrl(_root.action.qmlPath)
        )

        if(component.status == Component.Ready ||
                component.status == Component.Error
        )
        {
            finishCreation();
        }
        else
        {
            component.statusChanged.connect(finishCreation);
        }

        function finishCreation()
        {
            if(component.status === Component.Ready)
            {
                destroyDynamicItem()
                _action.dynamicItem = component.createObject(
                    _action,
                    {
                        action: _root.action
                    }
                );

                _action.dynamicItem.Layout.fillWidth = true
            }
            else if(component.status === Component.Error)
            {
                console.log(
                    "This action couldn't load: ", component.errorString()
                );
            }

            component.destroy()
        }
    }

    function destroyDynamicItem()
    {
        if(_action.dynamicItem != null)
        {
            _action.dynamicItem.destroy()
        }
    }

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: _root.action && _root.action.depth > 1 ?
            _foldButton.width + _root.itemSpacing : _root.itemSpacing

        Drag.active: _dragArea.drag.active
        Drag.dragType: Drag.Automatic
        Drag.supportedActions: Qt.MoveAction
        Drag.proposedAction: Qt.MoveAction
        Drag.mimeData: {
            "text/plain": _root.action ? _root.action.sequenceIndex.toString() : "",
            "type": "action",
            "root": _root.action ? _root.action.rootActionId : ""
        }
        Drag.onDragFinished: function(action)
        {
            if(action === Qt.IgnoreAction)
            {
                signal.reloadCurrentInputItem();
            }
        }

        // One line when it fits; too narrow for the name box at a readable
        // width beside Activation, Activation goes onto a second line under
        // the name.
        GridLayout {
            id: _header

            // The column's width, not the grid's own (which grows to its least
            // width when that is wider).
            readonly property bool wide: !_activation.shown || _content.width >=
                _foldButton.implicitWidth - Style.dp(10) + _headerIcon.implicitWidth
                + Style.dp(120) + _activation.implicitWidth
                + (_feedbackIcon.visible ? _feedbackIcon.implicitWidth + columnSpacing : 0)
                + (_removeButton.visible ? _removeButton.implicitWidth + columnSpacing : 0)
                + 3 * columnSpacing

            Layout.fillWidth: true
            Layout.preferredHeight: wide ? _foldButton.height : -1
            Layout.bottomMargin: Style.dp(10)
            columns: 6
            columnSpacing: Style.dp(10)
            rowSpacing: Style.dp(4)

            IconButton {
                id: _foldButton

                checkable: true
                checked: backend && _root.action && backend.isActionExpanded(
                    _root.action.id,
                    _root.action.sequenceIndex
                )
                text: checked ? bsi.icons.folded : bsi.icons.unfolded

                Layout.row: 0
                Layout.column: 0
                Layout.alignment: Qt.AlignVCenter
                Layout.leftMargin: -Style.dp(10)

                actionId: "editor.node.set.expanded"

                onClicked: () => ActionKinds.run(_root, actionId, {value: checked})
            }

            Label {
                id: _headerIcon

                Layout.row: 0
                Layout.column: 1

                font.family: Style.iconFont
                font.pixelSize: Style.dp(24)

                text: _root.action ? _root.action.icon : ""
            }

            JGTextField {
                id: _headerLabel
                // One per action: named by the action's own id.
                objectName: _root.action ? "actionLabel_" + String(_root.action.id).replace(/[^A-Za-z0-9]/g, "") : ""

                Layout.row: 0
                Layout.column: 2
                Layout.minimumWidth: Style.dp(72)
                Layout.fillWidth: true

                text: _root.action ? _root.action.actionLabel : ""

                onTextEdited: () => {
                    if (_root.action) {
                        _root.action.actionLabel = text
                    }
                }
            }

            // Activation and its "off" note: beside the name, or under it.
            RowLayout {
                id: _activation

                readonly property bool shown: _root.action
                    && _root.action.actionBehavior === "button"
                    && _root.action.canChangeActivation

                visible: shown
                Layout.row: _header.wide ? 0 : 1
                Layout.column: _header.wide ? 3 : 2
                Layout.columnSpan: _header.wide ? 1 : 4
                Layout.alignment: Qt.AlignVCenter
                spacing: Style.dp(10)

                TriggerMode {
                    id: _trigger
                    node: _root
                    visible: _root.action && _root.action.actionBehavior === "button" &&
                        _root.action.canChangeActivation

                    Layout.alignment: Qt.AlignVCenter

                    pressChecked: _root.action && _root.action.activateOnPress
                    releaseChecked: _root.action && _root.action.activateOnRelease

                    onPressCheckedChanged: function() {
                        if (_root.action) {
                            _root.action.activateOnPress = pressChecked
                        }
                    }
                    onReleaseCheckedChanged: function() {
                        if (_root.action) {
                            _root.action.activateOnRelease = releaseChecked
                        }
                    }
                }

                // Both off is allowed (it pauses the action), but say so.
                Label {
                    visible: _root.action && _root.action.actionBehavior === "button"
                        && _root.action.canChangeActivation
                        && !_root.action.activateOnPress && !_root.action.activateOnRelease
                    Layout.alignment: Qt.AlignVCenter
                    text: "This action is off, so it never runs."
                    color: Style.warn
                    font.pixelSize: Style.dp(12)
                }
            }

            // Errors and warnings alike, by their own icon and colour (the
            // binding header does the same).
            Label {
                id: _feedbackIcon

                visible: _root.action && _root.action.userFeedback.length > 0
                Layout.row: 0
                Layout.column: 4

                font.family: Style.iconFont
                font.pixelSize: Style.dp(24)

                text: _root.action ? Helpers.determineHintIcon(_root.action.userFeedback) : ""
                color: _root.action ? Helpers.determineHintColor(_root.action.userFeedback) : Style.error

                HoverHandler {
                    onHoveredChanged: () => {
                        if (!_root.action) {
                            return
                        }
                        _hintsTooltip.parent = parent
                        _hintsTooltip.x = -_hintsTooltip.width - 5
                        _hintsTooltip.y = parent.height + 5
                        _hintsTooltip.hints = _root.action.userFeedback
                        _hintsTooltip.visible = hovered
                    }
                }
            }

            IconButton {
                id: _removeButton
                visible: !_root.compactMode
                Layout.row: 0
                Layout.column: 5

                text: bsi.icons.remove

                PointerTip { text: "Remove this action" }

                actionId: "editor.node.remove"
                onClicked: ActionKinds.run(_root, actionId)
            }
        }

        // An action other inputs use too: OK changes it for all of them.
        Label {
            visible: text !== ""
            text: _root.action ? _root.action.sharedWith : ""
            wrapMode: Text.WordWrap
            color: Style.warn
            font.pixelSize: Style.dp(12)

            Layout.fillWidth: true
            Layout.leftMargin: _headerIcon.x
            Layout.bottomMargin: Style.dp(6)
        }

        RowLayout {
            id: _action

            property var dynamicItem: null

            Layout.fillWidth: true
            Layout.leftMargin: _headerIcon.x

            visible: _foldButton.checked

            Binding {
                target: _action
                property: "implicitHeight"
                value: _action.dynamicItem === null ? 0 :
                    _action.dynamicItem.implicitHeight
                when: _action.dynamicItem !== null
            }

            Component.onCompleted: loadDynamicItem()
            Component.onDestruction: destroyDynamicItem()
        }

        Rectangle {
            color: "transparent"
            z: -1
            height: _root.action && _root.action.lastInContainer ? Style.dp(15) : 0
            Layout.fillWidth: true
        }
    }

    // What kind of action each is, for the Add sections: action_kinds.js,
    // shared with Options → Actions → Add Action Menu.

    // The action's right-click menu (Gremlin.Menus): the three actions used
    // most (the order set in Options) to add straight away, the rest by kind.
    function _menuModel() {
        var names = (parentAction && parentAction.compatibleActions) ? parentAction.compatibleActions : []
        var add = function(name) {
            return MenuModel.action(name, function() {
                ActionKinds.run(_root, "editor.node.add.sibling", {kind: name})
            }, true, { actionId: "editor.node.add.sibling" })
        }
        var quick = names.slice(0, 3).map(function(n) {
            return MenuModel.action("Add " + n, add(n).run, true, { actionId: "editor.node.add.sibling" })
        })
        var groups = { map: [], axis: [], logic: [], other: [] }
        for (var i = 3; i < names.length; i++)
            groups[ActionKinds.kindOf(names[i])].push(add(names[i]))
        var canDelete = !!(parentAction && action) || !!(compactMode && inputItemModel && inputBinding)
        return MenuModel.menu("action-node", action ? action.name : "Action", quick, [
            MenuModel.section("add-map", "Add: Map to", groups.map),
            MenuModel.section("add-axis", "Add: Axis and Hat", groups.axis),
            MenuModel.section("add-logic", "Add: Logic and Timing", groups.logic),
            MenuModel.section("add-other", "Add: Other", groups.other),
            MenuModel.section("remove", "Remove", [
                MenuModel.action("Delete", function() {
                    ActionKinds.run(_root, "editor.node.remove")
                }, canDelete, { danger: true, actionId: "editor.node.remove" })
            ])
        ])
    }

    ContextMenu {
        id: _actionMenu
        build: _root._menuModel
    }

    MouseArea {
        x: _content.x + _header.x
        y: _content.y + _header.y
        width: _header.width
        height: _header.height
        z: 4
        // Right-click only opens the context menu; its items have their own actions.
        property string noAction: "Only opens the context menu, whose items have their own actions."
        acceptedButtons: Qt.RightButton
        onClicked: (mouse) => _actionMenu.openAt(_header, mouse.x, mouse.y)
    }

    MouseArea {
        id: _dragArea

        // The drag moves this action; its action takes the place (S125).
        property string actionId: "editor.node.move"

        x: _header.x
        y: _header.y
        z: -1
        width: _header.width + Style.dp(20)
        height: _header.height

        drag.target: _content
        drag.axis: Drag.YAxis

        onPressed: function()
        {
            _content.grabToImage(function(result)
            {
                _content.Drag.imageSource = result.url
            })
        }
    }

    Loader {
        active: _root.action && _root.action.name !== "Root"

        sourceComponent: DragDropArea {
            y: (_action.visible ? _action.y + _action.height : _header.y +
                _header.height) - height/2 + itemSpacing/2

            target: _header
            validationCallback: function(drag) {
                return drag.getDataAsString("type") === "action" &&
                    _root.action &&
                    drag.getDataAsString("root") === _root.action.rootActionId
            }
            dropCallback: function(drop) {
                modelData.dropAction(drop.text, modelData.sequenceIndex, "append");
            }
        }
    }
}
