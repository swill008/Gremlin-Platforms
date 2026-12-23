// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: Plugins (the Plugins window, turning a plugin on, the
// Elite Dangerous: Commands window). Written to claude/plans/help-style-guide.md:
// each topic opens with what it's for, then "How to", "What you see" and
// "Good to know" (empty sections left out).

.pragma library

var chapter = { id: "plugins", title: "Plugins" }

function _how(items) {
    return "<h4>How to</h4><ol><li>" + items.join("</li><li>") + "</li></ol>"
}

function _see(items) {
    return "<h4>What you see</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _good(items) {
    return "<h4>Good to know</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function topics() {
    var section = "Plugins"
    return [
        {
            id: "plugins-window",
            section: section,
            title: "Turn a plugin on",
            body: "<p>A plugin adds support for one other program, such as a game. It helps you make bindings for that program. It never adds an action, and it never changes your profile by itself.</p>"
                + "<p>A plugin is a program that can do anything you can do on this PC. Every plugin starts off, and it only runs after you enable it.</p>"
                + _how([
                    "Choose <b>Plugins › Plugins…</b> <a href=\"open:plugins.window\">Open ›</a>.",
                    "Pick a plugin in the list.",
                    "Choose <b>Enable</b>. A box names the plugin, its maker, its version and its file, says which files it can change, and asks you to confirm. <b>Cancel</b> is the main button.",
                    "Choose <b>Settings</b> to see the plugin's window. A plugin that is on also has its own item in the <b>Plugins</b> menu."
                ])
                + _see([
                    "<b>On</b>, <b>Off</b> or <b>Needs update</b> beside each plugin, with its name, version and maker.",
                    "The plugin you picked shows its details, one box for each part. They say what it can do, which files it reads and changes, and where it is. <b>Files it can change</b> also names a folder you typed in, while <b>Allow writing to this folder</b> is selected.",
                    "<b>Enable</b> or <b>Disable</b>, <b>Settings</b>, <b>Open Plugins Folder</b> and <b>Remove…</b>. Right-click a plugin for <b>Settings</b>, <b>Enable</b> or <b>Disable</b>, <b>Open Plugin's Folder</b> and <b>Remove…</b>."
                ])
                + _good([
                    "<b>Needs update</b> means the plugin was made for another version of Gremlin-Platforms. It isn't loaded. Ask its maker for a new one.",
                    "If a plugin's file changes, the plugin is off again and asks again.",
                    "If a plugin ever fails to answer, the program carries on and says so. A plugin that was running when the program crashed is off at the next start.",
                    "<b>Remove…</b> asks first, then moves the plugin's folder to the Recycle Bin. Bindings the plugin made keep working. They are ordinary bindings.",
                    "Plugins live in the <b>Plugins</b> folder. You can change it in <b>Options › Folders</b>. The change applies from the next start.",
                    "Turning a plugin on or off is listed in <b>History</b> under the plugin's name.",
                    "To follow what a plugin does, select <b>Plugin activity</b> on the <b>Trace</b> tab. Each event the plugin gets and each call it makes is one line with its name and time."
                ]),
            related: ["plugins-elite-commands", "plugins-map-to-control", "options-profile-folders"]
        },
        {
            id: "plugins-elite-commands",
            section: section,
            title: "Find a command in Elite Dangerous: Commands",
            body: "<p><b>Elite Dangerous: Commands</b> lists every command in the game, so you can give each one a control on your stick. It reads Elite's own keybinds files. It changes Elite's files only when you make keybinds active or rebind a command, and it keeps a backup first.</p>"
                + _how([
                    "Turn the plugin on. See <a href=\"topic:plugins-window\">Turn a plugin on</a>.",
                    "Choose <b>Plugins › Elite Dangerous: Commands</b>.",
                    "Pick a tab: <b>General</b>, <b>Ship</b>, <b>SRV</b> or <b>On Foot</b>. The window opens on <b>General</b> the first time, then on the tab you used last.",
                    "Open a group to see its commands, or type in <b>Find</b>. Groups with a match open by themselves.",
                    "Right-click a command for <b>Map to Control…</b>, <b>Find uses…</b>, <b>Go to Binding</b>, <b>Remove Binding</b>, <b>Copy Name</b>, <b>Copy Key</b>, <b>Rebind in Elite…</b> and <b>Undo</b>. A command with nothing bound also has <b>Accept Not Bound</b>. Right-click a group heading for <b>Open All</b>, <b>Close All</b>, <b>Close Other Groups</b> and <b>Accept All Not Bound in This Group</b>."
                ])
                + _see([
                    "Elite's own groups, in Elite's order. A closed group shows how many commands it holds.",
                    "For each command, what it is bound to in Elite, in two columns: <b>Keyboard</b> and <b>Controller</b>. Mouse buttons are in <b>Controller</b>.",
                    "A <b>—</b> means that kind could be bound and isn't. A blank cell means it can't be bound for that command.",
                    "A green <b>Mapped</b> tag means a Gremlin binding is linked to it, and a grey <b>Not offered</b> tag means it can't be mapped.",
                    "<b>Folder found</b> (green) or <b>Folder not found</b> (amber) on the Bindings folder row. When the folder can't be read, the list says <b>Bindings Not Found</b> and the reason is in the box. An area the keybinds have no commands in says <b>These keybinds have no commands in this area.</b>",
                    "<b>Open All</b> and <b>Close All</b> for the groups.",
                    "A <b>?</b> beside a heading or a row explains it."
                ])
                + _good([
                    "<b>Elite's Bindings folder</b> is a setting of the plugin. It is the standard folder at first. <b>Folder found</b> sits on its row.",
                    "<b>Browse…</b> next to <b>Elite's Bindings folder</b> and <b>Game folder</b> opens the folder chooser. The folder you pick fills the box. Then choose <b>Use This Folder</b> or <b>Use This Game Folder</b>.",
                    "Elite's files in a Bindings folder you typed in are changed only if you select <b>Allow writing to this folder</b> under its row. The checkbox is clear at first, and choosing another folder clears it. The standard folder needs no select.",
                    "<b>Open Folder</b> at the end of the <b>Elite's Bindings folder</b> row and the <b>Game folder</b> row opens that folder in Explorer. It is grayed out when the folder doesn't exist.",
                    "<b>Game folder</b> is where Elite is installed. Gremlin finds it in your Steam libraries, Epic and the Frontier launcher. A folder you type wins, and an empty box shows the folder it found in grey.",
                    "Each tab reads its own keybinds file. Elite's <b>StartPreset</b> file says which one.",
                    "The list is long, so only the rows you can see are drawn. The group headings stay while you scroll."
                ]),
            related: ["plugins-window", "plugins-map-to-control", "plugins-cannot-offer", "plugins-keybinds", "plugins-rebind", "plugins-checks", "plugins-watch"]
        },
        {
            id: "plugins-map-to-control",
            section: section,
            title: "Map a command to a control",
            body: "<p>Map to Control makes the binding for you. You pick a command, press a control, and the plugin adds the action that sends what Elite expects.</p>"
                + _how([
                    "Stop the profile if it is running. Pressing a control while it runs would also do what it is bound to.",
                    "Pick a command in <b>Elite Dangerous: Commands</b>.",
                    "Choose <b>Press to Bind Control</b> and press the control you want to use. A small box says <b>Press a control…</b>, and <b>Esc</b> cancels it.",
                    "Read <b>What will be added</b>. It lists the actions and the vJoy outputs that will be selected.",
                    "Choose <b>Map to Control</b>. The binding is added in the mode you chose, and its Note is the command's name.",
                    "Choose <b>Undo</b> to take back the plugin's last changes."
                ])
                + _see([
                    "A <b>Map to Keyboard</b> action, with any modifier keys first, when Elite expects a key.",
                    "A <b>Map to vJoy</b> action when Elite expects a vJoy button, a hat direction or half an axis. A modifier button gets a second one.",
                    "If the control already does something, the window shows what it does and asks whether to add beside it or to replace it.",
                    "If another command already uses that control, an amber box names it with <b>Use Anyway</b>, <b>Change Mine</b> and <b>Change</b> followed by the other command."
                ])
                + _good([
                    "If the vJoy output isn't selected in Output Module Setup, the plugin selects it and says so under <b>What will be added</b>.",
                    "You can change the Note afterwards in Device Bindings. The new binding is saved with your profile, so choose <b>File › Save Profile</b>.",
                    "If Elite's file changes later, the plugin lists the bindings that no longer match and offers to update them. Nothing changes until you say so."
                ]),
            related: ["plugins-elite-commands", "plugins-vjoy-order", "plugins-cannot-offer", "device-bindings-actions-map-to-vjoy"]
        },
        {
            id: "plugins-vjoy-order",
            section: section,
            title: "Tell Elite which vJoy device is which",
            body: "<p>Elite numbers vJoy devices its own way. The vJoy rows in <b>Hardware</b> check that Elite's numbers match yours, so a command lands on the right device.</p>"
                + _how([
                    "Open <b>Elite Dangerous: Commands</b> and look at the <b>Hardware</b> section.",
                    "On each vJoy row, choose <b>Check</b> and move a control that sends to that vJoy device. The row says <b>Confirmed</b> when it matches."
                ])
                + _good([
                    "You confirm this once. The plugin warns you when your vJoy devices change.",
                    "Gremlin follows what the control is bound to in the open profile, in the mode shown in the window. If it sends to another vJoy device, you can choose <b>Use vJoy device 2</b> (or whichever it is) or move another control."
                ]),
            related: ["plugins-map-to-control", "home-devices-vjoy-output"]
        },
        {
            id: "plugins-keybinds",
            section: section,
            title: "Use someone else's keybinds in Elite",
            body: "<p>Keybinds are a set of key and control assignments for Elite. You can keep your own and imported ones, and one is <b>Active</b>. Importing is done in the Elite window, with no extra screen.</p>"
                + _how([
                    "Choose <b>Import Keybinds…</b> in the <b>Keybinds</b> bar at the top. The program's own Open File dialog opens. Pick the file.",
                    "Pick the imported keybinds in the bar.",
                    "In the <b>Hardware</b> section, choose which of your devices stands for each of theirs, or <b>Nothing: leave these empty</b>. The same model of yours is chosen for you.",
                    "Look at the list. Each row shows <b>theirs → mine</b>. Change a single row with <b>Press to Bind Control</b>.",
                    "Choose <b>Make Active</b>. The window shows what changes in your profile, then writes Elite's files.",
                    "To name a keybinds or see what it holds, choose <b>Properties…</b> next to <b>Import Keybinds…</b>."
                ])
                + _see([
                    "<b>Active in Elite:</b> and the name of the keybinds Elite uses now. It shows only when it is not the keybinds you picked.",
                    "A <b>Compare</b> view that lists what differs between two keybinds, tagged Changed, Added or Removed. With nothing picked it says <b>Pick keybinds to compare with yours.</b>",
                    "<b>Recommended: Button 12</b> for a command, taken from your other profiles and configurations. Its <b>?</b> says how it was found.",
                    "<b>Used in Ship</b> on a control that another command already uses in that area.",
                    "In <b>Properties…</b>, a <b>Name</b> box, the file, its preset name, when it was imported, how many commands are bound, and each device it uses. A friendly name shows in the drop-down, with Elite's name in grey.",
                    "Right-click a keybinds entry for <b>Properties…</b>, <b>Rename…</b>, <b>Make Active</b>, <b>Undo in Elite</b>, <b>Compare with Active</b>, <b>Duplicate</b>, <b>Export…</b>, <b>Show in Folder</b> and <b>Delete</b>. The list stays open."
                ])
                + _good([
                    "The swap of hardware applies to every command in every area, button for button. A keyboard needs none, and their vJoy stays vJoy.",
                    "Elite may be running. Gremlin keeps a backup of only the files it changes, and <b>Undo</b> puts them back. It is also in <b>History</b>.",
                    "Your own keybinds can be named too, but <b>Delete</b> is greyed out for them. They are Elite's own files.",
                    "Make Active adds a new keybinds file and switches Elite to it last. Your own files are not overwritten."
                ]),
            related: ["plugins-elite-commands", "plugins-rebind"]
        },
        {
            id: "plugins-rebind",
            section: section,
            title: "Change a key in Elite",
            body: "<p><b>Rebind in Elite…</b> changes the key or control a command uses inside Elite's own keybinds file.</p>"
                + _how([
                    "Right-click a command in <b>Elite Dangerous: Commands</b> and choose <b>Rebind in Elite…</b>.",
                    "Press the key, mouse button, vJoy button or stick button you want. The small box says <b>Press a control…</b>, and <b>Esc</b> cancels it.",
                    "If the control is used by another command, choose <b>Use Anyway</b>, <b>Change Mine</b> or change the other command."
                ])
                + _good([
                    "A backup is kept first, and <b>Undo</b> puts the file back.",
                    "How Elite names a stick has not been checked in the game yet. Try one stick first."
                ]),
            related: ["plugins-keybinds", "plugins-elite-commands"]
        },
        {
            id: "plugins-checks",
            section: section,
            title: "Check your Elite keybinds",
            body: "<p>These parts of the Elite window help you find a binding that is missing, taken twice or on the wrong stick.</p>"
                + _how([
                    "Open <b>Elite Dangerous: Commands</b>.",
                    "Select the filter \"Not bound\" to list the commands that have nothing bound in the game. Each tab shows its own count.",
                    "Read <b>Missing devices</b> at the top. It checks your current keybinds against the devices plugged in now.",
                    "Open the <b>Conflicts</b> tab to see keys used by two commands that are active at the same moment. Each key has one card. Choose <b>Change</b> and the command's name, or <b>Keep Both</b>.",
                    "The <b>Accepted</b> tab lists <b>Accepted conflicts</b> and <b>Accepted not bound</b>. Choose <b>Undo</b> on a line to bring it back.",
                    "In the <b>Hardware</b> section, pick which of your devices each device in the keybinds should be. Choose <b>Reset to Default</b> to put the drop-downs back, then <b>Apply</b>."
                ])
                + _see([
                    "For each device that isn't plugged in, <b>Missing devices</b> says what kind it is and names your matching device. It gives how many commands use it, with examples. <b>Show in Hardware</b> opens it in Hardware.",
                    "A stick behind vJoy that isn't plugged in is listed too, with how many commands depend on it.",
                    "Elite's load report has a <b>Dismiss</b> button. The line turns grey and says it was seen. It turns yellow again when Elite writes a new report.",
                    "Under that, <b>Elite's last load report</b> in plain words, with the date Elite wrote it. When it is older than your keybinds, it says so and may be out of date. A line Gremlin doesn't know shows as Elite wrote it.",
                    "Drag the line between two column headings to resize a column, or double-click it to reset. Drag the bar under the list to make it taller or shorter. Both are kept.",
                    "For your own keybinds, <b>Apply</b> shows what will change. Then choose <b>Apply</b> or <b>Cancel</b>."
                ])
                + _good([
                    "Elite skips a keybinds file when one of its devices is missing. That is why your binds can seem to vanish.",
                    "A command in <b>General</b> is active in every area, so it can conflict with a command in any of them.",
                    "<b>Conflicts</b> leaves out keys Elite shares between situations, such as W for UI Panel Up and Move Forward. Those are never active together. Pairs Elite itself warns about are listed.",
                    "The mouse wheel over the commands list scrolls only that list.",
                    "<b>Apply</b> keeps a backup of the files it changes, and <b>Undo</b> puts them back. It is also in <b>History</b>."
                ]),
            related: ["plugins-elite-commands", "plugins-keybinds", "plugins-watch"]
        },
        {
            id: "plugins-watch",
            section: section,
            title: "Let a plugin watch Elite's keybinds",
            body: "<p>With <b>Watch Elite's keybinds in the background</b> on, the Elite plugin notices when Elite saves its keybinds, even when its window is closed. It is on by default.</p>"
                + _how([
                    "Open <b>Elite Dangerous: Commands</b>.",
                    "Select or clear <b>Watch Elite's keybinds in the background</b>.",
                    "To go back to an earlier copy, pick it in <b>Snapshots</b> and choose <b>Restore</b>."
                ])
                + _see([
                    "A line at the bottom of the main window when a plugin has something to tell you, with the plugin's name. Click it to open <b>Health</b>.",
                    "A <b>Plugins</b> part in <b>Health</b> that keeps each notice until you choose <b>Dismiss</b>.",
                    "<b>Snapshots</b>: a list of saved copies of Elite's keybinds files, with the local date and time and how many files each holds."
                ])
                + _good([
                    "Gremlin takes a snapshot only when a keybinds file changes outside Gremlin. A change counts only once the file is complete and stays the same for two checks in a row.",
                    "The first copy Gremlin kept of each file is never removed. 30 copies are kept in all.",
                    "<b>Restore</b> keeps a backup first, and <b>Undo</b> puts things back.",
                    "<b>Delete</b> on a snapshot asks first. Press Esc to keep it.",
                    "The red number on the <b>Health</b> button counts bindings only. Plugin notices are not in it."
                ]),
            related: ["plugins-checks", "plugins-elite-commands"]
        },
        {
            id: "plugins-cannot-offer",
            section: section,
            title: "Why a command can't be offered",
            body: "<p>A command is offered when a key, a mouse button, a vJoy button, a hat direction or half a vJoy axis can do it. Other commands are listed, with the reason behind their <b>?</b>.</p>"
                + _see([
                    "A command that Elite binds only to a physical stick has the grey <b>Not offered</b> tag, because Gremlin-Platforms can't send a stick's own buttons. You can still change that key with <b>Rebind in Elite…</b>.",
                    "A command bound to an axis movement that can't be sent is also left out.",
                    "A command with no binding in Elite has nothing to copy."
                ])
                + _good([
                    "You can still bind such a command yourself in Elite, or give it a key in Elite and map that key here.",
                    "A button can move a vJoy axis to one end while you hold it, and back to the middle when you let go. See <a href=\"topic:device-bindings-actions-map-to-vjoy\">Map to vJoy</a>."
                ]),
            related: ["plugins-map-to-control", "plugins-elite-commands"]
        }
    ]
}
