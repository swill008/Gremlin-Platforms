// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: Home and devices (cards, devices, modules, Export / Import Device,
// deleted devices). Written to claude/plans/help-style-guide.md: each topic
// opens with what it's for, then "How to", "What you see" and "Good to know"
// (empty sections left out).

.pragma library

var chapter = { id: "home-devices", title: "Home and devices" }

function topics() {
    return [
        {
            id: "home-devices-home",
            section: "Home",
            title: "Home and its cards",
            body: "<p>Home is where you see all your devices at a glance. <b>Home</b> <a href=\"open:view.home\">Open ›</a> shows one card for each device: your sticks, the <b>Keyboard</b>, <b>OSC</b>, each vJoy device, the Xbox controller and the <b>Logical Device</b>. A stick you set up before keeps its card when it isn't plugged in, grayed out (see <a href=\"topic:home-devices-disconnected\">Cards of devices that aren't plugged in</a>).</p>"
                + "<h4>How to</h4>"
                + "<ul>"
                + "<li>To open a device's page, double-click its card, or select it and press <b>Enter</b>. Input devices open <b>Device Bindings</b>; outputs open their <b>Output View</b>.</li>"
                + "<li>To move between cards, use the arrow keys.</li>"
                + "<li>To see a card's commands, right-click it (see <a href=\"topic:home-devices-card-menu\">Card menus</a>).</li>"
                + "<li>To take back a change to the cards, press <b>Ctrl+Z</b> (<b>Undo</b>). <b>Ctrl+Y</b> (<b>Redo</b>) puts it back again.</li>"
                + "</ul>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Compact view</b> makes each card a short row. It's also in Options <a href=\"show:option/Compact view\">Show me ›</a>, and if you change it there, Home follows at once while it's open. The same is true for <b>Show disconnected</b> and <b>Show devices without a module</b>.</li>"
                + "<li><b>Show disconnected</b>, right after <b>Compact view</b>, shows or hides the cards of devices that aren't plugged in. It's on until you turn it off, and Home remembers your choice the next time you start the program. You can undo it too.</li>"
                + "<li><b>Layout</b> picks <b>Single list</b>, <b>Side by side</b> or <b>Stacked</b>. It is also in <b>View › Home Layout</b>. <a href=\"show:menu/View/Home Layout\">Show me ›</a></li>"
                + "<li>Right-click empty space for <b>Unhide All Cards</b>, <b>Reset All Card Sizes</b>, <b>Hidden Cards</b> and <b>Layout</b>.</li>"
                + "<li><b>Undo</b> and <b>Redo</b> also sit beside the title of every right-click menu on Home.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Undo covers card sizes, order and stacks, <b>Reset Card Layout</b>, card images, Compact view, Show disconnected, Layout and the line between the lists.</li>"
                + "<li><b>Ctrl+Shift+Z</b> also works as Redo.</li>"
                + "<li>Home keeps about 50 Undo steps until you close the program. Loading another profile clears them.</li>"
                + "<li>You can't undo <b>Delete Device</b> here. Use <b>Tools › History</b> instead.</li>"
                + "<li>Turn on <b>Show devices without a module</b> to see a card for every connected device, even one you haven't set up yet. <a href=\"show:option/Show devices without a module\">Show me ›</a></li>"
                + "</ul>",
            related: ["home-devices-card-text", "home-devices-arrange-cards", "home-devices-card-menu", "device-bindings-actions-device-bindings-page"]
        },
        {
            id: "home-devices-card-text",
            section: "Home",
            title: "What a card shows",
            body: "<p>Each card sums up its device, from top to bottom.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>An image and the device name. The image is the device image you added, or else one made from the device map's background.</li>"
                + "<li>In <b>Compact view</b> the image is a small thumbnail on the left. A device with no image shows its icon there.</li>"
                + "<li>Its status, for example <b>Connected</b>, <b>Virtual</b> or <b>No module</b>. A device that isn't plugged in has a <b>Not connected</b> tag in the corner of its card, and the whole card is grayed out.</li>"
                + "<li>The buttons, axes and hats selected in its module, in words (\"1 hat\", \"2 hats\").</li>"
                + "<li>On output cards only, <b>Driven by: [device]</b>: the input devices whose actions send to it. With none, it reads <b>Driven by: [nothing]</b>.</li>"
                + "<li>The <b>last:</b> line: the last control you used. On an output card, it is the last thing sent while the profile runs.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The Driven by line updates as soon as you change an action. The <b>Output View</b> header shows the same line.</li>"
                + "<li>The last: line uses the control's friendly name. Hover it for the device's own name for that control.</li>"
                + "<li>A vJoy card that another program holds says \"In use by another program\".</li>"
                + "<li>A vJoy card with a red outline and <b>⚠ [n] outputs used but not claimed</b> has bindings that send to outputs its module doesn't use. <b>Claim</b> turns them on.</li>"
                + "<li><b>⚠ No output module, not sent</b> means bindings send to a vJoy that has no output module. <b>Set up</b> makes the module and claims them.</li>"
                + "<li>A grey <b>No output module yet</b> means nothing sends to that vJoy yet.</li>"
                + "<li>The OSC card shows its server instead of a status, for example \"Listening on all addresses, port 8001\". See <a href=\"topic:osc-card-line\">The OSC card on Home</a>.</li>"
                + "<li>A card whose module file can't be read says \"Module file damaged – inputs blocked\" in red. See <a href=\"topic:home-devices-damaged-file\">Fix a damaged module file</a>.</li>"
                + "<li>A red outline and \"⚠ n binding outputs not found\" mean some actions send to an output that isn't there. The output is missing or switched off.<ul>"
                + "<li>Hover the warning to see which ones: the first 10, then \"… and n more\".</li>"
                + "<li>To fix them, open the device's page and pick another output in each action.</li>"
                + "<li>Select <b>Binding output not found</b> in the page's Find bar to list them.</li>"
                + "<li>To see them across devices and fix several at once, use Health. See <a href=\"topic:tools-health\">Find problems with Health</a>.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["home-devices-home", "home-devices-input-modules", "home-devices-damaged-file", "device-bindings-actions-output-view"]
        },
        {
            id: "home-devices-arrange-cards",
            section: "Home",
            title: "Arrange and resize cards",
            body: "<p>Put the cards in the order and size you like. Home keeps both between sessions.</p>"
                + "<h4>How to</h4>"
                + "<ul>"
                + "<li>To move a card, drag it and drop it where the line shows.</li>"
                + "<li>To resize a card, drag its right edge, its bottom edge or its bottom-right corner.</li>"
                + "<li>To select several cards, Shift-click them, or drag a box over empty space.</li>"
                + "<li>To add to a selection, hold <b>Shift</b> while you drag. To clear it, click empty space or press <b>Esc</b>.</li>"
                + "<li>To stack cards, select them, right-click one and choose <b>Stack Selected Cards</b> (under <b>Cards</b>).</li>"
                + "<li>To take a card out of a stack, right-click it and choose <b>Unstack</b>. <b>Unstack All</b> breaks up the whole stack.</li>"
                + "<li>To put a card back to its default size, right-click it and choose <b>Reset Size</b>.</li>"
                + "</ul>"
                + "<h4>What you see</h4>"
                + "<table>"
                + "<tr><th>Command</th><th>What it does</th></tr>"
                + "<tr><td><b>Hide Selected Cards</b></td><td>Hides every selected card.</td></tr>"
                + "<tr><td><b>Reset Size of Selected Cards</b></td><td>Puts every selected card back to its default size.</td></tr>"
                + "<tr><td><b>Reset All Card Sizes</b></td><td>Puts every card back to its default size.</td></tr>"
                + "<tr><td><b>Reset Card Layout</b></td><td>Clears this card's size and its stack (under <b>Device</b>).</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>While you drag, an image of the card follows the pointer, and the other cards stay put. Dragging never stacks cards.</li>"
                + "<li>A box you drag selects every card it touches. Touching part of a stack selects the whole stack.</li>"
                + "<li>Dragging a box doesn't scroll the page. Use the wheel or the scroll bar, or move the box to the top or bottom edge.</li>"
                + "<li>Only cards of the same kind stack: inputs with inputs, outputs with outputs. Click a stacked card to bring it to the top.</li>"
                + "<li>A card has a smallest and a largest size. Cards in a stack share one size.</li>"
                + "<li><b>Reset All Card Sizes</b> is also in Options. It changes only sizes: stacks, order and hidden cards stay. <a href=\"show:option/Reset card sizes\">Show me ›</a></li>"
                + "<li>A card for a device that isn't plugged in, and a hidden card, keep their places in the order and in their stacks. They come back to the same spot. If a stick's name changes, its card keeps its place too.</li>"
                + "<li>When you delete a device, its place goes too.</li>"
                + "<li><b>Undo</b> (<b>Ctrl+Z</b>) puts back a move, a size, a stack or a layout change.</li>"
                + "</ul>",
            related: ["home-devices-home", "home-devices-card-menu", "home-devices-hidden-cards"]
        },
        {
            id: "home-devices-card-menu",
            section: "Home",
            title: "Card menus",
            body: "<p>Right-click a card to see every command for that device. Right-clicking a card also selects it. If several cards are selected, they stay selected, so a command can act on all of them.</p>"
                + "<h4>What you see</h4>"
                + "<table>"
                + "<tr><th>Part of the menu</th><th>What it holds</th></tr>"
                + "<tr><td>Beside the title</td><td><b>Undo</b> and <b>Redo</b>, for changes to the cards.</td></tr>"
                + "<tr><td>At the top</td><td><b>Open Device Bindings</b> (<b>Output View</b> on an output card), <b>Device Mapping Editor</b> and <b>Hide Card</b>.</td></tr>"
                + "<tr><td><b>Module</b></td><td><b>Module Setup…</b> (<b>Xbox Setup…</b> on the Xbox card), <b>Sensitivity…</b>, <b>Auto Mapping Tool</b> and <b>Calibration</b>.</td></tr>"
                + "<tr><td><b>View</b></td><td><b>vJoy Viewer</b>, <b>Device Information</b> and <b>Search this device</b>.</td></tr>"
                + "<tr><td><b>Cards</b></td><td>Stacking, hiding and sizes (see <a href=\"topic:home-devices-arrange-cards\">Arrange and resize cards</a>).</td></tr>"
                + "<tr><td><b>Device</b></td><td>The device's setup, images and files (below).</td></tr>"
                + "</table>"
                + "<p><b>Sensitivity…</b> opens the Sensitivity window for the whole device, with every axis listed on the left. It's on the card of any device that has at least one axis, plugged in or not, and it's left out while the profile runs. You can also open it for one axis from that axis's row on <b>Device Bindings</b>, and both ways change the same settings.</p>"
                + "<p>The <b>Device</b> part holds:</p>"
                + "<ul>"
                + "<li><b>Start Fresh…</b>: sets up a device whose module file is damaged.</li>"
                + "<li><b>Save Configuration to Library…</b>, <b>Copy Setup to Another Stick…</b>, <b>Swap with Another Stick…</b> and <b>Change vJoy Output…</b>: open the <b>Device Library</b> on that stick.</li>"
                + "<li><b>Add Device Image…</b>, <b>Change Device Image…</b> and <b>Remove Device Image</b>: the card's image (see below).</li>"
                + "<li><b>Export Device…</b> and <b>Import Device…</b>: share a device (see <a href=\"topic:home-devices-device-pack\">Share a device</a>).</li>"
                + "<li><b>Reset Card Layout</b>: clears the card's size and its stack.</li>"
                + "<li><b>Delete Device</b>: see <a href=\"topic:home-devices-delete-device\">Delete a device</a>.</li>"
                + "</ul>"
                + "<p>A device that has no name shows as \"Unnamed device\" on Home and on Device Bindings.</p>"
                + "<p>Each card shows only the items that apply to it. A stick's card has them all. The others leave these out:</p>"
                + "<table>"
                + "<tr><th>Card</th><th>Left out</th></tr>"
                + "<tr><td>vJoy</td><td>Calibration, the stick items, the image items, Delete Device</td></tr>"
                + "<tr><td>Xbox</td><td>Module Setup (it has Xbox Setup instead), Auto Mapping Tool, Calibration, vJoy Viewer, Device Information, the stick items, the image items, Delete Device</td></tr>"
                + "<tr><td>Keyboard, OSC</td><td>Auto Mapping Tool, Calibration, Device Information, the stick items</td></tr>"
                + "<tr><td>Logical Device</td><td>Module Setup, Auto Mapping Tool, Calibration, Device Information, the stick items</td></tr>"
                + "</table>"
                + "<p>The stick items are Copy Setup to Another Stick…, Swap with Another Stick… and Change vJoy Output…. Start Fresh shows only for a damaged module file.</p>"
                + "<p>The card of a device that isn't plugged in has the same menu. Only the items that need the device itself are grayed out. See <a href=\"topic:home-devices-disconnected\">Cards of devices that aren't plugged in</a> and <a href=\"topic:home-devices-edit-unplugged\">Edit a device that isn't connected</a>.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>To give a card an image, right-click it and choose <b>Add Device Image…</b> (under <b>Device</b>). The Keyboard card has it too, with no input module.</li>"
                + "<li>To change it later, choose <b>Change Device Image…</b>. To take it off, choose <b>Remove Device Image</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Remove Device Image doesn't ask. Press <b>Ctrl+Z</b> on Home, or use <b>Tools › History</b> <a href=\"open:tools.history\">Open ›</a>, to get the image back.</li>"
                + "<li>On a stick, the Keyboard or OSC, the image is the <b>device image</b>. You can also set it in the <b>Device Image</b> box in Module Setup.</li>"
                + "<li>The device image shows on the card, in Module Setup and in the Device Library. It shows ahead of the image made from the device map's background.</li>"
                + "<li>The device image isn't part of the device map.</li>"
                + "<li>vJoy and Xbox cards can't have an image.</li>"
                + "</ul>",
            related: ["home-devices-home", "home-devices-delete-device", "home-devices-input-modules", "getting-started-menus"]
        },
        {
            id: "home-devices-disconnected",
            section: "Home",
            title: "Cards of devices that aren't plugged in",
            body: "<p>Home can keep a card for every device you have set up before, even while it is unplugged. That way you can still edit it without plugging it in (see <a href=\"topic:home-devices-edit-unplugged\">Edit a device that isn't connected</a>) or delete it.</p>"
                + "<h4>How to</h4>"
                + "<ul>"
                + "<li>To show or hide these cards, select or clear <b>Show disconnected</b> on the Home bar, right after <b>Compact view</b>.</li>"
                + "<li>To use a device again, plug it in. Its card turns normal at once.</li>"
                + "</ul>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The card is grayed out and has a <b>Not connected</b> tag in its corner.</li>"
                + "<li>Its right-click menu is the one a plugged-in card has, so you can open <b>Device Bindings</b>, <b>Module Setup…</b>, <b>Sensitivity…</b> and the rest.</li>"
                + "<li>The items that only arrange cards still work: <b>Hide Card</b>, everything under <b>Cards</b> (stacking, unstacking and sizes) and <b>Reset Card Layout</b>.</li>"
                + "<li>Only <b>Calibration</b>, <b>vJoy Viewer</b>, <b>Device Information</b> and <b>Swap with Another Stick…</b> are grayed out. Hover one to read why: the device isn't plugged in.</li>"
                + "<li>Double-clicking the card, or pressing <b>Enter</b> on it, opens <b>Device Bindings</b>, as it does for a plugged-in device.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Show disconnected</b> is on until you turn it off, and Home remembers your choice the next time you start the program.</li>"
                + "<li>You can change and save its Module Setup while it is unplugged. Your changes take effect when it's reconnected.</li>"
                + "<li>The card keeps its place in the order and in its stack, whether <b>Show disconnected</b> is selected or not. It's right where you left it when it comes back.</li>"
                + "<li>Only devices with a module file get a card. The Keyboard, OSC, the Logical Device, vJoy and Xbox are always there, so they never show as not connected.</li>"
                + "<li>To get all of these cards off Home at once, clear <b>Show disconnected</b>. <b>Undo</b> (<b>Ctrl+Z</b>) takes that back.</li>"
                + "</ul>",
            related: ["home-devices-home", "home-devices-card-menu", "home-devices-arrange-cards", "home-devices-delete-device", "home-devices-edit-unplugged"]
        },
        {
            id: "home-devices-edit-unplugged",
            section: "Devices",
            title: "Edit a device that isn't connected",
            body: "<p>You can set up a stick without plugging it in. That helps when it's on another desk, being repaired or in a drawer, and you still want to change its bindings, selections or map. Your changes take effect when it's reconnected.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>On Home, right-click the card of the device that isn't plugged in, or double-click it. Its card is grayed out and tagged <b>Not connected</b>.</li>"
                + "<li>Open <b>Device Bindings</b>, <b>Module Setup…</b>, <b>Sensitivity…</b>, <b>Auto Mapping Tool</b> or the <b>Device Mapping Editor</b>, as you would for a plugged-in stick.</li>"
                + "<li>Change what you want and save, as usual.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Device Bindings, Module Setup, Sensitivity and the Device Mapping Editor show a line at the top: <b>This device isn't connected. You can edit it, and your changes will take effect when it's reconnected.</b></li>"
                + "<li>In <b>Module Setup</b>, a stick the program has never seen plugged in lists only its selected controls. A line says <b>Connect this device to view its full controls.</b></li>"
                + "<li>In lists of sticks, such as the Device Library's To list, a device that isn't plugged in ends in <b>(Not connected)</b>.</li>"
                + "</ul>"
                + "<h4>What you can edit</h4>"
                + "<ul>"
                + "<li>Its actions on <b>Device Bindings</b> and its axis settings in <b>Sensitivity…</b>.</li>"
                + "<li>Its selects and names in <b>Module Setup…</b>, and its map in the <b>Device Mapping Editor</b>.</li>"
                + "<li><b>Search this device</b>, <b>Export Device…</b>, <b>Import Device…</b> and <b>Change vJoy Output…</b>.</li>"
                + "<li>In the Device Library, <b>Copy to Another Stick…</b>, from it and to it, and <b>Make Active</b>.</li>"
                + "</ul>"
                + "<h4>What needs the device</h4>"
                + "<ul>"
                + "<li>Its inputs while the profile is running, live values and bars.</li>"
                + "<li>Recording a press on it, because nothing can press a control that isn't there.</li>"
                + "<li><b>Calibration</b>, the <b>vJoy Viewer</b>, <b>Device Information</b> and <b>Swap with Another Stick…</b>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Until the program has seen the device plugged in once, Module Setup shows only the controls you selected. Plug it in once to see all of them.</li>"
                + "<li>If you plug the device in while a window is open, the full list comes in and your unsaved changes stay.</li>"
                + "<li>Only a device with a module file can be edited this way. A device the program has never seen has no card.</li>"
                + "<li>Your changes belong to the device's Windows ID. If Windows gives the stick a new ID, its bindings stay under the old one.</li>"
                + "</ul>",
            related: ["home-devices-disconnected", "home-devices-card-menu", "home-devices-input-modules", "home-devices-unplugged", "home-devices-import-module-file", "device-mapping-editor-unplugged", "device-library-copy", "tools-search-fix", "device-bindings-actions-sensitivity-window"]
        },
        {
            id: "home-devices-hidden-cards",
            section: "Home",
            title: "Hide and unhide cards",
            body: "<p>Hiding a card only takes it off Home. Windows and games still see the device; to hide it from games, use <a href=\"topic:tools-hidhide\">HidHide</a>.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>To hide a card, right-click it and choose <b>Hide Card</b>. To hide several, select them and choose <b>Hide Selected Cards</b>.</li>"
                + "<li>To bring one back, right-click empty space on Home and open <b>Hidden Cards</b>. Click the card you want back.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul><li><b>Unhide All Cards</b> in the same menu brings them all back.</li></ul>",
            related: ["home-devices-home", "tools-hidhide"]
        },
        {
            id: "home-devices-delete-device",
            section: "Home",
            title: "Delete a device",
            body: "<p><b>Delete Device</b> removes a device's module file, its images and its actions in every mode. The program keeps a copy first, so you can get it back.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Stop the profile first. <b>Delete Device</b> doesn't work while a profile runs.</li>"
                + "<li>Right-click the card and choose <b>Delete Device</b> (under <b>Device</b>).</li>"
                + "<li>A window lists what will be removed. Choose <b>Continue</b>.</li>"
                + "<li>Choose the red <b>Delete Device</b> to confirm. <b>Cancel</b> or <b>Esc</b> keeps the device.</li>"
                + "<li>Save the profile. The device's actions are gone from the open profile, so it has unsaved changes.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The program always keeps an autosaved configuration of the device in the <b>Device Library</b> first, marked <b>Deleted</b>. If it can't save one, it deletes nothing.</li>"
                + "<li>The autosaved configuration holds the module file, the images and the actions in every mode. See <a href=\"topic:home-devices-backups\">Deleted devices and backups</a>.</li>"
                + "<li>The device's Device Bindings page, Device Mapping Editor and Module Setup close without asking.</li>"
                + "<li>A device still plugged in keeps its card, without a module. The card of an unplugged device goes.</li>"
                + "<li>A module file another device uses stays; only this device's actions go. The last message says what was kept.</li>"
                + "</ul>",
            related: ["home-devices-backups", "home-devices-card-menu"]
        },
        {
            id: "home-devices-backups",
            section: "Home",
            title: "Deleted devices and backups",
            body: "<p>Delete Device, Delete File, an import and Start Fresh each keep a copy first. You can get your setup back from it.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Delete Device</b> keeps an autosaved configuration of the stick in the <b>Device Library</b> (see <a href=\"topic:home-devices-delete-device\">Delete a device</a>).</li>"
                + "<li><b>Delete File</b> in Module Setup asks first and keeps an autosaved configuration of the module file in the Device Library. If it can't keep one, nothing is deleted.</li>"
                + "<li>An import over an existing device keeps the old module file in an \"imported\" folder inside the device folder.</li>"
                + "<li><b>Start Fresh…</b> moves a damaged module file aside and keeps it as a copy.</li>"
                + "</ul>"
                + "<h4>How to</h4>"
                + "<p>To put a deleted stick's setup on another stick:</p>"
                + "<ol>"
                + "<li>Choose <b>Tools › Device Setup › Device Library…</b> <a href=\"open:tools.deviceLibrary\">Open ›</a>.</li>"
                + "<li>Open <b>Autosaved Configurations</b> under the stick and pick its autosaved configuration.</li>"
                + "<li>Choose <b>Copy to Another Stick…</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Delete File keeps the device's images.</li>"
                + "<li>The Device Library keeps the newest autosaved configurations for each stick and drops older ones. <b>Save Configuration to Library…</b> on one makes it yours, so it is never dropped.</li>"
                + "<li>You can export a configuration as a device file and import it in <b>Tools › Device Setup › Export / Import Device</b> <a href=\"open:tools.devicePack\">Open ›</a>.</li>"
                + "</ul>",
            related: ["home-devices-delete-device", "home-devices-module-files", "home-devices-device-pack"]
        },

        {
            id: "home-devices-identical",
            section: "Devices",
            title: "Identical devices",
            body: "<p>Two devices of the same make each get a name of their own. Each then has its own module file, card, device map and calibration.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The first one keeps the plain name. The second is called \"&lt;name&gt; (2)\", the third \"&lt;name&gt; (3)\".</li>"
                + "<li>Each name stays with its device, whichever port it uses, in every session.</li>"
                + "<li>A \"(2)\" device plugged in on its own is still \"(2)\".</li>"
                + "<li>A device with no twin is never renamed.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul><li>To tell the two apart, compare their Joystick ID and Device ID in <b>Tools › Device Setup › Device Information</b> <a href=\"open:tools.deviceInfo\">Open ›</a>.</li></ul>",
            related: ["tools-device-information", "home-devices-module-files", "tools-q-identical-sticks"]
        },
        {
            id: "home-devices-unplugged",
            section: "Devices",
            title: "When a device is unplugged",
            body: "<p>Unplugging a stick is safe, even while the profile runs.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Its buttons are released, its hats centered and its axes read as centered, as if you had let go.</li>"
                + "<li>Its actions stay in the profile, and its card stays on Home.</li>"
                + "<li>A Merge Axis or Dual Axis Deadzone that uses it recalculates its result at once, with that axis centered.</li>"
                + "<li>If <b>Device change behavior</b> is set to stop the profile, a notice names the stick that was unplugged.</li>"
                + "<li>If you were editing it in Module Setup, your changes stay on screen. You can save them with <b>Save Module</b> even while the stick is unplugged.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>When the stick is back, your unsaved changes are still on screen.</li>"
                + "<li>You can save Keyboard, OSC and Xbox setups at any time.</li>"
                + "</ul>",
            related: ["home-devices-input-modules", "getting-started-device-missing", "getting-started-what-stop-releases", "home-devices-edit-unplugged"]
        },
        {
            id: "home-devices-vjoy-left-out",
            section: "Devices",
            title: "vJoy devices left out at start",
            body: "<p>A vJoy device with a setup problem is left out, and the program starts without it. The other vJoy devices work.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Once the main window is up, a message names each left-out device, says why, and how to fix it.</li>"
                + "<li>It shows again only when that changes, for example when a device is plugged in.</li>"
                + "</ul>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Fix the vJoy setup as the message says.</li>"
                + "<li>Restart the program.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A vJoy device is left out when Windows doesn't list it, or when it uses 8-way (discrete) hats.</li>"
                + "<li>It is also left out when two vJoy devices have the same number of axes, buttons and hats, so the program can't tell them apart.</li>"
                + "<li><b>Device Information</b> <a href=\"open:tools.deviceInfo\">Open ›</a> still lists a left-out device, marked \"left out (see message)\".</li>"
                + "<li>A vJoy device another program holds shows \"In use by another program\" on its card. The program tells you once each time the profile starts and tries again every 3 seconds.</li>"
                + "</ul>",
            related: ["getting-started-nothing-reaches-vjoy", "home-devices-vjoy-output", "tools-device-information"]
        },
        {
            id: "home-devices-record-input",
            section: "Devices",
            title: "Record an input by pressing it",
            body: "<p>Some pages have a red record button, for example <b>Add Key</b> on the Keyboard page or <b>Record Inputs</b> in a macro or condition. It lets you pick an input by pressing it.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Click the record button. The program waits for your input.</li>"
                + "<li>Press the button or key, move the axis, or push the hat.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Recording one input stops at the first press.</li>"
                + "<li>Recording several inputs stops at the first release.</li>"
                + "<li>An axis counts only after a big enough move. A hat counts only when pushed off center.</li>"
                + "<li>The Logical Device and the program's own virtual buttons are ignored.</li>"
                + "<li>To cancel, hold <b>Esc</b> for 1 second. A short tap doesn't cancel.</li>"
                + "</ul>",
            related: ["device-bindings-actions-keyboard-page", "device-bindings-actions-macro", "device-bindings-actions-condition"]
        },

        {
            id: "home-devices-input-modules",
            section: "Modules",
            title: "Set up an input module",
            body: "<p>An input module tells the program which controls on a device you use. Only the selected controls reach your actions, the viewers and the Auto Mapping Tool.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Right-click the card and choose <b>Module Setup…</b> (under <b>Module</b>).</li>"
                + "<li>Press a control on the device to select it, or select it yourself. Clear a control you don't use.</li>"
                + "<li>Give a control a <b>Friendly name</b> if you like.</li>"
                + "<li>Choose <b>Save Module</b> to keep your changes, or <b>Cancel</b> to drop them.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Module Setup also opens from <b>Tools › Device Setup › Input Module Setup</b>. <a href=\"open:tools.configureInput\">Open ›</a></li>"
                + "<li><b>Undo</b> and <b>Redo</b> (<b>Ctrl+Z</b>, <b>Ctrl+Y</b>) step through the selections and names, up to 100 steps, until you open another device.</li>"
                + "<li>The program keeps a friendly name only for a selected control.</li>"
                + "<li>If you have unsaved changes, Cancel or closing the window asks first. So does closing the program.</li>"
                + "<li><b>Esc</b> and <b>Enter</b> do nothing in Module Setup, because sticks can send them.</li>"
                + "<li>A module saved while the profile runs applies at once.</li>"
                + "<li>You can change and save a stick's module while it is unplugged (see <a href=\"topic:home-devices-edit-unplugged\">Edit a device that isn't connected</a>).</li>"
                + "<li>A stick's calibration is kept in its input module (see <a href=\"topic:tools-calibration\">Calibrate axes</a>).</li>"
                + "<li><b>Keyboard</b> is an input module too:<ul>"
                + "<li>Until you save it, every key counts as selected.</li>"
                + "<li>Press a key that isn't listed to add it, selected.</li>"
                + "<li>Key actions run only for selected keys.</li>"
                + "<li>Your typing in Windows and games is never affected.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["home-devices-vjoy-output", "home-devices-module-files", "tools-calibration", "getting-started-key-does-not-fire", "home-devices-xbox-input", "home-devices-edit-unplugged"]
        },
        {
            id: "home-devices-xbox-input",
            section: "Modules",
            title: "Use an Xbox pad as an input",
            body: "<p>A real Xbox pad plugged into this PC is an input device, like a stick. It has its own card and input module.</p>"
                + "<h4>What you see</h4>"
                + "<table>"
                + "<tr><th>Control</th><th>Numbers</th></tr>"
                + "<tr><td>Axes</td><td>1 left stick left/right, 2 left stick up/down, 4 right stick left/right, 5 right stick up/down, 7 left trigger, 8 right trigger</td></tr>"
                + "<tr><td>Buttons</td><td>1 A, 2 B, 3 X, 4 Y, 5 LB, 6 RB, 7 View, 8 Menu, 9 left stick click, 10 right stick click</td></tr>"
                + "<tr><td>Hat 1</td><td>The D-pad</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Each trigger is its own axis.</li>"
                + "<li>The <b>Xbox</b> button and the <b>Share</b> button aren't available, because the program doesn't receive them.</li>"
                + "<li>If a pad's Xbox connection stops answering, the pad can switch to an older layout with other numbers. The program treats this like unplugging and plugging the pad back in.</li>"
                + "<li>A running profile then does what <b>Device change behavior</b> in Options says. <a href=\"show:option/Device change behavior\">Show me ›</a></li>"
                + "<li>The system log and the Trace tab say the pad <b>changed layout</b>, with its axes and buttons before and after.</li>"
                + "<li>This topic is about a pad you hold. The program's own Xbox controller is an output; see <a href=\"topic:home-devices-xbox-output\">Xbox output module</a>.</li>"
                + "</ul>",
            related: ["home-devices-input-modules", "home-devices-xbox-output"]
        },
        {
            id: "home-devices-vjoy-output",
            section: "Modules",
            title: "Set up a vJoy output module",
            body: "<p>Each vJoy device has an output module. Only the outputs selected there are sent to vJoy.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Right-click the vJoy card and choose <b>Module Setup…</b> (under <b>Module</b>).</li>"
                + "<li>Select the axes, buttons and hats you will use.</li>"
                + "<li>Choose <b>Save Module</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>It also opens from <b>Tools › Device Setup › Output Module Setup</b>. <a href=\"open:tools.configureOutput\">Open ›</a> With the Xbox card selected, it opens Xbox Setup.</li>"
                + "<li>Saving an output module also saves the profile, if the profile has a file. If the profile has unfinished actions, the program doesn't save it, and the window tells you.</li>"
                + "<li>The vJoy driver sets the most a device can have. The output module sets what the program may use.</li>"
                + "<li>An action that sends to an output that isn't selected sends nothing. The program keeps it and marks it <b>(not claimed)</b>. Select the output to make it work.</li>"
                + "<li>A module saved while the profile runs applies at once.</li>"
                + "<li>A profile with Map to vJoy actions opens on a PC without vJoy, and keeps those actions.</li>"
                + "<li>A vJoy device set to <b>Input</b> under <b>vJoy Behavior</b> on the <b>vJoy</b> page of Options is listed with your sticks. <a href=\"show:optionpage/vjoy\">Show me ›</a></li>"
                + "<li>The program doesn't offer such a device under <b>vJoy Initial Values</b>.</li>"
                + "</ul>",
            related: ["home-devices-input-modules", "home-devices-xbox-output", "home-devices-vjoy-left-out", "getting-started-nothing-reaches-vjoy"]
        },
        {
            id: "home-devices-xbox-output",
            section: "Modules",
            title: "Xbox output module",
            body: "<p>The program's Xbox pads are virtual Xbox 360 pads from the <b>ViGEmBus</b> driver (a driver that lets games see an Xbox 360 controller). Each pad passes every control straight to the driver, so there is nothing to select. One Xbox card on Home stands for all of them.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>To set how many pads are on, right-click the Xbox card and choose <b>Xbox Setup…</b>.</li>"
                + "<li>Set the <b>Number of Xbox pads</b>, 1 to 4, and choose <b>OK</b>. <b>Cancel</b> leaves it as it was.</li>"
                + "<li>To stop sending to every Xbox pad, turn <b>Xbox output</b> off in Xbox Setup. The Xbox card then shows <b>Off</b> and games see no Xbox controller.</li>"
                + "<li>To send to a pad, right-click an input's row on the Device Bindings page and choose <b>Insert</b>.</li>"
                + "<li>Choose <b>Map to Xbox</b>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<p>Double-click the Xbox card for its <b>Output View</b>. <a href=\"open:view.xboxOutput\">Open ›</a> It has:</p>"
                + "<ul>"
                + "<li>One section for each pad that is on and has a Map to Xbox action. Click a heading to fold it.</li>"
                + "<li>The section heading names the pad, the devices that drive it and how many controls are bound.</li>"
                + "<li>In each section: the pad's image, lit from what is sent to it, then the <b>Mapped axes</b> and <b>Mapped buttons</b> rows.</li>"
                + "<li>Next come the pad's controls, from Left Stick X to DPad. Under each control is a line for every input that sends to it, such as <i>VKBsim Gladiator EVO R · Button 1</i>.</li>"
                + "<li>At the top, <b>Find</b>, the type filter and <b>Show only bound controls</b>. They narrow every pad's list.</li>"
                + "<li>While the profile runs, sticks and triggers show a live bar, and buttons and the D-pad a lit dot.</li>"
                + "<li>When the ViGEmBus driver is missing, a red line at the top says so, with <b>Open Xbox Setup</b>.</li>"
                + "<li>While Xbox output is off, a line says so instead, with <b>Open Xbox Setup</b>. Your Map to Xbox actions stay and send nothing.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Pad 1 is <b>Xbox 360 Controller</b>; pads 2-4 are Xbox 360 2, Xbox 360 3 and Xbox 360 4.</li>"
                + "<li>Lowering the number unplugs the extra pads at once, also while the profile is running.</li>"
                + "<li>If you lower the number while a pad you turn off still has Map to Xbox actions, Xbox Setup lists them and asks first.<ul>"
                + "<li><b>Yes</b> keeps them, marked with a red ⚠, until you move them to a pad that is on or raise the number again.</li>"
                + "</ul></li>"
                + "<li>Xbox Setup checks the driver: <b>ViGEmBus driver found</b> with its version, or what is wrong and what to do.</li>"
                + "<li>In Xbox Setup, <b>Open Drivers</b> opens <b>Tools › Drivers</b>, which installs the driver (see <a href=\"topic:tools-drivers\">Drivers</a>). <b>Test ViGEmBus</b> opens Windows Game Controllers.</li>"
                + "<li>You can also send to a pad from a Logical Device control: right-click it and choose <b>Insert</b>.</li>"
                + "<li>A pad appears when a Map to Xbox action first sends to it while the profile runs. It disappears when the profile stops. The program never sends to a pad that is off in Xbox Setup.</li>"
                + "<li>Each section opens the first time, and the program remembers which ones you fold. With no pad bound yet, the page says so.</li>"
                + "<li>Use the arrow beside a control to show or hide its input lines. The type filter offers Sticks, Triggers, Buttons and D-Pad.</li>"
                + "<li><b>Show only bound controls</b> is selected at first, and the program remembers your choice.</li>"
                + "<li><b>Appearance…</b> on the bar under the toolbar changes how the list looks; its <b>Live</b> section turns the bars and dots on or off.</li>"
                + "<li>The section headings look like the list's group rows. <b>Group</b> in Appearance changes them; <b>Space between groups</b> sets the space between pads.</li>"
                + "</ul>",
            related: ["device-bindings-actions-map-to-xbox", "home-devices-vjoy-output", "tools-viewers", "getting-started-xbox-does-nothing"]
        },
        {
            id: "home-devices-module-files",
            section: "Modules",
            title: "Module files",
            body: "<p>Each device has its own module file, kept apart from your profiles. It holds the device's selected controls, friendly names, image, device map, Appearance and calibration.</p>"
                + "<h4>What you see</h4>"
                + "<p>In Module Setup, the <b>Module File</b> part shows the <b>Device folder</b>. It reads \"(not saved yet)\" until the file exists. It offers:</p>"
                + "<table>"
                + "<tr><th>Control</th><th>What it does</th></tr>"
                + "<tr><td><b>Import from</b></td><td>Copies another file into this device's file (see <a href=\"topic:home-devices-import-module-file\">Import a module file</a>).</td></tr>"
                + "<tr><td><b>Browse for File</b></td><td>Picks a file to import from anywhere.</td></tr>"
                + "<tr><td><b>Open Modules Folder</b></td><td>Opens the folder that holds every device folder.</td></tr>"
                + "<tr><td><b>Delete File</b></td><td>It asks first, and you confirm with the red <b>Delete File</b>. The program keeps an autosaved configuration (see <a href=\"topic:home-devices-backups\">Deleted devices and backups</a>).</td></tr>"
                + "</table>"
                + "<p>A message line under them says what an import, its Undo or Delete File did. It is plain when it worked and red when it failed.</p>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>For an input device, the <b>Device Image</b> box sets the device image: <b>Add Device Image…</b> (or <b>Change Device Image…</b>) and <b>Remove Device Image</b>.</li>"
                + "<li>The device image shows ahead of the image made from the device map's background. Nothing changes until you choose <b>Save Module</b>.</li>"
                + "<li><b>Select All</b> and <b>Clear All</b>, at the bottom right of Module Setup, select or clear every input on screen. Nothing is saved until you choose <b>Save Module</b>, and each is one Undo step.</li>"
                + "<li>Axes carry the same name in Module Setup, History and the vJoy Viewer's <b>Axes over time</b> (for example <b>X Axis</b>). If you gave an axis a name, that name comes first.</li>"
                + "<li>For a vJoy output, <b>Add Background Image…</b> adds an image at the bottom of the device map's background.</li>"
                + "<li>When the stick still opens a file of another name, a note says so. Import that file to copy it here.</li>"
                + "<li>Browse for File opens in the folder you last picked a module file from. Add Device Image… and Add Background Image… open in the folder you last picked an image from.</li>"
                + "</ul>",
            related: ["home-devices-import-module-file", "home-devices-damaged-file", "getting-started-saved-where", "home-devices-device-pack"]
        },
        {
            id: "home-devices-import-module-file",
            section: "Modules",
            title: "Import a module file",
            body: "<p><b>Import from</b> copies a module file you choose into this device's file. The file you choose stays where it is.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In Module Setup, open <b>Module File</b>.</li>"
                + "<li>Choose a file under <b>Import from</b>, or choose <b>Browse for File</b>. If you have unsaved selections, it asks first.</li>"
                + "<li>Read the message line under Module File. It says what was imported.</li>"
                + "<li>To take the import back, click the message's <b>Undo</b> link. The previous file comes back. Pictures the import copied in are removed, and so is a device folder it made.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The Undo link lasts until the next message, until you close the message with its ×, or until you close the window.</li>"
                + "<li>If the device's file was saved again after the import, Undo asks <b>Undo the Import?</b> first and names the changed files. If you renamed the device folder since, Undo finds it by its new name.</li>"
                + "<li>Only the controls this device has are kept. The message names the ones left out.</li>"
                + "<li>This device's image and your actions stay as they are.</li>"
                + "<li>The previous file is kept in the \"imported\" folder inside the device folder.</li>"
                + "<li>A failed import or Undo shows its message in red.</li>"
                + "<li>The program refuses an import in these cases:<ul>"
                + "<li>The file can't be read, or isn't a module file.</li>"
                + "<li>You import a vJoy file onto a stick, or a stick file onto a vJoy.</li>"
                + "<li>The current file can't be read.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["home-devices-module-files", "home-devices-backups", "home-devices-edit-unplugged"]
        },
        {
            id: "home-devices-damaged-file",
            section: "Modules",
            title: "Fix a damaged module file",
            body: "<p>A module file that can't be read is never overwritten, so nothing in it is lost. Until you fix it, the device's inputs are blocked. Module Setup and the Device Mapping Editor say in their own window that the file is damaged.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Its card says \"Module file damaged – inputs blocked\" in red.</li>"
                + "<li>You can't save into the file from Module Setup, the Device Mapping Editor or Export / Import Device.</li>"
                + "</ul>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Right-click the card and choose <b>Start Fresh…</b> (under <b>Device</b>). It asks first.</li>"
                + "<li>Set the device up again in Module Setup.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul><li>Start Fresh keeps the damaged file as a copy, with \"bad\" and the date added to its name. If it can't move the file, it says so.</li></ul>",
            related: ["home-devices-module-files", "home-devices-card-text", "home-devices-backups"]
        },
        {
            id: "home-devices-device-pack",
            section: "Modules",
            title: "Share a device with Export / Import Device",
            body: "<p><b>Tools › Device Setup › Export / Import Device</b> <a href=\"open:tools.devicePack\">Open ›</a> saves a device's setup as one device file (.gmap) that someone else can import. The Device Library can share the same file too. See <a href=\"topic:device-library-share-which\">Which way to share?</a></p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>On the <b>Export</b> tab, pick the device.</li>"
                + "<li>Under <b>Actions in these modes</b>, clear any modes you want to leave out. The row lists the device's actions in each mode. If no profile is open, the row doesn't appear and the window says the file won't include any actions.</li>"
                + "<li>Fill in <b>Made by</b> and <b>Note</b>. Whoever imports the file sees them.</li>"
                + "<li>Choose <b>Export…</b> and pick where to save it.</li>"
                + "<li>To find the file later, choose <b>Show Folder</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A card's <b>Export Device…</b> opens this window on the Export tab, with that device picked. Otherwise it opens on the first device that can be exported.</li>"
                + "<li>For a walk through the whole trip, see <a href=\"topic:home-devices-share-device\">Share a device with someone</a>.</li>"
                + "<li>The file holds the device folder (its module file and images) and its actions in the selected modes.</li>"
                + "<li>It also holds the output modules those actions send to, with their images. That includes a vJoy or Xbox pad used only inside a Macro or a Condition.</li>"
                + "<li>Every image the setup uses goes into the file, including images kept outside the device's folder. If the program can't read an image, the message after Export names it.</li>"
                + "<li>The sounds the actions use go into the file too. If the program can't read a sound, the message after Export names it.</li>"
                + "<li>A program or profile an action names is never copied, only its path. Whoever imports the file links it on their own PC.</li>"
                + "<li>Nothing personal leaves your PC. Your user name becomes <code>&lt;user&gt;</code> in every path, including a program's arguments.</li>"
                + "<li>Pictures lose the details that cameras and programs hide in them, such as where a photo was taken. The picture itself doesn't change.</li>"
                + "<li>A keyboard's chosen keys, the Logical Device and OSC inputs the actions use, and the targets of Send OSC actions go into the file too.</li>"
                + "<li>The window follows the open profile. Opening another profile, or plugging in or renaming a device, updates the modes and the list.</li>"
                + "<li>The size shown counts everything the selected modes will write. If a device is too big for one file (the limit is 64 MB), the program refuses before it writes anything. It never replaces your earlier file with one that can't be opened.</li>"
                + "<li>The file leaves out actions that aren't finished, such as a Play Sound with no sound chosen, and the message after Export names them. It also leaves out an input with no finished action, so an import never replaces a working input with an empty one.</li>"
                + "<li>An axis calibration is left out when the axis isn't one of the selected controls, and the message says so.</li>"
                + "<li>A vJoy is always named by its number, such as <b>vJoy 1</b>.</li>"
                + "<li>The program writes the file in the background. The window stays usable and shows <b>Exporting…</b>. Only one export runs at a time.</li>"
                + "<li>The file chooser opens in the folder you last used for a device file.</li>"
                + "<li>A device with no module file yet can't be exported. One whose file can't be read shows \"(file damaged)\".</li>"
                + "<li>Save the file outside the modules folder. The program keeps your name as typed and adds .gmap, so Throttle v2.1 becomes Throttle v2.1.gmap. If that name belongs to a file you didn't choose, the program asks before replacing it.</li>"
                + "</ul>",
            related: ["home-devices-device-pack-import", "home-devices-module-files", "home-devices-backups", "device-library-share-which"]
        },
        {
            id: "home-devices-device-pack-import",
            section: "Modules",
            title: "Import a device file",
            body: "<p>Import brings a device file (.gmap) in, either as a new device or onto one of your devices. Use it to set up a device from a file you or someone else exported.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Export / Import Device</b> <a href=\"open:tools.devicePack\">Open ›</a>, then open the <b>Import</b> tab and choose <b>Choose File…</b>.</li>"
                + "<li>Choose <b>As a new device</b>, or choose <b>Onto an existing device</b> and pick the device under <b>Put it on</b>.</li>"
                + "<li>Select the parts to bring in.</li>"
                + "<li>Choose <b>Import</b> and read the warning. Choose <b>Link…</b> beside a program you trust, then confirm. See <a href=\"topic:home-devices-device-pack-import-warning\">What the import warning lists</a>.</li>"
                + "<li>Read the message line. It says what was imported and has a <b>Restore Import</b> link.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A card's <b>Import Device…</b> opens the Import tab with that device suggested. You can still pick another file and another target.</li>"
                + "<li><b>As a new device</b> makes a new device folder from the file.<ul>"
                + "<li>If the name is already taken, the new one gets \"(2)\". It keeps that name and has its own card on Home.</li>"
                + "<li>If the file's device already has a folder here, you can't use <b>As a new device</b>. <b>Import</b> stays gray and says why, so choose <b>Onto an existing device</b>.</li>"
                + "</ul></li>"
                + "<li><b>As a new device</b> is already selected when no stick here has the file's id or name. The name box then starts with the file's device name.</li>"
                + "<li>If exactly one stick here has the file's name, <b>Onto an existing device</b> is chosen with that stick. That holds even for a stick you never set up. With two or more of that name, <b>As a new device</b> stays chosen and you pick.</li>"
                + "<li>A program from the file does nothing until you link it, even when the same path exists on your PC. Link it in the warning or later in Health.</li>"
                + "<li>The file's sounds go into the target device's own folder, so they travel with the stick. A sound whose name is taken by a different sound gets a free name.</li>"
                + "<li>If you import as a new device and plug the stick in later, the program asks <b>Apply the imported setup?</b> once.<ul>"
                + "<li><b>Apply</b> moves the setup and its actions to your stick, after an autosaved configuration in the Device Library.</li>"
                + "<li><b>Not Now</b> leaves everything as it is. You can still copy the setup from the Device Library.</li>"
                + "</ul></li>"
                + "<li><b>Import</b> stays gray, with the reason beside it, when it can't go ahead. That happens when:<ul>"
                + "<li>a new device has no name;</li>"
                + "<li>you import a stick's file onto a vJoy, or the other way round;</li>"
                + "<li>two outputs would land on the same vJoy.</li>"
                + "</ul></li>"
                + "<li>Importing waits until you stop the profile. While a profile runs, <b>Import</b> and <b>Restore Import</b> are gray, and resting the pointer on them tells you why. If an import is refused, nothing is written: no backup in the Device Library and no History entry.</li>"
                + "<li>The file size shown is an estimate of the module file and images only. The actions and output modules add to it.</li>"
                + "<li>The file's <b>Made by</b> and <b>Note</b> show above the list.</li>"
                + "<li>With <b>Onto an existing device</b>:<ul>"
                + "<li>Import adds the file's selected controls, including a keyboard's chosen keys, and never clears one of yours.</li>"
                + "<li>Each selected mode under <b>Actions in these modes</b> replaces the device's actions in that mode.</li>"
                + "<li>Other parts replace only what they hold. Other modes and devices are left alone.</li>"
                + "<li><b>Device image</b> (selected at first) brings the file's device image. Clear it to keep yours.</li>"
                + "<li>Each output module has an <b>Output name on this machine</b> box. Use <b>Open All</b> and <b>Close All</b> to fold the sections.</li>"
                + "<li>Calibration of an axis that isn't one of the selected controls is left out, and the message says so.</li>"
                + "</ul></li>"
                + "<li>The program refuses an import in these cases:<ul>"
                + "<li>You import a stick's file onto a vJoy, or a vJoy's file onto a stick.</li>"
                + "<li>The device's module file is damaged. Use <b>Start Fresh…</b> first.</li>"
                + "<li>A newer version of the program made the file. Update the program to import it.</li>"
                + "<li>The file unpacks to more than 64 MB.</li>"
                + "<li>The device already has a folder, and you chose <b>As a new device</b>.</li>"
                + "</ul></li>"
                + "<li>If the program can't open a file, it names the file and the reason. The reason may be an empty file, a non-device file, a newer version, a file that's too big, or an unreadable one.</li>"
                + "<li>For example: \"left stick.gmap: This file was made by a newer version of the program. Nothing is open.\"</li>"
                + "<li>The window empties and <b>Import</b> is off. The log has the details.</li>"
                + "<li>If an import fails partway, the program undoes everything it did, including inputs it added to OSC or the Logical Device. The message says so. If the files were written but the actions weren't, the message is red and says which part is missing.</li>"
                + "<li>A double click on <b>Replace</b> imports once.</li>"
                + "</ul>",
            related: ["home-devices-device-pack-import-warning", "home-devices-device-pack-restore-import", "home-devices-device-pack", "home-devices-damaged-file", "device-library-import"]
        },
        {
            id: "home-devices-device-pack-import-warning",
            section: "Modules",
            title: "What the import warning lists",
            body: "<p>Before an import changes anything, the warning shows what it will do, so you can check it first.</p>"
                + "<h4>What you see</h4>"
                + "<p>The warning lists everything the import changes. For each mode it shows the actions here and in the file. It also lists:</p>"
                + "<ul>"
                + "<li>outputs that move to another vJoy (under the vJoy they will be on);</li>"
                + "<li>Logical Device and OSC inputs to be added;</li>"
                + "<li>other devices the actions use;</li>"
                + "<li>programs the actions start, with their arguments and a <b>Link…</b> button, marked <b>Not linked</b> until you link them;</li>"
                + "<li>keys the actions type and network addresses they send to;</li>"
                + "<li>sounds the file brings;</li>"
                + "<li>vJoy buttons, axes and hats the file uses that your vJoy doesn't have. Actions that send to them do nothing.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A program does nothing until you link it, so link only programs you trust. You can also do it later in Health. See <a href=\"topic:tools-health\">Find problems with Health</a>.</li>"
                + "<li>Actions that pointed at the original stick now point at the stick you import onto. An action that names another device keeps that device and says \"Uses another device\".</li>"
                + "<li>When an output moves to another vJoy or Xbox pad, every action follows, including actions inside a Macro or a Condition.</li>"
                + "<li>The import creates missing modes under their parent, or under Default when the parent isn't here. The warning names any Change Mode action that points to a mode that isn't here.</li>"
                + "<li>Select <b>Create the missing Logical Device inputs</b> to add the ones the file's actions need. The warning lists missing OSC inputs as \"Will be added to OSC\", and the import creates them in the same step.</li>"
                + "<li>The import matches Send OSC targets by ID, then by name, and adds them to OSC when they aren't here.</li>"
                + "<li>The import changes the open profile but doesn't save it. Save the profile to keep the new actions.</li>"
                + "<li>If no profile is open, the program imports the files but not the actions, and the message says so in red.</li>"
                + "</ul>",
            related: ["home-devices-device-pack-import", "home-devices-device-pack-restore-import"]
        },
        {
            id: "home-devices-device-pack-restore-import",
            section: "Modules",
            title: "Put a device back with Restore Import",
            body: "<p><b>Restore Import</b> puts a device back the way it was before an import. Use it when the import wasn't what you wanted.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose the <b>Restore Import</b> button, or the <b>Restore Import</b> link in the message line.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>With <b>Onto an existing device</b>, it restores the files, images and actions, and removes the modes and inputs the import added.</li>"
                + "<li>With <b>As a new device</b>, it removes the new device and the folder the import made.</li>"
                + "<li>It takes the sounds the import brought out of the device's folder too.</li>"
                + "<li>It follows the open profile, even after Save As. If another profile is open, it restores only the files.</li>"
                + "<li>If it can't put something back, the message names it. The message never says Restored when something went wrong.</li>"
                + "<li>If you renamed a mode since the import, the inputs go back under its new name. If a mode is no longer in the profile, the program leaves out its inputs, and the message says so, for example \"Left out, because the mode isn't in the profile: A, B.\"</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Restore Import</b> stays available until an import changes something, you open another file that opens, or you close the window. A file that can't be opened leaves it as it was.</li>"
                + "<li>If a file already matches the device, a popup called <b>Import Ignored</b> says the file already matches that device, so there is nothing to import. Nothing changes, and your earlier <b>Restore Import</b> stays available. Importing as a new device is never ignored.</li>"
                + "</ul>",
            related: ["home-devices-device-pack-import", "home-devices-device-pack-import-warning", "home-devices-device-pack"]
        },
        {
            id: "home-devices-share-device",
            section: "Modules",
            title: "Share a device with someone",
            body: "<p>Use this when you want a friend's stick to work the way yours does. You send one file, and your friend brings it in on their PC.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Export / Import Device</b> <a href=\"open:tools.devicePack\">Open ›</a> and pick your device on the <b>Export</b> tab.</li>"
                + "<li>Fill in <b>Made by</b> and <b>Note</b>. Then choose <b>Export…</b> and save the file.</li>"
                + "<li>Send the .gmap file to your friend.</li>"
                + "<li>Your friend opens the <b>Import</b> tab, chooses <b>Choose File…</b> and picks the file. If a stick with that name is plugged in, the program picks it for them.</li>"
                + "<li>Your friend chooses <b>Import</b> and reads the warning. Beside each program they trust, they choose <b>Link…</b> and pick that program on their PC.</li>"
                + "<li>If the stick isn't plugged in yet, your friend imports <b>As a new device</b>. When the stick is plugged in, the program asks <b>Apply the imported setup?</b></li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The file holds the setup, its pictures and its sounds. The sounds are kept in the stick's own folder, so they travel with it.</li>"
                + "<li>Your user name isn't in the file. Where your user folder was, a path shows <code>&lt;user&gt;</code>.</li>"
                + "<li>Programs and profiles come as paths only. Each shows <b>Not linked</b> until your friend links it.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Nobody has to link anything. A program that isn't linked does nothing, with no error, and your friend can link it later in Health.</li>"
                + "<li>If your friend changes their mind, <b>Restore Import</b> puts everything back.</li>"
                + "</ul>",
            related: ["home-devices-device-pack", "home-devices-device-pack-import", "home-devices-device-pack-import-warning", "device-library-share-which", "tools-health"]
        },

        {
            id: "home-devices-q-card-missing",
            section: "Common questions",
            title: "Where did my device's card go?",
            body: "<p>It may be hidden. Right-click empty space on Home and open <b>Hidden Cards</b>. See <a href=\"topic:home-devices-hidden-cards\">Hide and unhide cards</a>.</p>"
                + "<p>A device without a module shows only when <b>Show devices without a module</b> is on. See <a href=\"topic:home-devices-home\">Home and its cards</a>.</p>",
            related: ["home-devices-hidden-cards", "getting-started-device-missing"]
        },
        {
            id: "home-devices-q-input-missing",
            section: "Common questions",
            title: "Why doesn't an input show on the Device Bindings page?",
            body: "<p>Only the inputs selected in the device's input module show. Select it in Module Setup. See <a href=\"topic:home-devices-input-modules\">Set up an input module</a>.</p>",
            related: ["home-devices-input-modules"]
        },
        {
            id: "home-devices-q-get-deleted-back",
            section: "Common questions",
            title: "Can I get a deleted device back?",
            body: "<p>Yes. An autosaved configuration is kept in the Device Library first. See <a href=\"topic:home-devices-backups\">Deleted devices and backups</a>.</p>",
            related: ["home-devices-backups"]
        },
        {
            id: "home-devices-q-not-claimed",
            section: "Common questions",
            title: "What does \"(not claimed)\" mean?",
            body: "<p>That output isn't selected in its output module, so nothing is sent to it. See <a href=\"topic:home-devices-vjoy-output\">Set up a vJoy output module</a>.</p>",
            related: ["home-devices-vjoy-output"]
        },
        {
            id: "home-devices-q-two-same",
            section: "Common questions",
            title: "Why is my stick called \"(2)\"?",
            body: "<p>You have two of the same device, and each gets its own name. See <a href=\"topic:home-devices-identical\">Identical devices</a>.</p>",
            related: ["home-devices-identical"]
        },
        {
            id: "home-devices-q-cannot-save-module",
            section: "Common questions",
            title: "Why won't Module Setup save?",
            body: "<p>The most likely reason is a damaged module file. See <a href=\"topic:home-devices-damaged-file\">Fix a damaged module file</a>. An unplugged stick can still be saved: see <a href=\"topic:home-devices-edit-unplugged\">Edit a device that isn't connected</a>.</p>",
            related: ["home-devices-unplugged", "home-devices-damaged-file", "home-devices-edit-unplugged"]
        }
    ]
}
