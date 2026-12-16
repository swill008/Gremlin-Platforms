// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: the Device Bindings page and every action.
// Written to claude/plans/help-style-guide.md: each topic opens with what
// it's for, then "How to", "What you see" and "Good to know" (empty sections
// left out).

.pragma library

var chapter = { id: "device-bindings-actions", title: "Device Bindings and actions" }

function _how(items) {
    return "<h4>How to</h4><ol><li>" + items.join("</li><li>") + "</li></ol>"
}

function _see(items) {
    return "<h4>What you see</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _good(items) {
    return "<h4>Good to know</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _link(id, title) {
    return "<a href=\"topic:device-bindings-actions-" + id + "\">" + title + "</a>"
}

function topics() {
    var page = "Device Bindings page"
    var actions = "Actions"
    var questions = "Common questions"
    return [
        // ---- Device Bindings page ----
        {
            id: "device-bindings-actions-device-bindings-page",
            section: page,
            title: "The Device Bindings page",
            body: "<p>The Device Bindings page lists one device's inputs and the actions on each. It works like the <a href=\"topic:logical-device-about\">Logical Device</a> page, with the same Find bar, list, menus and action editor.</p>"
                + _how([
                    "Double-click a card on <a href=\"topic:home-devices-home\">Home</a>, or choose <b>View › Device Bindings</b> <a href=\"show:menu/View/Device Bindings\">Show me ›</a>.",
                    "Pick the mode you want to edit in the <b>Mode</b> box on the mode bar <a href=\"show:modebar\">Show me ›</a>.",
                    "Click an input's row to open all its actions in the editor beside the list.",
                    "Click an action's row to open only that action."
                ])
                + _see([
                    "Click the device's name (the small arrow beside it) to open a list of the devices, and pick one. The arrows beside the title still step to the previous or next device.",
                    "While the action pane is open, its title is followed by the mode it belongs to, in small grey letters, for example \"in Default mode\".",
                    "Each input's row shows its <b>Note</b>. The rows under it show each action and where it sends: a vJoy output, keys, a mode or a file.",
                    "After the input's name, <b>Bindings [2]</b> gives the count in this mode. A box follows for each target, for example [vJoy 1 · Button 1].",
                    "The boxes line up in one column. If they don't all fit, the row ends with \"…\": point at it to see them all.",
                    "A row with nothing bound shows no Bindings count."
                ])
                + _good([
                    "The page lists only the inputs ticked in the device's <b>Module Setup…</b>. You add or remove inputs there, not here.",
                    "With no inputs ticked, the page says so. Right-click the page and choose Module Setup… to tick some.",
                    "<b>OK</b> puts an action in the open profile. It is written to disk when you choose <b>File › Save Profile</b> <a href=\"show:menu/File/Save Profile\">Show me ›</a>.",
                    "Groups, order and custom names are kept in the device's <a href=\"topic:home-devices-module-files\">module file</a>, so every profile shows them. See " + _link("layout", "Group, order and name inputs") + ".",
                    "With <b>Show LED dots</b> and <b>Show live bars</b> on, a pressed input lights its row and the list jumps to it.",
                    "To change what each row shows, see " + _link("appearance-details", "Choose the details on groups and rows") + ".",
                    "The <b>Keyboard</b> card opens its own page. See " + _link("keyboard-page", "Set up keyboard keys") + ".",
                    "A vJoy or Xbox card opens its <b>Output View</b> instead. See " + _link("output-view", "Output View") + "."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-filter", "device-bindings-actions-layout",
                      "device-bindings-actions-menus", "modes-mode-box", "device-bindings-actions-appearance"]
        },
        {
            id: "device-bindings-actions-layout",
            section: page,
            title: "Group, order and name inputs",
            body: "<p>Groups, order and names keep a long list of inputs easy to find. They work as on the <a href=\"topic:logical-device-group-controls\">Logical Device</a> page.</p>"
                + _how([
                    "To rename an input, right-click it and choose <b>Rename</b>. Module Setup shows the same name.",
                    "To remove a custom name, right-click and choose <b>Row › Clear Name</b>. It asks first; the system name stays.",
                    "To group inputs, select them, right-click and open <b>Group</b>. Type a new name in <b>Group as</b>, or pick a group under <b>Move to</b>.",
                    "To add, move or delete groups, use <b>Groups</b> in the right-click menu.",
                    "To move an input, drag it by its handle. Drag a group by its header.",
                    "To sort, right-click, open <b>Order</b> and choose <b>By System Name</b>, <b>By Your Name</b> or <b>Group Names A to Z</b>."
                ])
                + _good([
                    "Deleting a group keeps its inputs. They move to <b>Ungrouped</b>.",
                    "These changes are saved when you save the profile (<b>Ctrl+S</b>). Until then the title shows <b>*</b>.",
                    "<b>Discard</b> in the save-changes box drops them.",
                    "They are kept in the device's module file, so every profile shows the same groups, order and names.",
                    "If the device's inputs or layout change somewhere else before you save, that newer version wins. A note says your unsaved changes for the device were dropped.",
                    "This can happen through History Restore, the Device Library, Export / Import Device or Module Setup.",
                    "Changing only the device's image or device map keeps your changes.",
                    "<b>Undo</b> takes these changes back too. See " + _link("undo", "Undo a change on the Device Bindings page") + "."
                ]),
            related: ["device-bindings-actions-device-bindings-page", "device-bindings-actions-menus",
                      "device-bindings-actions-undo", "logical-device-group-controls"]
        },
        {
            id: "device-bindings-actions-menus",
            section: page,
            title: "Device Bindings page menus",
            body: "<p>What each right-click menu on the Device Bindings page holds. The Logical Device, Keyboard and OSC pages share the same menus.</p>"
                + "<h4>What you see</h4>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Right-click on</th><th align=\"left\">Menu items</th></tr>"
                + "<tr><td>Empty space</td><td><b>Module Setup…</b>, <b>Appearance…</b>, <b>Groups</b> (<b>New Group</b>), <b>Order</b></td></tr>"
                + "<tr><td>An input</td><td><b>Add Action</b>, <b>Rename</b>, <b>History</b>, <b>Row</b> (<b>Clear Name</b>, <b>Delete actions…</b>), <b>Group</b> (<b>Group as</b>, <b>Move to</b>); on an axis also <b>Sensitivity…</b></td></tr>"
                + "<tr><td>A group header</td><td><b>Rename Group</b>, <b>Groups</b> (<b>Move Group Up</b>, <b>Move Group Down</b>, <b>Delete Group</b>)</td></tr>"
                + "<tr><td>An action row</td><td><b>Open</b>, <b>Delete</b></td></tr>"
                + "</table>"
                + _good([
                    "<b>Undo</b> and <b>Redo</b> are always beside the menu's title.",
                    "<b>Delete actions…</b> asks first. The red <b>Delete Actions</b> removes every action on that input in this mode; the input stays.",
                    "Delete actions… isn't offered for the input open in the editor.",
                    "With several inputs selected, the menu's title counts them. Add Action, Rename and History are left out.",
                    "<b>History</b> opens <a href=\"topic:tools-history\">History</a> showing only that input in this mode.",
                    "<b>Sensitivity…</b> opens the " + _link("sensitivity-window", "Sensitivity window") + " for that axis. It is hidden while the profile runs."
                ]),
            related: ["device-bindings-actions-layout", "device-bindings-actions-delete-action", "logical-device-menus",
                      "device-bindings-actions-sensitivity-window"]
        },
        {
            id: "device-bindings-actions-filter",
            section: page,
            title: "Filter the inputs",
            body: "<p>The <b>Find</b> bar above the list shows only the inputs you want to see.</p>"
                + _how([
                    "Type a system name, a custom name or a group name. <b>Ctrl+F</b> jumps to the box.",
                    "To show one kind of input, set the type box from <b>All inputs</b> to <b>Buttons</b>, <b>Axes</b> or <b>Hats</b>.",
                    "To clear the typing, choose <b>×</b> or press <b>Esc</b>."
                ])
                + _see([
                    "A line under the box says how many inputs are found.",
                    "The action box <b>Type</b> shows inputs with one kind of action, such as Map to vJoy, Macro or Change Mode.",
                    "The <b>Output</b> box shows inputs that send to one place. It lists only the places in use.",
                    "<b>Ungrouped</b> shows only inputs that aren't in a group.",
                    "<b>No bindings in this mode</b> shows only inputs with nothing bound.",
                    "<b>Binding output not found</b> shows only inputs that send to an output that isn't there. Their action rows show a red <b>⚠</b>: point at it to see why.",
                    "<b>Clear</b> resets every Find filter: the typing, the type box, the ticks and the Type and Output boxes."
                ])
                + _good([
                    "When nothing matches, the page says so. Choose <b>Clear Filters</b>, or Clear on the bar, to show everything again."
                ]),
            related: ["device-bindings-actions-device-bindings-page", "device-bindings-actions-add-action"]
        },
        {
            id: "device-bindings-actions-add-action",
            section: page,
            title: "Add an action to an input",
            body: "<p>An action says what an input does when you use it: press a button, move an axis or push a hat.</p>"
                + _how([
                    "Open the device's Device Bindings page.",
                    "Right-click the input's row and choose <b>Add Action</b>. The action editor opens beside the list.",
                    "Choose the action and set it up.",
                    "Choose <b>OK</b>.",
                    "To keep it on disk, choose <b>File › Save Profile</b> <a href=\"show:menu/File/Save Profile\">Show me ›</a> (<b>Ctrl+S</b>)."
                ])
                + _good([
                    "<b>Close pane after OK</b> closes the editor after OK. Drag the editor's left edge to make it wider.",
                    "If the editor has unsaved changes and you open another input or action, a box asks first:<ul>"
                        + "<li><b>Save</b> keeps the changes.</li>"
                        + "<li><b>Discard</b> drops them.</li>"
                        + "<li><b>Cancel</b> stays on the input you were editing.</li></ul>",
                    "Leaving the page asks the same.",
                    "If you switch modes while the editor is open, the editor stays on its mode. OK saves to that mode.",
                    "If that mode is deleted, the editor closes and a notice says why.",
                    "While the profile runs, you can't edit actions. <b>Run</b> asks first when the editor has changes."
                ]),
            related: ["device-bindings-actions-choose-action", "device-bindings-actions-right-click",
                      "device-bindings-actions-delete-action", "device-bindings-actions-undo"]
        },
        {
            id: "device-bindings-actions-right-click",
            section: page,
            title: "Add an action from the right-click menu",
            body: "<p>Right-click an action in the editor to add another action beside it.</p>"
                + _see([
                    "The first three items are the top three actions in your <b>Actions offered</b> list <a href=\"show:option/Actions offered\">Show me ›</a>.",
                    "The rest are grouped under <b>Add: Map to</b>, <b>Add: Axis and Hat</b>, <b>Add: Logic and Timing</b> and <b>Add: Other</b>.",
                    "<b>Delete</b> removes the action."
                ])
                + _good([
                    "Actions offered sets the order here and in the <b>Add Action</b> list."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-choose-action"]
        },
        {
            id: "device-bindings-actions-bindings",
            section: page,
            title: "Arrange the bindings on an input",
            body: "<p>An input can have more than one binding, each with its own actions.</p>"
                + _how([
                    "To label a binding, type a <b>Note</b> in its header. It shows on the input's row.",
                    "To change the order, drag a binding by its handle.",
                    "To remove a binding, choose the remove button in its header.",
                    "If it has actions, a box says how many go with it. Choose the red <b>Remove Binding</b> to confirm."
                ])
                + _good([
                    "Removing a binding can't be undone.",
                    "Each action has its own label box. If you leave it blank, no label shows.",
                    "On a button, some actions have switches for press and release. With both off, the action never runs and says so."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-treat-as"]
        },
        {
            id: "device-bindings-actions-treat-as",
            section: page,
            title: "Treat an axis or hat as a button",
            body: "<p><b>Treat as</b> in a binding's header lets an axis or a hat run button actions. A button or a key has no Treat as.</p>"
                + _how([
                    "Choose <b>Treat as</b> <b>Button</b>. Add Action now offers the button actions.",
                    "For an axis, set the range in <b>Activate between</b>. Entering the range presses; leaving it releases.",
                    "Set <b>when entered from</b>: <b>Anywhere</b>, <b>Above</b> (from higher values only) or <b>Below</b> (from lower values only).",
                    "For a hat, tick the directions under <b>Activate on</b>. Any of them presses the button."
                ])
                + _good([
                    "To go back, choose Treat as <b>Axis</b> or <b>Hat</b>.",
                    "If the binding has actions, changing Treat as asks first and says how many actions it removes.",
                    "Choose the red <b>Change and Remove</b> to go ahead. This can't be undone.",
                    "An axis already inside the range when you choose <b>Run</b> gives no press until it leaves and comes back."
                ]),
            related: ["device-bindings-actions-bindings", "device-bindings-actions-choose-action"]
        },
        {
            id: "device-bindings-actions-safety-net",
            section: page,
            title: "Unfinished actions and recovery copies",
            body: "<p>An action with a problem shows a warning or error icon on its row. Point at the icon to see why.</p>"
                + _see([
                    "A warning: the action still runs.",
                    "An error: the action is not finished. <b>Run</b> skips it.",
                    "When you save, an <b>Unfinished Actions</b> box lists them, each with its first error. They won't be saved.",
                    "Choose <b>Save without them</b> to save the rest, or <b>Cancel</b> to go back and finish them."
                ])
                + "<h4>Unsaved edits after the program closed unexpectedly</h4>"
                + "<p>While a profile has unsaved changes, the program saves a recovery copy about once a minute. This works for a new, never-saved profile too.</p>"
                + "<p>If the program closed with unsaved changes, <b>Unsaved Edits Found</b> appears the next time you open that profile or start the program. It names the profile and when the edits were made.</p>"
                + "<ul>"
                + "<li><b>Restore</b> opens the edits. Save the profile to keep them.</li>"
                + "<li><b>Discard</b> deletes them.</li>"
                + "<li><b>Not now</b> keeps them to be offered again later.</li>"
                + "</ul>"
                + _good([
                    "Recovery copies are in the recovery folder inside the data folder (<b>File › Open Data Folder</b> <a href=\"show:menu/File/Open Data Folder\">Show me ›</a>).",
                    "Saving, Discard or closing the program normally deletes the copy.",
                    "A Play Sound or Load Profile action whose file is missing is kept with a warning. It does nothing until the file is back.",
                    "A profile that names an action that is no longer in it still opens. A message says how many actions were left out and names them. The file changes only when you save.",
                    "The red or yellow icon on an action goes as soon as you fix the field. You don't need to choose OK first.",
                    "A profile with an action this program doesn't know still opens. A message names the action; it is kept as it was but does nothing."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-q-not-kept",
                      "device-bindings-actions-play-sound", "device-bindings-actions-load-profile"]
        },
        {
            id: "device-bindings-actions-delete-action",
            section: page,
            title: "Delete an action",
            body: "<p>Deleting an action takes it off the input in the current mode only.</p>"
                + _how([
                    "Open the device's Device Bindings page.",
                    "Right-click the action's row and choose <b>Delete</b>.",
                    "A box asks first. Choose the red <b>Delete Action</b>."
                ])
                + _good([
                    "<b>Enter</b> and <b>Esc</b> both cancel, so you can't delete by accident.",
                    "If the editor is open on that input with unsaved changes, the box says so. Deleting closes the editor and drops them.",
                    "To delete every action of an input in this mode, right-click the input and choose <b>Row › Delete actions…</b>.",
                    "To take a delete back, see " + _link("undo", "Undo a change on the Device Bindings page") + ".",
                    "The profile on disk changes only when you save it."
                ]),
            related: ["device-bindings-actions-undo", "device-bindings-actions-add-action", "device-bindings-actions-menus"]
        },
        {
            id: "device-bindings-actions-undo",
            section: page,
            title: "Undo a change on the Device Bindings page",
            body: "<p><b>Undo</b> and <b>Redo</b> step back and forward through what OK and Delete changed. They also cover changes to groups, order and names.</p>"
                + _how([
                    "Choose Undo or Redo under the Find bar, or beside the right-click menu's title.",
                    "Or press <b>Ctrl+Z</b> to undo, and <b>Ctrl+Y</b> or <b>Ctrl+Shift+Z</b> to redo."
                ])
                + _see([
                    "Beside the buttons, \"Last change\" names the newest change. After an Undo it reads \"Undone\".",
                    "Point at a button to see the change it takes back or does again."
                ])
                + _good([
                    "Undo and Redo don't work while an action is open in the editor. Choose <b>OK</b> or close the editor first.",
                    "They don't work while the profile runs either.",
                    "Opening another device clears every step. Loading another profile keeps the steps for groups, order and names.",
                    "If a change can't be undone, it stays in the list and a notice says so.",
                    "Saved changes are also kept in <a href=\"topic:tools-history\">History</a> (<b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a>)."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-delete-action", "tools-history"]
        },
        {
            id: "device-bindings-actions-keyboard-page",
            section: page,
            title: "Set up keyboard keys",
            body: "<p>The <b>Keyboard</b> page lists the keys you added and the actions on each. It works like the Device Bindings page, with the same Find bar, menus, action editor and Undo.</p>"
                + _how([
                    "Double-click the Keyboard card on Home.",
                    "Choose <b>Add Key…</b> on the Find bar, then press the key. Hold <b>Esc</b> to stop.",
                    "Click the key's row to open its actions, or right-click it and choose <b>Add Action</b>.",
                    "Set up the action and choose <b>OK</b>."
                ])
                + _good([
                    "Add Key… is also in the right-click menu, under <b>Add Inputs</b>.",
                    "The keys you add are kept in the Keyboard's module file, so every profile lists them, with or without actions.",
                    "The key list, groups, order and names are saved when you save the profile.",
                    "To delete a key, right-click it and choose <b>Key › Delete</b>. It asks first; choose the red <b>Delete Key</b>.",
                    "This removes the key's actions in this mode. A key with no actions left in any mode leaves the list.",
                    "Delete shows only on a key with actions in this mode, or with no actions at all.",
                    "To name a key, right-click it and choose <b>Rename</b>. <b>Key › Clear Name</b> removes the name.",
                    "The key's <b>Note</b> shows on its row.",
                    "<b>Order</b> offers <b>By Key Name</b>, <b>By Your Name</b> and <b>Group Names A to Z</b>. See " + _link("layout", "Group, order and name inputs") + ".",
                    "Undo covers OK, Delete, Add Key and changes to groups, order and names. See " + _link("undo", "Undo a change on the Device Bindings page") + "."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-map-to-keyboard",
                      "device-bindings-actions-layout", "device-bindings-actions-menus"]
        },
        {
            id: "device-bindings-actions-output-view",
            section: page,
            title: "Output View",
            body: "<p>A vJoy or Xbox output device opens its <b>Output View</b> instead of a Device Bindings page. It shows, live, what the output module sends.</p>"
                + "<p>You don't edit bindings here. To change one, open the input device's Device Bindings page.</p>"
                + _see([
                    "On a vJoy card: each output and what sends to it.",
                    "On the Xbox card: one section for each Xbox pad that is on and bound.",
                    "Each Xbox section shows the pad's live image, the devices that drive it, and what sends to each Xbox control."
                ])
                + _good([
                    "An action sending to an output that isn't ticked in Output Module Setup shows <b>(not claimed)</b>. Nothing is sent to that output."
                ]),
            related: ["device-bindings-actions-device-bindings-page", "device-bindings-actions-appearance",
                      "device-bindings-actions-map-to-vjoy", "device-bindings-actions-map-to-xbox"]
        },
        {
            id: "device-bindings-actions-appearance",
            section: page,
            title: "Change how a page looks",
            body: "<p>Appearance changes how a page looks, never what it does.</p>"
                + _how([
                    "Choose <b>Appearance…</b>. On a list page it is on the bar under the toolbar and in the right-click menu.",
                    "Change the sections you want. Changes show at once.",
                    "<b>Open All</b> and <b>Close All</b> expand or fold the sections.",
                    "Choose <b>Save Appearance</b> to keep the changes."
                ])
                + "<h4>What you see</h4>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Section</th><th align=\"left\">What it changes</th></tr>"
                + "<tr><td><b>Shown</b></td><td>Which parts of the page show</td></tr>"
                + "<tr><td><b>Group details</b></td><td>The line under each group's name (see " + _link("appearance-details", "Choose the details on groups and rows") + ")</td></tr>"
                + "<tr><td><b>Row details</b></td><td>What each input's row shows after its name</td></tr>"
                + "<tr><td><b>Bindings</b></td><td>The Bindings count and target boxes: sizes, fonts, colors, border, corners and spacing</td></tr>"
                + "<tr><td><b>Live</b></td><td>The LED dots and live bars (Device Bindings page only)</td></tr>"
                + "<tr><td><b>Handles</b></td><td>The drag handles</td></tr>"
                + "<tr><td><b>List</b></td><td>The list as a whole</td></tr>"
                + "<tr><td><b>Rows</b></td><td>Alignment and width of the rows, and the space between groups</td></tr>"
                + "<tr><td><b>Group</b>, <b>Parent Row</b>, <b>Action Row</b></td><td>Row size, padding and colors</td></tr>"
                + "<tr><td><b>Text</b></td><td>The text</td></tr>"
                + "<tr><td><b>Selection</b></td><td>How a selected row looks</td></tr>"
                + "</table>"
                + "<p>Group details, Row details and Bindings aren't on the Xbox Output View.</p>"
                + "<h4>A look for each device</h4>"
                + "<ul>"
                + "<li>Each list page keeps its own look in the program's settings: Device Bindings, Logical Device, Keyboard, OSC and the Xbox Output View.</li>"
                + "<li>On Device Bindings, each device can have its own look. A device without one uses the shared Device Bindings look.</li>"
                + "<li>Save Appearance saves the look for the device shown.</li>"
                + "<li><b>Apply to all devices</b> makes the shown look the shared one, and clears every device's own look.</li>"
                + "<li><b>Copy from device…</b> loads the shared look or another device's look into the panel. Nothing is saved until you choose Save Appearance.</li>"
                + "</ul>"
                + "<h4>Output View</h4>"
                + "<p>An Output View's look is saved in that device's <a href=\"topic:home-devices-module-files\">module file</a>. Its sections are <b>Screen</b>, <b>Layout</b>, <b>Pads</b>, <b>Meters</b>, <b>Buttons</b> and <b>Colors</b>.</p>"
                + _good([
                    "<b>Reset Appearance</b> (red) goes back to the program's default look.",
                    "On Device Bindings, Reset Appearance resets only the device shown.",
                    "On an Output View, <b>Copy Appearance from…</b> copies another output device's look.",
                    "After a reset or a copy, choose Save Appearance to keep it.",
                    "When the window is too narrow for the list, the editor and the panel side by side, the panel closes. Choose Appearance… to open it again.",
                    "Closing the panel with unsaved changes asks first."
                ]),
            related: ["device-bindings-actions-appearance-details", "device-bindings-actions-device-bindings-page",
                      "device-bindings-actions-output-view", "logical-device-appearance"]
        },
        {
            id: "device-bindings-actions-appearance-details",
            section: page,
            title: "Choose the details on groups and rows",
            body: "<p>In <b>Appearance…</b>, <b>Group details</b> and <b>Row details</b> choose the extra facts the list shows. Counts are for the mode shown.</p>"
                + "<h4>Group details</h4>"
                + "<p>These set what the line under each group's name shows. Details use the Bindings count's style, in [brackets] when <b>Brackets</b> is on.</p>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Setting</th><th align=\"left\">Shows</th><th align=\"left\">On by default</th></tr>"
                + "<tr><td><b>Controls by type</b></td><td>29 buttons · 6 axes · 1 hat</td><td>Yes</td></tr>"
                + "<tr><td><b>Bindings by type</b></td><td>[30 bindings] after each type</td><td>Yes</td></tr>"
                + "<tr><td><b>No bindings</b></td><td>[1 with no bindings]</td><td>No</td></tr>"
                + "<tr><td><b>Binding output not found</b></td><td>[1 binding output not found], in the warning color</td><td>No</td></tr>"
                + "<tr><td><b>Output devices</b></td><td>[outputs: vJoy 1, Xbox 360 1]</td><td>No</td></tr>"
                + "<tr><td><b>Action types</b></td><td>[30 Map to vJoy, 2 Macro]</td><td>No</td></tr>"
                + "<tr><td><b>Custom names</b></td><td>[5 custom names]</td><td>No</td></tr>"
                + "<tr><td><b>Other modes</b></td><td>[also in mode Combat]</td><td>No</td></tr>"
                + "<tr><td><b>Wrap details</b></td><td>On: a long line wraps. Off: one line ending \"…\"; point at it to see all.</td><td>No</td></tr>"
                + "<tr><td><b>Hide empty</b></td><td>Leaves out details that are 0. The type itself still shows.</td><td>No</td></tr>"
                + "</table>"
                + "<p>Example with the first three on: 29 buttons [30 bindings] · 6 axes [6 bindings] · [1 with no bindings]</p>"
                + "<h4>Row details</h4>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Setting</th><th align=\"left\">Shows</th><th align=\"left\">On by default</th></tr>"
                + "<tr><td><b>Bindings and targets</b></td><td>Bindings [2] and a box for each target</td><td>Yes</td></tr>"
                + "<tr><td><b>Action types</b></td><td>[Map to vJoy, Map to Xbox]</td><td>No</td></tr>"
                + "<tr><td><b>Binding output not found</b></td><td>[binding output not found], in the warning color</td><td>No</td></tr>"
                + "<tr><td><b>Other modes</b></td><td>[also in mode Combat]</td><td>No</td></tr>"
                + "<tr><td><b>System name</b></td><td>[system name: Button 5], only on rows with a custom name</td><td>No</td></tr>"
                + "<tr><td><b>Has a condition</b></td><td>[has a condition]</td><td>No</td></tr>"
                + "<tr><td><b>No bindings</b></td><td>[no bindings], only on rows with none</td><td>No</td></tr>"
                + "<tr><td><b>Wrap details</b></td><td>On: a long row wraps. Off: one line ending \"…\"</td><td>No</td></tr>"
                + "</table>"
                + "<h4>Words used</h4>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Word</th><th align=\"left\">Means</th></tr>"
                + "<tr><td><b>Binding output not found</b></td><td>The output a binding sends to isn't there. The device is missing or turned off, or doesn't have that button or axis.</td></tr>"
                + "<tr><td><b>No bindings</b></td><td>Nothing is bound in the mode shown.</td></tr>"
                + "<tr><td><b>Custom name</b></td><td>A name you give a control.</td></tr>"
                + "<tr><td><b>System name</b></td><td>The control's own name.</td></tr>"
                + "</table>"
                + _good([
                    "To hide the Bindings count and boxes, turn off Bindings and targets in Row details.",
                    "Group details and Row details aren't on the Xbox Output View."
                ]),
            related: ["device-bindings-actions-appearance", "device-bindings-actions-device-bindings-page",
                      "device-bindings-actions-filter"]
        },

        // ---- Actions ----
        {
            id: "device-bindings-actions-choose-action",
            section: actions,
            title: "Choose an action",
            body: "<p><b>Add Action</b> lists the actions that suit the input type: axis, button, hat or key.</p>"
                + _see([
                    "Most actions do one thing, such as " + _link("map-to-vjoy", "Map to vJoy") + " or " + _link("map-to-keyboard", "Map to Keyboard") + ".",
                    "Some actions hold other actions, for example Condition, Chain, Double Tap and Split Axis. Add that action first, then the actions it runs inside it.",
                    "The others that hold actions are Tempo, Smart Toggle, Merge Axis, Dual Axis Deadzone, Axis Delta and Hat as Buttons."
                ])
                + _good([
                    "<b>Actions offered</b> <a href=\"show:option/Actions offered\">Show me ›</a> in <a href=\"topic:options-profile-options\">Options</a> sets the order of the list. It can also hide actions you never use.",
                    "<b>Map to vJoy</b> is listed only when at least one vJoy device can be an output.",
                    "An action that holds others can't be dragged into one of its own actions. The drop is refused and the action stays where it was."
                ]),
            related: ["device-bindings-actions-add-action", "device-bindings-actions-right-click", "device-bindings-actions-reference", "options-profile-options"]
        },
        {
            id: "device-bindings-actions-map-to-vjoy",
            section: actions,
            title: "Map to vJoy",
            body: "<p>Sends the input to a vJoy axis, button or hat. vJoy is a virtual joystick driver that games read like a real stick.</p>"
                + _how([
                    "Pick the vJoy device, by its output module name, then the output.",
                    "For an axis, choose <b>Absolute</b> (the vJoy axis follows the input) or <b>Relative</b>.",
                    "<b>Relative</b> moves the vJoy axis steadily while the input is held off-center. <b>Speed</b> sets how fast.",
                    "For a button, tick <b>Invert activation</b> if you want pressed and released swapped."
                ])
                + _good([
                    "If you switch to another vJoy device, the same output is kept if that device has it ticked. If not, the first ticked output of the same kind is picked.",
                    "A new Map to vJoy starts on the first ticked output this mode doesn't use yet. When all are used, it starts on the first one.",
                    "The output list offers only outputs that are ticked in Output Module Setup and that the vJoy device really has.",
                    "A Relative axis stops when the input rests for 1 second, or when something else moves that vJoy axis.",
                    "If two inputs hold the same vJoy button, it stays pressed until both have let go. Only Map to vJoy actions count this way: a macro or script that sets the button lets it go at once.",
                    "If the vJoy driver itself fails while a script or a Condition uses it, an error box says <b>Error encountered with vJoy.</b> with the reason, and the profile pauses. Map to vJoy and macro steps only write it to the log. An output that is missing or not ticked is not an error: it reads as neutral.",
                    "An output that can't be sent shows in red, for example <b>⚠ Button 57</b>. Point at it to see why.",
                    "To fix it, pick another output from the list. Or tick that output in <a href=\"topic:home-devices-vjoy-output\">Output Module Setup</a> <a href=\"show:menu/Tools/Device Setup/Output Module Setup\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-map-to-xbox", "device-bindings-actions-map-to-logical-device",
                      "home-devices-vjoy-output", "device-bindings-actions-q-vjoy-not-claimed"]
        },
        {
            id: "device-bindings-actions-map-to-xbox",
            section: actions,
            title: "Map to Xbox",
            body: "<p>Sends the input to a virtual Xbox 360 controller. There is nothing to tick in Module Setup.</p>"
                + _how([
                    "In <b>Xbox</b>, pick the pad. It lists the pads turned on in <b>Xbox Setup</b>, and the pad this action already uses.",
                    "In <b>Target</b>, pick the Xbox control. It lists only the controls that suit the input.",
                    "For an axis on a trigger, choose <b>Full axis</b> or <b>Upper half</b>.",
                    "For a button, tick <b>Invert activation</b> if you want pressed and released swapped."
                ])
                + _see([
                    "Pad 1 is Xbox 360 Controller.",
                    "An axis drives sticks and triggers. A button or key drives buttons and triggers. A hat drives the D-pad, buttons and sticks.",
                    "<b>Full axis</b> uses the whole axis travel for the trigger.",
                    "<b>Upper half</b> uses only center to full, so the trigger is released at center."
                ])
                + _good([
                    "A button, key or hat on a trigger pulls it fully while pressed. A hat on a stick moves it in the hat's direction.",
                    "If a saved target doesn't suit the input any more, it stays in the list and keeps working.",
                    "A pad that is off in Xbox Setup shows a red ⚠ and isn't sent to. Turn it on there, or pick another pad.",
                    "Map to Xbox needs the <b>ViGEmBus</b> driver. Without it, the action shows a warning and stays in the profile. See <a href=\"topic:home-devices-xbox-output\">Xbox output module</a>.",
                    "To send a Logical Device control to Xbox, see <a href=\"topic:logical-device-send-to-xbox-vjoy\">Send a control to Xbox or vJoy</a>."
                ]),
            related: ["device-bindings-actions-map-to-vjoy", "logical-device-send-to-xbox-vjoy", "home-devices-xbox-output"]
        },
        {
            id: "device-bindings-actions-map-to-logical-device",
            section: actions,
            title: "Map to Logical Device",
            body: "<p>Sends the input to a control on the Logical Device, the program's own virtual device.</p>"
                + _how([
                    "Pick a Logical Device control of the same type.",
                    "For an axis, choose <b>Absolute</b> or <b>Relative</b>. With Relative, <b>Speed</b> sets how fast it moves.",
                    "For a button, tick <b>Invert activation</b> if you want pressed and released swapped."
                ])
                + _good([
                    "If two inputs hold the same Logical Device button, it stays pressed until both have let go, and so does everything it drives. Only Map to Logical Device actions count this way: a macro that releases the button lets it go at once.",
                    "<b>Assign Hardware</b> on the Logical Device page creates these actions for you (<b>Tools › Mapping › Logical Device</b> <a href=\"show:menu/Tools/Mapping/Logical Device\">Show me ›</a>).",
                    "On a Logical Device control, you can't send the control to itself, so the list leaves it out.",
                    "If it is the only control of its type, a new control is made for the action.",
                    "A saved action that sends a control to itself shows that control, marked as blocked. It does nothing at Run; pick another control.",
                    "A loop between controls is stopped. See <a href=\"topic:logical-device-q-loop\">Why was a loop between controls stopped?</a>"
                ]),
            related: ["logical-device-assign-hardware", "logical-device-about", "logical-device-q-loop"]
        },
        {
            id: "device-bindings-actions-map-to-keyboard",
            section: actions,
            title: "Map to Keyboard",
            body: "<p>Holds keys down while the input is held, and lets go when the input is released.</p>"
                + _how([
                    "Choose <b>Record Keys</b>.",
                    "Press the keys for the <b>Key Combination</b>."
                ])
                + _good([
                    "Shift, Ctrl, Alt and Win are pressed first. The other keys follow in the order you pressed them.",
                    "The keys are pressed once and don't repeat while you hold the input. For a key that repeats, use a " + _link("macro", "Macro") + " with Repeat Mode <b>Hold</b>.",
                    "The keys go out at once, even while an Exclusive macro is playing."
                ]),
            related: ["device-bindings-actions-macro", "device-bindings-actions-keyboard-page"]
        },
        {
            id: "device-bindings-actions-map-to-mouse",
            section: actions,
            title: "Map to Mouse",
            body: "<p>Clicks a mouse button or moves the pointer.</p>"
                + _how([
                    "Choose the <b>Mode</b>: <b>Button</b> clicks a mouse button, <b>Motion</b> moves the pointer.",
                    "For Button, record the mouse button. Wheel Up and Wheel Down are sent once per press.",
                    "For Motion on a button, set <b>Minimum speed (px/s)</b>, <b>Maximum speed (px/s)</b>, <b>Time to maximum speed (sec)</b> and <b>Direction (degrees)</b>.",
                    "For Motion on an axis, set <b>Control motion of</b> to <b>X Axis</b> or <b>Y Axis</b>."
                ])
                + _good([
                    "Motion from several inputs adds up. Two buttons pushing right move faster; left and right cancel out.",
                    "Each button or hat speeds up on its own, from its minimum to its maximum speed.",
                    "A mode change and <b>Stop</b> stop the pointer. <b>Pause</b> doesn't.",
                    "After a mode change, the pointer keeps moving only if the new mode also moves the mouse from the same input.",
                    "With tracing on, the Trace tab shows a line for each mouse change.",
                    "A running profile never reads the mouse, so a mouse button can't run actions. It can only be sent."
                ]),
            related: ["device-bindings-actions-macro"]
        },
        {
            id: "device-bindings-actions-macro",
            section: actions,
            title: "Macro",
            body: "<p>Plays a list of steps: Joystick, Keyboard, Logical Device, Mouse Button, Mouse Motion, Pause and vJoy.</p>"
                + _how([
                    "To add steps one at a time, pick the kind of step in the box and choose <b>Add Step</b>.",
                    "For a Keyboard step, choose <b>Record Input</b> and press the key. Then pick <b>Press</b> or <b>Release</b> beside it. A step sends only one of them, so a key tap needs a Press step and a Release step.",
                    "To record steps, choose <b>Record Inputs</b> and tick what to record: Keyboard, Mouse, Axis, Button, Hat and Timings. Then start and stop the recording. If the pane is too narrow for the whole <b>Record Inputs</b> row, <b>Hat</b>, <b>Timings</b> and <b>Start Recording</b> move to a second line.",
                    "Choose the <b>Repeat Mode</b> (see below).",
                    "Tick <b>Exclusive</b> or <b>Pre-Emptive</b> if this macro must not play alongside others."
                ])
                + "<h4>What you see</h4>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Choice</th><th align=\"left\">What it does</th></tr>"
                + "<tr><td><b>Single</b></td><td>Plays the steps once per press.</td></tr>"
                + "<tr><td><b>Count</b></td><td>Plays the steps the number of <b>Times</b> you set.</td></tr>"
                + "<tr><td><b>Toggle</b></td><td>One press starts repeating; the next press stops it. A second press while it is still waiting to play also switches it off.</td></tr>"
                + "<tr><td><b>Hold</b></td><td>Repeats while you hold the input. It always plays at least once.</td></tr>"
                + "<tr><td><b>Delay (sec)</b></td><td>The wait between repeats, for Count, Toggle and Hold.</td></tr>"
                + "<tr><td><b>Exclusive</b></td><td>Waits for any macro that is playing to finish. Other macros then wait until this one is done.</td></tr>"
                + "<tr><td><b>Pre-Emptive</b></td><td>Shows when Exclusive is ticked. The macro starts at once and pauses the others; they carry on when it ends. If it paused an Exclusive macro, other macros still wait until that one is done.</td></tr>"
                + "</table>"
                + "<p>For example, a key that repeats while you hold a button: add a Keyboard step set to Press, then one for the same key set to Release. Choose Repeat Mode <b>Hold</b> and set <b>Delay (sec)</b> for the gap between key presses.</p>"
                + _good([
                    "<b>Delay (sec)</b> comes after the last step, before the steps play again. It doesn't change the wait between steps.",
                    "The delay ends at once when you release a Hold macro or switch a Toggle macro off. A Count macro has no delay after its last time.",
                    "Release and press again during the delay, and the macro starts again.",
                    "Map to Keyboard keys go out at once, even while an Exclusive macro is playing.",
                    "Between steps without a <b>Pause</b>, the macro waits for <b>Macro Default Delay</b> in <a href=\"topic:options-profile-profile-settings\">Profile Settings</a> <a href=\"show:optionpage/startup-macros\">Show me ›</a>.",
                    "If the profile doesn't set one, it uses <b>Default delay</b> in Options <a href=\"show:option/Default delay\">Show me ›</a>.",
                    "A Joystick step acts like the stick itself. It only works for controls ticked in the stick's Module Setup.",
                    "New Joystick, Keyboard, Logical Device, Mouse Button and vJoy button steps start on <b>Press</b>. A step you change to a button input or to another kind of step also starts on <b>Press</b>.",
                    "A new vJoy step starts on the first ticked vJoy output. With none ticked, a notice asks you to tick one first.",
                    "A Logical Device or OSC step is added only when there is something to choose. With nothing to choose, no step is added and a notice says to add a Logical Device control or an OSC input first.",
                    "A step the program can't read shows as <b>Unreadable step</b>. It does nothing and is saved unchanged; you can remove it.",
                    "Mouse buttons can be recorded as steps, but a mouse button is never an input. See " + _link("map-to-mouse", "Map to Mouse") + "."
                ]),
            related: ["device-bindings-actions-map-to-keyboard", "device-bindings-actions-map-to-mouse", "options-profile-profile-settings"]
        },
        {
            id: "device-bindings-actions-response-curve",
            section: actions,
            title: "Response Curve",
            body: "<p>Changes how an axis responds, for example to make the center gentler. The actions below it get the changed value.</p>"
                + _how([
                    "Choose the curve type (see below). Picking a curve type shows the curve you made for that type, or its default S shape if you have not edited it yet. Your edits to each type stay until you Save or <b>Reset to Default</b>.",
                    "Drag the points, or type <b>X</b> and <b>Y</b> under <b>Chosen Point</b>, below the grid.",
                    "Set the <b>Deadzone</b>, the part of the travel that is ignored: <b>Lower half</b> and <b>Upper half</b>, each from its outer end to the center."
                ])
                + _see([
                    "<b>Piecewise Linear</b>: straight lines between the points.",
                    "<b>Cubic Spline</b>: a smooth curve through the points.",
                    "<b>Cubic Bezier Spline</b>: a smooth curve through the points, bent by each point's handles.",
                    "<b>Invert Curve</b> flips the curve.",
                    "<b>Symmetric</b> mirrors your edits around the center: drag a point on either side and its mirror moves too.",
                    "Hold <b>Shift</b> while you drag a point or handle to scale the whole curve toward the center line, so you can bring the output down to 10 % or 1 %. Undo brings it back.",
                    "The end points drag up or down through the full range, from −1 to +1; they stay at the two ends of the travel sideways.",
                    "Hold the pointer still over a point, an end point, a handle, the live dot or empty chart to read a one-line hint.",
                    "A dot on the curve shows where the axis is now and what the curve gives for it, with the profile running or not. Only axes ticked in <b>Module Setup…</b> show a dot.",
                    "Right-click the grid for <b>Add Point Here</b> (a point at the spot you clicked, as a double-click does) and <b>Delete Point</b> (the chosen point, as the Delete key). <b>Reset to Default</b> loads the default curve of the current Curve type. Symmetric and the deadzone stay, and Undo brings your curve back. In the Sensitivity window the window's own items follow."
                ])
                + "<p>The " + _link("sensitivity-window", "Sensitivity window") + " can use a Response Curve as a Normal or Precision curve: choose <b>Advanced (Response Curve)</b> there.</p>",
            related: ["device-bindings-actions-axis-sensitivity", "device-bindings-actions-sensitivity-window", "device-bindings-actions-dual-axis-deadzone",
                      "device-bindings-actions-split-axis"]
        },
        {
            id: "device-bindings-actions-axis-sensitivity",
            section: actions,
            title: "Axis Sensitivity",
            body: "<p>Makes an axis gentler or quicker, and can limit how far it goes. The actions below it get the changed value. It is offered on axes only.</p>"
                + _how([
                    "Choose <b>Control style</b>: <b>Center</b> for a stick, <b>One end</b> for a throttle.",
                    "For <b>One end</b>, choose <b>Gentle at</b>: <b>Start</b> or <b>End</b> of the travel.",
                    "Set <b>Curvature</b> and <b>Output range</b> (see below)."
                ])
                + _see([
                    "<b>Curvature</b> runs from −100 to +100. At 0 the axis is unchanged. Above 0 it is gentler near the center, or near the gentle end; below 0 it is quicker there. At −100 and +100 the effect is strongest, and a negative number is the exact opposite of the same positive number.",
                    "<b>Output range</b> runs from 10 to 100 %. Full deflection gives this much output.",
                    "The small graph shows the result next to a dashed line for the unchanged axis."
                ])
                + "<h4>A slower stick while a button is held</h4>"
                + "<p>The " + _link("sensitivity-window", "Sensitivity window") + " sets this up for you. These are the same steps by hand.</p>"
                + "<ol><li>On the stick's axis, add a " + _link("condition", "Condition") + ". Choose <b>Add Condition</b>, pick a Joystick or Keyboard condition on your button and set it to <b>Pressed</b>.</li>"
                + "<li>For true, add an Axis Sensitivity for the slow setting, for example with a label \"Precision\" and a lower <b>Output range</b>.</li>"
                + "<li>For false, add an Axis Sensitivity for the normal setting, for example labelled \"Normal\".</li>"
                + "<li>After the Condition, add one " + _link("map-to-vjoy", "Map to vJoy") + ". It sends whichever value the Condition chose.</li></ol>"
                + _good([
                    "The output keeps rising over the whole travel at every setting.",
                    "A number typed outside a range is set to its nearest end.",
                    "The new setting applies from the next movement of the axis. Pressing the button alone changes nothing until the stick moves.",
                    "The button must be ticked in Module Setup, like any input a condition reads."
                ]),
            related: ["device-bindings-actions-sensitivity-window", "device-bindings-actions-response-curve", "device-bindings-actions-condition",
                      "device-bindings-actions-map-to-vjoy"]
        },
        {
            id: "device-bindings-actions-sensitivity-window",
            section: actions,
            title: "Sensitivity window",
            body: "<p>Sets up an axis's sensitivity in one place, with an optional slower <b>Precision mode</b> on a button. It writes the actions for you.</p>"
                + _how([
                    "Right-click an axis on the Device Bindings page and choose <b>Sensitivity…</b>. To set every axis of a controller in one window, right-click its input module card on Home and choose <b>Sensitivity…</b> there instead.",
                    "Step <b>1 Control style</b>: choose <b>Center (sticks)</b> for a stick or <b>One end (throttles)</b> for a throttle.",
                    "Step <b>2 Curve</b>: choose <b>Basic</b> or <b>Advanced</b> at the top. For a Basic curve, click <b>Linear</b>, <b>Gentle</b>, <b>Very gentle</b> or <b>Half speed</b>, then choose <b>Gentle at</b> under them: <b>None</b> for no gentle part, <b>Center</b> for a stick, or <b>Start</b> or <b>End</b> for a throttle. Then adjust <b>Curvature</b> and <b>Output range</b> under the chart. <b>Curvature</b> works even with <b>Gentle at</b> on <b>None</b>: moving it starts the curve (and turns <b>Gentle at</b> on).",
                    "Step <b>3 Precision mode</b>: for a slower setting on a button, switch on <b>Precision mode</b>.",
                    "Click <b>Bind Button</b> and press the stick button or key to use as the <b>Precision button</b>. Hold Esc to stop, or choose <b>Cancel</b>. The box says \"Press a key or button. Hold Esc to stop.\" Choose <b>Hold</b> or <b>Toggle</b>.",
                    "While Precision mode is on, <b>Editing</b> appears in step 2. Choose <b>Precision</b> beside <b>Editing</b> (or click the Precision curve on the chart) and set the Precision curve in step 2 the same way. Choose <b>Normal</b> to go back to the Normal curve.",
                    "Click <b>Save</b>."
                ])
                + _see([
                    "At the top, the axis's name and a one-line summary, for example <b>Center stick · Basic curve · Precision off</b>. The summary always matches what the window shows.",
                    "The four curve choices are <b>Linear</b> (0, 100 %), <b>Gentle</b> (40, 100 %), <b>Very gentle</b> (80, 100 %) and <b>Half speed</b> (0, 50 %). The one that matches the curve is lit.",
                    "The chart shows the curve you are editing in bold, the other curve faint when Precision is on, and a dashed line for the unchanged axis.",
                    "A gold dot shows where the stick is now, for a Basic curve and for an Advanced curve alike. The filled gold dot is on the curve in use; a hollow grey dot is on the other curve.",
                    "The <b>Stick</b> and <b>Output</b> bars right next to the chart show where the stick is and what the curve gives. Hold the pointer over the <b>Output</b> bar to read the output as a percentage and whether Precision is on. If later actions on the axis change the value again, it names them.",
                    "Beside the chart, <b>Stick Position</b> gives the output at a quarter, half, three quarters and full stick: the <b>Stick</b> row, then <b>Output</b> (or <b>Normal</b> and <b>Precision</b> when Precision mode is on). The key (<b>Normal</b>, <b>Precision</b>, <b>Unchanged</b>) is under it.",
                    "Nothing in the window opens or closes by itself. Steps 1, 2 and 3 are always on the page; <b>Editing</b> appears only while Precision mode is on.",
                    "The chart is the same size every time, with the table beside it, so nothing jumps when you change a setting. If the window is shorter than its contents, a scrollbar shows on the right.",
                    "The first time it opens, the window fits its content. After that it never changes size by itself, and it opens at the size you last left it.",
                    "Hold the pointer over a control to read its note: the chart says what the gold dot is and <b>Precision mode</b> says what it does. At the left of the bottom bar, the note <b>Save writes every edited axis.</b> reminds you what Save does; <b>Save</b> shows the same note when you hold the pointer over it.",
                    "If Save is greyed, the same place in the bottom bar says why and names the axis that is not finished, for example <b>Y Axis: bind a precision button to save.</b> When the missing piece is the precision button, <b>Needed to save</b> also shows beside it. Save checks every axis you changed before it writes any, so it never saves only some of them. While the profile runs the window can be looked at but not saved."
                ])
                + "<h4>Every axis of a controller</h4>"
                + "<p>When you open the window from an input module card on Home, its title is <b>Sensitivity —</b> followed by the controller's name, and a list of the controller's axes runs down the left side. A dot next to an axis means it already has sensitivity settings. Click an axis to show and change its settings.</p>"
                + "<p>You can move between axes as often as you like. Each axis keeps the changes you made to it, along with its own Undo steps, until you click Save or Cancel. An axis with changes that aren't saved yet shows its name in italics and the word <b>edited</b>. Save then writes every edited axis, and each axis written is its own Undo step on the Device Bindings page. Cancel, or closing the window with its X, asks <b>Discard the changes to</b> the axis name (when only one axis has changes) or <b>Discard the changes to N axes?</b> (when two or more do) if you have unsaved changes: click <b>Discard</b> to drop the changes on every axis, or <b>Keep editing</b> to go back to the window.</p>"
                + "<p>If the Device Bindings page is showing that controller when you open the window, you can undo a Save there as usual. If it is showing another controller, or is not open, the Save is still written and listed in History, but the page's Undo can't take it back. Open the window again and change the settings, or use <b>Remove from</b> the axis.</p>"
                + "<p>When you open the window from an axis on the Device Bindings page, it shows just that axis, without the list.</p>"
                + "<h4>Copy to other axes</h4>"
                + "<p><b>Copy to other axes…</b> at the top right lists the controller's other axes. Tick the ones that should get the shown axis's settings and click <b>Copy</b>. An axis that already has its own settings is marked <b>its own settings are replaced</b>; an axis you have already changed is marked <b>edited</b>.</p>"
                + "<p>Nothing is written yet: the copied axes become edited, and Save writes them with the others. Cancel drops the copies, after it asks you to confirm. On an axis that already had changes, its Undo brings them back. The button is greyed, with <b>no other axes</b>, when the controller has only one axis.</p>"
                + "<h4>Basic or Advanced curve</h4>"
                + "<p>Each curve (Normal and Precision) is <b>Basic</b> or <b>Advanced (Response Curve)</b>; you choose with the <b>Basic</b> / <b>Advanced</b> switch at the top of step 2, and <b>Editing</b> picks the curve while Precision mode is on. <b>Basic</b> uses the curve choices and the sliders, and Save puts an " + _link("axis-sensitivity", "Axis Sensitivity") + ".</p>"
                + "<p><b>Advanced (Response Curve)</b> puts the " + _link("response-curve", "Response Curve") + " editor's chart in the window's chart: your own points. Its curve is drawn in the curve's color (blue for Normal, orange for Precision). The rest of the editor is in step 2 too, in the place of the Basic controls: the curve type, <b>Invert Curve</b>, <b>Symmetric</b>, <b>Chosen Point</b> and the <b>Deadzone</b> rows. Their values stay between -1 and 1. Save puts a Response Curve in its place.</p>"
                + "<p>Switching to Advanced starts from the Basic curve as a smooth curve in the same shape (a Cubic Bezier Spline). Switching between Basic and Advanced keeps both: nothing is lost and nothing asks.</p>"
                + "<p>Your changes stay in the window, for each curve type and for Basic and Advanced, until you click Save or <b>Reset to Default</b>. Save writes the kind and curve type you have selected. Cancel drops all unsaved changes, after it asks you to confirm.</p>"
                + "<p>Hold the pointer over a point, handle or the chart for a hint.</p>"
                + "<h4>Undo, Redo and the right-click menu</h4>"
                + "<p>The window keeps its own steps, so you can try things and go back. <b>Ctrl+Z</b> is <b>Undo</b>; <b>Ctrl+Y</b> and <b>Ctrl+Shift+Z</b> are <b>Redo</b>.</p>"
                + "<p>A drag of a slider or point is one step, and so is each choice. It holds the last 50 steps.</p>"
                + "<p>Opening the window or clicking Save starts a fresh list. Nothing reaches the profile before Save.</p>"
                + "<p>Right-click the window (not a text box) or the Basic chart for a menu:</p>"
                + "<ul><li>" + [
                    "<b>Undo</b> and <b>Redo</b>.",
                    "<b>Copy Normal to Precision</b> (<b>Copy Precision to Normal</b> while you are editing Precision): gives one curve the other's kind and settings. Only with Precision mode on.",
                    "<b>Reset to Linear</b>: puts the curve you are editing back to a straight line.",
                    "<b>Reset to Default</b> (Basic chart): sets the curve you are editing to Curvature 0, Output range 100 %, Gentle at None; the Control style stays. On the Advanced chart it loads the default curve of the current Curve type.",
                    "<b>Revert to Saved</b>: drops your unsaved changes and reads the axis again. You can undo it.",
                    "On the Advanced chart the menu starts with <b>Add Point Here</b> and <b>Delete Point</b>, then these items."
                ].join("</li><li>") + "</li></ul>"
                + "<h4>Preview</h4>"
                + "<p>The window always previews while it is open. The bars, the dot and the Output bar's tooltip show the axis's last known value at once. With the profile not running, pressing your Precision button switches the dot and the bars to the Precision curve at once.</p>"
                + "<p>With <b>Hold</b>, Precision is on while you hold the button. With <b>Toggle</b>, one press turns it on and the next press turns it off, and it starts off each time the window opens.</p>"
                + "<p>Nothing is sent to vJoy or any other output until Run. The <b>Preview only</b> note on the bars says so.</p>"
                + _good([
                    "With Precision on, Save puts a " + _link("condition", "Condition") + " on your button with one curve for each setting.",
                    "<b>Hold</b> uses the Condition test <b>Pressed</b>. <b>Toggle</b> uses <b>Toggled on</b>.",
                    "Only the axis is changed. The precision button keeps its own actions.",
                    "While the profile runs, the window shows the real <b>Precision</b> state, <b>on</b> or <b>off</b>. It can be looked at but not saved.",
                    "At Run, a change of Precision applies from the next movement of the axis. Pressing the button alone changes nothing until the stick moves.",
                    "<b>Bind Button</b> only hears buttons and keys ticked in <b>Module Setup…</b>. If a press isn't picked up, tick that button or key there first.",
                    "Open the window again on the same axis to change its settings. It reads back what it wrote.",
                    "<b>Remove from</b> the axis (bottom left) takes the window's actions off the axis and keeps the others. It asks first. It is greyed when the axis has nothing saved.",
                    "Save and Remove are one <b>Undo</b> step for each axis written."
                ]),
            related: ["device-bindings-actions-axis-sensitivity", "device-bindings-actions-response-curve", "device-bindings-actions-condition",
                      "device-bindings-actions-menus", "device-bindings-actions-undo"]
        },
        {
            id: "device-bindings-actions-split-axis",
            section: actions,
            title: "Split Axis",
            body: "<p>Splits one axis into two parts, each with its own actions. <b>Split axis at</b> sets where the lower or left part ends and the upper or right part begins.</p>"
                + _good(["Each part is stretched to the full range, so each one works like a whole axis."]),
            related: ["device-bindings-actions-merge-axis", "device-bindings-actions-response-curve"]
        },
        {
            id: "device-bindings-actions-merge-axis",
            section: actions,
            title: "Merge Axis",
            body: "<p>Combines two axes into one value for the actions in its <b>Actions</b> list, for example two pedals into one rudder.</p>"
                + _how([
                    "Pick or create a <b>Merge axis instance</b>: a named merge setup that several inputs can share.",
                    "On the first axis, press <b>Use This Axis</b> beside <b>First axis</b>. It takes the axis whose actions you are editing.",
                    "Choose the <b>Merge operation</b> (see below), add the actions, and press <b>OK</b>.",
                    "Add a Merge Axis to the second axis too, with the same instance, and press <b>Use This Axis</b> beside <b>Second axis</b>."
                ])
                + _see([
                    "<b>Average</b>, <b>Minimum</b>, <b>Maximum</b> and <b>Sum</b> combine the two values that way.",
                    "<b>Maximum Deflection</b> uses whichever axis is furthest from center. When both are equally far, the second axis wins.",
                    "<b>Bidirectional</b> and <b>Closest to Center</b> are also offered."
                ])
                + _good([
                    "A new Merge Axis joins the first setup there is. Only when there is none does it start its own, \"Merge Axis 1\".",
                    "The <b>+</b> button makes a new setup and selects it. The pencil renames it.",
                    "The list offers the one you're editing, a new one, and any that other inputs already use. Deleted ones aren't listed.",
                    "If you pick one that another input uses, both inputs share it, and it keeps its name.",
                    "When a stick that feeds it is unplugged during a Run, that axis reads as centered at once and the merged value is worked out again then."
                ]),
            related: ["device-bindings-actions-split-axis", "device-bindings-actions-dual-axis-deadzone"]
        },
        {
            id: "device-bindings-actions-dual-axis-deadzone",
            section: actions,
            title: "Dual Axis Deadzone",
            body: "<p>Applies one deadzone to a pair of axes, such as a stick's X and Y. It has a round <b>Inner</b> deadzone and a square <b>Outer</b> limit.</p>"
                + _how([
                    "Pick or create a <b>Deadzone instance</b>: a named deadzone setup that several inputs can share.",
                    "On the first axis, press <b>Use This Axis</b> beside <b>First axis</b>. It takes the axis whose actions you are editing.",
                    "Add a Dual Axis Deadzone to the second axis too, with the same instance, and press <b>Use This Axis</b> beside <b>Second axis</b>.",
                    "Add the actions for each axis's result to its own action list."
                ])
                + _good([
                    "A new Dual Axis Deadzone joins the first setup there is. Only when there is none does it start its own, \"Dual Axis Deadzone 1\".",
                    "The <b>+</b> button makes a new setup and selects it. The pencil renames it.",
                    "The list offers the one you're editing, a new one, and any that other inputs already use. Deleted ones aren't listed.",
                    "If you pick one that another input uses, both inputs share it, and it keeps its name.",
                    "When a stick that feeds it is unplugged during a Run, that axis reads as centered at once and the result is worked out again then."
                ]),
            related: ["device-bindings-actions-response-curve", "device-bindings-actions-merge-axis"]
        },
        {
            id: "device-bindings-actions-axis-delta",
            section: actions,
            title: "Axis Delta",
            body: "<p>Turns axis movement into button presses. Each time the axis moves by the <b>Change threshold</b>, it presses and releases one set of actions.</p>"
                + _see([
                    "<b>Positive change</b>: the actions for the axis value going up.",
                    "<b>Negative change</b>: the actions for the axis value going down."
                ])
                + _good([
                    "A new Axis Delta starts with the <b>Threshold</b> set in Options under <b>Axis Delta</b> <a href=\"show:option/Threshold\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-split-axis"]
        },
        {
            id: "device-bindings-actions-condition",
            section: actions,
            title: "Condition",
            body: "<p>Runs one action list when its conditions are true and another when they are false.</p>"
                + _how([
                    "Choose <b>Any</b> (one condition is enough) or <b>All</b> (every condition must be true).",
                    "Choose <b>Add Condition</b> and pick its kind: Joystick, Keyboard, Current Input, vJoy or Logical Device state.",
                    "Add the actions for true and for false."
                ])
                + _good([
                    "A condition on an input that isn't ticked in Module Setup sees it as not pressed or centered.",
                    "A condition on a stick plugged in later works once it is connected.",
                    "A condition on a stick that is unplugged counts as false, so later presses run the actions for false. Nothing runs at the moment you unplug it. OSC conditions aren't affected.",
                    "An unplugged stick keeps the name saved in the profile in the editor.",
                    "Releasing an input sends the release to the same actions its press ran, even if the condition changed while you held it.",
                    "New button and key conditions start on <b>Pressed</b>.",
                    "A stick button or key condition can test <b>Pressed</b> or <b>Toggled on</b>. Toggled on turns on with one press and off with the next, while the profile runs.",
                    "Every button and key starts each Run toggled off. Hat conditions don't offer Toggled on.",
                    "<b>Toggled on</b> is not the " + _link("smart-toggle", "Smart Toggle") + " action. Smart Toggle on the same button can disagree with it, because a long hold there acts only while held.",
                    "A new vJoy condition starts on the first ticked vJoy output. With none ticked, it isn't added and a notice says why."
                ]),
            related: ["device-bindings-actions-chain", "device-bindings-actions-tempo", "device-bindings-actions-smart-toggle",
                      "device-bindings-actions-sensitivity-window"]
        },
        {
            id: "device-bindings-actions-chain",
            section: actions,
            title: "Chain",
            body: "<p>Each press runs the next <b>Sequence</b> of actions in turn.</p>"
                + _how([
                    "Choose <b>Add Chain Sequence</b> for each sequence, and add its actions.",
                    "Set <b>Timeout (sec, 0 = never)</b>."
                ])
                + _good([
                    "After the timeout passes with no press, the chain starts again at the first sequence."
                ]),
            related: ["device-bindings-actions-double-tap", "device-bindings-actions-condition"]
        },
        {
            id: "device-bindings-actions-double-tap",
            section: actions,
            title: "Double Tap",
            body: "<p>Gives a single tap and a double tap their own actions. Two taps within <b>Double-tap threshold (sec)</b> count as a double tap.</p>"
                + _see([
                    "<b>exclusive</b>: a single tap waits to see if a second tap comes. Then only the single-tap or the double-tap actions run.",
                    "<b>combined</b>: the single-tap actions run at once on every press. A double tap also runs the double-tap actions."
                ])
                + _good([
                    "A new Double Tap starts with the <b>Duration</b> set in Options under <b>Double Tap</b> <a href=\"show:option/Double Tap duration\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-tempo", "device-bindings-actions-chain"]
        },
        {
            id: "device-bindings-actions-tempo",
            section: actions,
            title: "Tempo",
            body: "<p>Gives a <b>Short press</b> and a <b>Long press</b> their own actions. A press longer than <b>Long-press threshold (sec)</b> is a long press.</p>"
                + _see([
                    "<b>Activate on</b> sets whether the actions run on <b>press</b> or on <b>release</b>."
                ])
                + _good([
                    "A new Tempo starts with the <b>Duration</b> set in Options under <b>Tempo</b> <a href=\"show:option/Tempo duration\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-double-tap", "device-bindings-actions-smart-toggle"]
        },
        {
            id: "device-bindings-actions-smart-toggle",
            section: actions,
            title: "Smart Toggle",
            body: "<p>One input works as a toggle or as a hold, depending on how long you press it.</p>"
                + _see([
                    "A quick press (let go within <b>Hold time (sec)</b>) turns its actions on until you press again.",
                    "A longer hold keeps them on only while you hold it."
                ])
                + _good([
                    "A Smart Toggle that is on stays on when you change mode. It ends with a quick press in its own mode, or when you Stop.",
                    "A new Smart Toggle starts with the <b>Duration</b> set in Options under <b>Smart Toggle</b> <a href=\"show:option/Smart Toggle duration\">Show me ›</a>."
                ]),
            related: ["device-bindings-actions-tempo"]
        },
        {
            id: "device-bindings-actions-hat-as-buttons",
            section: actions,
            title: "Hat as Buttons",
            body: "<p>Gives each hat direction its own action list.</p>"
                + _see([
                    "<b>Button mode</b>: <b>4 way</b> gives up, down, left and right. <b>8 way</b> adds the four diagonals."
                ])
                + _good([
                    "Switching from 8 way to 4 way asks first when the diagonals have actions. <b>Switch to 4 way</b> removes them."
                ]),
            related: ["device-bindings-actions-choose-action"]
        },
        {
            id: "device-bindings-actions-change-mode",
            section: actions,
            title: "Change Mode",
            body: "<p>Changes the running mode when you press the input. The program remembers the modes you have been in, so you can step back.</p>"
                + _how([
                    "In the <b>Mode</b> box <a href=\"show:modebar\">Show me ›</a>, pick the mode you press the input from. Add Change Mode to the input there.",
                    "Choose the kind. For Switch, pick the mode under <b>Switch to mode</b>; for Temporary, under <b>Temporarily switch to mode</b>. For Cycle, choose <b>Add Mode</b> for each mode in the list.",
                    "To come back, pick the mode you go to in the Mode box and add a Change Mode there too, such as Previous or Unwind. Temporary needs none."
                ])
                + "<h4>What you see</h4>"
                + "<table cellpadding=\"3\"><tr><th align=\"left\">Choice</th><th align=\"left\">What it does</th></tr>"
                + "<tr><td><b>Switch</b></td><td>Goes to the mode you pick.</td></tr>"
                + "<tr><td><b>Previous</b></td><td>Goes back to the mode you were in before this one. Pressing it again returns you, so it flips between two modes.</td></tr>"
                + "<tr><td><b>Unwind</b></td><td>Leaves this mode for the one before it. Each press steps one mode further back.</td></tr>"
                + "<tr><td><b>Cycle</b></td><td>Each press goes to the next mode in a list you make.</td></tr>"
                + "<tr><td><b>Temporary</b></td><td>Goes to a mode while you hold the input, and back when you let go.</td></tr>"
                + "</table>"
                + _good([
                    "Use Previous to flip between two modes with one button.",
                    "Use Unwind to go back along the way you came, one mode per press.",
                    "How the program remembers your path: see <a href=\"topic:modes-while-running\">How modes change while the profile runs</a>.",
                    "Cycle's first press goes to the mode after the current one. If the current mode isn't in the list, it goes to the first.",
                    "Cycle skips deleted modes.",
                    "A key or button held when the mode changes is let go when you release it. See <a href=\"topic:modes-while-running\">How modes change while the profile runs</a>.",
                    "Modes are added, renamed and deleted in <b>Manage Modes</b> <a href=\"show:modebar/Manage Modes\">Show me ›</a>. Renaming a mode updates the Change Mode actions that name it.",
                    "When you come back to a mode you were in earlier, <b>Mode cycle resolution</b> in Options decides how your path is shortened. See <a href=\"topic:modes-cycle-resolution\">Come back to a mode you passed</a>."
                ]),
            related: ["device-bindings-actions-load-profile", "modes-modes", "modes-manage", "modes-while-running", "modes-cycle-resolution"]
        },
        {
            id: "device-bindings-actions-load-profile",
            section: actions,
            title: "Load Profile",
            body: "<p>Loads another profile file when you press the input. Set <b>Profile filename</b>, or choose <b>Select File</b>.</p>"
                + _good([
                    "If a profile is running, the program reads the new file first. Only when it can be read does it stop the old one, load the new one and run that.",
                    "It doesn't load over unsaved changes. Nothing else happens, and a notice, <b>Load Profile Waited</b>, asks you to save or discard them first.",
                    "If the file is missing or can't be read, nothing is loaded, the error shows, and the profile that is running goes on running.",
                    "A profile whose Load Profile file is missing still opens. The action shows a warning."
                ]),
            related: ["device-bindings-actions-change-mode", "getting-started-run"]
        },
        {
            id: "device-bindings-actions-pause-and-resume",
            section: actions,
            title: "Pause and Resume",
            body: "<p>Pauses the whole profile, so it ignores your controls, or resumes it. The profile keeps running in the same mode.</p>"
                + _see([
                    "<b>Pause</b> ignores every control in the profile, not only the input the action is on.",
                    "<b>Resume</b> listens to the controls again.",
                    "<b>Toggle</b> pauses when running and resumes when paused."
                ])
                + _good([
                    "While paused, the status bar shows a yellow <b>Paused</b> tag beside <b>Running</b>.",
                    "An input with a Pause and Resume or a Load Profile action keeps working while paused. Its other actions run too.",
                    "What you press while paused is ignored. <b>Resume</b> doesn't play it back.",
                    "Letting go is ignored too. A button or hat you let go of while paused stays on until you use it again.",
                    "What is already under way goes on, such as a macro or a moving pointer.",
                    "It doesn't hold a button down. To hold one with a quick press and let it go with the next, use <a href=\"topic:device-bindings-actions-smart-toggle\">Smart Toggle</a>.",
                    "Each <b>Run</b> starts un-paused.",
                    "A saved Pause and Resume action whose choice the program can't read loads as Pause. The system log says so."
                ]),
            related: ["device-bindings-actions-smart-toggle", "device-bindings-actions-change-mode"]
        },
        {
            id: "device-bindings-actions-play-sound",
            section: actions,
            title: "Play Sound",
            body: "<p>Plays a WAV, MP3 or OGG file at the chosen <b>Volume</b>. Type the file's path in the box, or pick the file.</p>"
                + _good([
                    "<b>Playback mode</b> in Options <a href=\"show:option/Playback mode\">Show me ›</a> sets what happens when sounds overlap:<ul>"
                        + "<li><b>Sequential</b> plays them one after another.</li>"
                        + "<li><b>Interrupt</b> stops the one playing.</li>"
                        + "<li><b>Overlap</b> plays them together.</li></ul>",
                    "Sounds play only while the profile runs. <b>Stop</b> cuts them off.",
                    "A missing file shows a warning, and pressing the input plays nothing."
                ]),
            related: ["device-bindings-actions-text-to-speech"]
        },
        {
            id: "device-bindings-actions-text-to-speech",
            section: actions,
            title: "Text to Speech",
            body: "<p>Speaks the text you type. You can put it on a button or a keyboard key.</p>"
                + _how([
                    "Type the text.",
                    "Choose what happens when other speech is playing (see below).",
                    "Set <b>Volume</b>, <b>Rate</b> and <b>Pitch</b>."
                ])
                + _see([
                    "<b>Interrupt</b> stops the speech playing and speaks this at once.",
                    "<b>Queue Front</b> speaks this next, before other waiting speech.",
                    "<b>Queue Back</b> speaks this after all waiting speech."
                ])
                + _good([
                    "Typing <code>${current_mode}</code> in the text speaks the current mode's name.",
                    "Speech plays only while the profile runs. <b>Stop</b> cuts it off.",
                    "Choose the engine and voice in Options under <b>Voice Settings</b> <a href=\"show:option/Voice settings\">Show me ›</a>. If that voice is gone, the engine's default voice speaks.",
                    "<b>Rate</b> and <b>Volume</b> scale the <b>Speed</b> and <b>Volume</b> set in Voice Settings. <b>Pitch</b> changes only Windows voices. See <a href=\"topic:options-profile-voice-settings\">Choose how Text to Speech sounds</a>."
                ]),
            related: ["options-profile-voice-settings", "device-bindings-actions-play-sound"]
        },
        {
            id: "device-bindings-actions-send-osc",
            section: actions,
            title: "Send OSC",
            body: "<p>Sends an OSC message (a network message many control apps use), for example to light a Stream Deck key. You can put it on a button, a key or an axis.</p>"
                + _how([
                    "Choose the <b>Target</b>: one of OSC's targets, or <b>Reply to sender</b> (the address of the last message received).",
                    "Type the <b>Address</b>. It starts with \"/\".",
                    "Under <b>Values</b>, set each value to Fixed or Input value (see below).",
                    "Choose each value's type (see below).",
                    "On a button or key, choose whether it sends on press, on release or both."
                ])
                + _see([
                    "<b>Fixed</b>: sent as you type it.",
                    "<b>Input value</b>: 1 or 0 for a button. For an axis, a number from <b>Min:</b> to <b>Max:</b>, 0 to 1 unless you change them. Min and Max show only while a value is set to Input value.",
                    "A new action starts with one Input value. <b>Add Value</b> adds a Fixed value; the remove button beside a value removes it.",
                    "<b>Auto</b> uses the type last received on that address, or Float. The others are <b>Int</b>, <b>Float</b>, <b>Bool</b> and <b>Text</b>."
                ])
                + _good([
                    "It sends only while the profile runs, and only while <b>OSC output (Send OSC actions and feedback)</b> is on.",
                    "That setting is on the <b>Output</b> tab of OSC's <b>OSC Setup…</b>, where the targets are set too. See <a href=\"topic:osc-output-tab\">Output tab</a>.",
                    "A target that was removed shows as <b>Missing target</b>: pick another one.",
                    "An address that doesn't start with \"/\" shows a warning.",
                    "Every message it sends shows in the OSC Monitor as <b>Out</b> (<b>Tools › OSC Monitor</b> <a href=\"show:menu/Tools/OSC Monitor\">Show me ›</a>).",
                    "For the value types and the type codes sent, see <a href=\"topic:osc-value-types\">OSC value types</a> and <a href=\"topic:osc-tech-out\">OSC values the program sends</a>."
                ]),
            related: ["osc-output-tab", "osc-value-types", "osc-send", "options-profile-osc"]
        },
        {
            id: "device-bindings-actions-run-command",
            section: actions,
            title: "Run Command",
            body: "<p>Starts a program. Set the <b>Executable</b> and its <b>Arguments</b>.</p>"
                + _good([
                    "Arguments are split on spaces. Put quotes around values that contain spaces.",
                    "The program runs with your own permissions.",
                    "If the program can't be started, the log says so once and nothing else happens."
                ]),
            related: ["device-bindings-actions-load-profile"]
        },
        {
            id: "device-bindings-actions-description",
            section: actions,
            title: "Description",
            body: "<p>A note on the input. It does nothing when you press the input.</p>",
            related: ["device-bindings-actions-choose-action"]
        },
        {
            id: "device-bindings-actions-reference",
            section: actions,
            title: "Reference",
            body: "<p>Reuses an action you already added, on an input of the same type.</p>"
                + _how([
                    "Add a <b>Reference</b> action to the input.",
                    "Pick the action you want to reuse. The list shows only actions you added yourself.",
                    "Press one of the two icons to the right of the list: <b>Share this action</b> or <b>Duplicate this action</b>. Rest the pointer on an icon to see its name. The action takes the place of the Reference.",
                    "Choose <b>OK</b>."
                ])
                + _see([
                    "Share: both inputs use the same action, so a change to one changes both.",
                    "Duplicate: a separate copy you can change on its own.",
                    "Each entry shows the mode in brackets, the device and input, then the action after an arrow, for example '[Default] Joystick - Button 2' followed by 'Map to vJoy'.",
                    "The list is in order, with numbers by value: Button 2 comes before Button 10. Each action is listed once.",
                    "Actions you are editing and haven't saved yet are listed the same way."
                ])
                + _good([
                    "The red warning icon stays until you press one of the two icons. Picking an action in the list isn't enough: a Reference on its own does nothing, and it isn't saved.",
                    "A shared action's editor says <b>Shared with …</b> and names the other inputs.",
                    "<b>OK</b> changes a shared action for every input that uses it. <b>Undo</b> puts it back for all of them."
                ]),
            related: ["device-bindings-actions-choose-action", "device-bindings-actions-undo"]
        },

        // ---- Common questions ----
        {
            id: "device-bindings-actions-q-cannot-edit",
            section: questions,
            title: "Why can't I change an action?",
            body: "<p>Because the profile is running. You can't edit actions on the Device Bindings, Keyboard, OSC and Logical Device pages while it runs.</p>"
                + "<p>Choose <b>Stop</b> <a href=\"show:toolbar/Run\">Show me ›</a>, then edit. See <a href=\"topic:getting-started-run\">Run and Stop</a>.</p>",
            related: ["device-bindings-actions-add-action"]
        },
        {
            id: "device-bindings-actions-q-action-missing",
            section: questions,
            title: "Why is an action missing from the Add Action list?",
            body: "<p>The list shows only the actions that suit the input type. <b>Actions offered</b> in <a href=\"topic:options-profile-options\">Options</a> can also hide actions <a href=\"show:option/Actions offered\">Show me ›</a>.</p>",
            related: ["device-bindings-actions-choose-action"]
        },
        {
            id: "device-bindings-actions-q-not-kept",
            section: questions,
            title: "Why did my action not stay after I closed the program?",
            body: "<p><b>OK</b> keeps the action in the open profile only. Choose <b>File › Save Profile</b> <a href=\"show:menu/File/Save Profile\">Show me ›</a> (<b>Ctrl+S</b>) to write it to disk.</p>"
                + "<p>If the program closed unexpectedly before you saved, the edits may be offered back. See <a href=\"topic:device-bindings-actions-safety-net\">Unfinished actions and recovery copies</a>.</p>",
            related: ["device-bindings-actions-add-action"]
        },
        {
            id: "device-bindings-actions-q-unfinished",
            section: questions,
            title: "Why does Save say some actions are not finished?",
            body: "<p>Those actions have an error, so they can't be saved. Choose <b>Cancel</b> to go back and finish them, or <b>Save without them</b> to leave them out. A Condition with an unfinished condition, such as <b>Current Input</b> with no test, counts as not finished: the whole Condition is left out, both lists. At Run it is left out too, and the rest of the profile runs. See <a href=\"topic:device-bindings-actions-safety-net\">Unfinished actions and recovery copies</a>.</p>",
            related: ["device-bindings-actions-safety-net"]
        },
        {
            id: "device-bindings-actions-q-vjoy-not-claimed",
            section: questions,
            title: "Why is a Map to vJoy output red with ⚠?",
            body: "<p>The program can't send to that output. Point at it to see why:</p>"
                + "<ul>"
                + "<li>the output isn't ticked in the vJoy device's Output Module Setup,</li>"
                + "<li>the vJoy device doesn't have it, or</li>"
                + "<li>that vJoy device is turned off.</li>"
                + "</ul>"
                + "<p>To fix it, pick another output from the list. Or tick this output in <a href=\"topic:home-devices-vjoy-output\">Output Module Setup</a> <a href=\"show:menu/Tools/Device Setup/Output Module Setup\">Show me ›</a>.</p>"
                + "<p>To find them all, look at the device's card on Home, which counts them. The Find tick <b>Binding output not found</b> lists them.</p>"
                + "<p>To fix many at once, see <a href=\"topic:tools-health\">Find problems with Health</a>.</p>",
            related: ["device-bindings-actions-map-to-vjoy", "device-bindings-actions-filter"]
        },
        {
            id: "device-bindings-actions-q-same-action",
            section: questions,
            title: "How do I use the same action on two inputs?",
            body: "<p>Add a " + _link("reference", "Reference") + " action to the second input, and share the first input's action.</p>",
            related: ["device-bindings-actions-reference"]
        }
    ]
}
