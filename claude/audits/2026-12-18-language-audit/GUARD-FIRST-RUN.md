# Writing-guide guard: first run (test/unit/test_writing_guide_text.py)

Run on lang/guard (cut from lang/batch), before any text was rewritten. Non-ASCII characters (arrows, the Show me link arrow) appear as escapes or replacement marks in the log copy only.

## Counts

| Area | long-sentence | sentence-count | filler | banned-word | spec-ref | exclamation |
|---|---|---|---|---|---|---|
| Help | 42 | 13 | 2 | 0 | 0 | 0 |
| What's New | 101 | 0 | 2 | 0 | 0 | 0 |
| Window | 2 | 0 | 0 | 0 | 0 | 0 |

Banned words in release notes before 2.0.0 are skipped on purpose (they name the old words when those were current).


## Help (57)

- device_bindings_actions.js:device-bindings-actions-treat-as: 30 words (max 25) [long-sentence]: Use Treat as in a binding's header when you want an axis or hat to run button actions, for example to press a button when a throttle passes a point.
- device_bindings_actions.js:device-bindings-actions-appearance: 30 words (max 25) [long-sentence]: Each list page keeps its own look in the program's settings, so each of these pages can look different: Device Bindings, Logical Device, Keyboard, OSC and the Xbox Output View.
- device_bindings_actions.js:device-bindings-actions-map-to-vjoy: 33 words (max 25) [long-sentence]: Use Map to vJoy to make a game see your stick's axis, button or hat on a virtual joystick. vJoy (a virtual joystick that games read like a real stick) must be installed.
- device_bindings_actions.js:device-bindings-actions-map-to-vjoy: 31 words (max 25) [long-sentence]: If the vJoy driver itself fails while a script or a Condition is using it, an error box says Error encountered with vJoy. and gives the reason, and the profile pauses.
- device_bindings_actions.js:device-bindings-actions-macro: 27 words (max 25) [long-sentence]: For example, to repeat a key while you hold a button, add a Keyboard step set to Press, then one for the same key set to Release.
- device_bindings_actions.js:device-bindings-actions-response-curve: 31 words (max 25) [long-sentence]: Hold Shift while you drag a point or handle to scale the whole curve toward the center line, so you can bring the output down to 10 % or 1 %.
- device_bindings_actions.js:device-bindings-actions-response-curve: 5 sentences (max 3) [sentence-count]: Right-click the grid for Add Point Here, which adds a point where you clicked, like a double-click. Delete Point deletes the chosen point, l
- device_bindings_actions.js:device-bindings-actions-axis-sensitivity: 5 sentences (max 3) [sentence-count]: Curvature runs from \u2212100 to +100. At 0 the axis is unchanged. Above 0 it's gentler near the center, or near the gentle end. Below 0 it's qui
- device_bindings_actions.js:device-bindings-actions-sensitivity-window: 27 words (max 25) [long-sentence]: If Save is grayed out, the bottom bar says why and names the axis that isn't finished, for example Y Axis: bind a precision button to save.
- device_bindings_actions.js:device-bindings-actions-sensitivity-window: 34 words (max 25) [long-sentence]: When you open the window from an input module card on Home, its title is Sensitivity � followed by the controller's name, and a list of the controller's axes runs down the left side.
- device_bindings_actions.js:device-bindings-actions-sensitivity-window: 29 words (max 25) [long-sentence]: If you have unsaved changes, the program asks Discard the changes to the axis name, or Discard the changes to N axes? when two or more axes have changes.
- device_bindings_actions.js:device-bindings-actions-sensitivity-window: filler word 'just' [filler]: When you open the window from an axis on the Device Bindings page, it shows just that axis, without the list.
- device_bindings_actions.js:device-bindings-actions-sensitivity-window: 4 sentences (max 3) [sentence-count]: editor's chart in the window, with your own points. The rest of the editor is in step 2 too, in place of the Basic controls. It has the curv
- device_bindings_actions.js:device-bindings-actions-condition: 28 words (max 25) [long-sentence]: Use Condition to run one list of actions when something is true and another list when it isn't, for example a different action while a button is held.
- device_bindings_actions.js:device-bindings-actions-change-mode: 4 sentences (max 3) [sentence-count]: Choose the kind. For Switch, pick the mode under Switch to mode. For Temporary, pick it under Temporarily switch to mode. For Cycle, choose 
- device_bindings_actions.js:device-bindings-actions-reference: 29 words (max 25) [long-sentence]: Each entry shows the mode in brackets, the device and input, then the action after an arrow, for example '[Default] Joystick - Button 2' followed by 'Map to vJoy'.
- device_bindings_actions.js:device-bindings-actions-q-unfinished: 5 sentences (max 3) [sentence-count]: Those actions have an error, so the program can't save them. Choose Cancel to go back and finish them, or Save without them to leave them ou
- getting_started.js:getting-started-check-updates: 29 words (max 25) [long-sentence]: With Check for updates Show me � on in Options (on by default), the program also checks when it starts, and tells you only when there's a newer version.
- getting_started.js:getting-started-run: 27 words (max 25) [long-sentence]: If you plug in or remove a controller while the profile runs, Device change behavior Show me � in Options decides what happens: Stop, Ignore or Reload.
- getting_started.js:getting-started-menus: 26 words (max 25) [long-sentence]: Closes a menu, leaves a text box (what you typed stays), or closes Options, Help, About, Check for Updates, Device Information, HidHide or the Device Library.
- getting_started.js:getting-started-search-boxes: 34 words (max 25) [long-sentence]: You'll find them in Help, History, Options, the Search window, the Live Log Reader, Keyboard Shortcuts, the Logical Device page (and its Assign Hardware list), the control pages, Layers, Chips and the Device Library.
- getting_started.js:getting-started-profiles: 26 words (max 25) [long-sentence]: To open one, choose File � Load Profile� Show me � (Ctrl+O), or pick it from File � Recent (the last 5 you opened or saved).
- getting_started.js:getting-started-profiles: 27 words (max 25) [long-sentence]: With Load profiles automatically Show me � on in Options, the profile you chose for a program loads and runs when that program comes to the front.
- getting_started.js:getting-started-command-line: 29 words (max 25) [long-sentence]: You can start the program from a shortcut or a script and tell it which profile to open, whether to run it, and whether to start out of sight.
- getting_started.js:getting-started-control: 32 words (max 25) [long-sentence]: Also gives where each item is and its size, color, focus, selection, tool tip and value, the open menu an item is in, and rows for named items such as list rows.
- getting_started.js:getting-started-saved-where: 4 sentences (max 3) [sentence-count]: Profile (File � Save Profile Show me �) holds your modes, actions, profile settings and scripts. When a save works, you see it only in the s
- getting_started.js:getting-started-q-first-steps: 4 sentences (max 3) [sentence-count]: Start by setting up an input module for your stick and an output module for vJoy. Xbox needs no module. Then add actions and choose Run. See
- getting_started.js:getting-started-q-one-stick-two: 4 sentences (max 3) [sentence-count]: Use modes. Each mode has its own actions, so the same stick can do a different job in each one. Add a Change Mode action to switch between t
- home_devices.js:home-devices-home: 4 sentences (max 3) [sentence-count]: Home is where you see all your devices at a glance. Home Open � shows one card for each device. Your sticks, the Keyboard, OSC, each vJoy de
- home_devices.js:home-devices-home: 28 words (max 25) [long-sentence]: A stick you have set up before but that isn't plugged in right now keeps its card too, grayed out (see Cards of devices that aren't plugged in).
- home_devices.js:home-devices-home: 4 sentences (max 3) [sentence-count]: Compact view makes each card a short row. It's also in Options Show me �. If you change it there, Home follows at once while it's open. The 
- home_devices.js:home-devices-backups: 26 words (max 25) [long-sentence]: You can also export a saved setup as a device file and import it in Tools � Device Setup � Export / Import Device Open �.
- home_devices.js:home-devices-device-pack: 29 words (max 25) [long-sentence]: Tools � Device Setup � Export / Import Device Open � saves a copy of a device's setup as one device file (.gmap), so someone else can import it.
- home_devices.js:home-devices-device-pack-import: 44 words (max 25) [long-sentence]: If the program can't open a file, it names the file and the reason, for example The reason is one of these: the file is empty, it isn't a device file, a newer version made it, it's too big, or it can't be read.
- home_devices.js:home-devices-device-pack-import: 26 words (max 25) [long-sentence]: If an import fails partway, the program undoes everything it did, including inputs it added to OSC or the Logical Device, and the message says so.
- logical_device.js:logical-device-send-to-xbox-vjoy: 28 words (max 25) [long-sentence]: Here's the whole path: physical control \u2192 Assign Hardware \u2192 Logical Device control \u2192 Map to Xbox or Map to vJoy \u2192 Xbox 360 Controller or vJoy device.
- logical_device.js:logical-device-q-loop: 28 words (max 25) [long-sentence]: A loop happens when a control's actions send back to the same control, directly or through other controls (for example Axis 1 \u2192 Axis 2 \u2192 Axis 1).
- modes.js:modes-undo-delete: 4 sentences (max 3) [sentence-count]: In Manage Modes, Undo and Redo take back and put back four kinds of change: adding, renaming and deleting a mode, and changing Inherits from
- options_profile.js:options-profile-general: 26 words (max 25) [long-sentence]: With Keep vJoy devices awake on, Windows counts each send as input, so it turns the displays on about once a minute while the profile runs.
- options_profile.js:options-profile-voice-settings: 4 sentences (max 3) [sentence-count]: Speed and Volume here are the main settings. Each Text to Speech action's own Rate and Volume adjust them. At Rate 0 and Volume 1.0, an acti
- options_profile.js:options-profile-voice-settings: 32 words (max 25) [long-sentence]: If the chosen engine can't speak (files not downloaded, no internet, or an error from Microsoft), a Windows voice speaks the phrase instead, and the gray line under the rows says why.
- options_profile.js:options-profile-scripts-cant-load: 30 words (max 25) [long-sentence]: A profile still opens when one of its scripts can't load, for example because the file or a module it needs is missing, or because the script has an error.
- options_profile.js:options-profile-scripts-cant-load: 26 words (max 25) [long-sentence]: If it still can't load, the profile doesn't run, and an error box names the script and the reason, for example Could not run the profile.
- osc.js:osc-add-input: 31 words (max 25) [long-sentence]: If the address is empty, doesn't start with , or is already used with the same data and source, the window tells you why and stays open with what you typed.
- osc.js:osc-feedback-rows: 27 words (max 25) [long-sentence]: Min and Max (default 0 and 1): a button sends Max when pressed and Min when released, and an axis sends its position from Min to Max.
- tools.js:tools-auto-mapping-tool: 26 words (max 25) [long-sentence]: The reason is that the output module doesn't use the control, the vJoy device doesn't have it, or another input in this mode already uses it.
- tools.js:tools-search: 6 sentences (max 3) [sentence-count]: Tag is a tick between Listen and the box. It's off at first. See Menus, keys and the Command Palette. With it on, Enter turns what you typed
- tools.js:tools-screen-saver-mode: 27 words (max 25) [long-sentence]: After a 5-second countdown, shown as Cancel test (N), the test switches off the devices set to Automatic, then turns the displays off and keeps them off.
- tools.js:tools-screen-saver-mode: 28 words (max 25) [long-sentence]: Hold off while a game controller is in use (on at first) means nothing happens while you play with a joystick, throttle or gamepad, even in a window.
- tools.js:tools-screen-saver-mode: 26 words (max 25) [long-sentence]: These count as using a controller: a button press, a hat pushed off center, or an axis moving by at least Movement needed within 1 second.
- tools.js:tools-screen-saver-wake-pc: 28 words (max 25) [long-sentence]: Some devices show up in Windows as a keyboard or mouse even though you don't use them that way, such as a game controller with a mouse part.
- tools.js:tools-screen-saver-keep-off: 28 words (max 25) [long-sentence]: It does this at most once a second, until you press a key or move the mouse, and the status line tells you how many times it happened.
- tools.js:tools-screen-saver-awake: 31 words (max 25) [long-sentence]: Under What keeps the PC awake, Screen Saver Mode lists the devices, programs and system parts that keep Windows awake, so you can find out why your screen never turns off.
- tools.js:tools-live: 27 words (max 25) [long-sentence]: Live, the red button on the Debug tab, shows every line the program logs as it happens, at full detail, so you can watch what's going on.
- tools.js:tools-input-monitor: 33 words (max 25) [long-sentence]: The Input Monitor tab shows each input as it happens, so you can check that the program sees your controls: the device and input, its value, the mode and the actions it ran.
- tools.js:tools-trace-lines: filler word 'in order to' [filler]: Read the points in order to see where an input stopped.
- tools.js:tools-red-debug-mode: 27 words (max 25) [long-sentence]: You'll see a red frame and a DEBUG badge at the top of every window while Diagnostic logs is ALL, Live is running or Tracing is on.

## What's New (103)

- 1.0.30.md:11: filler word 'just' [filler]: Help (F1) in the Button Map or the Device Library opens just that chapter, and View Full Help shows everything.
- 1.0.30.md:15: 38 words (max 25) [long-sentence]: Show me � and Open � links point at a menu item, toolbar button or Options setting (Help opens the menu and outlines the item), or open the window a topic is about and stay open beside it.
- 1.0.30.md:16: 35 words (max 25) [long-sentence]: There are many more topics, including the tray (and the memory it gives back while hidden), what Stop releases, command-line options, unfinished actions, Treat as, unplugged sticks in the Button Map, Clear History, and more.
- 1.0.31.md:11: 27 words (max 25) [long-sentence]: On the HidHide page, Reset Devices restarts the ticked devices so every program opens them again, because HidHide only checks a device when a program opens it.
- 1.0.31.md:25: 27 words (max 25) [long-sentence]: OSC Monitor (OSC page � Monitor, or Tools � OSC Monitor) shows the last 200 messages in and out, with Pause, a filter and Add as Input�.
- 1.0.31.md:26: 34 words (max 25) [long-sentence]: A new Send OSC action, two-way feedback (send modes, vJoy values and Logical Device controls back out), encoder mode, a list of targets, and finding other OSC devices on the network (off by default).
- 1.0.31.md:34: 27 words (max 25) [long-sentence]: While a profile has unsaved changes, the program keeps a recovery copy about every minute, and after a crash you can choose Restore, Discard or Not now.
- 1.0.32.md:6: 26 words (max 25) [long-sentence]: Map to vJoy, Map to Xbox, Map to Logical Device and Send OSC show a red \u26a0 on their target, with a tooltip that says why.
- 1.0.32.md:10: 30 words (max 25) [long-sentence]: Claiming outputs, saving a module, turning a vJoy on or off, and changing OSC's settings or the Logical Device update it at once, so you don't need to reopen anything.
- 1.0.32.md:16: 29 words (max 25) [long-sentence]: Feedback rows sit on the OSC page under their input, with Add Feedback, Companion feedback (Key text, Key color) and a group called Feedback not tied to an input.
- 1.0.32.md:22: 29 words (max 25) [long-sentence]: Conditions (OSC input� in a Joystick condition), macros (an OSC step, and Record captures OSC) and scripts (Choose an OSC input, and sending to named targets) can use OSC.
- 1.0.32.md:37: 27 words (max 25) [long-sentence]: Configuration, Logical Device, Keyboard and OSC each have their own, on the page bar and in the right-click menu, with row alignment, width and space between groups.
- 1.0.32.md:44: 29 words (max 25) [long-sentence]: on Home cards, the Output View header, the viewers, Button Map labels and the Xbox page follow every change: actions, modes, Undo, the OSC page and the Logical Device.
- 1.0.32.md:55: 26 words (max 25) [long-sentence]: We rewrote the OSC chapter, and covered the Configuration and Keyboard pages, held layouts, the Input Tester, Device Pack limits, recovery copies and the loop guard.
- 1.0.33.md:21: 27 words (max 25) [long-sentence]: Device Map Options (Ctrl+,) and Keyboard Shortcuts (Ctrl+K) open as small windows with a pin and an �, and when unpinned they close on a click elsewhere.
- 1.0.33.md:26: 39 words (max 25) [long-sentence]: For input modules, the Home cards, Module Setup, the HidHide window, the Device Library and the Export / Import previews now show every visible background layer together, as the Device Mapping Editor does, instead of only the bottom picture.
- 1.0.33.md:51: 27 words (max 25) [long-sentence]: Import As a new device (a twin with a taken name gets and keeps its own bindings) or Onto an existing device (with a preview and warning).
- 1.0.34.md:9: 30 words (max 25) [long-sentence]: On Device Bindings, Keyboard, Logical Device and OSC, a row that has bindings shows the word Bindings, the count [n] and one box per target, lined up in one column.
- 1.0.34.md:11: 28 words (max 25) [long-sentence]: Appearance � Bindings sets how they look: the word, the number and the boxes (size, font, colors, border, square or rounded corners, spacing), with a reset to defaults.
- 1.0.34.md:13: 30 words (max 25) [long-sentence]: Group details: Controls by type, Bindings by type (for example ), No bindings, Binding output not found, Output devices, Action types, Custom names, Other modes, Wrap details and Hide empty.
- 1.0.34.md:27: 27 words (max 25) [long-sentence]: The picture shows on the card, in Module Setup and in the Device Library ahead of the background picture, and travels with Export / Import and Restore.
- 1.0.34.md:42: 30 words (max 25) [long-sentence]: OSC and the Logical Device get their cards, and output bars follow bindings you add while it's open. shows when nothing does, and long chip names are shortened with .
- 1.0.34.md:56: 29 words (max 25) [long-sentence]: The Background Opacity slider in the Device Mapping Editor no longer logs warnings while you drag it, and the chip tooltip sits just above the pointer at every zoom.
- 1.0.35.md:5: 30 words (max 25) [long-sentence]: One search box finds keys, actions, names and outputs across every profile in your profiles folder, the open profile (marked (open), unsaved changes included) and the Device Library's saved setups.
- 1.0.35.md:10: 41 words (max 25) [long-sentence]: The sidebar has Look in (All profiles, This profile only, Device Library), Show (Keys, Actions, Names, vJoy, Xbox, OSC, each with its count), Health (Used twice, Binding output not found, No bindings, Not plugged in) and Recent (your last 10 searches).
- 1.0.35.md:12: 31 words (max 25) [long-sentence]: Search also looks at text you typed into an action (a note, spoken text, a command line, a sound file, a label), and shows it under Notes in the detail pane.
- 1.0.35.md:18: 29 words (max 25) [long-sentence]: When nothing is found, Search says what it looked for and where, offers Did you mean <word>? and one-click fixes (search all profiles, turn off a toggle, clear filters).
- 1.0.35.md:22: 33 words (max 25) [long-sentence]: Right-click a row, a vJoy Viewer chip, an Xbox Output View row or a mode in Manage Modes, and Search opens with the text filled in (for example ) and searches at once.
- 1.0.35.md:26: 52 words (max 25) [long-sentence]: Each action, macro step and condition now says for itself which inputs, outputs and modes it points at, and one part of the program answers for everything that asks: Search, Binding output not found, the Xbox pads in use, the vJoy Viewer, Driven by, the Xbox Output View and the row details.
- 1.0.37.md:5: 28 words (max 25) [long-sentence]: This covers Map to Mouse, Map to Keyboard, the Macro joystick, key and mouse-button steps, the joystick and keyboard Conditions, and the key and joystick settings of scripts.
- 1.0.38.md:5: 29 words (max 25) [long-sentence]: Screen Saver Mode keeps its own idle time from your keyboard and mouse only, with two timers: one starts the screen saver and the other powers off the displays.
- 1.0.38.md:8: 37 words (max 25) [long-sentence]: The same devices make Windows switch the displays back on a split second after they power off, so Gremlin-Platforms powers them off again (at most once a second) until you press a key or move the mouse.
- 1.0.38.md:9: 29 words (max 25) [long-sentence]: The devices from your last Refresh Devices (remembered after a restart) are disabled just before the displays power off, and enabled again at your first key or mouse movement.
- 1.0.38.md:12: 33 words (max 25) [long-sentence]: It holds off while a full-screen program is in front (you can switch this off), while a program such as a video player keeps the display on, and while the PC is locked.
- 1.0.39.md:5: 35 words (max 25) [long-sentence]: Only ticked devices reset Screen Saver Mode's idle time, so a game controller or other device that also acts as a mouse or keyboard (for example a Steam Controller) no longer keeps the screens awake.
- 1.0.39.md:8: 31 words (max 25) [long-sentence]: With the tab open, a device's row lights up with in use now for a couple of seconds whenever you use it, so you can see which row is which device.
- 1.0.39.md:10: 28 words (max 25) [long-sentence]: While Screen Saver Mode is on and nothing is ticked, neither timer runs, and the window says Waiting: tick at least one keyboard or mouse on Wake PC.
- 1.0.39.md:16: 28 words (max 25) [long-sentence]: If Windows says disabling a device needs a restart, we switch the device back on at once, and devices waiting for a restart are always switched back on.
- 1.1.1.md:7: 31 words (max 25) [long-sentence]: Tick each axis by name, pick the buttons and hats, add a device with the + Add device row at the end of the list, and remove one with its \u2715.
- 1.1.1.md:18: 27 words (max 25) [long-sentence]: They're X Axis, Y Axis, Z Axis, X Rotation, Y Rotation, Z Rotation, Slider 1 and Slider 2 (short: X, Y, Z, Rx, Ry, Rz, S1, S2).
- 1.1.2.md:21: 27 words (max 25) [long-sentence]: A repeat delay now ends when you let go, a second tap cancels a waiting Toggle macro, and other macros no longer run during an exclusive one.
- 1.1.3.md:5: 26 words (max 25) [long-sentence]: A button or key of your choice switches to it (Hold while it's down, or Toggle on and off), and Press� picks the button or key.
- 1.1.3.md:8: 26 words (max 25) [long-sentence]: Live Stick and Output bars and a dot on the curve follow you while you move the axis, and a Stick at table sits beside them.
- 1.1.3.md:16: 34 words (max 25) [long-sentence]: The new Hold off while a game controller is in use setting in Screen Saver Mode holds the timers while you press a button or move a stick or hat on a game controller.
- 1.1.3.md:19: 27 words (max 25) [long-sentence]: The test Toggled on follows the on/off state of a button or key (press once to turn on, again to turn off), and sits next to Pressed.
- 2.0.1.md:3: 32 words (max 25) [long-sentence]: You can now give every Text to Speech action a voice you pick in Voice Settings, set a whole controller's axes in one Sensitivity window, and keep your unplugged controllers on Home.
- 2.0.1.md:3: 27 words (max 25) [long-sentence]: Gremlin-Platforms 2.0.1 is a native Windows program that looks and works the way it did before, so your profiles, windows and settings carry on as they were.
- 2.0.1.md:9: 27 words (max 25) [long-sentence]: A new switch in the OSC area of the Trace tab makes the program listen only on 127.0.0.1 while it's on, and your OSC settings are paused.
- 2.0.1.md:10: 28 words (max 25) [long-sentence]: You can choose from four engines: the Windows voices already on your PC (the default), Piper with 16 English voices, Kokoro with 28 English voices, and Microsoft online.
- 2.0.1.md:11: 29 words (max 25) [long-sentence]: When you pick one, the program shows what it needs to download, where from, how big it is and under which license, and nothing downloads until you click Download.
- 2.0.1.md:16: 27 words (max 25) [long-sentence]: When an update check finds a newer version, its notes appear at the top of What's New with a Get Update� button that opens the Update window.
- 2.0.1.md:17: 27 words (max 25) [long-sentence]: Each one appears grayed out with Not connected on it, in the place it had before, so your card order and stacks stay as you left them.
- 2.0.1.md:18: 33 words (max 25) [long-sentence]: A Not connected card's menu still holds the items that make sense for it: Sensitivity�, Module Setup� (view only), the picture items, Hide Card, Stack and Unstack, Reset Size and Reset Card Layout.
- 2.0.1.md:27: 29 words (max 25) [long-sentence]: If the engine you chose can't speak a phrase (for example, the voice isn't downloaded yet, you're offline, or Microsoft returns an error), a Windows voice speaks it instead.
- 2.0.1.md:28: 31 words (max 25) [long-sentence]: In the Device Mapping Editor, when you press a control that has no chip on the map, the pool now scrolls to it and lights it up for about 2 seconds.
- 2.0.1.md:28: 27 words (max 25) [long-sentence]: A new option, Filter the pool to a control that isn't on the map, filters the pool down to that control instead, and it's off by default.
- 2.0.1.md:31: 26 words (max 25) [long-sentence]: A new switch in Options � General � Startup and Tray, under Check for updates, turns the bar that appears after an update on or off.
- 2.0.1.md:33: 33 words (max 25) [long-sentence]: It reads from top to bottom in three steps (Control style, Curve and Precision mode) under a header with the axis name and a one-line summary that always matches what the window shows.
- 2.0.1.md:34: 28 words (max 25) [long-sentence]: Precision mode now has a single switch on its own line in step 3, with its button, Hold or Toggle, and the Normal and Precision choices right there.
- 2.0.1.md:36: 31 words (max 25) [long-sentence]: While any edited axis is unfinished, Save stays gray and the bar at the bottom says which axis needs what, for example that a precision button still has to be bound.
- 2.0.1.md:39: 34 words (max 25) [long-sentence]: The headings, row labels, the summary line, the color key, the warning about replaced settings and the note at the bottom saying what Save writes (or why it can't save yet) are still shown.
- 2.0.1.md:40: 38 words (max 25) [long-sentence]: In the action editor, the chart has a largest size, the Chosen Point boxes sit under the chart, and the Deadzone rows sit below them, so nothing is cut off at the right or bottom edge any more.
- 2.0.1.md:56: 29 words (max 25) [long-sentence]: The table beside the chart now has the heading Stick Position, and its rows are just Stick and Output, or Stick, Normal and Precision when Precision mode is on.
- 2.0.1.md:56: filler word 'just' [filler]: The table beside the chart now has the heading Stick Position, and its rows are just Stick and Output, or Stick, Normal and Precision when Precision mode is on.
- 2.0.1.md:57: 27 words (max 25) [long-sentence]: The row of tick boxes headed Apply to other axes is gone, and you now copy with the Copy to other axes� button in the window's header.
- 2.0.1.md:58: 27 words (max 25) [long-sentence]: The Sensitivity window's button for taking its settings off an axis now reads, for example, Remove from X Axis, and it's shown in the neutral button look.
- 2.0.1.md:65: 29 words (max 25) [long-sentence]: An action read from a saved profile used to keep the Button input type, so a Condition on an axis or hat acted like a button after a restart.
- 2.0.1.md:67: 36 words (max 25) [long-sentence]: A key that only the profile lists no longer vanishes after Undo then Redo of its last action's delete, and a key added to a device with no module file is no longer lost at Save.
- 2.0.1.md:73: 37 words (max 25) [long-sentence]: A script with two variables of the same name now loads, a bool variable holding 1 no longer stops the profile from saving, and renaming a script that wasn't in the list no longer raises an error.
- 2.0.1.md:77: 34 words (max 25) [long-sentence]: Claims from Module Setup now count in a running Run without a restart, every Run starts with buttons and keys Switched on off, and Keep vJoy devices awake is followed at each Run start.
- 2.0.1.md:78: 30 words (max 25) [long-sentence]: New Axis Delta, Double Tap, Tempo and Smart Toggle actions now follow Action defaults, and a new Map to Logical Device on an empty Logical Device now makes a control.
- 2.0.1.md:79: 28 words (max 25) [long-sentence]: Device Pack, saved setups and Save to Device Library no longer drop macros with key steps and keyboard Conditions, and Send OSC target names no longer stay stale.
- 2.0.1.md:80: 26 words (max 25) [long-sentence]: It stays responsive while a Copy, Swap, Change vJoy Output, Save, Import or Move works through many saved profiles or files, and the window keeps repainting.
- 2.0.1.md:83: 28 words (max 25) [long-sentence]: It listens from start-up when Listen for OSC messages is on, follows changes made in OSC's Module Setup, and shows an error when the port can't be bound.
- 2.0.1.md:87: 28 words (max 25) [long-sentence]: Options shows the real names for settings that showed raw names, such as Keep vJoy devices awake instead of and Allow control from other programs instead of .
- 2.0.2.md:4: 48 words (max 25) [long-sentence]: We also fixed the problems we found in a full check of the program: a profile that you could save but not run, Device Library renames that didn't take, OSC rows that never showed when a message last arrived, and a handful of wrong words and error lines.
- 2.0.2.md:8: 48 words (max 25) [long-sentence]: Health, Search, History, the Input Monitor, the Input Tester, Trace, Device Information and gremlin-ctl now all name a controller the same way: your own name for it first, then its connected name, its module name, the name the profile saved, and only as a last resort its id.
- 2.0.2.md:9: 42 words (max 25) [long-sentence]: Its device list now names each vJoy device vJoy Device 1, vJoy Device 2 and so on, as Device Information and the Input Tester already did. vJoy outputs, such as the Home cards and Map to vJoy, keep the short vJoy 1.
- 2.0.2.md:11: 33 words (max 25) [long-sentence]: Each row on the OSC page now shows, at its right end, whether the button is Released or Pressed and when a message last reached it, for example Released � last seen: never.
- 2.0.2.md:19: 27 words (max 25) [long-sentence]: Renaming a controller in the Device Library while it was unplugged changed only the Library's own list when the controller was known only by its device folder.
- 2.0.2.md:26: 27 words (max 25) [long-sentence]: Pressing OK in an action pane wrote an inputItemChanged error to the log, and opening a Macro with a vJoy button step wrote a dozen 'axis-mode' errors.
- 2.0.3.md:4: 29 words (max 25) [long-sentence]: You're much less likely to lose unsaved work now, a running profile lets go of its outputs when it should, and a large controller's device map opens without freezing.
- 2.0.3.md:9: 26 words (max 25) [long-sentence]: Add, change or remove a card's Device Image, add a Background Image behind the chips, and import, paste or reset a Map Image on the map.
- 2.0.3.md:30: 28 words (max 25) [long-sentence]: A new controller now takes over a saved device folder by name only when its buttons, axes and hats match and the folder's own controller isn't plugged in.
- 2.0.3.md:38: 41 words (max 25) [long-sentence]: A card goes when its device is unplugged and returns in its old place, and with none the viewer says The bars start at the stick's real position, and cards with long names keep their blue bars clear of the names.
- 2.0.3.md:52: 30 words (max 25) [long-sentence]: The View menu shows every key, menu items that can't be used turn gray instead of vanishing, and every item works out whether it applies each time its menu opens.
- 2.0.3.md:56: 37 words (max 25) [long-sentence]: The map stays still at its zoom when Background mode opens, Show Print Area goes back to how it was when Print & Export closes, and a file that isn't an image is refused with a message.
- 2.0.3.md:58: 30 words (max 25) [long-sentence]: Change target and Remove binding show from the first right-click, matched letters are highlighted in search results, and the Search box stays black with a blue border while you type.
- 2.0.3.md:60: 29 words (max 25) [long-sentence]: In the macro editor, Hat, Timings and Start Recording move to a second line when the row is too narrow, and a long Screen Saver Mode status line wraps.
- 2.0.3.md:64: 26 words (max 25) [long-sentence]: The feedback values are now Off value and On value, the TouchOSC import counts what it skipped, and the actions say Follow (required) and Volume (%).
- 2.0.3.md:76: 30 words (max 25) [long-sentence]: It used to freeze for about three seconds each time it opened the map of a controller with many vJoy bindings, and for over a second when you left it.
- 2.0.3.md:94: 26 words (max 25) [long-sentence]: The Home card now updates its last input, a Change input no longer stays on Pressed, and Bulk capture now makes axes when Axis is chosen.
- 2.0.3.md:96: 31 words (max 25) [long-sentence]: Messages name an axis the same way everywhere (X Axis, Slider 1, or your own name), and a damaged module file or an unreadable OSC message is described in plain words.
- 2.0.3.md:97: 26 words (max 25) [long-sentence]: Trace now shows mouse output, a failed Delete File no longer leaves a History entry, and the + in Merge Axis no longer writes error lines.
- 2.0.4.md:8: 29 words (max 25) [long-sentence]: The window now names the file and says why, for example that it was made by a newer version, is too big, is empty or isn't a device file.
- 2.0.4.md:9: 30 words (max 25) [long-sentence]: While a profile runs, Import and Restore Import are grayed out, and a tooltip says A refused import writes nothing: no backup in the Device Library and no History entry.
- 2.0.4.md:11: 40 words (max 25) [long-sentence]: The warning now lists the Logical Device and OSC inputs the import will add, other devices the actions use, actions that run a program, play a sound or load a profile, and Change Mode actions to modes that aren't here.
- 2.0.4.md:12: 33 words (max 25) [long-sentence]: The size now includes everything that goes into the file (the module file, images, output modules and actions for the modes you tick), and it updates as you tick or untick a mode.
- 2.0.4.md:18: 36 words (max 25) [long-sentence]: Send OSC targets, keyboard keys you chose, images kept outside the device's folder, and the Logical Device and OSC inputs that Conditions and Macro steps use now go into the file and come back on import.
- 2.0.4.md:25: 26 words (max 25) [long-sentence]: Importing the OSC file, a Logical Device file, or a file onto a stick with unsaved Device Bindings changes froze the program and lost unsaved work.
- 2.0.4.md:32: 32 words (max 25) [long-sentence]: The name box now starts with the file's device name for a device this PC doesn't have, a new twin appears in the lists, and the chosen device stays after an import.
- 2.0.4.md:35: 29 words (max 25) [long-sentence]: In the Device Library, Undo of a Copy, Swap or Change vJoy Output said but left the open profile changed if you had saved it under a new name.
- 2.0.4.md:39: 30 words (max 25) [long-sentence]: The topics now describe what happens during a Run, why a file can't be opened, that the profile must be saved to keep the actions, and the output name box.

## Window (2)

- DialogAutoMappingTool.qml:292: 26 words (max 25) [long-sentence]: Also claim the matching outputs: when it's off, the program makes actions only for outputs the output module already claims and lists the rest as skipped.
- DialogDeviceMappingEditor.qml:3382: 27 words (max 25) [long-sentence]: This saves the layout's chips, leaders and drawings under a name, so you can apply it to any device later with File � Templates � Apply Template.
