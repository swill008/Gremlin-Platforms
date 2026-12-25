// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: the Binding Flow Editor (16 S54-S115, S116-S150): the window,
// boxes and connections, loops through Wait, the live layer, Undo, the docked
// Plain actions, and the small paths on the binding pages' rows. The window is
// called the Binding Flow Editor everywhere; "Flow Editor" is only the toolbar
// caption and the row menu's "Edit in Flow Editor" (16 S56). Written to
// claude/plans/help-style-guide.md.

.pragma library

var chapter = { id: "binding-flow-editor", title: "Binding Flow Editor" }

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
    return "<a href=\"topic:binding-flow-editor-" + id + "\">" + title + "</a>"
}

function _table(head, rows) {
    var out = "<table cellpadding=\"3\"><tr>"
    for (var i = 0; i < head.length; ++i)
        out += "<th align=\"left\">" + head[i] + "</th>"
    out += "</tr>"
    for (var r = 0; r < rows.length; ++r)
        out += "<tr><td>" + rows[r].join("</td><td>") + "</td></tr>"
    return out + "</table>"
}

function topics() {
    var window_ = "The window"
    var build = "Build a binding"
    var watch = "Watch, move and undo"
    var questions = "Common questions"
    return [
        // ---- The window ----
        {
            id: "binding-flow-editor-about",
            section: window_,
            title: "The Binding Flow Editor",
            body: "<p>The Binding Flow Editor shows a binding as boxes joined by connections. A control's box leads to the actions it runs, and they lead to the outputs. Use it to build bindings, and to watch them work.</p>"
                + "<p>There is one Binding Flow Editor for the whole program. You can leave it open and keep using the rest of the program.</p>"
                + _how([
                    "Choose the toolbar button <b>Flow Editor</b>, or <b>Tools › Mapping › Binding Flow Editor</b>. It opens as you left it, and shows everything the first time.",
                    "Or open one control. On a binding page, double-click the control's row, or select it and press <b>Enter</b> or <b>Ctrl+E</b>.",
                    "You can also right-click the row and choose <b>Edit in Flow Editor</b>, or point at the row and choose the button of that name.",
                    "In Health, choose <b>Open</b> on a <b>Loop without a Wait box</b> line to see the loop."
                ])
                + _see([
                    "A menu bar, the <b>Setup</b> panel on the left, the chart in the middle, the <b>Action Library</b> panel on the right and a status bar.",
                    "The right end of the menu bar says <b>Running</b> while the profile is running and <b>Stopped</b> while it isn't."
                ])
                + _good([
                    "If the window is already open, every way in brings it to the front and shows that control. Opening it from the toolbar changes nothing in it.",
                    "With several rows selected, the editor shows the first selected control only.",
                    "The window remembers its size, its place, and whether each side panel is pinned or open."
                ]),
            related: ["binding-flow-editor-window", "binding-flow-editor-setup", "binding-flow-editor-connections",
                      "device-bindings-actions-add-action"]
        },
        {
            id: "binding-flow-editor-window",
            section: window_,
            title: "Menus, keys and the status bar",
            body: "<p>The Binding Flow Editor has the Device Mapping Editor's frame. It has a menu bar, side panels, a chart with rulers and a status bar. Each menu row has a declared action, so an agent can do what you do.</p>"
                + _table(["Menu", "What it holds"], [
                    ["<b>File</b>", "<b>Save Profile</b> (Ctrl+S; the same save as the main window's, so renames are saved too), <b>Save as Flow…</b> (grayed until a box is selected) and <b>Close</b> (Ctrl+W). Closing with unsaved changes in the profile asks Save, Don't Save or Cancel; Don't Save keeps the changes in the open profile."],
                    ["<b>Edit</b>", "<b>Undo</b> (Ctrl+Z) and <b>Redo</b> (Ctrl+Y), each with the change's name; <b>Select All</b> (Ctrl+A); <b>Duplicate</b> (Ctrl+D); <b>Delete</b> (Delete)"],
                    ["<b>View</b>", "<b>Zoom In</b> (Ctrl+=), <b>Zoom Out</b> (Ctrl+-), <b>Reset View</b> (Ctrl+0); <b>Show Everything</b>, <b>Show Only the Picked Control</b>, <b>Show Only a Mode</b>, <b>Fade Highlights</b>. <b>Show Guides</b> (Ctrl+;), <b>Clear Guides</b>, <b>Grid</b> with <b>Show Grid</b> (Ctrl+') and <b>Size</b>, <b>Snap to Grid</b> (Ctrl+Shift+'), <b>Snap to Entities</b> (Ctrl+Shift+;). <b>Setup</b> (F6), <b>Action Library</b> (F7), <b>Reset Panels</b>"],
                    ["<b>Insert</b>", "<b>Action…</b>, <b>Frame</b>"],
                    ["<b>Arrange</b>", "<b>Tidy Everything</b>, <b>Tidy Selection</b>, <b>Reset All Sizes</b>, <b>Layout</b>, <b>Reset Layout</b>, every Align and Distribute command, <b>Zoom to Selection</b> (Ctrl+2), <b>Zoom to Fit</b> (Ctrl+1)"],
                    ["<b>Leader</b>", "<b>Leader Color…</b>, <b>Weight</b>, <b>Add Straight Spine</b>, <b>Add Curved Spine</b>, <b>This Segment</b>, <b>All Segments</b>, <b>Clear All Spines</b>, <b>Delete Spine</b>, <b>Delete Leader</b>. <b>Detach Output End</b>, <b>Detach Input End</b>, <b>Outline</b>, <b>Arrowheads</b> (<b>Start</b>, <b>End</b>, <b>Swap Heads</b>), <b>Copy Format</b> (Ctrl+Alt+C) and <b>Paste Format</b> (Ctrl+Alt+V). The same rows are in a leader's right-click menu, and <b>Leader Color…</b> opens the <b>Choose Color</b> box"],
                    ["<b>Options</b>", "<b>Switch the Map to the Control You Move</b>, <b>Auto-Adjust Items While Resizing</b>, <b>Show Unbound Items</b>, <b>Default Layout</b>, <b>Text Size</b> and <b>Reset Text Sizes</b>. <b>Text Size</b> holds <b>Box Titles</b>, <b>Box Details</b>, <b>Point Labels</b> and <b>Small Notes</b>. <b>Leader Defaults</b> holds <b>Shape</b>, <b>Weight</b>, <b>Color…</b> (the <b>Choose Color</b> box), <b>Outline</b>, <b>Arrowheads</b> (<b>Start</b>, <b>End</b>) and <b>Reset Leader Defaults</b>"],
                    ["<b>Help</b>", "<b>Help</b> (F1), which opens this chapter, and <b>Keyboard Shortcuts…</b> (Ctrl+K), which opens the Keyboard Shortcuts window"]
                ])
                + _see([
                    "The status bar shows, from the left, the zoom (\"View 100%\"), what is shown, the mode (\"Mode Default\") and the last change.",
                    "The last change reads, for example, \"Last change: Add connection Tempo (short) → Smart Toggle\".",
                    "While a box's settings are open it says \"Editing: &lt;action&gt; (OK is one Undo step)\".",
                    "While the profile is running it shows the last event and its whole time instead, for example \"Last press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end\"."
                ])
                + _good([
                    "<b>Switch the Map to the Control You Move</b> in the <b>Options</b> menu is a checkbox, selected at first. See " + _link("live", "Watch a press") + ".",
                    "<b>Text Size</b> opens four lists of sizes, one for each kind of text on the chart: box titles, box details, point labels and small notes. Each list marks the size the editor started with as \"(default)\". A change redraws the chart at once and changes nothing in the profile.",
                    "<b>Reset Text Sizes</b> puts every kind back. A box grows to fit larger text, and the lines in a box sit in the middle of it from top to bottom.",
                    "The options in the <b>Options</b> menu are the same for every profile.",
                    "<b>Show Only a Mode</b> opens a list of the modes. See " + _link("show-mode", "Show only one mode") + ".",
                    "The guide, grid and snap rows work as in the Device Mapping Editor. See " + _link("grid", "Use the grid, snapping and guides") + ".",
                    "<b>Fade Highlights</b> is a checkbox, selected at first. Clear it to keep each control's lights on until that control's next event.",
                    "<b>Insert › Action…</b> is grayed while the profile is running, but <b>Insert › Frame</b> still works. See " + _link("frames", "Frames") + ".",
                    "The two side panels can be pinned and folded, and you can drag their inner edge to resize them. In a narrow window they give way to the chart."
                ]),
            related: ["binding-flow-editor-about", "binding-flow-editor-undo", "binding-flow-editor-live"]
        },
        {
            id: "binding-flow-editor-views",
            section: window_,
            title: "Views and the Overview",
            body: "<p>The <b>View</b> dropdown at the top of the <b>Setup</b> panel lists the <b>Overview</b> and every view you have opened. Each view keeps its own zoom, pan and selection, and they are saved with the profile.</p>"
                + _how([
                    "Open the <b>View</b> dropdown and choose a name to switch to that view.",
                    "Double-click a control or a device in <b>Setup</b>, or right-click it and choose <b>Open View</b>, to open its view. If it is open already, you switch to it.",
                    "Click the <b>×</b> beside a view to close it. The <b>Overview</b> has none and can't be closed.",
                    "In the <b>Overview</b>, tick or clear the checkboxes in <b>Setup</b> to choose what the chart shows: devices, groups, controls, <b>Keyboard</b>, the modes and <b>Unbound (N)</b>."
                ])
                + _see([
                    "The checkboxes appear only while the <b>Overview</b> is shown. A box that is partly ticked means some of what is under it is ticked.",
                    "With something cleared, the status bar says \"Showing: Overview (2 devices, 1 mode, 31 bindings)\"; with nothing ticked, \"Showing: nothing ticked\"."
                ])
                + _good([
                    "A new device, control or mode arrives ticked.",
                    "Changing a view, a tick, the zoom or the pan does not mark the profile as changed. Views are written the next time you save.",
                    "<b>Options › Switch the Map to the Control You Move</b> opens the moved control's view at the end of the list."
                ])
        },
        {
            id: "binding-flow-editor-setup",
            section: window_,
            title: "Pick a control in the Setup panel",
            body: "<p>The <b>Setup</b> panel lists every device with its controls, the Logical Device, the modes and the outputs. Click a control to select it and bring it into view; double-click it to open a view of its paths. See " + _link("binding-flow-editor-views", "Views and the Overview") + ".</p>"
                + _how([
                    "Type in <b>Find a control…</b> to narrow the tree. The <b>Keyboard</b> entry lists the keys that have bindings; <b>No actions</b> lists no keys.",
                    "Choose <b>All</b>, <b>Bound</b> or <b>No actions</b> to show every control, the ones with a binding, or the ones with none.",
                    "Click a control. It is selected and its boxes are brought into view when the view draws them; what is shown does not change.",
                    "Double-click it, or right-click it and choose <b>Open View</b>, to open a view of its paths. <b>View › Show Only the Picked Control</b> does the same.",
                    "Choose <b>View › Show Everything</b> to go back to the <b>Overview</b> with everything ticked.",
                    "Scroll to the end of the tree for <b>Unbound (N)</b>. It lists every item no binding reaches, by mode. Click a row to find the item on the chart, or right-click it for <b>Show on Map</b>, <b>Delete</b>, <b>Layout ›</b> and <b>Reset Layout</b>."
                ])
                + _good([
                    "The <b>Unbound</b> group is left out when nothing is unbound. See " + _link("unbound-layouts", "Unbound items and layouts") + ".",
                    "A control dropped on empty chart does nothing.",
                    "To start a binding on a control that has none, see " + _link("start-binding", "Start a binding on a control with no binding") + "."
                ]),
            related: ["binding-flow-editor-start-binding", "binding-flow-editor-lanes", "binding-flow-editor-show-mode", "binding-flow-editor-about"]
        },
        // ---- Build a binding ----
        {
            id: "binding-flow-editor-start-binding",
            section: build,
            title: "Start a binding on a control with no binding",
            body: "<p>You can build a new binding in the editor, not only change one. Pick the control, and the editor draws its control box with an empty <b>out</b> point.</p>"
                + _how([
                    "In the <b>Setup</b> panel, pick a control that has no binding in the mode shown.",
                    "Drag from its out point to a box, or choose <b>Insert › Action…</b> after it.",
                    "The binding is made with that first connection, as one Undo step."
                ])
                + _good([
                    "The empty control box isn't saved. A binding with no connection out of it and no boxes placed for it never reaches the profile file.",
                    "This is how two controls can feed one action. Start a binding on each control, and connect both to the same box.",
                    "You can't start a binding while the profile is running."
                ]),
            related: ["binding-flow-editor-share-box", "binding-flow-editor-setup", "binding-flow-editor-connections"]
        },
        {
            id: "binding-flow-editor-connections",
            section: build,
            title: "Boxes, connection points and connections",
            body: "<p>A binding is boxes joined by connections. A connection runs from a named point on one box to another box. Several connections can leave one point, and several can arrive at one box.</p>"
                + _how([
                    "To connect, drag from a box's connection point to another box, or the other way. Press <b>Esc</b> during the drag to cancel it.",
                    "To select a leader, click it. To delete it, press <b>Delete</b> or choose <b>Edit › Delete</b>.",
                    "To select several boxes and connections, drag a rectangle on empty chart, or choose <b>Edit › Select All</b>.",
                    "To add a box, choose <b>Insert › Action…</b> or drag an item from the <b>Action Library</b> panel onto the chart."
                ])
                + _see([
                    "A box with several points names them beside the points: a Condition's <b>true</b> and <b>false</b>, a Tempo's <b>short</b> and <b>long</b>.",
                    "Response Curve and Axis Sensitivity have an <b>out</b> point. Only the connections that leave it get the changed value. Every other point gets the value as it arrived.",
                    "Connections are light lines between small round points. Green, red and blue show state only: lit, stopped and selected."
                ])
                + _good([
                    "Deleting a connection removes that connection alone and keeps both boxes.",
                    "A leader let go on empty chart keeps that end free. See " + _link("leaders", "Leaders") + ".",
                    "Deleting a box removes it and its connections, as one Undo step with no question. The boxes after it stay in the profile.",
                    "Every change takes effect on the open profile at once. There is no Apply.",
                    "The program refuses a connection into a box that can't take what arrives, or that brings a different input type. See " + _link("q-refused", "Why was my connection refused?") + "."
                ])
                + "<h4>The order of connections</h4>"
                + "<p>Connections that leave one point run one after another, lowest number first. A number shows on a point that has two or more connections.</p>"
                + _good([
                    "To change the order, right-click a connection and choose <b>Move Earlier</b> or <b>Move Later</b>. Each is one named Undo step.",
                    "A new connection takes the next number. Deleting one closes the gap.",
                    "If one connection stops, for example at a Condition that is false, the others on the same point still run."
                ]),
            related: ["binding-flow-editor-leaders", "binding-flow-editor-share-box", "binding-flow-editor-box-settings",
                      "binding-flow-editor-loops", "binding-flow-editor-q-refused"]
        },
        {
            id: "binding-flow-editor-leaders",
            section: build,
            title: "Leaders: draw, bend, detach and attach",
            body: "<p>A leader is a line that joins boxes. A leader with both ends on connection points is a connection, and the profile follows it. A leader with a free end is loose: it is only drawn on the chart.</p>"
                + _how([
                    "To draw a leader, drag from a box's output or input point. Let go on a point that fits to connect it, or on empty chart to leave that end free.",
                    "To move an end, select the leader and drag the handle at its end. Let go on a point to attach it, or on empty chart to leave it free. Press <b>Esc</b> to cancel.",
                    "To take an end off a box, right-click the leader and choose <b>Detach Output End</b> or <b>Detach Input End</b>.",
                    "To attach a free end, select the leader, right-click a box and choose <b>Reconnect to This Box</b>.",
                    "To bend a leader, right-click it and choose <b>Add Straight Spine</b> or <b>Add Curved Spine</b>. Drag a spine to move it.",
                    "To delete a spine, select it and press <b>Delete</b>. With no spine selected, <b>Delete</b> removes the selected leaders and boxes."
                ])
                + _see([
                    "A loose leader is dashed and dimmer, with an open ring at each free end. It never lights.",
                    "A leader gets brighter under the pointer. A click selects it and turns it green, with a handle at each end and each spine.",
                    "<b>Snap to Grid</b> and <b>Snap to Entities</b> apply to spines and free ends."
                ])
                + _good([
                    "A refused end is not lost. The leader stays with that end free where you let go, and the status bar says why.",
                    "A loose leader does nothing. The profile ignores it and Health names it. It is saved with the profile.",
                    "A loose leader is not kept in a Device Pack or a flow.",
                    "Each drag is one Undo step. Moving boxes leaves their leaders attached, and they follow.",
                    "<b>Tidy Everything</b>, <b>Tidy Selection</b>, <b>Align</b> and <b>Distribute</b> move boxes only. Spines and free ends stay where you put them.",
                    "While the profile is running, changes to a leader's look and spines and to loose leaders still work. Drawing, attaching or detaching an end that makes or removes a connection does not."
                ]),
            related: ["binding-flow-editor-leader-style", "binding-flow-editor-connections", "binding-flow-editor-q-leader-free",
                      "binding-flow-editor-grid"]
        },
        {
            id: "binding-flow-editor-leader-style",
            section: build,
            title: "Leader color, weight, outline and arrowheads",
            body: "<p>Each leader has its own look. The <b>Leader</b> menu and a leader's right-click menu use the same names as the Device Mapping Editor.</p>"
                + _table(["Row", "What it does"], [
                    ["<b>Leader Color…</b>", "Picks the leader's color. The theme's line color is the first choice."],
                    ["<b>Weight</b>", "0.8, 1.1, 1.5, 2.0, 2.5, 3.0 or 4.0. New leaders start at 1.5."],
                    ["<b>This Segment</b>, <b>All Segments</b>", "Make one segment or every segment <b>Curved</b>, <b>Straight</b> or <b>Right-Angle</b>. New leaders start right-angle."],
                    ["<b>Outline</b>", "<b>Solid</b>, <b>Dashed</b> or <b>Dotted</b>."],
                    ["<b>Arrowheads</b>", "<b>Start</b> and <b>End</b> each take <b>None</b>, <b>Solid</b> or <b>Hollow</b>. <b>Swap Heads</b> swaps the two."],
                    ["<b>Clear All Spines</b>", "Takes every spine off the selected leaders."],
                    ["<b>Copy Format</b>, <b>Paste Format</b>", "The last rows of the <b>Leader</b> section, in both menus. They copy one leader's look to others."]
                ])
                + _how([
                    "To copy a look, select a leader and choose <b>Copy Format</b> or press <b>Ctrl+Alt+C</b>. Select other leaders and choose <b>Paste Format</b> or press <b>Ctrl+Alt+V</b>.",
                    "To set the look new leaders start with, choose <b>Options › Leader Defaults</b>. <b>Reset Leader Defaults</b> puts the first choices back."
                ])
                + _good([
                    "Copy Format takes the weight, color, outline, arrowheads and the shape of the first segment. It leaves the spines out.",
                    "Paste Format is one Undo step. It is grayed until you have copied a format.",
                    "A leader's look is saved with the profile and makes no History entry. A connection keeps its look in a Device Pack, a Device Library configuration and a flow.",
                    "Changing the defaults changes no leader that is already drawn."
                ]),
            related: ["binding-flow-editor-leaders", "binding-flow-editor-window", "binding-flow-editor-undo"]
        },
        {
            id: "binding-flow-editor-share-box",
            section: build,
            title: "Use one action from two places",
            body: "<p>To use one box from two places, connect both places into that box. The box runs each time either connection brings it something, with the value that connection brings.</p>"
                + _how([
                    "Show both controls, by picking both or by showing everything.",
                    "Draw a connection from each control's box, or from any point, to the same action box.",
                    "To get a separate copy instead, select the box and choose <b>Edit › Duplicate</b> (Ctrl+D), or right-click it and choose <b>Duplicate</b>.",
                    "To copy boxes elsewhere, right-click them and choose <b>Copy</b> or <b>Cut</b>. Then right-click empty map and choose <b>Paste Here</b>.",
                    "To make boxes alike, right-click one and choose <b>Copy Format</b> (its size) or <b>Copy Settings</b>. Then right-click another and choose <b>Paste Format</b> or <b>Paste Settings</b>.",
                    "<b>Paste Settings</b> works on boxes of the same kind and keeps each box's name. The status bar says how many boxes changed."
                ])
                + _good([
                    "A box with several connections in is one live box with one memory. It doesn't wait for its other connections.",
                    "Two controls into one Smart Toggle means a press of either flips the same toggle.",
                    "A box that needs a separate memory for each place is two boxes. Use <b>Duplicate</b>.",
                    "A test that needs two controls at once is a Condition set to <b>All</b>.",
                    "If one press reaches a box by two connections, the box runs twice, in the order of the connections.",
                    "The Reference action is gone. This is its replacement."
                ]),
            related: ["binding-flow-editor-connections", "device-bindings-actions-smart-toggle", "device-bindings-actions-condition"]
        },
        {
            id: "binding-flow-editor-box-settings",
            section: build,
            title: "Change a box's settings",
            body: "<p>Each action has its own settings form. You open it from the box. The form holds only the action's own settings, because what used to be its lists are now the box's connection points.</p>"
                + _how([
                    "Double-click the box away from its values, or select it and press <b>Enter</b>. The form opens, titled with the action, the device, the control and the mode, for example \"Tempo · T.16000M · Button 3 · Mode Default\".",
                    "Change the settings. Above them, <b>Label</b> names the box, and <b>Activate on press</b> and <b>Activate on release</b> choose when it runs.",
                    "Choose <b>OK</b> to apply the settings as one Undo step, or <b>Cancel</b> to change nothing."
                ])
                + _see([
                    "While the form is open, the box stays outlined.",
                    "Each form of a branching action says, in one line, that its points are connected on the chart."
                ])
                + _good([
                    "The form doesn't block the editor. You can scroll and zoom the chart and move boxes while it is open.",
                    "Only one settings form is open at a time. Double-click another box and the open form comes to the front; nothing changes until you close it.",
                    "Undo and Redo are grayed until the form closes. <b>OK</b> with nothing changed makes no step.",
                    "Moving a box never makes <b>OK</b> fail, because a box's place isn't part of its settings.",
                    "If the same input is changed in another window, the chart follows. Then <b>OK</b> is refused with \"This input was changed while its action editor was open.\"",
                    "If the mode is deleted while the form is open, it closes with a notice that names the mode.",
                    "A form stays on the mode it was opened for when the mode on the bar changes.",
                    "To change one value on the box's second line, click it. It opens there on the box. With one box selected, <b>F2</b> opens its first value.",
                    "A press that turns into a drag only moves the box, and no value opens."
                ]),
            related: ["binding-flow-editor-connections", "binding-flow-editor-control-box", "device-bindings-actions-choose-action"]
        },
        {
            id: "binding-flow-editor-control-box",
            section: build,
            title: "The control box: Treat as, Note and order",
            body: "<p>The first box of every path is the control's own box. Double-click it away from its values to set <b>Treat as</b>, the control's virtual button settings and its <b>Note</b>.</p>"
                + _how([
                    "Double-click the control box away from its values.",
                    "Set <b>Treat as</b> for an axis or a hat, or write a <b>Note</b>.",
                    "To change the order of a control's bindings in the mode, right-click the control box and choose <b>Move Earlier</b> or <b>Move Later</b>."
                ])
                + _see([
                    "A control box whose <b>Treat as</b> isn't the control's own kind carries a small label beside its name, for example \"axis as button\"."
                ])
                + _good([
                    "Each binding has its own control box, with its own <b>Treat as</b>. One axis can hold several bindings in a mode, each with its own virtual button.",
                    "Bindings run in the order of their control boxes. <b>Move Earlier</b> and <b>Move Later</b> are Undo steps.",
                    "If the binding has connections, changing <b>Treat as</b> asks you first."
                ]),
            related: ["device-bindings-actions-treat-as", "device-bindings-actions-bindings", "binding-flow-editor-box-settings"]
        },
        {
            id: "binding-flow-editor-loops",
            section: build,
            title: "Loops and the Wait box",
            body: "<p>A loop of connections is allowed only when every way round it passes a <a href=\"topic:device-bindings-actions-wait\">Wait</a> box. This stops a loop from running with no pause.</p>"
                + _how([
                    "Add a <b>Wait</b> box (<b>Insert › Logic and Timing › Wait</b>).",
                    "Draw a connection from an action after it back to an earlier box.",
                    "Set Wait's <b>Repeat</b> to <b>Hold</b>, <b>Count</b> or <b>Toggle</b>."
                ])
                + _see([
                    "The connection a Wait box sends back is drawn dashed, with a loop mark.",
                    "While you drag a connection that would make a loop with no Wait box, the line turns red and the reason shows at the pointer.",
                    "A loop frame notes \"loops through the Wait box\". On a row's small path, a loop shows as a turn-back arrow with the word \"repeats\"."
                ])
                + _good([
                    "A connection that would make a loop with no Wait box is refused, however it is made. That holds for the editor, the control API and the plugin Applier.",
                    "A profile file that holds such a loop still opens. Health lists it as <b>Loop without a Wait box</b>, and the number on the toolbar counts it.",
                    "When the profile runs, only the boxes of that loop are left out, and the user log names them. The rest of the profile runs."
                ]),
            related: ["device-bindings-actions-wait", "binding-flow-editor-q-loop-health", "binding-flow-editor-q-refused"]
        },
        // ---- Watch, move and undo ----
        {
            id: "binding-flow-editor-lanes",
            section: watch,
            title: "Modes, gates and claims on the chart",
            body: "<p>The chart is one blank map. Each binding starts as a row of boxes, and the rows go down from the top left in Manage Modes' order. You can move any box anywhere.</p>"
                + _see([
                    "When the profile has more than one mode, each control box shows a small tag with its mode's name, for example \"Combat\". With one mode there is no tag.",
                    "Every path starts with its control, then two dashed gates, then its boxes. A leader joins the control to its <b>Mode</b> gate, and the <b>Mode</b> gate to its <b>Claim</b> gate.",
                    "The <b>Mode</b> gate says \"active\" when the path's mode is the current mode, and \"not active\" when it isn't. A path a child mode inherits reads \"active (inherited by &lt;child&gt;)\".",
                    "The <b>Claim</b> gate says \"claimed: &lt;device&gt;\" or \"not claimed\". Double-click it to open Module Setup for that device.",
                    "A child mode's own bindings are drawn as boxes. The bindings it inherits are one dashed chip, with the mode's tag, that names the controls. You can move the chip like a box.",
                    "While the profile is paused, a <b>Pause</b> gate is drawn on each path, and the boxes that keep running while paused are marked."
                ])
                + _good([
                    "The gates can't be deleted, and they aren't saved in the profile.",
                    "Their leaders are leaders like any other. You can detach, reconnect, delete, style and spine them, one Undo step each.",
                    "A path with a cut leader stops there, and Health names the leader.",
                    "A cut <b>Claim</b> leader is not used while the path ends only at an Xbox pad.",
                    "A central box joins the paths that pass the same Mode or Claim gate. You can select it, and <b>Delete</b> splits it back into gates, as <b>Split into Gates</b> does. That is one Undo step.",
                    "A mode's own bindings for a control replace its parent's. For a control it has no bindings for, the parent's run.",
                    "Two modes may reach the same box. It is drawn once, with the first such mode in Manage Modes' order, and carries the \"shared\" mark.",
                    "A box you drop on an empty part of the map belongs to the mode shown in the status bar. It has no binding until you connect it.",
                    "Switching modes stays allowed while the profile is running. The status bar and the Mode gates follow the current mode."
                ]),
            related: ["binding-flow-editor-setup", "modes-modes", "binding-flow-editor-running"]
        },
        {
            // D-16-GATES-RESIZE, D-16-GATES-CENTRAL (16 S372-S374, S70); Reset Size and Reset All Sizes.
            id: "binding-flow-editor-resize",
            section: watch,
            title: "Make a box bigger or smaller",
            body: "<p>Any box, gate, central box or free control box can be given a size of your own. Its text wraps to the width you give it.</p>"
                + _see([
                    "Click an item. Eight small squares appear on its edges and corners.",
                    "Drag an edge to change one side, or a corner to change both. Dragging the left or top side moves the item too.",
                    "The drag stops where the item's title would no longer fit on one line. A central box also keeps room for each of its points.",
                    "Press <b>Esc</b> while dragging to cancel the resize.",
                    "With several items selected, each shows its squares. Drag one: every selected item of the same type (control boxes, action boxes or central boxes) takes the same new size.",
                    "With <b>Options › Auto-Adjust Items While Resizing</b> selected (as at first), growing an item moves only what it would overlap, in the drag's direction. Making it smaller moves nothing back. Hold <b>Alt</b> as you let go to do the opposite for that one drag."
                ])
                + _good([
                    "One drag is one Undo step, for example \"Resize Map to vJoy\", with the items it moved out of the way.",
                    "Right-click a box, a control box, a gate or a central box and choose <b>Reset Size</b> to give it back its normal size. With several items selected it resets them all.",
                    "<b>Arrange › Reset All Sizes</b> puts every item back to its normal size, in one Undo step.",
                    "<b>Tidy Everything</b> and <b>Tidy Selection</b> keep your sizes.",
                    "A size is saved with the box's place. It travels with the binding and makes no History entry.",
                    "A box's points spread evenly along its edge once you have sized it.",
                    "A central box made with <b>Make a Central Box</b> is compact, with one point for each path, a little apart.",
                    "Its leaders gather on one vertical line on each side. A height you give it spreads the points evenly.",
                    "Resizing works while the profile is running."
                ]),
            related: ["binding-flow-editor-lanes", "binding-flow-editor-move-and-tidy", "binding-flow-editor-undo"]
        },
        {
            id: "binding-flow-editor-show-mode",
            section: watch,
            title: "Show only one mode",
            body: "<p>Use <b>View › Show Only a Mode</b> to look at one mode's bindings without the others in the way. The other modes stay on the chart, dimmed, so you keep your bearings.</p>"
                + _how([
                    "Choose <b>View › Show Only a Mode</b>, then the mode. Its row shows a check. The first row, <b>All Modes</b>, shows every mode at full strength.",
                    "Choose <b>View › Show Everything</b> to show every path again. It leaves the mode choice alone."
                ])
                + _see([
                    "Boxes, gates and chips of the other modes turn dimmed. You can't click, select, drag or connect them; clicks go to the empty map. Frames stay as they are.",
                    "The status bar says what is shown, for example \"Showing: T.16000M (4 controls) · Combat only, other modes dimmed\"."
                ])
                + _good([
                    "Show Only a Mode changes how the chart looks, not what it holds. It moves nothing, makes no Undo step and doesn't change the profile.",
                    "A box that the picked mode also reaches is drawn at full strength, even if another mode's binding reaches it too.",
                    "Tidy Everything still tidies the dimmed boxes. A frame you drag carries every box inside it, dimmed or not.",
                    "It works while the profile is running, and the lights on dimmed boxes are dimmed too.",
                    "The picked mode is kept for the whole program, like Fade Highlights. A profile that has no such mode shows all modes. It is cleared when the profile no longer has that mode, deleted or renamed.",
                    "<b>Show Only the Picked Control</b> is a separate choice: it narrows the chart to one control's paths. You can use both."
                ]),
            related: ["binding-flow-editor-lanes", "binding-flow-editor-setup", "modes-modes"]
        },
        {
            id: "binding-flow-editor-move-and-tidy",
            section: watch,
            title: "Move, tidy and zoom the boxes",
            body: "<p>Drag boxes to put them where you want. A box you haven't moved is laid out in rows from the top left. A new binding goes on the next free row below the lowest box.</p>"
                + _how([
                    "Drag a box, or several selected boxes. The move is one Undo step, made when you let go.",
                    "Choose <b>Arrange › Tidy Everything</b> to lay out every box in rows from the top left. One mode follows the next, with an empty row between them.",
                    "Choose <b>Tidy Selection</b> to line up only the selected boxes in rows, from where they are now.",
                    "Use the Align and Distribute commands on the <b>Arrange</b> menu to line boxes up.",
                    "To put boxes in a set shape, see " + _link("unbound-layouts", "Unbound items and layouts") + ".",
                    "Zoom with <b>View › Zoom In</b> and <b>Zoom Out</b>, from 10% to 400%. <b>Zoom to Fit</b> shows everything.",
                    "The mouse wheel zooms at the pointer, as in the Device Mapping Editor: the spot under the pointer stays under it. <b>Shift+wheel</b> scrolls across. <b>Ctrl+wheel</b> scrolls up and down.",
                    "To pan, drag with the middle mouse button anywhere, or hold <b>Space</b> and drag with the left button. The pointer is a hand while you pan.",
                    "The chart has no scroll bars. You can pan past the outermost box on every side, until only a fifth of the view still shows the chart. You can drag a box into empty space."
                ])
                + _good([
                    "A box's place is saved on the box in the profile. It travels with the binding in an export, a Device Library configuration, a restore and a Device Pack.",
                    "A move doesn't write a recovery copy by itself, and it makes no History entry. It is saved with your next ordinary save.",
                    "Tidy is one Undo step named \"Tidy Everything\" or \"Tidy Selection\", however many boxes move.",
                    "Zoomed out below 60%, a box shrinks to a chip with its title only. Press anywhere on a chip to select or move it, and drag a box around chips to select them. The connection points show only at 60% and above.",
                    "A chip says the full name of its box or control on one line.",
                    "A path's two gates become one dashed \"Mode · Claim\" chip while both are at home and both leaders are whole.",
                    "Items from another profile, such as a Device Pack or a Device Library configuration, keep their shape. They land together on the first free rows below everything.",
                    "Restore and importing a whole profile keep every box where it was saved.",
                    "The Swap's automatic backup puts everything back where it was, boxes included.",
                    "Moving and tidying boxes still work while the profile is running."
                ]),
            related: ["binding-flow-editor-undo", "binding-flow-editor-running", "binding-flow-editor-lanes", "binding-flow-editor-grid", "binding-flow-editor-unbound-layouts"]
        },
        {
            id: "binding-flow-editor-unbound-layouts",
            section: watch,
            title: "Unbound items and layouts",
            body: "<p>An <b>unbound item</b> is an item on the map that no binding reaches. For example, a box or flow joined to no control, a loop with no way in, or a control box with no binding yet. A layout puts the boxes in a set shape.</p>"
                + _how([
                    "Choose <b>Options › Show Unbound Items</b> to show them in the view of one control; it is selected at first. Clear it to see only the control's own paths. <b>Show Everything</b> always shows them.",
                    "Find them in the <b>Setup</b> panel, under <b>Unbound (N)</b>. Right-click a row and choose <b>Show on Map</b> to bring it into view.",
                    "Choose <b>Arrange › Layout ›</b> and then <b>Left to Right</b>, <b>Top to Bottom</b>, <b>Bands by Mode</b> or <b>Bands by Device</b>. It lays out the selected boxes, or everything when none is selected.",
                    "Right-click empty map, a box or a Setup row to see <b>Layout ›</b> and <b>Reset Layout</b> for what you clicked.",
                    "Choose <b>Arrange › Reset Layout</b> to put the same boxes back as they were first laid out. <b>Options › Default Layout ›</b> sets that shape."
                ])
                + _good([
                    "A layout keeps your sizes and bend points. <b>Reset Layout</b> forgets places, sizes and bend points, and keeps leader looks and connections.",
                    "The two layouts by mode and by device draw one frame for each mode or device. The next layout of the same boxes replaces those frames. Frames you made stay.",
                    "Each is one Undo step, named for the layout, and works while the profile is running.",
                    "When <b>Show Unbound Items</b> is clear, a box you drop in the view of one control is still made. The status bar says it was added as an unbound item."
                ]),
            related: ["binding-flow-editor-setup", "binding-flow-editor-move-and-tidy", "binding-flow-editor-undo"]
        },
        {
            // The Device Mapping Editor's grid, snapping and guides, the Flow Editor's own copy
            // (16 S59, S339, S340; D-16-NO-BANDS); the words are device_mapping_editor.js's.
            id: "binding-flow-editor-grid",
            section: watch,
            title: "Use the grid, snapping and guides",
            body: "<p>Use the grid and guides to line boxes up, as in the Device Mapping Editor.</p>"
                + "<h4>Grid and snapping</h4><ul><li>" + [
                    "<b>View › Grid</b> has <b>Show Grid</b> (<b>Ctrl+'</b>) and the grid's <b>Size</b>.",
                    "<b>View › Snap to Grid</b> (<b>Ctrl+Shift+'</b>) turns snapping to the grid on or off.",
                    "<b>View › Snap to Entities</b> (<b>Ctrl+Shift+;</b>) snaps to the edges and middles of other boxes, with guide lines.",
                    "Hold <b>Ctrl</b> while dragging to skip snapping."
                ].join("</li><li>") + "</li></ul>"
                + "<h4>Guides</h4><ol><li>" + [
                    "Drag down out of the top ruler for a horizontal guide, or right out of the left ruler for a vertical one.",
                    "Drag a guide to move it. Drop it on its ruler to delete it."
                ].join("</li><li>") + "</li></ol>"
                + _good([
                    "Boxes you move snap their edges or middles to a guide before anything else.",
                    "<b>View › Show Guides</b> (<b>Ctrl+;</b>) hides and shows them. <b>View › Clear Guides</b> removes them all.",
                    "With <b>Snap to Grid</b> on, a box you drop and a new binding land on the grid.",
                    "Guides work above and left of where the rows start too. A guide is added where you let go of it, and drawn at its place.",
                    "The guides are saved with the profile, as box places are. Each change is one Undo step, and History doesn't list them.",
                    "The grid settings and Show Guides are the same for every profile, and the editor keeps them as you left them."
                ]),
            related: ["binding-flow-editor-move-and-tidy", "device-mapping-editor-view", "device-mapping-editor-rulers"]
        },
        {
            id: "binding-flow-editor-frames",
            section: watch,
            title: "Frames",
            body: "<p>A frame is a labelled rectangle you draw round part of the chart. It keeps its boxes together and gives them a name, for example \"Throttle\". A frame is drawn behind the boxes and belongs to no mode, so you see it in every view.</p>"
                + _how([
                    "Choose <b>Insert › Frame</b>, then drag on the chart where the frame goes. Type its label and press <b>Enter</b>.",
                    "Drag the frame by its label or its edge. Every box that is fully inside it moves with it.",
                    "Hold <b>Ctrl</b> while you drag to move the frame alone, without the boxes.",
                    "Select the frame and drag one of its eight handles to change its size. Nothing else moves.",
                    "Double-click the label, or select the frame and press <b>F2</b>, to rename it.",
                    "Select the frame and press <b>Delete</b> to take it away. The boxes inside it stay where they are."
                ])
                + _good([
                    "Nothing is put into a frame for you. A box belongs to a frame only while it sits fully inside it.",
                    "You can draw and move a frame anywhere on the chart, above and left of where the rows start too.",
                    "Each change to a frame is one Undo step. Moving, resizing, renaming and deleting a frame also work while the profile is running. So does drawing a frame with <b>Insert › Frame</b>, but the rest of the Insert menu is grayed then.",
                    "A frame is saved with the profile's layout. It makes no History entry, and Compare doesn't count it.",
                    "<b>Tidy Everything</b> and <b>Tidy Selection</b> never move a frame.",
                    "Frames stay in the profile: an export of a device or a Device Library configuration doesn't take them."
                ]),
            related: ["binding-flow-editor-move-and-tidy", "binding-flow-editor-undo"]
        },
        {
            id: "binding-flow-editor-running",
            section: watch,
            title: "While the profile is running",
            body: "<p>While the profile is running, the Binding Flow Editor is for looking. You can't change what the profile does, but you can move boxes and tidy them.</p>"
                + _see([
                    "You can pick a control, filter, scroll, zoom, select, press a control to find it, and open a box's settings to read them.",
                    "Drawing connections, deleting, dropping, <b>OK</b> in a settings form and <b>Insert › Action…</b> are grayed out or do nothing.",
                    "The Action Library rows in the docked panel are grayed. The running note reads \"The profile is running.\""
                ])
                + _good([
                    "Every way in to the editor opens it for looking and moving boxes only. A drop on a row does nothing.",
                    "<b>Undo</b> works only when the newest step is a move of boxes. It is grayed when the newest step is a change to the connections, and the list stays in order.",
                    "Frames are layout too: you can draw, move, resize, rename and delete a frame.",
                    "Stop the profile to change a binding."
                ]),
            related: ["binding-flow-editor-live", "binding-flow-editor-move-and-tidy", "device-bindings-actions-q-cannot-edit"]
        },
        {
            id: "binding-flow-editor-live",
            section: watch,
            title: "Watch a press: the lights",
            body: "<p>While the editor is open and the profile is running, every event on a control lights its path. A press, a release, an axis move or a hat change all light it.</p>"
                + _see([
                    "The control, gates, boxes and connections the event took light up green. The ones it didn't take stay gray. The control's box and the output boxes it reached are bright green, so the two ends of the path stand out.",
                    "Each control lights on its own, so two controls pressed together are both lit, and so are their rows in <b>Setup</b>. A new event on a control replaces that control's lights.",
                    "A control's light fades 2 seconds after its last event. While the control is held (a button down, a hat pushed, an axis moved well off centre) it stays lit. It fades 2 seconds after you let it go.",
                    "To keep the lights on, clear <b>View › Fade Highlights</b>. Each control's lights then stay until its next event.",
                    "A release that comes less than half a second after its press keeps the press's path lit beside its own. A quick tap then shows what the press reached, and the status bar says, for example, \"Last press and release: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end\".",
                    "A box that ran more than once for one press shows a small count, \"×3\", or \"round 3\" inside a Wait loop.",
                    "Where a press stopped, the box turns red and says why, for example \"stopped here: Button 5 isn't held (nothing on false)\". A binding that didn't run shows \"not run: another mode\" or \"not run: paused\" on its gate.",
                    "For an axis, a small label on the lit connections shows the value, such as 0.42 into a Response Curve and 0.31 out of it.",
                    "Point at a lit connection to see that step's time. The status bar shows the whole time, end to end."
                ])
                + _good([
                    "With the profile stopped, the chart shows no lights, and stopping the profile clears them.",
                    "Showing the lights changes nothing about what a press does. It doesn't count a press twice.",
                    "Axis labels update no more often than Trace's axis rate, and end on the real final value when the axis stops.",
                    "The stop reason says the same words as Trace's Path row."
                ])
                + "<h4>Find a control by pressing it</h4>"
                + "<p>With the editor open, press a control on a device, whether or not the profile is running.</p><p>The editor selects it in <b>Setup</b> and scrolls the tree to it, with a green edge round its row. It brings its path into view in every mode that has one, and outlines it in green. It finds joystick buttons, axes and hats only, not keys or the Logical Device.</p>"
                + _good([
                    "If its paths don't fit the view, the editor zooms out until they all show, and stays there.",
                    "A found path comes into view whole, with its control box's mode tag.",
                    "While <b>Options › Switch the Map to the Control You Move</b> is selected, which it is at first, the map switches to that control. If you are looking at one control, the map shows the control you moved. If the map shows everything, the control is found where it is.",
                    "With it clear, the map stays as it is. The control's row is still found in <b>Setup</b>, and the status bar says \"Pressed: &lt;control&gt; (not shown)\".",
                    "A control the map doesn't show is found in <b>Setup</b> only while <b>Options › Input highlighting</b> is on and nothing holds it. Calibration, Listen and a running profile hold it, as on the Device Bindings page. A control the map shows is found whether or not the profile is running."
                ]),
            related: ["binding-flow-editor-running", "tools-trace", "binding-flow-editor-lanes"]
        },
        {
            id: "binding-flow-editor-undo",
            section: watch,
            title: "Undo and Redo in the Binding Flow Editor",
            body: "<p>The Binding Flow Editor and the four binding pages share one Undo list. <b>Ctrl+Z</b> in either window takes back the latest change made in either, and each step's name says where it was made.</p>"
                + _see([
                    "<b>Edit › Undo</b> and <b>Redo</b> read \"Undo &lt;name&gt;\" and \"Redo &lt;name&gt;\".",
                    "Every right-click menu on the map starts with the same <b>Undo</b> and <b>Redo</b>, each with its step's name and key.",
                    "One step is one change to the connections, one <b>OK</b> in a box's settings, one Delete, or one move of boxes.",
                    "A Tidy, Align or Distribute is one step, and so is one change a page makes to groups, order or names."
                ])
                + _good([
                    "The list keeps 50 steps. A new change clears Redo, and opening another profile empties the list.",
                    "While a box's settings are open, Undo and Redo are grayed.",
                    "Changes made by the control API, the plugin Applier, Search's fix and Manage Modes have their own Undo. They show in an open chart but aren't steps here.",
                    "Saved changes are also kept in <a href=\"topic:tools-history\">History</a>. A move of boxes makes no History entry."
                ]),
            related: ["device-bindings-actions-undo", "binding-flow-editor-running", "tools-history"]
        },
        {
            id: "binding-flow-editor-library-panel",
            section: watch,
            title: "The Action Library panel",
            body: "<p>The panel on the right of the editor lists the actions and flows of the Action Library. To add one, drag its row onto the chart or onto a control's box. Or select the row and press <b>Enter</b>, or right-click it and choose <b>Use in Flow Editor</b>.</p>"
                + _see([
                    "<b>Open Library</b> at the top.",
                    "A box <b>Find an action or a flow…</b>. Type in it and the list narrows as you type.",
                    "<b>Show</b> and <b>Level</b> as boxed buttons under the find box, on one row when the panel is wide enough. If you drag the panel narrower, <b>Level</b> wraps to its own line.",
                    "A boxed <b>Fits</b> list at the panel's full width, that follows the control you picked. It reads \"Fits: &lt;control&gt; (a button / an axis / a hat)\", or \"Fits: any control\" when several controls are shown or none is picked.",
                    "Four groups with their counts: <b>Plain actions</b>, <b>Built-in flows</b>, <b>Mine</b> and <b>Imported</b>. <b>Plain actions</b> holds every action your Add Action Menu in Options offers, in its order."
                ])
                + _good([
                    "Choose <b>Any control</b> in the <b>Fits</b> list to switch the filter off, and the picked control to follow it again.",
                    "Options › Actions › Add Action Menu keeps ordering and hiding the actions here, in the <b>Insert</b> menus and in the row menu's <b>Insert</b>.",
                    "The panel can be pinned and folded like the Device Mapping Editor's panels, and it remembers its width. The list has its own scroll bar strip at the right, so no row is covered.",
                    "While the profile is running, the rows are grayed.",
                    "Inserting a flow needs no question. It goes in at once, wherever you drop it or however you choose Insert.",
                    "A mode the flow tests that the profile doesn't have is made, under Default. So is a Logical Device input, OSC input or OSC target the flow names and the profile doesn't have.",
                    "A vJoy this PC doesn't have is replaced by one of this PC's vJoys, the ones neither the profile nor the flow uses first. An output another action of the profile already sends to keeps the flow's own vJoy.",
                    "Inserting only adds, and one Undo takes the whole insert back, with the modes and inputs it made."
                ]),
            related: ["options-profile-add-action-menu", "device-bindings-actions-right-click", "binding-flow-editor-connections"]
        },
        {
            id: "binding-flow-editor-small-path",
            section: watch,
            title: "Read the small path on a row",
            body: "<p>On the binding pages, a row whose binding is more than one plain output shows a small path in place of the chip. It reads the same on Device Bindings, Keyboard, Logical Device and OSC.</p>"
                + _see([
                    "One tag for each box, in order. A tag names the action and where it goes, as the chip does.",
                    "A fork is drawn as a split with each point named, such as short and long, or true and false. A join is drawn as the branches meeting at one output.",
                    "A loop through a Wait box is a turn-back arrow with the word \"repeats\".",
                    "A control with more than one binding shows one path for each, on its own line, in the order they run. After three it says \"+N more bindings\".",
                    "A path of more than about six tags folds into \"… +N\". Point at the row to see the whole path."
                ])
                + _good([
                    "Point at a row to see a small picture of the binding's chart with its gates. The button <b>Edit in Flow Editor</b> is there too.",
                    "The line \"Double-click the row or press Enter to open it in the Binding Flow Editor.\" shows there too.",
                    "The path changes at once when the binding changes, whether in the editor, by Undo, by a History restore or from another window.",
                    "A Map to vJoy box that can't be sent shows the red \"⚠\" and its tooltip on its tag."
                ]),
            related: ["device-bindings-actions-device-bindings-page", "binding-flow-editor-about"]
        },
        // ---- Common questions ----
        {
            id: "binding-flow-editor-q-refused",
            section: questions,
            title: "Why was my connection refused?",
            body: "<p>The program refuses a connection it can't make, and says why in one line in the status bar. Nothing changes and no message box opens.</p>"
                + _see([
                    "\"Not connected: that would make a loop without a Wait box.\" Send one connection of the loop through a <b>Wait</b> box.",
                    "\"Not connected: Tempo takes a button, and X Axis is an axis.\" A box takes the input type of the connections that reach it.",
                    "A connection from a box to itself is refused too."
                ])
                + _good([
                    "The control API gives the same sentence as its reason."
                ]),
            related: ["binding-flow-editor-connections", "binding-flow-editor-loops"]
        },
        {
            id: "binding-flow-editor-q-leader-free",
            section: questions,
            title: "Why does my leader end in the air?",
            body: "<p>An end that does not touch a point is free. A leader let go on a point that does not fit stays, with that end free where you let go. The status bar says why.</p>"
                + _how([
                    "Drag the free end onto a point that fits, or right-click a box and choose <b>Reconnect to This Box</b>.",
                    "Or leave it loose. A loose leader is drawn dashed, does nothing, and Health names it."
                ]),
            related: ["binding-flow-editor-leaders", "binding-flow-editor-q-refused"]
        },
        {
            id: "binding-flow-editor-q-add-action-gone",
            section: questions,
            title: "How do I add an action now?",
            body: "<p>The binding pages no longer have an action pane or a tree of actions. Use <b>Insert</b> in the row menu to add an action, and the Binding Flow Editor to set it up.</p>"
                + "<p>Double-click a row, or press <b>Enter</b>, to open the editor on that control.</p>",
            related: ["device-bindings-actions-add-action", "binding-flow-editor-about"]
        },
        {
            id: "binding-flow-editor-q-loop-health",
            section: questions,
            title: "What is \"Loop without a Wait box\"?",
            body: "<p>Health lists it when a profile holds boxes that make a loop with no Wait box in it. The profile doesn't run those boxes.</p>"
                + _how([
                    "Choose <b>Open</b> on the line. The Binding Flow Editor opens at that control with the loop shown.",
                    "Send one connection of the loop through a <b>Wait</b> box, or delete a connection."
                ]),
            related: ["binding-flow-editor-loops", "tools-health"]
        }
    ]
}
