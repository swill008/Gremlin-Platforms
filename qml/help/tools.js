// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: Tools (viewers, calibration, device information, History,
// Auto Mapping Tool, HidHide, Drivers, Input Tester, Search, Health, Screen Saver
// Mode, Live Log Reader). Device Mapping Editor and Device Library have
// chapters of their own. Written to claude/plans/help-style-guide.md: each
// topic opens with what it's for, then "How to", "What you see" and "Good to
// know" (empty sections left out).

.pragma library

var chapter = { id: "tools", title: "Tools" }

function topics() {
    return [
        {
            id: "tools-viewers",
            section: "Devices",
            title: "Watch live values in the viewers",
            body: "<p>The viewers show live values so you can check what your devices are doing. They only show values and never change anything.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>vJoy Viewer</b> <a href=\"open:tools.vjoyViewer\">Open ›</a> shows each physical device beside the vJoy device it drives.<ul>"
                + "<li>The physical side shows the inputs the input module uses, and the vJoy side shows what was sent to vJoy while the profile runs.</li>"
                + "<li>Only connected sources get a card. The Keyboard, OSC and the Logical Device always count as connected.</li>"
                + "<li>When you unplug a stick, its card goes. It comes back in its old place when you plug the stick in again.</li>"
                + "<li>If no card is left, the window says \"None of your connected devices send to vJoy yet.\"</li>"
                + "<li>A card shows Running only while its device is running, and its bars start at the stick's real position.</li>"
                + "<li>On a card with long names, the blue bars start after the names.</li>"
                + "<li>The rows follow the mode the profile is in, using a parent mode's binding when the mode has none. A row with no output in that mode is dimmed and names the mode.</li>"
                + "<li>A button that changes mode has its own row. Its chip shows the mode it goes to, and pressing it moves the rows to that mode.</li>"
                + "<li><b>Mapped hats</b> shows each hat that sends to a vJoy hat, with its own direction and the vJoy hat's direction.</li>"
                + "<li>Every vJoy axis an input sends to gets a full row under <b>Mapped axes</b>, even when the input is a button.</li>"
                + "<li>An output on a vJoy other than the usual one reads like \"v2 30\". A short tap still lights its chip.</li>"
                + "<li>An output the output module doesn't use reads <b>Output not claimed</b>. Nothing is sent to it.</li>"
                + "<li>Each card header shows <b>Mode: [name]</b>, with <b>(held)</b> after it while a temporary mode is on. It reads <b>Not running</b> when no profile runs.</li>"
                + "<li>When the mode changes, a note shows for a moment, for example <b>Run → Extra · Boost (EVO R Button 5)</b>. It names what changed the mode.</li>"
                + "<li>Use it as a quick check that your move registered. <b>Device Bindings</b> shows the full bindings.</li>"
                + "</ul></li>"
                + "<li>The Xbox 360 Controller's <b>Output View</b> <a href=\"open:view.xboxOutput\">Open ›</a> shows one section for each Xbox pad that is on and bound.<ul>"
                + "<li>Each section shows the pad's live image, the devices that drive it and the inputs that send to each control.</li>"
                + "<li>If you load another profile while the view is open, it follows the new profile.</li>"
                + "<li>The ViGEmBus check and the number of pads are in <b>Xbox Setup</b>. See <a href=\"topic:home-devices-xbox-output\">Xbox output module</a>.</li>"
                + "</ul></li>"
                + "<li><b>Input Tester…</b> <a href=\"show:menu/Tools/Viewers/Input Tester…\">Show me ›</a> opens a separate program that shows which controllers your games can see. See <a href=\"topic:tools-input-tester\">Check what a game sees (Input Tester)</a>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The vJoy Viewer also opens from the toolbar and from a card's menu.</li>"
                + "</ul>",
            related: ["home-devices-xbox-output", "home-devices-vjoy-output", "tools-input-monitor"]
        },
        {
            id: "tools-calibration",
            section: "Devices",
            title: "Calibrate axes",
            body: "<p>Calibration teaches the program where the center and the ends of each axis are, so you get the axis's full travel. It happens before any action sees the axis.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Device Setup › Calibration</b> <a href=\"open:tools.calibration\">Open ›</a>, or <b>Calibration</b> in a card's menu.</li>"
                + "<li>Choose the input module. Every axis of that module is listed.</li>"
                + "<li>For each axis, move the stick and choose <b>Calibrate Center</b> and <b>Calibrate Extrema</b>. You can also type the values yourself.</li>"
                + "<li>Press the axis's save button, or choose <b>Save All</b> to save every unsaved axis at once.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Not saved</b> means the axis has changes you haven't saved yet.</li>"
                + "<li><b>(not claimed)</b> means the input module doesn't use this axis.</li>"
                + "<li>Each bar is labeled <b>Raw</b> or <b>Calibrated</b>, and each box is labeled <b>Lowest</b>, <b>Center from</b>, <b>Center to</b> or <b>Highest</b>. Rest the pointer on an axis's two buttons to read <b>Reset this axis</b> and <b>Save this axis</b>.</li>"
                + "<li>The message line at the bottom tells you what the last save did. If nothing was written, it says why, in red. It stays until the next message.</li>"
                + "<li><b>Undo</b> and <b>Redo</b> (<b>Ctrl+Z</b>, <b>Ctrl+Y</b>) step back and forward through each axis's changes, until you choose another module.</li>"
                + "<li>Beside them, a line such as \"Last change: <i>axis</i>, <i>what</i>\" names the newest change. After an Undo it reads \"Undone: a change to <i>axis</i>\".</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>An axis put back to its saved values is no longer unsaved.</li>"
                + "<li>The program doesn't save an axis that can't work, and the message line tells you why and what to do.<ul>"
                + "<li>For example, the lowest and highest values may be the same, or the center may be outside them.</li>"
                + "</ul></li>"
                + "<li>If you leave with unsaved axes, the program asks you first.</li>"
                + "</ul>",
            related: ["home-devices-input-modules", "getting-started-saved-where"]
        },
        {
            id: "tools-device-information",
            section: "Devices",
            title: "Device Information",
            body: "<p><b>Tools › Device Setup › Device Information</b> <a href=\"open:tools.deviceInfo\">Open ›</a> lists every device Windows reports. Use it when you have two identical devices and need to tell them apart.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>For each device you see Name, Axes, Buttons, Hats, VID, PID, Joystick ID and Device ID. The window opens wide enough for the whole Device ID and the full names. On a narrow screen it scrolls sideways.</li>"
                + "<li>A device that has no Joystick ID shows \"–\" there.</li>"
                + "<li><b>Esc</b> closes the window.</li>"
                + "<li>A vJoy device the program leaves out is marked \"left out (see message)\".</li>"
                + "<li>The program's own Xbox pads are marked \"this program's Xbox pad\".</li>"
                + "</ul>",
            related: ["home-devices-home"]
        },
        {
            id: "tools-auto-mapping-tool",
            section: "Devices",
            title: "Create actions with the Auto Mapping Tool",
            body: "<p>Use the Auto Mapping Tool to set up a whole stick at once. It creates a Map to vJoy action for each input of an input module, sending it to the same number on a vJoy output module.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Mapping › Auto Mapping Tool</b> <a href=\"open:tools.autoMappingTool\">Open ›</a>, or <b>Auto Mapping Tool</b> in a card's menu.</li>"
                + "<li>Select the input modules and the output modules you want. The first selected input goes to the first selected output, the second to the second, and so on.</li>"
                + "<li>Choose <b>Select Mode</b> to pick the mode for the new actions. It starts on the mode in the Mode box.</li>"
                + "<li>Choose <b>Create 1:1 Actions</b>. The result tells you which mode the actions went into.</li>"
                + "<li>Save the profile to keep the new actions.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Combine onto selected outputs</b> reuses the selected outputs in turn when you have more inputs than outputs.</li>"
                + "<li><b>Also claim the matching outputs on the output module</b> (off at first) turns on the outputs the new actions need before it creates them.</li>"
                + "<li><b>Overwrite used inputs</b>: when it's off, the tool keeps existing actions. When it's on, it replaces them, and it remembers your choice.<ul>"
                + "<li>With it on, <b>Create 1:1 Actions</b> asks first. The red <b>Replace Actions</b> removes every action on those inputs in that mode, macros included.</li>"
                + "<li><b>Enter</b> and <b>Esc</b> cancel the question.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Each run is one entry in <b>Tools › History</b>. To take it back, click <b>Undo this run</b> in the result.</li>"
                + "<li>The button does the same as <b>Restore to before this change</b> on that entry, and greys out once used.</li>"
                + "<li>The new actions are in the open profile until you save it.</li>"
                + "<li>If the Mode box shows a different mode from the one the actions went into, the result tells you.</li>"
                + "<li>The tool fills only the outputs the output module uses. It lists each skipped control with the reason.<ul>"
                + "<li>The output list shows every vJoy. One with no output module reads <b>vJoy [n] (no output module)</b>. Creating actions onto it makes the module first.</li>"
                + "<li>The reason is that the output module doesn't use the control, the vJoy device lacks it, or another input in this mode already uses it.</li>"
                + "</ul></li>"
                + "<li>\"Already used\" counts every input of the profile in that mode, including sticks that aren't plugged in and the Logical Device. It also counts Map to vJoy actions inside other actions, such as Condition, Chain and Tempo.</li>"
                + "<li>If a vJoy device is set in Options to be read as an input, you can't send to it. The result then says \"vJoy <i>N</i> is used as an input\".</li>"
                + "<li>If an input module ends up without an output, the result names it. Select more outputs, or turn on <b>Combine onto selected outputs</b>.</li>"
                + "<li>You can't create actions while the profile runs, so stop the profile first.</li>"
                + "<li><b>Esc</b> doesn't close this window, so a stick that sends Esc can't close it by accident.</li>"
                + "</ul>",
            related: ["getting-started-first-setup", "home-devices-vjoy-output", "modes-mode-box"]
        },
        {
            id: "tools-hidhide",
            section: "Devices",
            title: "Hide controllers from games with HidHide",
            body: "<p>Use HidHide (a separate driver) when a game picks up your physical sticks and you want it to see only vJoy or the Xbox pads. HidHide hides the physical controllers from games, and Gremlin-Platforms can still see them.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Device Setup › HidHide</b> <a href=\"open:tools.hidhide\">Open ›</a>.</li>"
                + "<li>Turn on <b>Gremlin-Platforms controls HidHide</b> so the program can change HidHide's settings.</li>"
                + "<li>Turn on <b>HidHide Enabled</b> to start hiding.</li>"
                + "<li>Select the devices you want to hide. A hidden device is dimmed and marked HIDDEN.</li>"
                + "<li>Choose how the list works. To hide your sticks from your games, keep <b>Allow list</b> (the default):<ul>"
                + "<li><b>Allow list</b>: leave your game off the list. Every program that isn't on it, including every game and every copy of a game, can't see the hidden devices.</li>"
                + "<li><b>Block list</b>: add your game with <b>Add Program</b>. Only the programs on the list can't see the hidden devices, so add each copy of the game.</li>"
                + "</ul></li>"
                + "<li>Choose <b>Test HidHide</b> to open the Windows Game Controllers panel. With <b>Allow list</b>, a hidden device should be missing there.<ul>"
                + "<li>With <b>Block list</b>, the panel still shows the device, because the panel isn't on the list. Use the Input Tester to check instead.</li>"
                + "</ul></li>"
                + "<li>Start the game. See <a href=\"topic:tools-hidhide-timing\">Start the game after a HidHide change</a>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Gremlin-Platforms controls HidHide</b>: until it's on, you can see the settings but not change them. The exception is the program list. <b>Add Program</b> and <b>Remove Program</b> still work, and they change only the list this program keeps.<ul>"
                + "<li>The program sends that list to HidHide when you turn the switch on, or at the next start if <b>Start Automatically</b> is on.</li>"
                + "<li>A yellow line reminds you to turn the switch on to change HidHide from here.</li>"
                + "<li>While it's on, the lists here replace HidHide's own lists, so anything you added in HidHide's own window is removed.</li>"
                + "</ul></li>"
                + "<li><b>HidHide Enabled</b> turns hiding on and off. If the driver refuses, the switch flips back and the error shows.</li>"
                + "<li><b>Start Automatically</b> applies both switches each time the program starts. All switches start off.</li>"
                + "<li><b>Gaming devices only</b> shortens the device list to gaming devices.</li>"
                + "<li><b>Allow list</b> (the default): only the listed programs, and this program, see hidden devices.</li>"
                + "<li><b>Block list</b>: the listed programs don't see hidden devices, and every other program does.</li>"
                + "<li><b>Add Program</b> adds a program to the list. Before a program is removed, you're asked first, and the red <b>Remove Program</b> confirms it.</li>"
                + "<li><b>Input Tester</b> shows what a game sees. See <a href=\"topic:tools-input-tester\">Check what a game sees (Input Tester)</a>.</li>"
                + "<li><b>Add Input Tester to the list</b> appears while the tester isn't on the list, and it adds the tester the way <b>Add Program</b> does.</li>"
                + "<li><b>Update path</b> appears when the list has an older copy of the tester, and it puts the current one on the list.</li>"
                + "<li><b>Restart Input Tester</b> appears in the warning that the tester started before the last HidHide change. It opens a fresh tester, so close the old window.</li>"
                + "<li><b>Last Status</b>, under the buttons, shows the Input Tester's last result.</li>"
                + "<li><b>Reset Devices…</b> restarts your sticks. See <a href=\"topic:tools-hidhide-reset\">Restart your sticks with Reset Devices</a>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The page shows the HidHide version the installer put in, the same number as <b>Tools › Drivers</b>. If there's no installer number, it shows the driver file's version instead.</li>"
                + "<li>If the driver is missing, the page says \"HidHide isn't installed\". <b>Tools › Drivers</b> installs it. See <a href=\"topic:tools-drivers\">Install and update the drivers (Drivers)</a>.</li>"
                + "<li>HidHide hides only HID devices, which are the controllers games read through DirectInput or raw input. Xbox controllers that games read through XInput aren't HID devices, so HidHide doesn't hide them. That includes this program's own Xbox pads.</li>"
                + "<li>If you turn <b>Gremlin-Platforms controls HidHide</b> off, HidHide stays as it is. To show hidden devices again, clear them first.</li>"
                + "<li>The window opens high enough to show <b>Programs</b> and its list. If you've resized it, it keeps your size.</li>"
                + "<li><b>Esc</b> closes the window.</li>"
                + "<li>The page warns you when a listed game is running from another folder.</li>"
                + "<li>While HidHide's own window (HidHide Configuration Client) is open, no other program can talk to HidHide. The page tells you, so close HidHide's window.</li>"
                + "<li>The exact rules are in <a href=\"topic:tools-tech-hidhide\">How HidHide decides</a>.</li>"
                + "</ul>",
            related: ["tools-hidhide-timing", "tools-hidhide-reset", "tools-input-tester", "tools-tech-hidhide", "home-devices-hidden-cards", "getting-started-device-missing", "tools-q-game-sees-both"]
        },
        {
            id: "tools-hidhide-timing",
            section: "Devices",
            title: "Start the game after a HidHide change",
            body: "<p>HidHide checks a program only at the moment the program opens a device. A game that already has a stick open keeps it, even after you change HidHide. So set HidHide up first, then start the game.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Change HidHide on its page <a href=\"open:tools.hidhide\">Open ›</a>.</li>"
                + "<li>Restart any listed game that was running, or choose <b>Reset Devices…</b> (see <a href=\"topic:tools-hidhide-reset\">Restart your sticks with Reset Devices</a>).</li>"
                + "<li>If the Input Tester is open, restart it too. Choose <b>Restart Input Tester</b> on this page, or <b>Restart tester</b> in the tester's own window.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The page warns you when a listed program that is running was started before the last HidHide change. Restart it so the change applies.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>This applies to every change: hidden devices, the program list, <b>HidHide Enabled</b>, and Allow or Block.</li>"
                + "<li>Programs started after a change get the new settings.</li>"
                + "<li>HidHide has no \"check again\" command. Unplugging the stick and plugging it back in also makes every program open it again.<ul>"
                + "<li>Don't do this in the middle of a game.</li>"
                + "</ul></li>"
                + "<li>If you turned <b>HidHide Enabled</b> off and back on, check these cases:<ul>"
                + "<li>No listed program was running while it was off, so there's nothing to do.</li>"
                + "<li>A listed game was running, or started, while it was off. Restart it, or choose <b>Reset Devices…</b>.</li>"
                + "<li>This program never needs either, because it always sees your devices.</li>"
                + "</ul></li>"
                + "<li>HidHide lists a program by its full path. Capital letters don't matter, and spaces are fine.</li>"
                + "<li>A copy of the game in another folder, such as a test build (PTU) beside the main one (LIVE), is a different program. List each copy.</li>"
                + "<li>HidHide knows a hidden device by its Windows device path. If you plug a stick into another USB port, it can get a new path that isn't hidden.<ul>"
                + "<li>The Input Tester and the Trace tab's HidHide row show this.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["tools-hidhide", "tools-hidhide-reset", "tools-input-tester", "tools-tech-hidhide"]
        },
        {
            id: "tools-hidhide-reset",
            section: "Devices",
            title: "Restart your sticks with Reset Devices",
            body: "<p><b>Reset Devices…</b> restarts your sticks in Windows, as if you unplugged them and plugged them back in. Every program then opens them again and HidHide checks them anew, so you don't have to restart the game.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Center your sticks first, so they don't send movement while they restart.</li>"
                + "<li>On the HidHide page <a href=\"open:tools.hidhide\">Open ›</a>, choose <b>Reset Devices…</b>, the red button by the <b>Devices</b> heading.</li>"
                + "<li>Select the devices you want to restart. The hidden ones are already selected.</li>"
                + "<li>Choose <b>Reset N Devices</b>. Windows may ask for administrator permission, once for all of them.</li>"
                + "<li>Read each row's result in the list.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The list shows your plugged-in USB game controllers, but never vJoy or this program's Xbox pads.</li>"
                + "<li>Rows carry the tags <b>hidden</b> and <b>in the profile</b> where they apply.</li>"
                + "<li>The list follows plugging and unplugging while the window is open.</li>"
                + "<li>Xbox pads aren't selected, and their row says they can't be restarted live. You can still select one.</li>"
                + "<li>If a listed game is running, its name appears too.</li>"
                + "</ul>"
                + "<table><tr><th>Result</th><th>What it means</th></tr>"
                + "<tr><td><b>reset ✓ · back after N.N s</b></td><td>The device restarted and came back.</td></tr>"
                + "<tr><td><b>reset ✓ · not back after 10 s</b></td><td>The device restarted but hasn't come back yet.</td></tr>"
                + "<tr><td><b>needs a Windows restart, or unplug it and plug it back in</b></td><td>Windows can't restart this device while it's running. Restart Windows, or unplug the device and plug it back in.</td></tr>"
                + "<tr><td><b>not found</b></td><td>The device was already gone.</td></tr>"
                + "<tr><td><b>permission declined</b></td><td>You said No to Windows, so nothing was reset.</td></tr>"
                + "<tr><td><b>failed</b></td><td>The restart failed. The row gives the code.</td></tr>"
                + "<tr><td><b>back ✓ (plugged back in)</b></td><td>A device that wasn't back has come back.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Use <b>Reset Devices…</b> after you change HidHide while a game or the Input Tester is running. You can also use it when the Input Tester shows <b>Programs can see it: should be hidden</b> for a stick you hid.</li>"
                + "<li>Each \"started before the last HidHide change\" warning has the same button.</li>"
                + "<li>While a stick restarts (about 2 to 3 seconds), the program holds its axes where they were and releases its buttons. A running game loses the stick for that moment, so don't do this in the middle of a game.</li>"
                + "<li>Some controllers, such as an Xbox One controller, can only be restarted by unplugging them.</li>"
                + "<li>A reset doesn't change HidHide's settings, so no \"started before\" warning follows.</li>"
                + "<li>A running Input Tester sees the sticks come back and checks them again.</li>"
                + "<li>The program also writes the results to the system log.</li>"
                + "</ul>",
            related: ["tools-hidhide", "tools-hidhide-timing", "tools-tech-hidhide"]
        },
        {
            id: "tools-drivers",
            section: "Devices",
            title: "Install and update the drivers (Drivers)",
            body: "<p>The program needs three drivers: <b>vJoy</b> (virtual joysticks games can read), <b>ViGEmBus</b> (virtual Xbox 360 pads) and <b>HidHide</b> (hides your controllers from games). <b>Tools › Drivers</b> installs and updates them, and sets up the vJoy devices.</p>"
                + "<p>Setup has the same page: see <a href=\"topic:getting-started-setup-drivers\">Setup's Drivers page</a>.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>.</li>"
                + "<li>Select the drivers you want to install or update.</li>"
                + "<li>If you need to, set up the vJoy devices. See <a href=\"topic:tools-drivers-vjoy-devices\">Set up vJoy devices</a>.</li>"
                + "<li>Choose <b>Apply</b>. The box <b>Apply driver changes</b> tells you what will happen and when. Choose <b>OK</b>.</li>"
                + "<li>The program may then ask a few more questions, in this order:<ul>"
                + "<li><b>The profile is running</b>: it has to stop while the vJoy devices change. Choose <b>Yes</b> to stop the profile, or <b>No</b> to change nothing.</li>"
                + "<li><b>vJoy update and your devices</b>: vJoy is being updated, and the box names the devices the program has noted. Choose <b>OK</b>.</li>"
                + "<li><b>Devices in use</b>: another program is using a device you change or remove. Choose <b>Yes</b> to change it anyway, or <b>No</b> to go back.</li>"
                + "<li><b>Devices that can't be told apart</b>: two devices have the same numbers of axes, buttons and hats. Choose <b>Yes</b> to go ahead, or <b>No</b> to go back.</li>"
                + "</ul></li>"
                + "<li>Windows asks for administrator permission, so choose <b>Yes</b>.</li>"
                + "<li>A progress line shows each step, such as \"Installing vJoy 2.2.2.0…\", and then each driver shows its result.</li>"
                + "<li>If Windows needs a restart, choose <b>Restart now</b> or <b>Restart later</b>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>One row for each driver: vJoy, ViGEmBus and HidHide.</li>"
                + "<li>Each row shows what is installed now: <b>not installed</b>, a version number, or <b>update available</b>: <i>old</i> → <i>new</i>. The number is the installer's, the same one HidHide and Xbox Setup show. If there's no installer number, the row shows the driver file's version instead.</li>"
                + "<li>A missing driver has its box selected already. An older driver has an update box that starts cleared, so select it to update.</li>"
                + "<li>A driver at the same version or newer has no box, and the program never touches it.</li>"
                + "<li>Under <b>vJoy devices</b> you see the device list. See <a href=\"topic:tools-drivers-vjoy-devices\">Set up vJoy devices</a>.</li>"
                + "<li>Rows marked <b>lost in the vJoy update</b> each have a <b>Repair</b> button. See <a href=\"topic:tools-drivers-vjoy-update\">Keep your vJoy devices through a vJoy update</a>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The program includes its own copy of each driver: vJoy 2.2.2.0, ViGEmBus 1.22.0 and HidHide 1.5.230.</li>"
                + "<li>For vJoy and HidHide, it also checks the project's GitHub page for a newer version.<ul>"
                + "<li>It uses a newer version only if Windows shows the project itself signed it.</li>"
                + "<li>The signers are Brunner Elektronik AG for vJoy and Nefarius Software Solutions for HidHide.</li>"
                + "<li>If not, or if you have no internet connection, it uses its own copy.</li>"
                + "</ul></li>"
                + "<li>ViGEmBus has no newer version, because the project has ended and 1.22.0 is the last one.</li>"
                + "<li>The program checks each copy against a stored fingerprint before it runs, and never runs a copy that doesn't match.</li>"
                + "<li>If a step fails, the others still run, and each result gives the reason.</li>"
                + "<li>The program itself never runs as administrator. A small helper, <b>Gremlin Device Helper</b>, does the driver work.</li>"
                + "<li>Updating HidHide takes two restarts. See <a href=\"topic:tools-drivers-hidhide-update\">Update HidHide in two restarts</a>.</li>"
                + "<li>If vJoy or ViGEmBus is missing, the message about it has an <b>Open Drivers</b> button that opens this window.<ul>"
                + "<li>Install the driver, then restart the program.</li>"
                + "</ul></li>"
                + "<li><b>Update Now</b> (the program's own update) never changes a driver.</li>"
                + "<li>If you uninstall Gremlin-Platforms, the three drivers stay installed.</li>"
                + "<li>Setup also checks the Microsoft Visual C++ Runtime. <b>Tools › Drivers</b> doesn't.</li>"
                + "</ul>",
            related: ["tools-drivers-vjoy-devices", "tools-drivers-vjoy-update", "tools-drivers-hidhide-update", "getting-started-setup-drivers", "tools-hidhide", "home-devices-vjoy-output", "home-devices-xbox-output"]
        },
        {
            id: "tools-drivers-vjoy-devices",
            section: "Devices",
            title: "Set up vJoy devices",
            body: "<p>vJoy devices are the virtual joysticks your bindings send to and your games read. In <b>Tools › Drivers</b>, you choose how many you have and what each one has.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>.</li>"
                + "<li>Under <b>vJoy devices</b>, choose a <b>Preset</b>, or set the number in <b>Devices</b>.</li>"
                + "<li>In each row, select the device's axes and choose its buttons and hats.</li>"
                + "<li>To add a device, choose <b>+ Add device</b> in the last row of the list.</li>"
                + "<li>To remove a device, choose <b>✕</b> at the end of its row.</li>"
                + "<li>Choose <b>Apply</b>. See <a href=\"topic:tools-drivers\">Install and update the drivers (Drivers)</a>.</li>"
                + "<li>Then set up each new device's output module. Only the outputs you select there are sent to vJoy. See <a href=\"topic:home-devices-vjoy-output\">Set up a vJoy output module</a>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Preset</b> has three choices:<ul>"
                + "<li><b>1 device, full</b> (the default) gives one device with all 8 axes, 128 buttons and 4 hats.</li>"
                + "<li><b>2 devices, full</b> gives two such devices, vJoy 1 with 128 buttons and vJoy 2 with 127.</li>"
                + "<li><b>Custom</b> lets you set up each device yourself, up to 16. Changing any row switches <b>Preset</b> to <b>Custom</b>.</li>"
                + "</ul></li>"
                + "<li><b>Devices</b> sets how many devices you have, from 1 to 16. If you choose fewer, the highest-numbered devices are removed.</li>"
                + "<li>The device list has one row per device, and the column headings appear once at the top.</li>"
                + "<li>Each row shows the device's name, eight axis checkboxes, its buttons (0 to 128), its hats (0 to 4) and <b>✕</b>.</li>"
                + "<li>The checkboxes are the axes X Axis, Y Axis, Z Axis, X Rotation, Y Rotation, Z Rotation, Slider 1 and Slider 2.<ul>"
                + "<li>Their short names read <b>X</b>, <b>Y</b>, <b>Z</b>, <b>Rx</b>, <b>Ry</b>, <b>Rz</b>, <b>S1</b> and <b>S2</b>.</li>"
                + "</ul></li>"
                + "<li><b>+ Add device</b> shows in gray what it adds, such as \"vJoy 3 · 126 buttons\". It's gone once you have 16 devices.</li>"
                + "<li>If a device name is red, another program is using that device. Point at it to read <b>in use by another program</b>.</li>"
                + "<li>Under the list you see a hint and a line such as \"Showing 1-4 of 6 devices\".</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Each new device gets one button fewer than the one before: vJoy 1 has 128, and vJoy 16 has 113.<ul>"
                + "<li>The program tells vJoy devices apart only by their numbers of axes, buttons and hats.</li>"
                + "<li>Two devices with the same three numbers can't both be used.</li>"
                + "</ul></li>"
                + "<li>Every device keeps at least one axis, so you can't clear the last selected checkbox.</li>"
                + "<li>The program shows the devices vJoy already has as they are, and changes them only when you edit them.</li>"
                + "<li>When you edit, a line warns that running games lose the vJoy devices until they restart. Close your games first.</li>"
                + "<li>The program sets up all devices in one go, so the vJoy driver restarts only once.</li>"
                + "<li>You don't need to restart the program. It reads the new device list by itself, as when you plug in a stick. Running games do need a restart.</li>"
                + "<li>If <b>Apply</b> stopped the profile, start it again once the results show.</li>"
                + "<li>After the set-up, the program reads each device back from vJoy. If a device isn't what you asked for, its result says it failed.</li>"
                + "<li>The program's own devices are never marked as in use.</li>"
                + "<li>If the list is longer than the window, it scrolls, and the heading, the boxes and <b>Apply</b> stay in view.</li>"
                + "</ul>",
            related: ["tools-drivers", "tools-drivers-vjoy-update", "home-devices-vjoy-output"]
        },
        {
            id: "tools-drivers-vjoy-update",
            section: "Devices",
            title: "Keep your vJoy devices through a vJoy update",
            body: "<p>Updating vJoy can lose vJoy devices that you set up with older vJoy tools. The program notes your devices before the update and checks them afterwards, so you can put back any it lost.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>, select vJoy's update checkbox and choose <b>Apply</b>.</li>"
                + "<li>The box <b>vJoy update and your devices</b> names the devices the program has noted. Choose <b>OK</b>.</li>"
                + "<li>After the update, the program checks the devices again. If one is missing or different, the box <b>The vJoy update lost a device</b> names it. Choose <b>Repair Now</b> or <b>Repair Later</b>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<table><tr><th>Choice</th><th>What it does</th></tr>"
                + "<tr><td><b>Repair Now</b></td><td>Puts the lost devices back exactly as they were. It removes nothing.</td></tr>"
                + "<tr><td><b>Repair Later</b></td><td>Keeps each lost device in the list, marked <b>lost in the vJoy update</b>.</td></tr>"
                + "<tr><td><b>Repair</b></td><td>On a lost device's row, puts that device back at once, without <b>Apply</b>.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The check runs only when you update vJoy, not when you install it fresh.</li>"
                + "<li>If the program can't read your devices before the update, the box tells you. Check them in <b>Tools › Drivers</b> afterwards.</li>"
                + "<li>If you also changed the device list, the check runs after both the update and your changes.<ul>"
                + "<li>A device you removed on purpose isn't reported as lost.</li>"
                + "</ul></li>"
                + "<li>If a lost device comes back with the same layout, it drops off the list by itself.</li>"
                + "<li>The program leaves alone a device that only the update added, such as the new driver's own vJoy 1, and the results name it.</li>"
                + "<li>A repair is one more driver step, so Windows asks for administrator permission again.</li>"
                + "<li>After a repair, as after <b>Apply</b>, the program reads the devices again by itself. Running games need a restart.</li>"
                + "</ul>",
            related: ["tools-drivers", "tools-drivers-vjoy-devices", "home-devices-vjoy-output"]
        },
        {
            id: "tools-drivers-hidhide-update",
            section: "Devices",
            title: "Update HidHide in two restarts",
            body: "<p>HidHide can't be updated in one go, because Windows has to restart between removing the old HidHide and installing the new one. Until both restarts are done, your devices aren't hidden.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>, select HidHide's update checkbox and choose <b>Apply</b>.</li>"
                + "<li><i>Step 1 of 2.</i> A box tells you the old HidHide is removed now and the new one is installed after a restart. Choose <b>Continue</b>.</li>"
                + "<li>The old HidHide is removed, and Windows asks you to restart.</li>"
                + "<li><i>Step 2 of 2.</i> At its next start, the program asks you to finish the HidHide update. Choose <b>Install now</b>.</li>"
                + "<li>Windows asks for administrator permission, and the new HidHide is installed.</li>"
                + "<li>Windows asks for one more restart.</li>"
                + "<li>Open the HidHide page <a href=\"open:tools.hidhide\">Open ›</a> to check that your devices are hidden again.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>If you choose <b>Skip HidHide update</b> in step 1, HidHide stays as it is.</li>"
                + "<li>If you choose <b>Later</b> in step 2, the update waits. Until you finish, <b>Home</b> says \"HidHide didn't finish updating, so your devices aren't hidden yet.\" and shows <b>Finish Update</b>.</li>"
                + "<li>Windows asks for the first restart even when HidHide's own uninstaller doesn't.</li>"
                + "</ul>",
            related: ["tools-drivers", "tools-hidhide"]
        },
        {
            id: "tools-input-tester",
            section: "Devices",
            title: "Check what a game sees (Input Tester)",
            body: "<p>HidHide never hides anything from this program, so this program can't show you what a game sees. The <b>Gremlin Input Tester</b> is a small separate program that HidHide treats like a game. Set it up the way you set up your game, and it shows which controllers that game can see.</p>"
                + "<p>With <b>Block list</b>, put it on the list. With <b>Allow list</b>, leave it off.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Tools › Device Setup › HidHide</b> <a href=\"open:tools.hidhide\">Open ›</a>, with <b>Gremlin-Platforms controls HidHide</b> on.</li>"
                + "<li>With <b>Block list</b>, choose <b>Add Input Tester to the list</b>. With <b>Allow list</b>, skip this step, because a listed tester sees the hidden devices, as any listed program does.</li>"
                + "<li>Choose <b>Input Tester</b> on that page or on the toolbar <a href=\"show:toolbar/Input Tester\">Show me ›</a>.</li>"
                + "<li>Read the top line. It says <b>✓ Pass: programs see only what they should</b>, or <b>✗ Problem:</b> followed by what's wrong.</li>"
                + "<li>Move a stick. Its values change, and the row's <b>activity dot</b> blinks.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The top line. A problem reads, for example, \"programs can see 1 stick that should be hidden\".</li>"
                + "<li>The blue line under it says what HidHide's list means for this window.</li>"
                + "<li>The tabs <b>Devices</b> and <b>Logs</b>. See <a href=\"topic:tools-input-tester-logs\">The Input Tester's logs</a>.</li>"
                + "<li>The device rows, each with a verdict. See <a href=\"topic:tools-input-tester-rows\">Read the Input Tester's rows</a>.</li>"
                + "<li><b>All devices</b> shows every device at once.</li>"
                + "<li><b>Follow input</b> (a blue switch, like the program's others) picks the device you move, so you don't have to. It waits 1 second before it jumps to another device.</li>"
                + "<li><b>Copy result</b> copies the verdict and every row as text, ready to paste into a message.</li>"
                + "<li>The tester shows buttons 1 to 128 and hats 1 to 4. If there are more buttons than fit, the list scrolls.<ul>"
                + "<li>With <b>Follow input</b> on, a button you press scrolls into view.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Start the tester after a HidHide change. See <a href=\"topic:tools-hidhide-timing\">Start the game after a HidHide change</a>.</li>"
                + "<li>After a change, a yellow line in the tester says HidHide changed after the tester started. Choose <b>Restart tester</b> there, and a fresh tester opens while the old one closes. The HidHide page's <b>Restart Input Tester</b> also opens a fresh one, but leaves the old window open.</li>"
                + "<li>If Steam is running and can see your hidden sticks, a yellow line says so. Steam Input can pass a hidden stick on to a game.<ul>"
                + "<li>Add steam.exe to HidHide's Block list, or turn off Steam Input for your game.</li>"
                + "</ul></li>"
                + "<li>The HidHide page shows the tester's result as <b>Last Status</b>. The trace's HidHide row writes it too.</li>"
                + "<li>If HidHide's list has an older copy of the tester, the HidHide page says so. <b>Update path</b> puts the current one on the list.</li>"
                + "<li>If you open the tester on its own, it shows what it sees without a Pass or Problem. Open it from this program to compare.</li>"
                + "<li>The tester only reads and never changes anything. It's installed next to this program as <b>Gremlin Input Tester.exe</b>.</li>"
                + "<li>While Qt's QML debug server is on in the tester, a gold line shows at the right end of its bottom bar. It says <b>QML debug server on</b>. See <a href=\"topic:getting-started-command-line\">Start the program from a shortcut or a script</a>.</li>"
                + "<li>The exact rules are in <a href=\"topic:tools-tech-hidhide\">How HidHide decides</a>.</li>"
                + "</ul>",
            related: ["tools-input-tester-rows", "tools-input-tester-logs", "tools-hidhide", "tools-tech-hidhide", "tools-trace", "tools-q-game-sees-both"]
        },
        {
            id: "tools-input-tester-rows",
            section: "Devices",
            title: "Read the Input Tester's rows",
            body: "<p>Each row in the Input Tester is one device, with a verdict on whether programs can see it. Choose a row to see its values.</p>"
                + "<h4>What you see</h4>"
                + "<table><tr><th>Verdict</th><th>What it means</th></tr>"
                + "<tr><td><b>Hidden from programs</b></td><td>A hidden stick the tester can't see, as it should be. The row is grayed.</td></tr>"
                + "<tr><td><b>Programs can see it: should be hidden</b> (red)</td><td>A game on the list can see this stick as well as vJoy. Select it on the HidHide page, then choose <b>Restart tester</b>.</td></tr>"
                + "<tr><td><b>Programs can see it</b></td><td>A device programs should see, such as a vJoy device or an Xbox pad.</td></tr>"
                + "<tr><td><b>Programs can see it · not in use</b></td><td>A vJoy device that no output uses.</td></tr>"
                + "<tr><td><b>Programs can't see it: should be shown</b> (red)</td><td>A device programs should see but can't. Check it's plugged in and its output is on.</td></tr>"
                + "<tr><td><b>Not set up in Gremlin-Platforms</b></td><td>A device this program doesn't use. That's not a problem.</td></tr>"
                + "<tr><td>A vJoy stick that is only unplugged</td><td>The row says the stick isn't plugged in.</td></tr>"
                + "</table>"
                + "<ul>"
                + "<li>Each row says what it <b>Should be</b>: \"hidden from programs\" or \"seen by programs\".</li>"
                + "<li>When the tester can't see a device, the row says why, such as \"Programs can't see this device, but they should.\"</li>"
                + "<li>The sections: <b>YOUR CONTROLLERS</b>, <b>GREMLIN'S VIRTUAL JOYSTICKS (vJoy)</b> and <b>XBOX CONTROLLERS</b>.</li>"
                + "<li><b>Show details</b> adds <b>ALL GAME DEVICES IN WINDOWS</b>, which lists every game device Windows reports.</li>"
                + "<li>The bar at the bottom counts the joysticks, Xbox controllers and game devices this window sees.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>For a stick that should be hidden, also check that <b>HidHide Enabled</b> is on and the game is on the list.</li>"
                + "<li>The tester can tell two identical sticks apart, because it matches each device by its Windows device path first. Its <b>Windows name</b> for a twin is the driver's own name, without the number this program adds. See <a href=\"topic:tools-tech-hidhide\">How HidHide decides</a>.</li>"
                + "<li>It matches this program's Xbox pads by the Xbox slot each one got. A pad with no slot yet gets no verdict.</li>"
                + "<li>If a device is read again or changes layout, the tester shows its current state.</li>"
                + "</ul>",
            related: ["tools-input-tester", "tools-input-tester-logs", "tools-q-game-sees-both"]
        },
        {
            id: "tools-input-tester-logs",
            section: "Devices",
            title: "The Input Tester's logs",
            body: "<p>The Input Tester's <b>Logs</b> tab shows its own log and this program's logs. Use it to see why a device was or wasn't opened.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Log</b> picks the log to show.<ul>"
                + "<li><b>Tester log (tester.log)</b>: each device the tester tried to open, and what happened.</li>"
                + "<li><b>Gremlin trace.log</b> and <b>Gremlin system.log</b>: this program's trace and system log.</li>"
                + "<li><b>DirectInput reader (dill_debug.log)</b>: the log of the part that reads your sticks.</li>"
                + "</ul></li>"
                + "<li><b>Follow</b> keeps the view at the end as lines arrive.</li>"
                + "<li><b>Find</b> searches the lines.</li>"
                + "<li><b>Show</b> picks <b>All</b> lines or only <b>Warnings</b>.</li>"
                + "<li><b>Copy</b> copies the lines shown.</li>"
                + "<li><b>Open folder</b> opens the log's folder.</li>"
                + "</ul>"
                + "<table><tr><th>Tester log line</th><th>What it means</th></tr>"
                + "<tr><td><b>open → ok</b></td><td>The tester can see the device, so a game on the same list can see it too.</td></tr>"
                + "<tr><td><b>access denied (5)</b></td><td>HidHide hides the device from the tester. For a stick you hid, that's what you want.</td></tr>"
                + "<tr><td>\"left out: not a game device\"</td><td>A keyboard, mouse or other device the tester doesn't show.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>On the <b>Devices</b> tab, a device that HidHide hides shows as a dimmed \"left out\" row.</li>"
                + "<li>Other \"left out\" lines give their own reason.</li>"
                + "<li>If the file is big, the tab shows its last 512 KB.</li>"
                + "<li>When you open the tester from this program, it writes tester.log in the tester folder of the program's data folder.<ul>"
                + "<li>It rotates at the size set in <b>Options › Logs</b>. The tab says \"Log file settings: see Gremlin-Platforms Options › Logs\". See <a href=\"topic:options-profile-diagnostics\">Log settings</a>.</li>"
                + "</ul></li>"
                + "<li>If you open the tester on its own, it keeps its log in the window only.</li>"
                + "<li>Started with <code>--memory-lines</code> and the program's <code>--gremlin-dir</code>, the tester writes MEMORY lines to tester.log at each window it opens and closes. They give the same figures as the program's Memory row. Without <code>--gremlin-dir</code>, it writes nothing and says so when it starts.</li>"
                + "<li><b>Save Diagnostics…</b> includes the tester's logs, what this program expects it to see and its last result.</li>"
                + "</ul>",
            related: ["tools-input-tester", "tools-input-tester-rows", "getting-started-save-diagnostics"]
        },

        {
            id: "tools-history",
            section: "History",
            title: "See saved changes in History",
            body: "<p>History lists every saved change, newest first, so you can see what changed and when, and put an earlier version back. Each row shows the change's title, its time and its area, under day headings.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › History</b> <a href=\"open:tools.history\">Open ›</a>.</li>"
                + "<li>Pick a change. The right side tells you in plain words what restoring it will do.</li>"
                + "<li>To see the change line by line, choose <b>Show full before/after</b>. See <a href=\"topic:tools-history-compare\">Compare Before and After</a>.</li>"
                + "<li>To put an earlier version back, see <a href=\"topic:tools-history-restore\">Restore an earlier version</a>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The kinds of changes:<ul>"
                + "<li>Profile saves: each input whose actions changed, and parts such as modes and scripts.</li>"
                + "<li>Module files: selected controls and names, calibration, Appearance, the device map and the Logical Device.</li>"
                + "<li>The Device Library's list and configurations, labeled <b>Device Library</b>.</li>"
                + "<li>The settings you choose in Options, HidHide and OSC.</li>"
                + "</ul></li>"
                + "<li>Day headings: <b>Today</b>, <b>Yesterday</b>, then the date.</li>"
                + "<li><b>Folded rows</b>: if several changes in a row touch the same thing, they share one row that says how many it holds. Open the row to see each one.</li>"
                + "<li><b>Show</b> narrows the list to <b>All</b>, <b>Profile</b>, <b>Module files</b>, <b>Device Mapping Editor</b> or <b>Settings</b>.</li>"
                + "<li><b>Search</b> (<b>Ctrl+F</b>) finds a device, input or file in each change's title and subject.<ul>"
                + "<li>A line under it says \"N found\" or \"Nothing matches\". <b>×</b> or <b>Esc</b> clears it.</li>"
                + "</ul></li>"
                + "<li>A bar reading \"N new changes · Show\" appears when changes are saved while you look. Choose <b>Show</b> or <b>Refresh</b> to add them.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>History</b> in an editor shows only that editor's changes. <b>Show All</b> shows everything again.<ul>"
                + "<li>You find it on Device Bindings (for the selected input), on a Logical Device control's menu and in Module Setup.</li>"
                + "<li>It's also in the Device Mapping Editor's File menu and in Options.</li>"
                + "</ul></li>"
                + "<li><b>Tools › History</b> from the menu always shows every change.</li>"
                + "<li>Your selection and scroll position stay while you look.</li>"
                + "<li>If the buttons in the right pane, such as <b>Show full before/after</b> and <b>Restore to after</b>, don't fit, the pane scrolls.</li>"
                + "<li>Window sizes and positions, and the Device Mapping Editor's zoom, grid, guides and print area, are saved but never listed in History.</li>"
                + "<li><b>Days to keep changes</b> <a href=\"show:option/Days to keep changes\">Show me ›</a> (90) sets how long changes are kept.</li>"
                + "<li><b>Largest history file (MB)</b> <a href=\"show:option/Largest history file (MB)\">Show me ›</a> (20) sets how big each history file may grow. The oldest changes go first.</li>"
                + "<li>You set the history folder on the <b>Folders</b> page of Options <a href=\"show:option/History folder\">Show me ›</a>.<ul>"
                + "<li>After you move it, older changes stay in the old folder, and History shows only the new one.</li>"
                + "</ul></li>"
                + "<li>The program keeps the whole profile for the newest 20 saves of each profile.</li>"
                + "<li>If a line in a history file is damaged, the program skips it, and every other change still shows.</li>"
                + "<li>While the profile runs, a restore that would change the profile does nothing, so stop the profile first.</li>"
                + "</ul>",
            related: ["tools-history-compare", "tools-history-restore", "tools-history-clear", "getting-started-saved-where"]
        },
        {
            id: "tools-history-compare",
            section: "History",
            title: "Compare Before and After",
            body: "<p>Use <b>Show full before/after</b> when you want to see exactly what a change did. It shows <b>Before</b> and <b>After</b> side by side, lined up row for row.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In <b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a>, pick a change.</li>"
                + "<li>Choose <b>Show full before/after</b>.</li>"
                + "<li>Use <b>Previous Change</b> and <b>Next Change</b> to move between the changed lines.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>A changed line has a soft tint and a thin bar on its left edge: red on Before, green on After.</li>"
                + "<li>Inside a changed line, the words that changed have a stronger tint. Unchanged lines stay plain.</li>"
                + "<li><b>Previous Change</b> and <b>Next Change</b> move both sides together. Each one is grayed out when there's no change in that direction.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A \"Created\" change has no <b>Before</b>, and a \"Deleted\" change has no <b>After</b>.</li>"
                + "<li>If a version is no longer kept, such as an older save's whole profile, it shows \"Not kept.\"</li>"
                + "</ul>",
            related: ["tools-history", "tools-history-restore"]
        },
        {
            id: "tools-history-restore",
            section: "History",
            title: "Restore an earlier version",
            body: "<p>Restore lets you go back to how things were before a saved change, or put the change back after you undid it.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a> and pick the change.</li>"
                + "<li>Choose <b>Restore to before this change</b> to undo it.</li>"
                + "<li>To put back the version after the change instead, choose the link <b>Restore to after this change</b>.</li>"
                + "<li>Either choice asks you first. Confirm to restore.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>A restore adds no new row. The change you restored gets the tag <b>Restored · HH:MM</b>.</li>"
                + "<li>If you then undo that restore, the tag says <b>Reapplied · HH:MM</b>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>An input's actions go back into the open profile, but they aren't saved yet. Open that profile first, and save it to keep them.<ul>"
                + "<li>History records the restore when you save the profile.</li>"
                + "<li>History describes values in plain words: <b>Off</b> and <b>On</b>, \"vJoy 1 · Button 3\" and \"Gaming devices only\".</li>"
                + "</ul></li>"
                + "<li>The program saves a module file, with its images, and settings at once, and records the restore at once.</li>"
                + "<li>The Logical Device and OSC have their own module files, so you can restore their entries on their own.</li>"
                + "<li>When you restore a Device Library change, only that change is undone. Later changes to the Library stay.</li>"
                + "<li>The program writes a whole profile, from its save's entry, as a copy next to the profile.<ul>"
                + "<li>Open the copy with <b>File › Load Profile…</b> <a href=\"show:menu/File/Load Profile\">Show me ›</a>. It stays until you delete it.</li>"
                + "<li>If that folder is outside your profiles folder, the program asks first, and only the red <b>Write Here</b> writes the copy there.</li>"
                + "</ul></li>"
                + "<li>You can't restore a part of a profile, such as modes, Profile Settings or scripts, on its own.<ul>"
                + "<li>Restore the profile's save instead, below it in the list.</li>"
                + "</ul></li>"
                + "<li>You can't restore a \"Created\" change to <b>Before</b>, or a \"Deleted\" change to <b>After</b>. Those buttons are grayed out.</li>"
                + "<li>You can't restore a version that is no longer kept.</li>"
                + "</ul>",
            related: ["tools-history", "tools-history-compare", "getting-started-profiles"]
        },
        {
            id: "tools-history-clear",
            section: "History",
            title: "Clear History",
            body: "<p>Use <b>Clear History…</b>, the red button in History, to start History fresh. It deletes every saved change and the kept copies used to restore them, and you can't undo it.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Stop the profile first. While it runs, the button is grayed out.</li>"
                + "<li>Open <b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a> and choose <b>Clear History…</b>.</li>"
                + "<li>A box says how many changes and how many MB of kept copies go. Choose the red <b>Clear History</b>.</li>"
                + "<li>The message line then says \"History cleared.\"</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Cancel</b> has the focus in the box, so <b>Enter</b> and <b>Esc</b> both cancel.</li>"
                + "<li>Your profiles, module files and Device Library stay as they are.</li>"
                + "<li>The Device Library's Undo steps for this session go too.</li>"
                + "<li>History keeps a red \"History cleared\" entry with the date and what was deleted.<ul>"
                + "<li>Nothing before it can be restored or undone, so it has no Restore buttons.</li>"
                + "<li>History's own clean-up never removes it. Each later clearing adds another.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["tools-history", "device-library-undo"]
        },
        {
            id: "tools-search",
            section: "Search",
            title: "Search your profiles",
            body: "<p><b>Search</b> finds keys, actions, names and outputs in every profile as you type, so you can see where something is used. Each result tells you the profile, device, mode and input it belongs to.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Search</b> on the toolbar <a href=\"show:toolbar/Search\">Show me ›</a>, or press <b>Ctrl+Shift+F</b>. Search opens in a window of its own.</li>"
                + "<li>Type. Results show as you type.</li>"
                + "<li>Double-click a result, or select it and press <b>Enter</b>. The program changes the mode, opens the device's page and flashes the row. A single click only selects it.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Tag</b> is a checkbox between <b>Listen</b> and the box. It's off at first. With it on, <b>Enter</b> turns what you typed into a tag, and a second <b>Enter</b> opens the selected result.</li>"
                + "<li>A tag matches exactly, so <b>Button 5</b> finds Button 5 but not Button 15. With several tags, all must match. See <a href=\"topic:getting-started-search-boxes\">Filter lists with search boxes and tags</a>.</li>"
                + "<li><b>Listen</b> is the button at the left of the box. Press a stick control or a key, or send an OSC message, and Search looks for it.<ul>"
                + "<li>Search shows <b>Heard: …</b>, and <b>Esc</b> stops listening.</li>"
                + "<li>Search hears OSC only while <b>Listen for OSC messages</b> is on.</li>"
                + "</ul></li>"
                + "<li><b>The box</b> doesn't need the whole word. The letters you type, in order, are enough: <b>gr tog</b> finds \"Gear toggle\".</li>"
                + "<li>Exact matches and matches at the start of a word come first, and the matching letters are highlighted.</li>"
                + "<li>When you click into the empty box, your recent searches open in a drop-down under it.<ul>"
                + "<li>Use <b>Up</b> and <b>Down</b> to pick one, and <b>Enter</b> to search it again.</li>"
                + "<li><b>Clear recent searches</b>, at the end of the list, empties it.</li>"
                + "</ul></li>"
                + "<li>A prefix narrows your search to one place: <b>key:</b>, <b>vjoy:</b>, <b>xbox:</b>, <b>osc:</b>, <b>mouse:</b>, <b>mode:</b>, <b>profile:</b>, <b>device:</b> or <b>action:</b>.<ul>"
                + "<li>Put a name with spaces in quotes, for example <b>device:\"T.16000M\"</b>.</li>"
                + "<li>The <b>?</b> button lists the prefixes with an example each.</li>"
                + "</ul></li>"
                + "<li>Three buttons beside the box are off at first: <b>Aa</b> (Match case), <b>ab</b> (Whole word) and <b>.*</b> (Regular expression).<ul>"
                + "<li>While <b>Regular expression</b> is on, letters-in-order matching is off.</li>"
                + "</ul></li>"
                + "<li><b>Suggestion list while typing</b> is at the left under the search bar, with the count after it, and it's off at first. Turn it on to see suggestions under the box.</li>"
                + "<li><b>Look in</b>, in the sidebar, offers <b>All profiles</b>, <b>This profile only</b> or <b>Device Library</b>.</li>"
                + "<li><b>Show</b>, in the sidebar, offers <b>Keys</b>, <b>Actions</b>, <b>Names</b>, <b>vJoy</b>, <b>Xbox</b> or <b>OSC</b>, each with its number of results.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Before you type, Search shows a short welcome with example searches, and it goes as soon as you type or results show.</li>"
                + "<li>Search looks in the open profile too, with its unsaved changes, marked <b>(open)</b>. It also looks in the Device Library's configurations.</li>"
                + "<li>Search changes a binding only when you choose <b>Remove binding…</b> or <b>Change target…</b>. See <a href=\"topic:tools-search-fix\">Fix a binding from Search</a>.</li>"
                + "<li>To find problems, such as outputs that aren't there, use <b>Health</b>. See <a href=\"topic:tools-health\">Find problems with Health</a>.</li>"
                + "<li>It also opens from <b>Tools › Mapping › Search…</b> <a href=\"show:menu/Tools/Mapping/Search…\">Show me ›</a>.</li>"
                + "<li>Right-click a row, a vJoy Viewer chip, an Xbox Output View row or a mode in Manage Modes, and choose <b>Find uses…</b>.</li>"
                + "<li>Right-click a Home card and choose <b>Search this device</b>. Search opens with the text filled in.</li>"
                + "<li><b>Up</b> and <b>Down</b> move through the results. <b>Esc</b> clears the box and its tags, and a second <b>Esc</b> closes Search. The <b>×</b> at the right and a double-click in the box also clear everything.</li>"
                + "<li>Search remembers its size and position, your last search, <b>Look in</b>, the filters and the three buttons.</li>"
                + "<li>The <b>Find</b> bar on a page only filters that page. Search looks through all your profiles.</li>"
                + "<li>To read the results, see <a href=\"topic:tools-search-results\">Read Search results</a>.</li>"
                + "</ul>",
            related: ["tools-search-results", "tools-search-fix", "tools-health", "tools-history", "tools-viewers"]
        },
        {
            id: "tools-search-results",
            section: "Search",
            title: "Read Search results",
            body: "<p>Search groups its results by profile, then by device, so you can see where each input is used. Each line shows the input, the mode and the action.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Each group heading has a count, such as \"3 uses\". Click a heading to fold it. <b>Fold all</b> and <b>Unfold all</b> do every group.</li>"
                + "<li>Click the <b>Input</b>, <b>Mode</b> or <b>Action</b> column heading to sort by it.</li>"
                + "<li>The <b>Input</b> and <b>Mode</b> columns keep the same width, so every line lines up with the headings.</li>"
                + "<li>An action's text shows in full. In a narrow window it's cut in the middle, so the number at the end stays.</li>"
                + "<li>The <b>Details</b> pane on the right shows the selected result in full: its actions and the modes it comes through.<ul>"
                + "<li>With nothing selected, it says \"Pick a result to see it here.\"</li>"
                + "<li>Under <b>Notes</b>, you see any text you typed into the action.</li>"
                + "<li>Close the pane with its ×. Search remembers whether it's open.</li>"
                + "</ul></li>"
                + "<li>Right-click a result for <b>Open</b>, <b>Open in Device Mapping Editor</b>, <b>Copy as text</b> and <b>Search for this target</b>.<ul>"
                + "<li>The menu and the pane also have <b>Remove binding…</b> and <b>Change target…</b>. See <a href=\"topic:tools-search-fix\">Fix a binding from Search</a>.</li>"
                + "</ul></li>"
                + "<li><b>Inherited from &lt;mode&gt;</b> on a line means the binding is set in that mode and used here, because this mode inherits it.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Search lists an inherited binding in every mode that uses it.</li>"
                + "<li>If you pick a result in another profile and the open profile has unsaved changes, Search asks you to save first. Then that profile opens.</li>"
                + "<li>A Device Library result opens the Device Library on that configuration.</li>"
                + "<li>For a device with no input module, Search offers <b>Open Device Mapping Editor</b> instead, and Search stays open.</li>"
                + "<li>If nothing is found, Search tells you what it looked for and where, and offers \"Did you mean …?\" when it spots a likely typing mistake.<ul>"
                + "<li>One-click fixes follow, such as <b>Search all profiles</b> or <b>Clear filters</b>.</li>"
                + "</ul></li>"
                + "<li>Search reads your profiles in the background. Meanwhile the line under the box says <b>Indexing N of M profiles…</b>.<ul>"
                + "<li>The results found so far are shown.</li>"
                + "<li>If Search can't read a profile, it lists the profile with the reason and still searches the others.</li>"
                + "</ul></li>"
                + "<li>Changes you make show up in the results, saved or not. So do profiles you copy into the profiles folder while the program runs.</li>"
                + "<li>Search shows no problem marks. Health does: see <a href=\"topic:tools-health\">Find problems with Health</a>.</li>"
                + "</ul>",
            related: ["tools-search", "tools-search-fix", "tools-health"]
        },
        {
            id: "tools-search-fix",
            section: "Search",
            title: "Fix a binding from Search",
            body: "<p>Remove a binding, or send it to another vJoy output, right from a Search result. This works even when the device isn't plugged in.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Right-click the result in Search, or select it and use the pane on the right.</li>"
                + "<li>To delete it, choose <b>Remove binding…</b>. A box names the binding and asks you to choose <b>Remove</b> or <b>Cancel</b>.</li>"
                + "<li>To send it somewhere else, choose <b>Change target…</b>. Pick the vJoy device and input, then confirm.</li>"
                + "<li>Save the profile to keep the change.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>For a device that isn't plugged in, search its name or its output, then use the same two choices.</li>"
                + "<li><b>Change target…</b> is there for <b>Map to vJoy</b> actions only. Its lists show only outputs that can be sent.</li>"
                + "<li>You can undo your Search changes with <b>Undo</b> (<b>Ctrl+Z</b>) in the Search window, until you save or close the profile.</li>"
                + "<li>A fix marks the profile as changed, and Search and Health update at once.</li>"
                + "<li>While the profile runs, a box tells you the binding can't be changed. Choose <b>Stop</b> first.</li>"
                + "<li><b>Open</b> shows the page of a device that isn't plugged in too, if it's set up here. You can edit its bindings there (see <a href=\"topic:home-devices-edit-unplugged\">Edit a device that isn't connected</a>).</li>"
                + "<li>To fix many problems at once, use Health. See <a href=\"topic:tools-health\">Find problems with Health</a>.</li>"
                + "</ul>",
            related: ["tools-search", "tools-search-results", "tools-health", "home-devices-edit-unplugged"]
        },
        {
            id: "tools-health",
            section: "Health",
            title: "Find problems with Health",
            body: "<p><b>Health</b> helps you find bindings that have a problem, such as an output that isn't there. It tells you why, and lets you fix them, one at a time or many at once.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Health</b> on the toolbar, after Search <a href=\"show:toolbar/Health\">Show me ›</a>, or choose <b>Tools › Mapping › Health…</b> <a href=\"show:menu/Tools/Mapping/Health…\">Show me ›</a>. Health opens in a window of its own.</li>"
                + "<li>In the sidebar, select the checks you want to see.</li>"
                + "<li>Click a line. The <b>Why</b> panel on the right says what is wrong and what you can do.</li>"
                + "<li>Right-click the line and choose a fix, such as <b>Change target…</b> or <b>Remove binding…</b>. Both appear the first time you right-click.</li>"
                + "<li>Save the profile to keep the change.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<table><tr><th>Check</th><th>What it means</th></tr>"
                + "<tr><td><b>Binding output not found</b></td><td>The output isn't there: the device is missing or off, or doesn't have that button or axis.</td></tr>"
                + "<tr><td><b>Used twice</b></td><td>Two or more inputs send to the same output in the same mode of the same profile.</td></tr>"
                + "<tr><td><b>No bindings</b></td><td>Nothing is bound to the input in that mode.</td></tr>"
                + "<tr><td><b>Not plugged in</b></td><td>That device isn't connected now.</td></tr>"
                + "<tr><td><b>Not linked</b></td><td>A Run Command or Load Profile that came in a device file and waits for you to link it. It isn't a fault.</td></tr>"
                + "</table>"
                + "<ul>"
                + "<li>The toolbar button shows, in red, how many bindings in the open profile have an output that isn't found. If there are none, it's gray with no number.</li>"
                + "<li><b>Not linked</b> isn't in that number, because it isn't a fault. The line at the top counts it by itself, for example \"0 problems and 1 file not linked in 1 profile\".</li>"
                + "<li>For a not-linked line, <b>Why</b> shows the path and arguments as they came, with <b>Link…</b>. You don't have to link it. See <a href=\"topic:device-bindings-actions-run-command\">Run Command</a>.</li>"
                + "<li><b>Look in</b> is <b>This profile only</b> (the default) or <b>All profiles</b>. Each check shows its count.</li>"
                + "<li>Lines are grouped by profile, then device, with <b>Input</b>, <b>Mode</b> and <b>Action</b> columns, as in Search.</li>"
                + "<li>A ⚠ in the action marks the problem. Point at it to see the reason. A device that isn't connected shows <b>Not plugged in</b>.</li>"
                + "<li><b>Why</b> gives the reason and what you can do, with links such as <b>Tools › Drivers</b> <a href=\"open:tools.drivers\">Open ›</a>.</li>"
                + "<li>The right-click menu has <b>Open</b>, <b>Change target…</b>, <b>Remove binding…</b> and <b>Copy as text</b>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>To remove several bindings together, pick them with <b>Ctrl+click</b> or <b>Shift+click</b>, then right-click and choose <b>Remove binding…</b>. <b>Change target…</b> works on one line at a time.</li>"
                + "<li><b>Undo</b> (<b>Ctrl+Z</b>) takes the whole change back until you save or close the profile.</li>"
                + "<li>While the profile runs, a box tells you the binding can't be changed. Choose <b>Stop</b> first.</li>"
                + "<li>A fix updates Health and the toolbar count at once.</li>"
                + "<li>The Device Bindings page keeps its own red ⚠ and its Find checkbox <b>Binding output not found</b>.</li>"
                + "<li>You can also fix a single binding from Search. See <a href=\"topic:tools-search-fix\">Fix a binding from Search</a>.</li>"
                + "</ul>",
            related: ["tools-search-fix", "tools-search", "tools-drivers", "getting-started-nothing-reaches-vjoy"]
        },
        {
            id: "tools-screen-saver-mode",
            section: "Screen Saver Mode",
            title: "Let the screen rest with Screen Saver Mode",
            body: "<p>Some devices, such as some throttles, flight panels and microphones, report to Windows many times a second, even when nobody touches them. Windows then never starts its screen saver or turns the displays off, and that risks burn-in on an OLED monitor.</p>"
                + "<p><b>Screen Saver Mode</b> fixes this. It tracks your own idle time from your keyboard and mouse only, and acts on that.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Screen Saver Mode…</b> <a href=\"open:tools.screenSaverMode\">Open ›</a>.</li>"
                + "<li>Turn on <b>Screen Saver Mode</b>. It's off until you turn it on, and the program remembers your choice.</li>"
                + "<li>On the <b>Wake PC</b> tab, choose the keyboards and mice that count. See <a href=\"topic:tools-screen-saver-wake-pc\">Choose the keyboards and mice that wake the PC</a>.</li>"
                + "<li>On the <b>Settings</b> tab, turn off the timer you don't want.</li>"
                + "<li>Type a timer's wait, or leave it empty to use Windows' own time.</li>"
                + "<li>To try it, choose <b>Test now</b>, to the right of the <b>Screen Saver Mode</b> switch. It's grayed out until the mode is on.<ul>"
                + "<li>A 5-second countdown, shown as <b>Cancel test (N)</b>, comes first. Then the test switches off the devices set to <b>Automatic</b>, turns the displays off and keeps them off. The timers' waits and holds don't apply to a test.</li>"
                + "<li>During the countdown, <b>Cancel test (N)</b>, a key press, a mouse click or the mouse wheel stops the test. Moving the mouse doesn't.</li>"
                + "<li>Afterwards, your first key press or mouse movement turns the displays on again and switches the devices back on.</li>"
                + "</ul></li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Screen saver</b> starts the screen saver you chose in Windows when your idle time reaches its wait.</li>"
                + "<li><b>Power off displays</b> turns every display off when your idle time reaches its wait, and keeps them off.</li>"
                + "<li>Both timers are on at first. Each acts once when your idle time reaches its wait.</li>"
                + "<li>An empty wait uses Windows' time: the screen saver wait, or the power plan's time to turn off the display.<ul>"
                + "<li>The program reads Windows' times again each time the countdown starts, so it picks up any change you make in Windows.</li>"
                + "<li>For example, set the screen saver after 5 minutes and the displays off after 15.</li>"
                + "</ul></li>"
                + "<li><b>Hold off during full-screen programs</b> (on at first) means nothing happens while a full-screen game or a presentation is in front.</li>"
                + "<li><b>Hold off while a game controller is in use</b> (on at first) means nothing happens while you use a joystick, throttle or gamepad. This holds even in a window.<ul>"
                + "<li>Using a controller means a button press, a hat pushed off center, or an axis moving at least <b>Movement needed</b> within 1 second. <b>Movement needed</b> is a share of the axis range, 5% at first.</li>"
                + "<li>Only movement counts, never where an axis rests. A throttle left halfway, or a stick that drifts a little, doesn't hold anything.</li>"
                + "<li>The hold lasts <b>Hold for</b> minutes after the last press or movement, 5 at first.</li>"
                + "<li>The devices on the <b>Devices</b> tab never count, and neither do this program's own vJoy and Xbox outputs. A device of the same make and model as one on the <b>Devices</b> tab is left out too.</li>"
                + "<li>The two values are grayed out while the switch is off.</li>"
                + "<li>The <b>Hold</b> row then says <b>On hold: a game controller is in use</b>, with the device's name.</li>"
                + "</ul></li>"
                + "<li>The status line shows your idle time beside Windows' idle time. See <a href=\"topic:tools-screen-saver-awake\">Find what keeps the PC awake</a>.</li>"
                + "<li>A long status line wraps in a small window instead of running past its edge.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The program counts these as you: the keyboards and mice selected on <b>Wake PC</b>, and keys and mouse movements other programs send.</li>"
                + "<li>These never count as you: joysticks, gamepads, microphones, and the keys this program's own bindings send. A game controller can hold the timers (see above), but it never wakes the displays or starts your idle time again.</li>"
                + "<li>Any key or mouse movement that counts ends the screen saver or wakes the displays, and starts your idle time again.</li>"
                + "<li>If the power-off wait isn't longer than the screen saver's, the window warns you that the screen saver won't show.</li>"
                + "<li>Nothing happens while a program asks Windows to keep the display on, as a playing video does, and the status line tells you so.</li>"
                + "<li>Nothing happens while the PC is locked, because Windows looks after a locked PC itself.</li>"
                + "<li>When a hold ends, the countdown starts again from that moment.</li>"
                + "<li>If no screen saver is chosen in Windows, the <b>Screen saver</b> timer does nothing, but <b>Power off displays</b> still works.</li>"
                + "<li>A timer whose Windows time is never, with no time typed, does nothing either.</li>"
                + "<li><b>Screen Saver Mode</b> works only while Gremlin-Platforms is open, with or without a running profile, and it also works from the tray.</li>"
                + "<li>The tray icon's menu has <b>Screen Saver Mode</b> (the same switch) and <b>Turn displays off now</b>.<ul>"
                + "<li>After <b>Turn displays off now</b>, the program ignores mouse movement until the displays are off, and for 2 seconds after.</li>"
                + "<li>A key press, a mouse click or the mouse wheel still stops it, or wakes the displays.</li>"
                + "</ul></li>"
                + "<li>If the program can't listen to the keyboard and mouse, the window tells you and does nothing.</li>"
                + "<li>Changes to these settings aren't kept in History. They go to the trace's <b>State</b> block (see <a href=\"topic:tools-trace\">Follow your controls with Trace</a>).</li>"
                + "</ul>",
            related: ["tools-screen-saver-wake-pc", "tools-screen-saver-keep-off", "tools-screen-saver-awake", "tools-q-screen-stays-on", "tools-trace"]
        },
        {
            id: "tools-screen-saver-wake-pc",
            section: "Screen Saver Mode",
            title: "Choose the keyboards and mice that wake the PC",
            body: "<p>Some devices, like a controller with a mouse part, appear in Windows as a keyboard or mouse you never use. Their constant reports would keep your idle time at 0. On the <b>Wake PC</b> tab, select only the devices you really use.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In <b>Tools › Screen Saver Mode…</b> <a href=\"open:tools.screenSaverMode\">Open ›</a>, open the <b>Wake PC</b> tab.</li>"
                + "<li>Press a key on your keyboard, and its row selects itself.</li>"
                + "<li>Click a button on your mouse, and its row selects itself.</li>"
                + "<li>Select or clear any other row yourself.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Under the heading <b>Allow this device to wake the PC</b>, you see one row per device, such as \"Steam Controller · mouse, keyboard\".</li>"
                + "<li>Each row says how it got its selection: <b>selected when you pressed a key</b>, <b>selected when you clicked</b>, <b>selected by you</b> or <b>you cleared it</b>.</li>"
                + "<li><b>in use now</b>: the row lights up for about 2 seconds after its device sends a key, a click or mouse movement.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Every device starts cleared, including one you plug in later.</li>"
                + "<li>Moving the mouse or turning the wheel selects nothing. The program notices devices only while the tab is open.</li>"
                + "<li>If a device lights up when you aren't touching anything, such as a drifting game controller, leave it cleared.</li>"
                + "<li>A row lighting up never changes its selection.</li>"
                + "<li>The program keeps your selections, even after a restart. If you unplug a selected device, it keeps its selection for when it comes back.</li>"
                + "<li>Input that other programs send, such as remote desktop, always counts. It comes with no device, so there's nothing to select.</li>"
                + "<li>If nothing is selected, neither timer runs. The status line on <b>Settings</b> asks you to select at least one keyboard or mouse.</li>"
                + "<li><b>Wake PC</b> doesn't change the Devices list. The devices set to <b>Automatic</b> there are still switched off while the displays are off.</li>"
                + "</ul>",
            related: ["tools-screen-saver-mode", "tools-screen-saver-keep-off"]
        },
        {
            id: "tools-screen-saver-keep-off",
            section: "Screen Saver Mode",
            title: "Keep the displays off",
            body: "<p>Devices that never go quiet also make Windows switch the displays back on a moment after they go off. <b>Screen Saver Mode</b> keeps the displays off in two ways. It turns them off again, and it can switch those devices off while the displays are off.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In <b>Tools › Screen Saver Mode…</b> <a href=\"open:tools.screenSaverMode\">Open ›</a>, open the <b>Devices</b> tab and choose <b>Refresh Devices</b>.</li>"
                + "<li>New devices start as <b>Automatic</b>, which means the program switches them off while the displays are off. To leave a device alone, set it to <b>Manual</b>.</li>"
                + "<li>If Windows asks you to allow <b>Gremlin Device Helper</b>, choose <b>Yes</b>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>After <b>Power off displays</b> acts, each time Windows turns the displays back on by itself, the program turns them off again.<ul>"
                + "<li>It does this at most once a second until you press a key or move the mouse. The status line tells you how many times it happened.</li>"
                + "</ul></li>"
                + "<li>When <b>Power off displays</b> acts, it first switches off each device set to <b>Automatic</b>.<ul>"
                + "<li>It waits until they're done and then turns the displays off, so the switching doesn't wake them.</li>"
                + "<li>Your first key or mouse movement switches the devices back on.</li>"
                + "</ul></li>"
                + "<li>The <b>Devices</b> tab, headed <b>Devices that never go quiet</b>, has one row per device, with its reports a second, <b>Automatic</b> or <b>Manual</b>, and <b>Remove</b>.<ul>"
                + "<li>A device not found this time keeps its row and choice. It shows no rate, and reads, for example, \"Not found · last seen today 16:27\".</li>"
                + "<li>Below the list you see when you last chose <b>Refresh Devices</b>, such as \"Checked 16:27 · 4 found, 1 not found\".</li>"
                + "</ul></li>"
                + "<li><b>Wait for devices to switch off</b>, under the timers, sets the longest the program waits for the devices, 1 to 60 seconds (10 at first).</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>If you never choose <b>Refresh Devices</b>, the program switches nothing off. Turning the displays off again still works.</li>"
                + "<li><b>Refresh Devices</b> adds new devices and updates the others, but never removes one. The program keeps the list, even after a restart.</li>"
                + "<li><b>Remove</b> takes a device off the list at once. If the device is found again, it comes back as a new one.</li>"
                + "<li>A single device keeps its row in any USB port. Two identical devices found by the same <b>Refresh Devices</b> each get a row of their own, starting with the choice they shared. While both rows are on the list, a twin moved to another USB port is left alone until the next <b>Refresh Devices</b>.</li>"
                + "<li>The program never switches off virtual devices (vJoy and its own Xbox pads), and their choice is locked.</li>"
                + "<li>Switching a device off needs administrator rights, so <b>Gremlin Device Helper</b>, a small separate program, does it.<ul>"
                + "<li>Windows asks you to allow it once each time the program starts, and it closes with the program.</li>"
                + "<li>It only takes requests from this program, and only for the devices in the list.</li>"
                + "</ul></li>"
                + "<li>If you refuse, or the helper can't run, the <b>Devices</b> tab tells you devices can't be disabled. Choose <b>Try again</b> to be asked again.</li>"
                + "<li>Before each step, the program writes the device to a small record file, then checks with Windows and writes the result.</li>"
                + "<li>The program switches back on only the devices it switched off, and never touches a device you switched off yourself.</li>"
                + "<li>If Windows needs a restart to switch a device off, the program switches it back on at once.</li>"
                + "<li>If the program closes or the PC restarts while devices are off, the program switches them on at its next start.</li>"
                + "<li>If you unplug a device while it's switched off, it's switched on when you plug it in again.</li>"
                + "<li>OLED monitors still run their panel maintenance while they're off.</li>"
                + "</ul>",
            related: ["tools-screen-saver-mode", "tools-screen-saver-awake", "tools-screen-saver-wake-pc"]
        },
        {
            id: "tools-screen-saver-awake",
            section: "Screen Saver Mode",
            title: "Find what keeps the PC awake",
            body: "<p>Under <b>What keeps the PC awake</b>, Screen Saver Mode lists the devices, programs and system parts that keep Windows awake. This shows why your screen never turns off. The status table shows what Screen Saver Mode is doing.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Tools › Screen Saver Mode…</b> <a href=\"open:tools.screenSaverMode\">Open ›</a>.</li>"
                + "<li>On <b>Settings</b>, choose <b>Refresh Programs</b> or <b>Refresh System</b>. For devices, choose <b>Open Devices</b>, then <b>Refresh Devices</b>.</li>"
                + "<li>To test the whole sequence, choose <b>Test now</b>. See <a href=\"topic:tools-screen-saver-mode\">Let the screen rest with Screen Saver Mode</a>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Devices</b> shows the counts, such as \"4 automatic · 1 manual · 1 not found\", or \"No devices yet\". <b>Open Devices</b> opens the <b>Devices</b> tab.<ul>"
                + "<li><b>Refresh Devices</b>, on that tab, reads every device for about 4 seconds and adds the ones that never go quiet. See <a href=\"topic:tools-screen-saver-keep-off\">Keep the displays off</a>.</li>"
                + "</ul></li>"
                + "<li><b>Programs</b>: <b>Refresh Programs</b> lists the programs, drivers and services that ask Windows to keep the display on.<ul>"
                + "<li>They hold Screen Saver Mode off until they stop.</li>"
                + "<li>One that also keeps the PC from sleeping says <b>also keeps the PC awake</b>.</li>"
                + "</ul></li>"
                + "<li><b>System</b>: <b>Refresh System</b> lists what keeps the PC from sleeping without keeping the display on.</li>"
                + "<li><b>Ignore</b>, on each Programs and System row: when it's on, Windows ignores that row's requests, and when it's off, Windows listens again.</li>"
                + "<li><b>Test now</b> runs the real sequence after a 5-second countdown, shown as <b>Cancel test (N)</b>.</li>"
                + "</ul>"
                + "<table><tr><th>Status row</th><th>What it shows</th></tr>"
                + "<tr><td><b>Listener</b></td><td>Whether the program is listening to the keyboard and mouse.</td></tr>"
                + "<tr><td><b>Your idle time</b></td><td>The program's idle time, and <b>last reset by</b>: what last started it again.</td></tr>"
                + "<tr><td><b>Windows' idle time</b></td><td>Windows' own idle time. It stays near 0 while a device keeps Windows awake.</td></tr>"
                + "<tr><td><b>Screen saver</b></td><td>The screen saver timer.</td></tr>"
                + "<tr><td><b>Power off displays</b></td><td>The power-off timer. It reads \"switching devices off…\" while devices switch off.</td></tr>"
                + "<tr><td><b>Wake-ups</b></td><td>\"none this time\", or how often Windows turned the displays back on. From 3 times, a hint to look at Devices.</td></tr>"
                + "<tr><td><b>Hold</b></td><td>Why nothing happens now, such as a full-screen program in front.</td></tr>"
                + "<tr><td><b>Last time away</b></td><td>A summary of the last time the displays were off, such as \"Displays off 12 min 46 s · 1 wake-up\".</td></tr>"
                + "<tr><td><b>Devices back on</b></td><td>\"all back on\", or the device still switched off, with <b>Try again</b>.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Refresh Devices</b> only reads the devices. None of them counts as you.</li>"
                + "<li>Windows gives the Programs and System lists only to administrators, so each time you choose their buttons, Windows asks for administrator rights.<ul>"
                + "<li>If you refuse, the section tells you and nothing else happens.</li>"
                + "</ul></li>"
                + "<li>Each <b>Ignore</b> change asks for administrator rights. It's a Windows setting, so it stays even when the program is closed.</li>"
                + "<li>A program is listed by its file name, such as RustDesk.exe.</li>"
                + "<li>A driver or service is listed by its full Windows name, marked (driver) or (service).<ul>"
                + "<li>For example, \"USB Audio 2.0 (USB\\VID_0DB0&amp;PID_CD0E…)\" for a sound device.</li>"
                + "<li>A line under it often says why, such as \"An audio stream is currently in use.\"</li>"
                + "</ul></li>"
                + "<li>During the test countdown, a key, a click or the mouse wheel cancels the test. Moving the mouse doesn't.</li>"
                + "<li><b>last reset by</b> names a device, with (keyboard) or (mouse), or input sent by a program. A jittery mouse shows up here.</li>"
                + "<li>If you're reporting a problem, select <b>Screen Saver Mode</b> on the <b>Trace</b> tab of <b>Debug › Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a> and turn <b>Tracing</b> on.<ul>"
                + "<li>Let it happen again, then send trace.log, or use <b>Save Diagnostics…</b>.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["tools-screen-saver-mode", "tools-screen-saver-keep-off", "tools-trace-rows", "tools-q-screen-stays-on"]
        },

        {
            id: "tools-live-log",
            section: "Live Log Reader",
            title: "Read the logs in the Live Log Reader",
            body: "<p>The Live Log Reader shows the program's logs, so you can see what it did and what went wrong. It has four tabs: <b>Config</b>, <b>Debug</b>, <b>Input Monitor</b> and <b>Trace</b>.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Debug › Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a>.</li>"
                + "<li>Choose a tab, and on <b>Debug</b> choose a log under <b>Log</b>.</li>"
                + "<li>Use <b>Show</b> and <b>Find</b> to narrow the lines.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Config</b> shows which profiles, modules and settings files were read and saved, and when. Use it to check how a file loads.<ul>"
                + "<li>It starts empty at every start. <b>Copy All</b> copies it, and <b>Clear Log</b> empties it after asking you.</li>"
                + "</ul></li>"
                + "<li><b>Debug</b> shows the diagnostic logs in the Logs folder.<ul>"
                + "<li><b>System</b> (system.log): errors, warnings and blocked outputs.</li>"
                + "<li><b>Scripts</b> (user.log) and <b>Events</b> (event.log).</li>"
                + "<li><b>Qt</b> (qt.log): messages from the program's window toolkit, each with the time.</li>"
                + "<li><b>All logs</b>: every file together in time order, each line tagged with its log.</li>"
                + "</ul></li>"
                + "<li><b>Show</b> sets the lowest level shown. <b>Find</b> shows only lines with that text, and a line tells you \"N found\" or \"Nothing matches\".</li>"
                + "<li><b>Load Whole File</b>: a large file shows only its last 512 KB at first, and this button reads all of it.</li>"
                + "<li><b>Clear Log</b> empties the shown file in place after asking you. It deletes nothing, and the program keeps writing to the file. Only the red <b>Clear Log</b> in the question clears it.</li>"
                + "<li><b>Log Files…</b> opens the Log Files window, which lists every log with its size and can clear them. See <a href=\"topic:options-profile-log-files\">Clear log files</a>.</li>"
                + "<li><b>Diagnostic logs</b> <a href=\"show:option/Diagnostic logs\">Show me ›</a>, at the bottom of the tab, sets what gets written. It's the same setting as in Options.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Warnings and errors are in color.</li>"
                + "<li><b>Show</b> only filters what is already in the file. If the program isn't writing a level, there are no lines to show.</li>"
                + "<li>You can't undo clearing a log.</li>"
                + "<li>With <b>Log When Not Responding</b> <a href=\"show:option/Log When Not Responding\">Show me ›</a> on, system.log records when the program stops responding for 5 seconds.<ul>"
                + "<li>It says where the program was stuck, and when it responds again.</li>"
                + "<li>It also watches the input thread, which handles your controls, and writes \"Input thread not responding\" when that thread stops.</li>"
                + "<li>The program checks the two separately, because your controls can keep working while the window is frozen.</li>"
                + "</ul></li>"
                + "<li>Every program log, qt.log included, rotates at the size set in <b>Options › Logs</b> and keeps that number of older copies. See <a href=\"topic:options-profile-diagnostics\">Log settings</a>.</li>"
                + "</ul>",
            related: ["tools-live", "tools-input-monitor", "tools-trace", "tools-red-debug-mode", "getting-started-save-diagnostics"]
        },
        {
            id: "tools-live",
            section: "Live Log Reader",
            title: "Watch every log line with Live",
            body: "<p><b>Live</b>, the red button on the <b>Debug</b> tab, shows every line the program logs as it happens, at full detail. The files keep the <b>Diagnostic logs</b> level.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>In <b>Debug › Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a>, open the <b>Debug</b> tab.</li>"
                + "<li>Select <b>Start empty</b> if you want the view cleared when Live starts.</li>"
                + "<li>Choose <b>Live</b>. A <i>Live started</i> line is added, and new lines are tagged [System], [Scripts] or [Events].</li>"
                + "<li>To see them together, choose <b>All logs</b> under <b>Log</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Show</b> and <b>Find</b> work as always, even while Live runs.</li>"
                + "<li><b>Clear View</b> empties the view, never a file. <b>Save Feed…</b> saves the view to a text file.</li>"
                + "<li>If you stop Live, the lines stay on screen. <b>Show Log File</b> goes back to the file.</li>"
                + "<li>Live stops when the Live Log Reader closes.</li>"
                + "</ul>",
            related: ["tools-live-log", "tools-red-debug-mode"]
        },
        {
            id: "tools-input-monitor",
            section: "Live Log Reader",
            title: "Watch inputs with the Input Monitor",
            body: "<p>The <b>Input Monitor</b> tab shows each input as it happens, so you can check that the program sees your controls. You see the device and input, its value, the mode and the actions it ran.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Run the profile.</li>"
                + "<li>In <b>Debug › Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a>, open the <b>Input Monitor</b> tab.</li>"
                + "<li>Choose <b>Monitor</b> and use your devices.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li><b>Map to vJoy</b> and <b>Map to Xbox</b> actions say where they send the input.</li>"
                + "<li>An input with no actions shows <i>no bindings</i>. Clear <b>Inputs with no bindings</b> to hide those.</li>"
                + "<li>An axis shows about 10 values a second, and the program writes nothing to a file.</li>"
                + "<li>The Input Monitor stops when the Live Log Reader closes.</li>"
                + "</ul>",
            related: ["tools-live-log", "tools-viewers"]
        },
        {
            id: "tools-trace",
            section: "Live Log Reader",
            title: "Follow your controls with Trace",
            body: "<p>The <b>Trace</b> tab follows the controls you select, step by step, from the stick to vJoy. Use it when a control stops working or acts oddly in a game, because the trace shows where the input stopped.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Open <b>Debug › Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a> and choose the <b>Trace</b> tab.</li>"
                + "<li>Select the sticks to follow. Selecting a stick selects all its controls, and you can expand it to select only some.</li>"
                + "<li>Select any extra rows you need. See <a href=\"topic:tools-trace-rows\">The extra Trace rows</a>.</li>"
                + "<li>Turn <b>Tracing</b> on before you start the game. You'll find the switch in the tab, and in <b>Debug › Tracing</b> <a href=\"show:menu/Debug/Tracing\">Show me ›</a>.</li>"
                + "<li>Play as usual. If a control misbehaves, look at the trace lines around that moment.</li>"
                + "<li>When everything works again, turn <b>Tracing</b> off.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Each control shows where it goes in the open profile, such as \"→ vJoy 3 X\".</li>"
                + "<li>The trace lines. See <a href=\"topic:tools-trace-lines\">Read the trace lines</a>.</li>"
                + "<li><b>Find</b>, <b>Show</b> (<b>All</b> or <b>Warnings</b>) and <b>Points</b> narrow the view. <b>Points</b> shows a count, such as \"Points: 18 of 19\", and \"Points: All\" when nothing is hidden. Hold the pointer over it to read which points are hidden.</li>"
                + "<li>The list of sticks on the left is wide enough to show every name. Drag its right edge to change its width, which the program remembers.</li>"
                + "<li>Choose the fold control to fold the list away to a small tab at the left edge of the trace view. The trace then uses the full width. Click the tab to open the list again.</li>"
                + "<li>Below the sticks that are plugged in, the list shows sticks that aren't plugged in but still have trace settings. They are grayed and marked <b>not plugged in</b>, and a tool tip gives the last time the program saw each one.</li>"
                + "<li>Clear their checkboxes to remove them. A stick leaves the list when every setting for it is cleared.</li>"
                + "<li>The notes of a heading, such as \"(calls, changes, sticks not hidden)\", are in its tool tip, so the names stay short.</li>"
                + "<li>The list of trace lines has its own scroll bar, in a lane of its own beside the lines.</li>"
                + "<li>The <b>State</b> block shows as one folded line, \"State (N lines) ▸\". Click it to read the lines. trace.log keeps every line.</li>"
                + "<li>The bar at the bottom counts the sticks, \"N plugged in · M not plugged in\", then the controls selected, the lines and \"trace.log X MB of N MB\".</li>"
                + "<li><b>Clear View</b> empties the view but never the file. The tab keeps the last 5000 lines.</li>"
                + "<li><b>Options ▾</b>, at the right end of the tab bar, holds the trace options:<ul>"
                + "<li><b>Axis lines</b> sets how many lines an axis writes a second, from 0.1 to 50 (10 at first). Type a value, then press <b>Enter</b>.</li>"
                + "<li>The sizes of trace.log and its older copy, and the line \"Log file settings: see Options › Logs\". The size trace.log may grow to is <b>Trace file (trace.log) up to (MB)</b> on that page.</li>"
                + "<li><b>Clear Log</b> empties trace.log in place after asking you, and clears the view. It leaves the older copy, trace.log.1, alone. It is grayed out while trace.log is empty.</li>"
                + "</ul></li>"
                + "<li><b>Log Files…</b> opens the Log Files window. See <a href=\"topic:options-profile-log-files\">Clear log files</a>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>You can close the Live Log Reader, and tracing keeps running. The red frame shows that it's on.</li>"
                + "<li>Keys on the keyboard aren't traced.</li>"
                + "<li>When you let go of an axis, it always writes its last value. If the file fills too fast, lower <b>Axis lines</b>.</li>"
                + "<li>Tracing is off when the program starts, unless you select <b>Keep tracing on after a restart</b>. The program keeps your selections.</li>"
                + "<li>The lines go to trace.log in the Logs folder. trace.log has its own size. Set it with <b>Trace file (trace.log) up to (MB)</b> on <b>Options › Logs</b> <a href=\"show:option/Trace file (trace.log) up to (MB)\">Show me ›</a>. When it is full, the program keeps one older copy, trace.log.1.</li>"
                + "<li>The trace writes a <b>State</b> block when tracing turns on and when part of the program's state changes.<ul>"
                + "<li>It holds the profile, the selections and the Screen Saver Mode settings. Save Diagnostics writes the same block.</li>"
                + "</ul></li>"
                + "<li>When tracing turns on, and at midnight, the trace writes a date line, such as \"--- 2026-11-23 ---\".</li>"
                + "<li><b>Save Diagnostics…</b> includes trace.log.</li>"
                + "<li>With tracing off, the program writes nothing and it costs you nothing.</li>"
                + "</ul>",
            related: ["tools-trace-lines", "tools-trace-rows", "tools-trace-osc", "tools-input-monitor", "tools-hidhide", "tools-red-debug-mode", "getting-started-save-diagnostics", "osc-troubleshooting"]
        },
        {
            id: "tools-trace-lines",
            section: "Live Log Reader",
            title: "Read the trace lines",
            body: "<p>Each trace line has the time, the control, the <b>point</b> it was written at, and what happened there. Read the points one by one to see where an input stopped.</p>"
                + "<h4>What you see</h4>"
                + "<table><tr><th>Point</th><th>What it says</th></tr>"
                + "<tr><td><b>RAW</b></td><td>The value as the program gets it from the stick's driver. If there's no RAW line, the program never got the move.</td></tr>"
                + "<tr><td><b>WIRING</b></td><td>Whether the program uses the control, the mode, and the actions that ran, or \"no actions\".</td></tr>"
                + "<tr><td><b>OUTPUT</b></td><td>What was sent to vJoy, the Xbox 360 pad or the mouse, and whether it was written.</td></tr>"
                + "<tr><td><b>BLOCKED</b></td><td>Not sent, because the vJoy output module doesn't use that output, the vJoy device doesn't have it, or an Xbox 360 write was refused.</td></tr>"
                + "<tr><td><b>EVENT</b></td><td>Tracing on or off, Run and Stop, a device plugged in, unplugged or <b>changed layout</b>, and a mode change.</td></tr>"
                + "<tr><td><b>HIDHIDE</b></td><td>What the program asked HidHide and the answer, and changes made outside the program.</td></tr>"
                + "<tr><td><b>OUT OF STEP</b></td><td>The out-of-step check found a stick or a vJoy output that doesn't match.</td></tr>"
                + "<tr><td><b>MEMORY</b></td><td>How much memory the program uses, at each window, page and tray change. See <a href=\"topic:tools-trace-rows\">The extra Trace rows</a>.</td></tr>"
                + "<tr><td><b>OSC</b>, <b>WINDOW</b>, <b>TIMING</b></td><td>Lines from the extra rows. See <a href=\"topic:tools-trace-rows\">The extra Trace rows</a>.</td></tr>"
                + "<tr><td><b>API</b></td><td>One control call: who called, the call, how long it took and the result.</td></tr>"
                + "<tr><td><b>FRAMES</b></td><td>How many frames a window drew in a second, and the pages it built and tore down.</td></tr>"
                + "<tr><td><b>PATH</b></td><td>Why a binding ran or didn't, step by step.</td></tr>"
                + "<tr><td><b>USER</b></td><td>A button, menu item, checkbox, tab or shortcut you used.</td></tr>"
                + "<tr><td><b>SYSTEM</b></td><td>Sleep and wake, displays, lock and unlock, Remote Desktop, screens and clock jumps.</td></tr>"
                + "<tr><td><b>PLUGIN</b></td><td>An event or call of a plugin, and its errors.</td></tr>"
                + "<tr><td><b>FILE</b></td><td>The program saving one of its data files.</td></tr>"
                + "</table>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>With <b>Keep vJoy devices awake</b> on, each send to an idle vJoy device writes an OUTPUT line, such as \"vJoy 1 keep-alive reset (idle 60 s)\".</li>"
                + "<li>Map to Mouse writes one line per change, never one per pointer step, such as \"Mouse motion stopped\".</li>"
                + "<li>A device that changed layout shows its axes and buttons before and after.</li>"
                + "</ul>",
            related: ["tools-trace", "tools-trace-rows"]
        },
        {
            id: "tools-trace-rows",
            section: "Live Log Reader",
            title: "The extra Trace rows",
            body: "<p>Besides your sticks, the Trace tab has extra rows to select. Each one follows another part of the program.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Out-of-step check</b>, on a stick, checks every second that the program gets that stick's moves.<ul>"
                + "<li>It reads the stick directly and compares with the last value the program got.</li>"
                + "<li>It also reads each vJoy axis back and compares with what the program last wrote.</li>"
                + "<li>A difference that lasts over a second is a warning, shown in yellow at the top. <b>Go to line</b> jumps to it.</li>"
                + "</ul></li>"
                + "<li><b>HidHide</b> writes every HidHide request with its result, and checks HidHide every 5 seconds for outside changes.<ul>"
                + "<li>An outside change is, for example, <b>HidHide Enabled</b> turned off or a game taken off the list.</li>"
                + "<li>The trace checks that each selected stick is hidden. If it isn't, the trace says the game can see it.</li>"
                + "</ul></li>"
                + "<li><b>OSC</b> follows OSC messages. See <a href=\"topic:tools-trace-osc\">Trace OSC messages</a>.</li>"
                + "<li><b>Screen Saver Mode</b> follows the listener, the countdown, each hold and action, and each Refresh with Windows' answer.</li>"
                + "<li><b>Window</b> follows the main window and its pages. Use it when the window goes blank, jumps screens or isn't where you left it.</li>"
                + "<li><b>Timing</b> shows how long each stick event waits, how long its actions take, and how long until vJoy is written.</li>"
                + "<li><b>Response Times</b> shows how long windows, maps and files take to open. It has nine parts to select.<ul>"
                + "<li>Four time opening: <b>Device maps</b>, <b>Windows and pages</b>, <b>Profiles and files</b> and <b>Devices</b>.</li>"
                + "<li>Three time the lists: <b>Device answers per build</b>, <b>Lists and cards</b> and <b>Live Log (read and draw)</b>.</li>"
                + "<li>Two look at one window open and at the start: <b>Calls per window open</b> and <b>Startup</b>.</li>"
                + "<li><b>Device answers per build</b> times what each window build asks the devices. It starts cleared.</li>"
                + "<li><b>Lists and cards</b> times building the Home cards, pickers and lists. It starts cleared.</li>"
                + "<li><b>Live Log (read and draw)</b> times loading, refreshing and drawing the Live Log's lines. It starts cleared.</li>"
                + "<li><b>Calls per window open</b> writes one RESPONSE line each time a window or page opens. It gives the time from the command to the first frame, split into the open steps. It starts cleared.</li>"
                + "<li><b>Startup</b> splits the program's start into its parts, such as the settings read and the devices found. It also times the main window's first frame, the profile load and the profile start, and it starts cleared. To catch the start, also select <b>Keep tracing on after a restart</b> and restart; the time before the logs open is one figure.</li>"
                + "<li>These two parts time only their own steps. They don't switch on freeze detection.</li>"
                + "<li>Any step that takes 100 ms or more writes one RESPONSE line, with its parts under it. Use it when opening a device's map seems slow, because the line names the slow part.</li>"
                + "<li>The trace also writes a freeze of half a second or more, with how long it lasted and the last step before it. Sleep and wake write nothing.</li>"
                + "<li>This row covers every window and page that opens, loading and saving a profile, starting and stopping the profile, device changes and the program's start. While the window doesn't respond, the trace also notes where it's stuck.</li>"
                + "<li>The program measures and keeps nothing unless <b>Tracing</b> is on and at least one of the nine parts is selected.</li>"
                + "<li>If the program feels slow or freezes, select this row, turn <b>Tracing</b> on and repeat the slow thing once. Then choose <b>Help › Save Diagnostics…</b> and send the zip.</li>"
                + "<li>If the program is slow to start, also select <b>Keep tracing on after a restart</b>, then restart it.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A stick you aren't touching is normal for the out-of-step check, so it gets one quiet note, not a warning.</li>"
                + "<li>When the profile stops, vJoy is put back at rest, so stopping never shows as out of step.</li>"
                + "<li>While HidHide's own window is open, the program can't read HidHide. The trace says so once.</li>"
                + "<li>The program also writes Screen Saver Mode errors to the normal log, even with tracing off.</li>"
                + "<li>When Windows turns the displays back on while they are kept off, the line names what woke them.<ul>"
                + "<li>It gives the last input Windows saw right before, its device and kind, and whether it counted.</li>"
                + "<li>It also gives the time since the program last wrote to vJoy or an Xbox pad.</li>"
                + "<li>The program listens to game controllers only while the displays are kept off, and only to name them. They never count as input.</li>"
                + "</ul></li>"
                + "<li>The <b>Window</b> row writes a line when:<ul>"
                + "<li>the window is shown, hidden, minimized, maximized, restored or full screen;</li>"
                + "<li>it's moved or resized, in one line after it settles;</li>"
                + "<li>screens are added, removed or changed;</li>"
                + "<li>the window is hidden to the tray and shown again;</li>"
                + "<li>pages are loaded and unloaded, and any that fail;</li>"
                + "<li>the displays go off, on or dimmed, and the PC goes to sleep and wakes;</li>"
                + "<li>a stall starts and ends.</li>"
                + "</ul></li>"
                + "<li>Even with tracing off, the program keeps the last 200 window steps in memory. These are the <b>recent events</b>.<ul>"
                + "<li>The program writes them out when you choose <b>Debug › Save Window State</b>, after a \"Not responding\" report and after a \"Window:\" warning.</li>"
                + "</ul></li>"
                + "<li><b>Debug › Save Window State</b> <a href=\"show:menu/Debug/Save Window State\">Show me ›</a> writes the window's state to the system log and changes nothing.<ul>"
                + "<li>It covers where the window is, which pages are loaded, the last display and sleep reports, and the recent events.</li>"
                + "<li>The same text goes into the Save Diagnostics zip.</li>"
                + "</ul></li>"
                + "<li><b>Timing</b> writes one TIMING line every 10 seconds, with typical and worst times and how busy the program was.</li>"
                + "<li>A stick event that waits over 50 ms writes one warning, with how long it waited and how many events were held.</li>"
                + "<li><b>Memory</b> follows how much memory the program uses. It has four parts to select, and they start cleared.<ul>"
                + "<li><b>Process</b> writes a MEMORY line at each window opened or closed, page loaded or unloaded, tray move and memory release.<ul>"
                + "<li>Each line gives private memory, memory in RAM, graphics memory for each card, threads, handles, the graphics drivers loaded and processor use. Each shows its change since the line before.</li>"
                + "<li>It writes another line 30 seconds after each of those moves, unless another one comes first.</li>"
                + "<li>Between them, it checks every 10 seconds. It writes a line only when private memory or RAM moved by 1 MB or more, or a count changed. Every minute it writes a full line.</li>"
                + "</ul></li>"
                + "<li><b>Windows</b> adds one line for each open window to every window event. A line says whether the window has its own graphics device or shares one, and gives its screen, graphics card and drawn size. It also gives an estimate of its screen buffers, its item count and its ten most common object types.<ul>"
                + "<li>Each picture gets a line with its file, decoded size and shown size. A picture decoded to more than twice the area it's shown at is marked <b>decoded bigger than shown</b>.</li>"
                + "<li>Pieces that belong to a device carry its name, so you can group the lines by device.</li>"
                + "<li>The Device Mapping Editor also writes the size of each copy of its device-map data.</li>"
                + "</ul></li>"
                + "<li><b>Breakdown</b> splits the program's memory by kind (private, mapped and program files), and lists the largest loaded files and the Windows heaps. You ask for it with <code>gremlin-ctl call perf.memory</code> and <code>breakdown</code> set to <code>true</code>. It's never timed.</li>"
                + "<li><b>QML objects</b> counts the QML objects the program makes and ends, by type and by the file that made them. Each time a window closes, it writes the types that have more alive than at the mark. Use it when memory stays up after you close a window.</li>"
                + "<li>The row works only while <b>Tracing</b> is on. Cleared, it reads nothing, keeps nothing and starts no timer.</li>"
                + "<li>A memory read you ask for works with the checkboxes clear. <b>Save Diagnostics</b> and <code>gremlin-ctl call perf.memory</code> both take one.</li>"
                + "<li>To see only these lines, choose <b>Memory</b> under <b>Points</b>.</li>"
                + "</ul></li>"
                + "<li><b>Qt categories</b> turns on Qt's own memory and speed logging. It has two checkboxes, <b>Memory</b> and <b>Speed</b>, clear at first.<ul>"
                + "<li>The lines go to qt.log, not the trace, within its size limit. Cleared, only the program's own rule stays.</li>"
                + "<li>Like the other rows, it works only while <b>Tracing</b> is on.</li>"
                + "<li>If <code>QT_LOGGING_RULES</code> is set outside the program, it overrides these checkboxes. The row's tip says so.</li>"
                + "</ul></li>"
                + "<li><b>API</b> writes one API line for each control call, from gremlin-ctl, Claude's Gremlin tools or a plugin.<ul>"
                + "<li>A line gives who called, the call, the names of its settings, how long it took and the result: <b>ok</b> or the error code. It never gives the answer.</li>"
                + "<li>The values of the settings show only for calls on a short safe list. For any call that can carry typed text, a path or a profile value, only the names show.</li>"
                + "<li>The system log's API line still records every call.</li>"
                + "</ul></li>"
                + "<li><b>Redraws</b> counts how often each window draws.<ul>"
                + "<li>For each second a window drew, it writes one FRAMES line with the frames drawn, the longest frame, and the pages built and torn down. A window that doesn't draw writes nothing.</li>"
                + "<li>A window that draws more than 30 frames a second for 5 seconds with no input from you writes a warning. That can mean a layout or binding loop.</li>"
                + "<li>The call <code>perf.frames</code> gives the same counts.</li>"
                + "</ul></li>"
                + "<li><b>Path</b> says why a binding did or didn't run. For each event of a control you selected, it writes PATH lines with the value, the claim result, the mode and each binding looked at. They also give the actions that ran, the outputs written and the time between steps.<ul>"
                + "<li>A binding doesn't run in another mode. It doesn't run when its condition is false, when the program is paused or when the value is out of range.</li>"
                + "<li>An Xbox 360 output has no claim step.</li>"
                + "<li>An axis follows <b>Axis lines</b>.</li>"
                + "<li>The call <code>binding.explain</code> gives the same reason without pressing anything.</li>"
                + "</ul></li>"
                + "<li><b>User actions</b> writes one USER line for each button, menu item, checkbox, tab and keyboard shortcut you use. It gives the window, the control's id and the text it shows.<ul>"
                + "<li>It never writes what you type or the value you set. A value box writes only \"changed\".</li>"
                + "<li>The lines go to the Trace tab and trace.log only, never to History.</li>"
                + "</ul></li>"
                + "<li><b>System</b> writes a SYSTEM line when the PC sleeps or wakes, a display turns off or on, or the session is locked or unlocked. It also writes one when a Remote Desktop session starts or ends, a screen is added, removed or changed, or the clock jumps. A line says what changed, such as a screen's size and scale before and after.</li>"
                + "<li><b>Plugin activity</b> writes a PLUGIN line for each event a plugin gets and each call it makes. It gives the plugin's name and how long it took. A plugin error names the plugin, its file and the line.</li>"
                + "<li><b>Files</b> writes a FILE line each time the program saves one of its data files. It gives the file, the part that saved it, the process id, whether it's a test copy, the size and the result. It covers saves only, not reads.</li>"
                + "<li>All seven new rows start cleared. Like the other rows, each works only while <b>Tracing</b> is on, and cleared it hooks, reads, keeps and times nothing.</li>"
                + "</ul>",
            related: ["tools-trace", "tools-trace-lines", "tools-trace-osc", "tools-hidhide", "tools-screen-saver-mode", "plugins-window", "getting-started-save-diagnostics"]
        },
        {
            id: "tools-trace-osc",
            section: "Live Log Reader",
            title: "Trace OSC messages",
            body: "<p>The <b>OSC</b> row on the <b>Trace</b> tab follows OSC messages from the moment they arrive to what's sent back. It has five checkboxes, one for each area. Selecting <b>OSC</b> selects all five.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Receive</b> shows each message that arrives, with the sender, the address and its values.<ul>"
                + "<li>A sender that isn't on <b>Allowed senders</b>, a broken packet or a wildcard address shows as BLOCKED, with the reason.</li>"
                + "<li>It also shows the port opening and closing, and what holds it when it can't open.</li>"
                + "</ul></li>"
                + "<li><b>Inputs</b> shows which input an address reaches, such as \"/fader1 → OSC Axis 1 (axis)\", or \"no input matches\".<ul>"
                + "<li>It also shows the value before and after shaping, encoder ticks, and the event sent.</li>"
                + "<li>What the input's actions send shows as OUTPUT or BLOCKED lines, as for a selected stick control.</li>"
                + "</ul></li>"
                + "<li><b>Output</b> shows each message sent, with the target, address, values and what sent it.<ul>"
                + "<li>A refused send is BLOCKED with the reason, such as \"OSC output is Off\" or \"the profile isn't running\".</li>"
                + "</ul></li>"
                + "<li><b>Feedback</b> shows each Feedback row that was sent, held back by the rate, refused or resent.</li>"
                + "<li><b>Setup and files</b> shows when OSC's file is loaded or saved, when settings go back to their defaults, and Listen, Bulk capture, Run and Stop.</li>"
                + "</ul>"
                + "<h4>OSC test mode</h4>"
                + "<p><b>OSC test mode</b> checks OSC inside this PC. The program listens only on 127.0.0.1, and <b>Send test message</b> sends one message to it to show the receive path works.</p>"
                + "<p>Test mode is off each time the program starts. Switch it off to listen on your saved OSC settings again.</p>"
                + "<p>The switch is in the OSC area under the controls list. While it is on, the same status line shows on the OSC Monitor and the Home OSC card.</p>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Each line's control reads \"OSC\" and the area, such as \"OSC Receive\".</li>"
                + "<li>OSC lines go only to the Trace tab and trace.log, never to Live.</li>"
                + "<li>A busy address writes at most as many lines a second as <b>Axis lines</b> says, and adds how many messages came in between.</li>"
                + "<li>Expected refusals and drops, such as a sender that isn't allowed, follow the same limit.</li>"
                + "<li>An error, such as a failed send, is written at most 10 times, then once more with \"(repeated…)\".</li>"
                + "<li>The counts start again when the profile runs or tracing turns on.</li>"
                + "</ul>",
            related: ["tools-trace", "tools-trace-rows", "osc-troubleshooting"]
        },
        {
            id: "tools-red-debug-mode",
            section: "Live Log Reader",
            title: "Red debug mode",
            body: "<p>A red frame and a <b>DEBUG</b> badge appear at the top of every window while <b>Diagnostic logs</b> is <b>ALL</b>, <b>Live</b> runs or <b>Tracing</b> is on. The frame follows the setting as you change it, and it reminds you that the program is writing extra detail.</p>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Click the badge to open the Live Log Reader.</li>"
                + "<li>Device map exports and prints never include the frame.</li>"
                + "</ul>",
            related: ["tools-live", "tools-live-log", "tools-trace"]
        },

        // ---- Technical reference ----
        {
            id: "tools-tech-hidhide",
            section: "Technical reference",
            title: "How HidHide decides",
            body: "<p>These are the exact facts about the HidHide driver. Use them to work out why a program does or doesn't see a device.</p>"
                + "<table><tr><th>Item</th><th>What HidHide does</th></tr>"
                + "<tr><td>When it checks</td><td>Only when a program opens a device. A program that already has the device open keeps it after any change.</td></tr>"
                + "<tr><td><b>Allow list</b></td><td>Only the listed programs, and this program, can open hidden devices. Every other program is refused.</td></tr>"
                + "<tr><td><b>Block list</b></td><td>The listed programs are refused. Every program not on the list can open hidden devices.</td></tr>"
                + "<tr><td>Which program it judges</td><td>The program that opens the device. Windows' own system processes are never refused.</td></tr>"
                + "<tr><td>How a program is matched</td><td>By its full path: the same folder and file name. Capital letters are ignored. A copy in another folder is another program.</td></tr>"
                + "<tr><td>How a device is matched</td><td>By its Windows device path. Another USB port can give the stick a new path.</td></tr>"
                + "<tr><td>Commands</td><td>Read and set the program list, the hidden devices, <b>HidHide Enabled</b> and Allow or Block. There is no command to check running programs again.</td></tr>"
                + "<tr><td>Making it check again</td><td>Restart the program, use <b>Reset Devices…</b>, or unplug the stick and plug it back in.</td></tr>"
                + "<tr><td><b>Reset Devices…</b></td><td>Runs <code>pnputil /restart-device</code> on each selected stick's USB device, in one step, so Windows asks at most once.</td></tr>"
                + "<tr><td>After a reset</td><td>A stick is back after about 2-3 seconds with the same Windows ids, so HidHide's hidden list still matches it.</td></tr>"
                + "<tr><td>Reset results</td><td>Code 3010 means Windows needs a restart for this device. A declined prompt (code 1223) touches nothing.</td></tr>"
                + "<tr><td>While a stick restarts</td><td>This program sees it unplugged and back. A running profile follows <b>Device change behavior</b> <a href=\"show:option/Device change behavior\">Show me ›</a> in Options.</td></tr>"
                + "<tr><td>HidHide's own window</td><td>While HidHide Configuration Client is open, other programs can't talk to HidHide.</td></tr>"
                + "<tr><td>A refused open</td><td>The program gets \"access denied (5)\". The Input Tester's <b>Logs</b> tab shows it, and it means HidHide is working.</td></tr>"
                + "<tr><td>How the Input Tester matches</td><td>By Windows device path first, then Device ID, then VID, PID and name. Identical sticks are told apart.</td></tr>"
                + "</table>"
                + "<h4>What this means</h4>"
                + "<ul>"
                + "<li>Set HidHide up before you start the game. See <a href=\"topic:tools-hidhide-timing\">Start the game after a HidHide change</a>.</li>"
                + "<li>If another program can see the stick, it may pass it on. Steam does this through Steam Input when you haven't blocked it.</li>"
                + "<li>Whether a game gets the stick from Steam depends on that game's Steam Input setting, and that's why the Input Tester has its Steam line.</li>"
                + "</ul>",
            related: ["tools-hidhide", "tools-hidhide-timing", "tools-hidhide-reset", "tools-input-tester", "tools-q-game-sees-both"]
        },

        {
            id: "tools-q-identical-sticks",
            section: "Common questions",
            title: "How do I tell two identical sticks apart?",
            body: "<p>Compare their Joystick ID and Device ID in <b>Tools › Device Setup › Device Information</b> <a href=\"show:menu/Tools/Device Setup/Device Information\">Show me ›</a>. See <a href=\"topic:tools-device-information\">Device Information</a>.</p>",
            related: ["tools-device-information"]
        },
        {
            id: "tools-q-game-sees-both",
            section: "Common questions",
            title: "Why does my game see my stick and vJoy?",
            body: "<p>Running the profile doesn't hide controllers. Hide the physical stick with HidHide. See <a href=\"topic:tools-hidhide\">Hide controllers from games with HidHide</a>.</p>"
                + "<p>If the stick is hidden and the game still sees it, check these:</p>"
                + "<ul>"
                + "<li>You started the game after the last HidHide change. See <a href=\"topic:tools-hidhide-timing\">Start the game after a HidHide change</a>.</li>"
                + "<li>The stick is selected on the HidHide page, and <b>HidHide Enabled</b> is on.</li>"
                + "<li>The game's list entry is right. With <b>Allow list</b>, the game must <i>not</i> be on the list. With <b>Block list</b>, it <i>must</i> be.</li>"
                + "<li>The list has the exact path the game runs from. A test build (PTU) counts as a different program.</li>"
                + "<li>The stick is in the same USB port it was hidden in. Another port can give it a new path that isn't hidden.</li>"
                + "<li>Steam can pass a stick it sees on to a game. With <b>Block list</b>, add Steam to the list, or turn off Steam Input for the game.</li>"
                + "</ul>"
                + "<p>The Input Tester checks all of these at once: see <a href=\"topic:tools-input-tester\">Check what a game sees (Input Tester)</a>.</p>",
            related: ["tools-hidhide", "tools-input-tester", "tools-input-tester-rows", "tools-tech-hidhide"]
        },
        {
            id: "tools-q-older-version",
            section: "Common questions",
            title: "How do I get back an earlier version of a setting or binding?",
            body: "<p>Open <b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a>, pick the change and restore it. See <a href=\"topic:tools-history-restore\">Restore an earlier version</a>.</p>",
            related: ["tools-history-restore", "tools-history"]
        },
        {
            id: "tools-q-undo-auto-mapping-tool",
            section: "Common questions",
            title: "How do I take back what the Auto Mapping Tool made?",
            body: "<p>Click <b>Undo this run</b> in the tool's result. It puts back every input and claim the run changed. See <a href=\"topic:tools-auto-mapping-tool\">Create actions with the Auto Mapping Tool</a>.</p>",
            related: ["tools-auto-mapping-tool"]
        },
        {
            id: "tools-q-clear-history",
            section: "Common questions",
            title: "How do I delete everything in History?",
            body: "<p>Stop the profile, then choose <b>Clear History…</b> in <b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a>. You can't undo it. See <a href=\"topic:tools-history-clear\">Clear History</a>.</p>",
            related: ["tools-history-clear"]
        },
        {
            id: "tools-q-red-frame",
            section: "Common questions",
            title: "Why is there a red frame around every window?",
            body: "<p>You see it when <b>Diagnostic logs</b> is set to <b>ALL</b>, Live is running or <b>Tracing</b> is on. See <a href=\"topic:tools-red-debug-mode\">Red debug mode</a>.</p>",
            related: ["tools-red-debug-mode"]
        },
        {
            id: "tools-q-axis-off",
            section: "Common questions",
            title: "Why doesn't my axis reach its ends?",
            body: "<p>Calibrate it so each axis uses its full travel. See <a href=\"topic:tools-calibration\">Calibrate axes</a>.</p>",
            related: ["tools-calibration"]
        },
        {
            id: "tools-q-screen-stays-on",
            section: "Common questions",
            title: "Why does my screen never turn off or start the screen saver?",
            body: "<p>A device that never goes quiet, such as a throttle or a microphone, keeps Windows thinking someone is using the PC. A program asking Windows to keep the display on does the same.</p>"
                + "<p>Turn on <b>Screen Saver Mode</b> in <b>Tools › Screen Saver Mode…</b> <a href=\"open:tools.screenSaverMode\">Open ›</a>. To find out what keeps the PC awake, see <a href=\"topic:tools-screen-saver-awake\">Find what keeps the PC awake</a>.</p>"
                + "<p>With Screen Saver Mode on, look at its <b>Hold</b> row. If it says <b>On hold: a game controller is in use</b>, the named device was moved or pressed in the last few minutes.</p>"
                + "<p>To change this, set <b>Movement needed</b> or <b>Hold for</b>, or turn off <b>Hold off while a game controller is in use</b>. See <a href=\"topic:tools-screen-saver-mode\">Let the screen rest with Screen Saver Mode</a>.</p>",
            related: ["tools-screen-saver-mode", "tools-screen-saver-awake"]
        }
    ]
}
