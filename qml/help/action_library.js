// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: the Action Library (16 S151-S175; 01 S258, S262): the one window with the ready-made
// actions and flows, how to find an item, what its details show, and what you can do with it. Written
// to claude/writing-guide.md: each topic opens with what it's for, then "How to", "What you see" and
// "Good to know" (empty sections left out); on-screen labels in bold, exactly as shown. The words come
// from claude/glossary.md rows 285-290: "flow" for a saved group of boxes and connections, "Action
// Library" for the window and the docked panel, "Library" alone for the Device Library.
// D2 adds the lines for Use in Flow Editor and for dragging a row into the editor (S189-S207).

.pragma library

var chapter = { id: "action-library", title: "Action Library" }

function t(id, section, title, body, related) {
    return { id: id, section: section, title: title, body: body, related: related || [] }
}

function topics() {
    var window_ = "The window"
    var items = "Work with items"
    var questions = "Common questions"
    return [
        // ---- The window ----
        t("action-library-about", window_, "The Action Library",
            "<p>The <b>Action Library</b> keeps ready-made actions and flows in one place. A flow is a saved group of boxes and connections that you can reuse in any binding.</p>"
            + "<p>Use it to find a flow that already does what you want, read how it works, and keep your own flows for later.</p>"
            + "<h4>How to</h4>"
            + "<ol>"
            + "<li>Choose <b>Tools › Mapping › Action Library</b> <a href=\"show:menu/Tools/Mapping/Action Library\">Show me ›</a> <a href=\"open:tools.actionLibrary\">Open ›</a>.</li>"
            + "<li>Or, in the Binding Flow Editor, choose <b>Open Library</b> above the list of actions.</li>"
            + "<li>Or choose the <b>(i)</b> on a row of that list. The window opens with that item selected.</li>"
            + "<li>You can also press <b>Ctrl+K</b> and type <b>library</b> or <b>flow</b>.</li>"
            + "</ol>"
            + "<h4>Good to know</h4>"
            + "<ul>"
            + "<li>There is one Action Library window. Opening it again raises it.</li>"
            + "<li>The window keeps its size and place, and it stays open while you work elsewhere.</li>"
            + "<li>The Binding Flow Editor's docked list shows the same items, and its item menu has one more row, <b>Use in Flow Editor</b>. The window adds the details.</li>"
            + "<li>To use an item, go to the docked list. Drag the row onto the chart or onto a control's box, or right-click it and choose <b>Use in Flow Editor</b>. The window has no <b>Use in Flow Editor</b> button.</li>"
            + "</ul>",
            ["action-library-window", "action-library-find"]),
        t("action-library-window", window_, "What the window shows",
            "<p>The details of the selected item are on the left and the list is on the right.</p>"
            + "<h4>What you see</h4>"
            + "<ul>"
            + "<li>At the top of the list: <b>Find</b> with <b>Import Flow…</b> beside it, then <b>Show</b> and <b>Level</b> on one row, then <b>Fits</b> across the full width. See <a href=\"topic:action-library-find\">Find an item</a>.</li>"
            + "<li><b>Import Flow…</b> is beside <b>Find</b>. See <a href=\"topic:action-library-share\">Share a flow</a>.</li>"
            + "<li>Four folding groups, each with its count:<ul>"
            + "<li><b>Plain actions</b>: the kinds of action the program offers. This group starts closed.</li>"
            + "<li><b>Built-in flows</b>: flows that come with the program. You can use and copy them, but not change them.</li>"
            + "<li><b>Mine</b>: flows you saved or copied. The newest comes first.</li>"
            + "<li><b>Imported</b>: flows you brought in from a <b>.gflow</b> file. The newest comes first.</li>"
            + "</ul></li>"
            + "<li>Each row has its name and a tag, <b>Simple</b> or <b>Advanced</b>, on a flow. A long name is cut with “…” and shows in full when you point at it.</li>"
            + "</ul>"
            + "<h4>Good to know</h4>"
            + "<ul>"
            + "<li>A group's heading only folds or unfolds it.</li>"
            + "<li>A group with nothing in it still shows, with a count of 0.</li>"
            + "</ul>",
            ["action-library-about", "action-library-details"]),
        t("action-library-find", window_, "Find an item",
            "<p>Four controls above the list narrow it, so you see only what fits your task. The counts in the headings follow them.</p>"
            + "<h4>What you see</h4>"
            + "<ul>"
            + "<li><b>Find</b>: type to narrow the list as you type. It looks in the name and in the descriptions. For a plain action it looks in the name and the line that says what it does.</li>"
            + "<li><b>Show</b>: <b>All</b>, <b>Actions</b> or <b>Flows</b>.</li>"
            + "<li><b>Level</b>: <b>Any</b>, <b>Simple</b> or <b>Advanced</b>. It narrows flows only. Plain actions have no level, so <b>Show</b> decides them.</li>"
            + "<li><b>Fits</b>: <b>any control</b>, <b>a button</b>, <b>an axis</b> or <b>a hat</b>. It keeps the items that can start from that kind of control.</li>"
            + "</ul>"
            + "<h4>Good to know</h4>"
            + "<ul>"
            + "<li>The window remembers <b>Show</b> and <b>Level</b> for the next time. <b>Find</b> starts empty.</li>"
            + "<li><b>Fits</b> is not remembered. If the Binding Flow Editor shows one control, it starts as that control's kind.</li>"
            + "<li>The docked list in the editor has its own <b>Show</b> and <b>Level</b>. They start at <b>All</b> and <b>Any</b> each time.</li>"
            + "</ul>",
            ["action-library-window", "action-library-details"]),
        t("action-library-details", window_, "Read an item's details",
            "<p>Select a row to read about it before you use it. The facts line comes first, for example “Built-in · Simple · fits a button · a flow of 2 boxes with 1 open end · read-only”.</p>"
            + "<h4>What you see</h4>"
            + "<ul>"
            + "<li><b>What it does</b>: what the item is for.</li>"
            + "<li><b>Where to use it</b>: the kind of control or binding it suits.</li>"
            + "<li><b>How it flows</b>: the boxes and connections, drawn as the editor draws them. You can only look at it here.</li>"
            + "<li><b>Settings you'll want to change</b>: the boxes to set after you use it.</li>"
            + "<li>A plain action shows its heading, what it does, the controls it fits and its connection points. It has no chart.</li>"
            + "</ul>"
            + "<h4>Good to know</h4>"
            + "<ul>"
            + "<li>A section with nothing to say is left out. <b>How it flows</b> always shows for a flow.</li>"
            + "<li>An open end is a hollow circle with “open end” beside it. It is where your control connects, or where you connect something later.</li>"
            + "<li>A numbered badge on the chart matches a line in the list under it.</li>"
            + "</ul>",
            ["action-library-window", "action-library-items"]),
        // ---- Work with items ----
        t("action-library-items", items, "Copy, rename and delete a flow",
            "<p>The item menu holds what you can do with a row. Right-click it, or select it and press the <b>Menu</b> key or <b>Shift+F10</b>.</p>"
            + "<h4>How to</h4>"
            + "<ol>"
            + "<li>Select a flow.</li>"
            + "<li>Choose a button under its details, or open the item menu.</li>"
            + "<li>Choose <b>Duplicate to Mine</b> to keep a copy you can change. The copy is called “<i>name</i> (copy)” and is selected for you.</li>"
            + "<li>Choose <b>Rename…</b> to change its name. A name is one line of up to 40 characters.</li>"
            + "<li>Choose <b>Edit Description…</b> to change the description. It can be as long as you like.</li>"
            + "<li>Choose <b>Show in Folder</b> to open the folder that holds its file.</li>"
            + "<li>Choose <b>Delete…</b> and confirm. The file is removed.</li>"
            + "</ol>"
            + "<h4>Good to know</h4>"
            + "<ul>"
            + "<li>In the window, a built-in flow only offers <b>Duplicate to Mine</b> and <b>Export Flow…</b>. The editor's docked list also offers <b>Use in Flow Editor</b>. A built-in flow is part of the program, so it has no file and can't change.</li>"
            + "<li>A plain action is part of the program too, so the window has nothing to change on it.</li>"
            + "<li><b>Delete…</b> can't be undone, and it adds nothing to the History.</li>"
            + "<li>You can do all of this while a profile is running.</li>"
            + "<li>Use the arrow keys to move through the list. <b>Delete</b> asks to delete a flow of Mine or Imported.</li>"
            + "</ul>",
            ["action-library-details", "action-library-share"]),
        t("action-library-share", items, "Share a flow",
            "<p>A flow is one <b>.gflow</b> file, so you can send it to a friend or bring one in.</p>"
            + "<h4>How to</h4>"
            + "<ol>"
            + "<li>To bring flows in, choose <b>Import Flow…</b> and pick one or more <b>.gflow</b> files. Or drag the files onto the window.</li>"
            + "<li>To send one out, select the flow and choose <b>Export Flow…</b>.</li>"
            + "</ol>"
            + "<h4>Good to know</h4>"
            + "<ul>"
            + "<li>Imported flows go into <b>Imported</b>, and the last one you added is selected.</li>"
            + "<li>Only <b>.gflow</b> files can be added.</li>"
            + "<li>Any flow can be exported, built-in ones too. <b>Export Flow…</b> is the way to keep a copy of a flow outside the program.</li>"
            + "</ul>",
            ["action-library-items", "action-library-about"]),
        // ---- Common questions ----
        t("action-library-q-changed", questions, "Why can't I change a built-in flow?",
            "<p>Built-in flows come with the program, so they stay as they are. That way they are always there when you need them.</p>"
            + "<p>Choose <b>Duplicate to Mine</b> to get a copy. You can rename and describe the copy, and use it like any other flow.</p>",
            ["action-library-items"]),
        t("action-library-q-file", questions, "I put a file in the folder by hand. Where is it?",
            "<p>The window reads the folder again each time you switch back to it. Click the window, and the file shows in <b>Mine</b> or <b>Imported</b>.</p>"
            + "<p>To add a file from any other folder, choose <b>Import Flow…</b>.</p>",
            ["action-library-share"])
    ]
}
