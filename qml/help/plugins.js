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
                + "<p>A plugin is a program that can do anything you can do on this PC. Every plugin starts off, and it only runs after you turn it on.</p>"
                + _how([
                    "Choose <b>Plugins › Plugins…</b> <a href=\"open:plugins.window\">Open ›</a>.",
                    "Pick a plugin in the list.",
                    "Choose <b>Turn On</b>. A box names the plugin, its maker, its version and its file, and asks you to confirm. <b>Cancel</b> is the main button.",
                    "Choose <b>Open</b> to see the plugin's window. A plugin that is on also has its own item in the <b>Plugins</b> menu."
                ])
                + _see([
                    "<b>On</b>, <b>Off</b> or <b>Needs update</b> beside each plugin, with its name, version and maker.",
                    "Details for the plugin you picked: what it can do and which files it reads.",
                    "<b>Turn On</b> or <b>Turn Off</b>, <b>Open</b>, <b>Open Plugins Folder</b> and <b>Remove…</b>."
                ])
                + _good([
                    "<b>Needs update</b> means the plugin was made for another version of Gremlin-Platforms. It isn't loaded. Ask its maker for a new one.",
                    "If a plugin's file changes, the plugin is off again and asks again.",
                    "If a plugin ever fails to answer, the program carries on and says so. A plugin that was running when the program crashed is off at the next start.",
                    "<b>Remove…</b> asks first, then moves the plugin's folder to the Recycle Bin. Bindings the plugin made keep working. They are ordinary bindings.",
                    "Plugins live in the <b>Plugins</b> folder. You can change it in <b>Options › Folders</b>. The change applies from the next start.",
                    "Turning a plugin on or off is listed in <b>History</b> under the plugin's name."
                ]),
            related: ["plugins-elite-commands", "plugins-map-to-control", "options-profile-folders"]
        },
        {
            id: "plugins-elite-commands",
            section: section,
            title: "Find a command in Elite Dangerous: Commands",
            body: "<p><b>Elite Dangerous: Commands</b> lists every command in the game, so you can give each one a control on your stick. It reads Elite's own keybinds files. It changes nothing in Elite.</p>"
                + _how([
                    "Turn the plugin on. See <a href=\"topic:plugins-window\">Turn a plugin on</a>.",
                    "Choose <b>Plugins › Elite Dangerous: Commands</b>.",
                    "Pick a tab: <b>General</b>, <b>Ship</b>, <b>SRV</b> or <b>On Foot</b>.",
                    "Open a group to see its commands, or type in <b>Find</b>. Groups with a match open by themselves."
                ])
                + _see([
                    "Elite's own groups, in Elite's order. A closed group shows how many commands it holds.",
                    "For each command, what it is bound to in Elite.",
                    "<b>Open All</b> and <b>Close All</b> for the groups.",
                    "A <b>?</b> beside a heading or a row explains it."
                ])
                + _good([
                    "The Elite folder is a setting of the plugin. It is the standard folder at first.",
                    "Each tab reads its own keybinds file. Elite's <b>StartPreset</b> file says which one.",
                    "The list is long, so only the rows you can see are drawn. The group headings stay while you scroll."
                ]),
            related: ["plugins-window", "plugins-map-to-control", "plugins-cannot-offer"]
        },
        {
            id: "plugins-map-to-control",
            section: section,
            title: "Map a command to a control",
            body: "<p>Map to Control makes the binding for you. You pick a command, press a control, and the plugin adds the action that sends what Elite expects.</p>"
                + _how([
                    "Stop the profile if it is running. Pressing a control while it runs would also do what it is bound to.",
                    "Pick a command in <b>Elite Dangerous: Commands</b>.",
                    "Press the control you want to use.",
                    "Read <b>What will be added</b>. It lists the actions and the vJoy outputs that will be ticked.",
                    "Choose <b>Map to Control</b>. The binding is added in the mode you chose, and its Note is the command's name.",
                    "Choose <b>Undo</b> to take back the plugin's last changes."
                ])
                + _see([
                    "A <b>Map to Keyboard</b> action, with any modifier keys first, when Elite expects a key.",
                    "A <b>Map to vJoy</b> action when Elite expects a vJoy button, a hat direction or half an axis. A modifier button gets a second one.",
                    "If the control already does something, the window shows what it does and asks whether to add beside it or to replace it."
                ])
                + _good([
                    "If the vJoy output isn't ticked in Output Module Setup, the plugin ticks it and says so under <b>What will be added</b>.",
                    "You can change the Note afterwards in Device Bindings. The new binding is saved with your profile, so choose <b>File › Save Profile</b>.",
                    "If Elite's file changes later, the plugin lists the bindings that no longer match and offers to update them. Nothing changes until you say so."
                ]),
            related: ["plugins-elite-commands", "plugins-vjoy-order", "plugins-cannot-offer", "device-bindings-actions-map-to-vjoy"]
        },
        {
            id: "plugins-vjoy-order",
            section: section,
            title: "Tell Elite which vJoy device is which",
            body: "<p>Elite numbers vJoy devices its own way. <b>vJoy Order…</b> checks that Elite's numbers match yours, so a command lands on the right device.</p>"
                + _how([
                    "Choose <b>vJoy Order…</b> in <b>Elite Dangerous: Commands</b>.",
                    "For each of Elite's devices, press a control on the vJoy device you mean."
                ])
                + _good([
                    "You confirm this once. The plugin warns you when your vJoy devices change.",
                    "Stop the profile first, because pressing a control also does what it is bound to."
                ]),
            related: ["plugins-map-to-control", "home-devices-vjoy-output"]
        },
        {
            id: "plugins-cannot-offer",
            section: section,
            title: "Why a command can't be offered",
            body: "<p>A command is offered when a key, a mouse button, a vJoy button, a hat direction or half a vJoy axis can do it. Other commands are listed, with the reason behind their <b>?</b>.</p>"
                + _see([
                    "A command that Elite binds only to a physical stick can't be offered, because Gremlin-Platforms can't send a stick's own buttons.",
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
