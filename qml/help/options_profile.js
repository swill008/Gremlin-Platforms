// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: Options and profile (Options, Profile Settings, Scripts).
// Written to claude/plans/help-style-guide.md: each topic opens with what
// it's for, then "How to", "What you see" and "Good to know".

.pragma library

var chapter = { id: "options-profile", title: "Options and profile" }

function topics() {
    return [
        {
            id: "options-profile-options",
            section: "Options",
            title: "Options",
            body: "<p><b>Options</b> holds the program's own settings, and the open profile's settings and scripts. Only the pages under <b>This profile</b> are saved with the profile.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b> <a href=\"open:tools.options\">Open ›</a>, or <b>Options</b> on the toolbar.</li>"
                + "<li>Pick a section on the left.</li>"
                + "<li>Or type in <b>Search options</b> (<b>Ctrl+F</b>) to find a setting in any section, including the profile's pages.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>General</b>: startup and the tray, devices, vJoy, control from other programs and History. See <a href=\"topic:options-profile-general\">General options</a>.</li>"
                + "<li><b>Interface</b>: dark mode, size, input names and input highlighting. See <a href=\"topic:options-profile-interface\">Interface options</a>.</li>"
                + "<li><b>Actions</b>: which actions the add-action menus offer, and the settings of each action. See <a href=\"topic:options-profile-add-action-menu\">Choose the actions you can add</a>.</li>"
                + "<li><b>Voice Settings</b>: the engine, voice, speed and volume of every Text to Speech action. See <a href=\"topic:options-profile-voice-settings\">Choose how Text to Speech sounds</a>.</li>"
                + "<li><b>Profiles</b>: load a profile automatically when a game comes to the front. See <a href=\"topic:options-profile-auto-load\">Load a profile automatically for a game</a>.</li>"
                + "<li><b>Home</b>: the <b>Cards</b> group sets how the device cards look, and <b>Reset All Card Sizes</b>.</li>"
                + "<li><b>Folders</b>: where the program keeps its files. See <a href=\"topic:options-profile-folders\">Change where files are kept</a>.</li>"
                + "<li><b>Logs</b>, after Folders: every setting that affects log files. See <a href=\"topic:options-profile-diagnostics\">Log settings</a>.</li>"
                + "<li><b>This profile</b>, below Folders: the open profile's own pages.<ul>"
                + "<li><b>Startup and macros</b>: startup mode and macro delay. See <a href=\"topic:options-profile-profile-settings\">Profile Settings</a>.</li>"
                + "<li><b>vJoy</b>: how the profile treats each vJoy device, and its initial values.</li>"
                + "<li><b>Scripts</b>: the profile's scripts. See <a href=\"topic:options-profile-scripts\">Add scripts to a profile</a>.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The line under the search box says how many settings match, or \"Nothing matches\".</li>"
                + "<li>The <b>×</b> and a double-click in the box clear it. <b>Esc</b> clears it and leaves the box.</li>"
                + "<li>The Device Library's folder isn't in Options. You'll find it in <b>Device Library Settings</b>.</li>"
                + "<li>The Device Mapping Editor's settings aren't in Options either. You'll find them in its <b>Edit › Device Map Options…</b>.</li>"
                + "</ul>",
            related: ["options-profile-general", "options-profile-interface", "options-profile-voice-settings", "options-profile-profile-settings", "getting-started-saved-where"]
        },
        {
            id: "options-profile-general",
            section: "Options",
            title: "General options",
            body: "<p>The <b>General</b> section of Options covers startup, devices, vJoy, control from other programs and History. The log settings are on their own page, <b>Logs</b>.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Startup and Tray</b>:<ul>"
                + "<li><b>Start Gremlin-Platforms when Windows starts</b>: opens the program minimized each time you sign in to Windows. It's off at first. See <a href=\"topic:options-profile-start-with-windows\">Start the program with Windows</a>.</li>"
                + "<li><b>Check for updates</b> <a href=\"show:option/Check for updates\">Show me ›</a>: looks online for a new version each time the program starts.</li>"
                + "<li><b>Show What's New after an update</b> <a href=\"show:option/Show What's New after an update\">Show me ›</a>: after an update, a bar under the toolbar tells you and links to what changed. Turn it off if you don't want the bar. The change applies from the next start, and <b>Help › What's New…</b> still lists every version.</li>"
                + "<li><b>Minimize to tray</b>: closing or minimizing the window keeps the program running in the tray. See <a href=\"topic:options-profile-tray\">Keep the program running in the tray</a>.</li>"
                + "<li><b>HidHide</b> isn't set here. To turn it on each time the program starts, use <b>Start Automatically</b> in <b>Tools › Device Setup › HidHide</b> <a href=\"open:tools.hidhide\">Open ›</a>.</li>"
                + "</ul></li>"
                + "<li><b>Devices</b>:<ul>"
                + "<li><b>Device change behavior</b> <a href=\"show:option/Device change behavior\">Show me ›</a>: what happens when a device is plugged in or out while the profile runs.<ul>"
                + "<li><b>Stop</b>: the profile stops.</li>"
                + "<li><b>Ignore</b>: the profile keeps running as it is.</li>"
                + "<li><b>Reload</b> (the default): the profile stops and runs again with the new devices.</li>"
                + "</ul></li>"
                + "<li><b>Refresh axes when the profile starts</b> <a href=\"show:option/Refresh axes when the profile starts\">Show me ›</a>: sends every axis's current position again when you choose <b>Run</b>.</li>"
                + "<li><b>Refresh axis on mode change</b> <a href=\"show:option/Refresh axis on mode change\">Show me ›</a>: does the same when the mode changes.</li>"
                + "</ul></li>"
                + "<li><b>vJoy</b>:<ul>"
                + "<li><b>Keep vJoy devices awake</b> <a href=\"show:option/Keep vJoy devices awake\">Show me ›</a>: while the profile runs, it sends to each vJoy device again after 60 seconds with no change. It's only for older vJoy versions that stop responding when idle, and it's off at first.</li>"
                + "</ul></li>"
                + "<li><b>Control</b>:<ul>"
                + "<li><b>Allow control from other programs</b> <a href=\"show:option/Allow control from other programs\">Show me ›</a>: lets the gremlin-ctl command line and other programs on this PC read and control the program. It's off at first. See <a href=\"topic:getting-started-control\">Control the program from other programs</a>.</li>"
                + "</ul></li>"
                + "<li><b>History</b>:<ul>"
                + "<li><b>Days to keep changes</b> <a href=\"show:option/Days to keep changes\">Show me ›</a>: how long <b>Tools › History</b> keeps each change.</li>"
                + "<li><b>Largest history file (MB)</b> <a href=\"show:option/Largest history file (MB)\">Show me ›</a>: how big the history file may grow.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The program sends an axis you haven't moved since it started as centered until you move it.</li>"
                + "<li>With <b>Keep vJoy devices awake</b> on, Windows counts each send as input. It turns the displays on about once a minute while the profile runs. Leave it off unless your vJoy stops responding.</li>"
                + "<li>A change to <b>Keep vJoy devices awake</b> takes effect the next time you choose <b>Run</b>.</li>"
                + "</ul>",
            related: ["options-profile-options", "options-profile-tray", "options-profile-start-with-windows", "getting-started-control", "tools-hidhide", "tools-history"]
        },
        {
            id: "options-profile-tray",
            section: "Options",
            title: "Keep the program running in the tray",
            body: "<p>With <b>Minimize to tray</b> on, the program keeps running in the Windows system tray when you minimize or close its window. It's off at first.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>General</b>.</li>"
                + "<li>Under <b>Startup and Tray</b>, turn on <b>Minimize to tray</b> <a href=\"show:option/Minimize to tray\">Show me ›</a>.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The tray icon shows one image while the profile is stopped and another while it runs.</li>"
                + "<li>A left click brings the window back as it was: windowed, maximized or full screen.</li>"
                + "<li>A right click opens the <b>tray menu</b>:<ul>"
                + "<li><b>Show Gremlin-Platforms</b> or <b>Hide Gremlin-Platforms</b>: brings the window back or hides it.</li>"
                + "<li><b>Screen Saver Mode</b>: turns Screen Saver Mode on or off. See <a href=\"topic:tools-screen-saver-mode\">Let the screen rest with Screen Saver Mode</a>.</li>"
                + "<li><b>Turn displays off now</b>: turns your monitors off at once. The program ignores mouse movement until the displays are off, and for 2 seconds after.</li>"
                + "<li><b>Run Profile</b> or <b>Stop Profile</b>: runs or stops the profile.</li>"
                + "<li><b>Start with Windows</b>: a checkbox item. See <a href=\"topic:options-profile-start-with-windows\">Start the program with Windows</a>.</li>"
                + "<li><b>Exit Gremlin-Platforms</b>: quits the program.</li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The first time the window's X hides it, a tray notice says the program is still running. The notice appears only once.</li>"
                + "<li>To quit, choose <b>File › Exit</b> <a href=\"show:menu/File/Exit\">Show me ›</a> or <b>Exit Gremlin-Platforms</b> in the tray menu.</li>"
                + "<li>Exit from the tray brings the window back first, so you can answer any question about unsaved changes.</li>"
                + "<li>While it's in the tray, the program closes its pages to give memory back to Windows (<b>Release memory in the tray</b>). They open again when the window comes back. The profile keeps running.</li>"
                + "<li>The Device Bindings page stays open while it has unsaved display edits.</li>"
                + "<li>If Windows brings the window back by itself, for example after a monitor reconnects, the window stays on screen.</li>"
                + "<li>The tray icon comes back by itself if Windows Explorer restarts.</li>"
                + "<li>To start the program straight into the tray, use <code>--start-minimized</code> with Minimize to tray on. See <a href=\"topic:getting-started-command-line\">Start the program from a command line</a>.</li>"
                + "</ul>",
            related: ["options-profile-start-with-windows", "options-profile-general", "getting-started-command-line", "getting-started-run"]
        },
        {
            id: "options-profile-start-with-windows",
            section: "Options",
            title: "Start the program with Windows",
            body: "<p>The program can open by itself each time you sign in to Windows. It's off at first.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>General</b>.</li>"
                + "<li>Under <b>Startup and Tray</b>, turn on <b>Start Gremlin-Platforms when Windows starts</b>.</li>"
                + "<li>Or right-click the tray icon and select <b>Start with Windows</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Both places control the same setting, so a change in one shows in the other.</li>"
                + "<li>At sign-in the program opens minimized and doesn't start the profile.</li>"
                + "<li>With <b>Minimize to tray</b> on, it opens in the tray.</li>"
                + "<li>It needs no administrator permission.</li>"
                + "<li>Windows' own <b>Startup Apps</b> page lists the program while this is on.</li>"
                + "<li>Turning it off, or uninstalling the program, removes it from that list.</li>"
                + "<li>If you turned the program off in Windows' Startup Apps:<ul>"
                + "<li>In Options, the switch shows off with the note <b>Turned off in Windows' Startup Apps</b>.</li>"
                + "<li>In the tray menu, <b>Start with Windows</b> shows cleared.</li>"
                + "<li>Turning it on in either place opens Windows' Startup Apps page, so you can turn it back on there.</li>"
                + "</ul></li>"
                + "</ul>",
            related: ["options-profile-tray", "options-profile-general", "getting-started-command-line"]
        },
        {
            id: "options-profile-interface",
            section: "Options",
            title: "Interface options",
            body: "<p>The <b>Interface</b> section of Options sets how the program looks and how inputs are named. It has two groups: <b>Display</b> (dark mode, size, software drawing and GDI text) and <b>Inputs</b> (input names and input highlighting).</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Dark mode</b> <a href=\"show:option/Dark mode\">Show me ›</a>: dark colors, in every window at once.</li>"
                + "<li><b>UI scale</b> and <b>Ignore Windows display scaling</b>: the size of the program. See <a href=\"topic:options-profile-ui-scale\">Change the size of the program</a>.</li>"
                + "<li><b>Draw with the processor (software)</b> <a href=\"show:option/Draw with the processor (software)\">Show me ›</a>: draws the program with the processor instead of the graphics card. It's off at first.<ul>"
                + "<li>It saves memory while windows are shown, but it uses more processor, and the program keeps more memory while it's in the tray.</li>"
                + "<li>It takes effect the next time the program starts.</li>"
                + "</ul></li>"
                + "<li><b>Draw text with Windows GDI (uses less memory)</b> <a href=\"show:option/Draw text with Windows GDI (uses less memory)\">Show me ›</a>: draws the program's text through Windows GDI (Graphics Device Interface) instead of DirectWrite. It's on at first.<ul>"
                + "<li>It saves memory while the program is in the tray. Text looks the same in most windows.</li>"
                + "<li>It takes effect the next time the program starts.</li>"
                + "</ul></li>"
                + "<li><b>Input names</b> <a href=\"show:option/Input names\">Show me ›</a>: how inputs are named on screen.<ul>"
                + "<li><b>Numerical</b>: the number name, such as \"X Axis\" or \"Button 3\".</li>"
                + "<li><b>Label</b>: the name the program knows for that control on your device model.</li>"
                + "<li><b>Numerical and Label</b>: both. This is the usual choice.</li>"
                + "</ul></li>"
                + "<li><b>Input highlighting</b> <a href=\"show:option/Input highlighting\">Show me ›</a>: using a control selects its input on screen, when that device's page is open.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A control with no known label always shows its number name.</li>"
                + "<li>Editors such as Merge Axis, Dual Axis Deadzone and a script's input setting use the same names. Open editors change at once when you change this setting.</li>"
                + "</ul>",
            related: ["options-profile-ui-scale", "options-profile-options"]
        },
        {
            id: "options-profile-ui-scale",
            section: "Options",
            title: "Change the size of the program",
            body: "<p>The program follows the Windows display scale. To choose its size yourself, turn Windows scaling off for it.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>Interface</b>.</li>"
                + "<li>Turn on <b>Ignore Windows display scaling</b> <a href=\"show:option/Ignore Windows display scaling\">Show me ›</a>.</li>"
                + "<li>A <b>Restart Required</b> box opens. Choose <b>Restart</b> to restart now, <b>Later</b> to use it at the next start, or <b>Cancel</b> to undo the change.</li>"
                + "<li>Drag <b>UI scale</b> <a href=\"show:option/UI scale\">Show me ›</a> to a size from 70% to 200%, in steps of 5.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The program resizes when you let go of the slider. No restart is needed.</li>"
                + "<li>While Windows scaling is on, the UI scale slider is grayed out at 100%.</li>"
                + "<li>At a very large size, some windows can be larger than a small screen, for example at 200% on a 1920 × 1080 screen. Choose a smaller size, or move the window to a larger screen.</li>"
                + "<li>Turning Ignore Windows display scaling off again opens the same box.</li>"
                + "</ul>",
            related: ["options-profile-interface", "options-profile-options"]
        },
        {
            id: "options-profile-add-action-menu",
            section: "Options",
            title: "Choose the actions you can add",
            body: "<p>The <b>Add Action Menu</b> in Options sets which actions the Insert menus and the Binding Flow Editor's <b>Plain actions</b> list offer, and in what order.</p><p>Each action with settings also has its own group: <b>Macro</b>, <b>Change Mode</b>, <b>Double Tap</b>, <b>Smart Toggle</b>, <b>Tempo</b>, <b>Axis Delta</b>, <b>Play Sound</b> and <b>Text to Speech</b>. The <b>Text to Speech</b> group only points to Voice Settings.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>Actions</b>.</li>"
                + "<li>Under <b>Actions offered</b> <a href=\"show:option/Actions offered\">Show me ›</a>, select an action to offer it, or clear its checkbox to leave it out.</li>"
                + "<li>Drag an action by its handle to move it. Actions move only within their own group.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The line under the list says how many actions are offered, for example \"12 of 20 offered\".</li>"
                + "<li><b>Reset to Default</b> offers every action again: Map to vJoy, Macro and Response Curve first, the rest by name.</li>"
                + "<li>Options saves every change right away.</li>"
                + "<li>The rest of the Actions section holds each action's own settings, such as Macro's <b>Default delay</b>.</li>"
                + "</ul>",
            related: ["options-profile-options", "device-bindings-actions-add-action"]
        },
        {
            id: "options-profile-voice-settings",
            section: "Options",
            title: "Choose how Text to Speech sounds",
            body: "<p><b>Voice Settings</b> in Options sets the engine, voice, speed and volume for every Text to Speech action.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>Voice Settings</b>. <a href=\"show:option/Voice settings\">Show me ›</a></li>"
                + "<li>Pick an <b>Engine</b>, then a <b>Voice</b>.</li>"
                + "<li>If a <b>Download</b> button shows, click it. The line under it says what comes from where, how big it is and its license.</li>"
                + "<li>Set <b>Speed</b> and <b>Volume</b>.</li>"
                + "<li>Click <b>Test voice</b> to hear it. Click <b>Stop</b> to end it early.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Windows voices</b> (built in, offline): the voices installed in Windows. Nothing is downloaded or sent. This is the engine you start with.</li>"
                + "<li><b>Piper</b> (offline, download): natural voices that run on this PC. Each voice is one download.</li>"
                + "<li><b>Kokoro</b> (offline, download): natural voices that run on this PC and use more processor time. One download holds every Kokoro voice.</li>"
                + "<li><b>Microsoft online</b> (online): sends each phrase to Microsoft, over the internet, to be spoken. The first time you choose it, a box asks you to confirm. <b>Cancel</b> keeps the engine you had.</li>"
                + "<li><b>Remove</b> deletes the voice's files. When it was the last voice of an engine, the engine's shared files are removed too.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Nothing downloads until you click <b>Download</b>. Only one download runs at a time. <b>Cancel</b> deletes what was fetched, and every file is checked before it is used.</li>"
                + "<li><b>Speed</b> and <b>Volume</b> here are the main settings, and each Text to Speech action's own <b>Rate</b> and <b>Volume</b> adjust them. At Rate 0 and Volume 1.0, an action speaks exactly at these settings. <b>Pitch</b> is set per action, and only Windows voices use it.</li>"
                + "<li>A change applies from the next phrase, even while a profile runs.</li>"
                + "<li><b>Test voice</b> works whether or not the profile is running.</li>"
                + "<li>If the saved voice is no longer offered, the engine's default voice speaks and the <b>Voice</b> row shows <b>(default)</b>.</li>"
                + "<li>If the chosen engine can't speak, a Windows voice speaks the phrase instead. The gray line under the rows says why, such as files not downloaded, no internet, or an error from Microsoft.</li>"
                + "</ul>"
                + "<h4>Credits and licenses</h4>"
                + "<ul>"
                + "<li>The speech engine for Piper and Kokoro is sherpa-onnx (Apache-2.0) with ONNX Runtime (MIT). They are downloaded with the first neural voice.</li>"
                + "<li>Both read words aloud with espeak-ng (GPL-3.0), which is inside the downloaded engine and in each voice's files.</li>"
                + "<li>Kokoro: the Kokoro-82M model and its voices by hexgrad (Apache-2.0).</li>"
                + "<li>Piper voices, by dataset and license:<ul>"
                + "<li><b>Alba</b> (GB): datashare.ed.ac.uk/handle/10283/3270, CC BY 4.0.</li>"
                + "<li><b>Aru</b> (GB): the Liverpool University Acoustics Research Unit speech corpus, liverpool.ac.uk/architecture/research/acoustics-research-unit/speech-corpus, CC BY 4.0.</li>"
                + "<li><b>VCTK</b> (GB): datashare.ed.ac.uk/handle/10283/3443, CC BY 4.0.</li>"
                + "<li><b>Cori</b> (GB, medium and high), <b>John</b>, <b>Kristin</b> and <b>Norman</b> (US): LibriVox recordings, librivox.org, public domain.</li>"
                + "<li><b>Bryce</b> (US): public domain.</li>"
                + "<li><b>LJSpeech</b> (US, medium and high): keithito.com/LJ-Speech-Dataset, public domain.</li>"
                + "<li><b>LibriTTS</b> (US, high): openslr.org/60, CC BY 4.0.</li>"
                + "<li><b>LibriTTS-R</b> (US, medium): openslr.org/141, CC BY 4.0.</li>"
                + "<li><b>Joe</b> (US): github.com/OHF-Voice/voice-datasets, CC0.</li>"
                + "<li><b>Kathleen</b> (US): github.com/rhasspy/dataset-voice-kathleen, CC0.</li>"
                + "<li><b>Reza Ibrahim</b> (US): the Hedayatfar Persian Quran Audio and Ibrahim Walk English Quran Audio datasets by mah92 on huggingface.co, CC0.</li>"
                + "</ul></li>"
                + "<li>The full license texts are in the program's <b>licenses</b> folder.</li>"
                + "</ul>",
            related: ["options-profile-options", "device-bindings-actions-text-to-speech"]
        },
        {
            id: "options-profile-diagnostics",
            section: "Options",
            title: "Log settings",
            body: "<p>The program writes what it does to log files. They help when you report a problem. The <b>Logs</b> section of Options holds every setting that affects log files, and only those.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b> <a href=\"open:tools.options\">Open ›</a>, then <b>Logs</b>.</li>"
                + "<li>Change a setting. It takes effect at once, except the logs folder, which takes effect at the next start.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Logs folder</b> <a href=\"show:option/Logs folder\">Show me ›</a>: where the live log and the diagnostic logs are written. <b>Select</b> picks another folder and <b>Reset</b> puts the default back.</li>"
                + "<li><b>Diagnostic logs</b> <a href=\"show:option/Diagnostic logs\">Show me ›</a>: how much the program writes. It starts at <b>Warning</b>.<ul>"
                + "<li><b>Off</b>: nothing except errors, which still go to system.log.</li>"
                + "<li><b>ALL</b>: the most detail. It also turns on <b>red debug mode</b>, a red frame with the badge <b>DEBUG</b>.</li>"
                + "<li><b>Info</b>: what the program does, without the finest detail.</li>"
                + "<li><b>Warning</b>: only problems and warnings, and the lines <b>Profile started</b> and <b>Profile stopped</b>.</li>"
                + "<li><b>Error</b>: only errors.</li>"
                + "</ul></li>"
                + "<li><b>Log When Not Responding</b> <a href=\"show:option/Log When Not Responding\">Show me ›</a>: when the program freezes for 5 seconds, it writes where it got stuck to system.log. It's off at first.</li>"
                + "<li><b>Each log is up to (MB)</b> <a href=\"show:option/Each log is up to (MB)\">Show me ›</a>: a log that reaches this size is rotated. The full log becomes the newest older copy. From 1 to 1000 MB; 1 at first.</li>"
                + "<li><b>Older copies to keep of each log</b> <a href=\"show:option/Older copies to keep of each log\">Show me ›</a>: the copies are named .1 (newest) to .N. When a log is full, the oldest copy is deleted. From 1 to 10; 1 at first.</li>"
                + "<li><b>Trace file (trace.log) up to (MB)</b> <a href=\"show:option/Trace file (trace.log) up to (MB)\">Show me ›</a>: the trace log has its own size, because it fills much faster. From 1 to 1000 MB; 5 at first.</li>"
                + "<li><b>Crash dumps to keep</b> <a href=\"show:option/Crash dumps to keep\">Show me ›</a>: the newest crash dumps are kept, and when there are more, the oldest is deleted. From 1 to 100; 5 at first.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>All of these take effect at once, apart from the logs folder. A change goes into History.</li>"
                + "<li>Every program log rotates while it is written. These are system.log, user.log, qt.log, crash.log, the Device Helper's log and the Input Tester's log. crash.log rotates at the next start.</li>"
                + "<li>To clear logs by hand, or to see every log file with its size, use <b>Debug › Log Files…</b>. See <a href=\"topic:options-profile-log-files\">Clear log files</a>.</li>"
                + "<li>Log When Not Responding watches the window and the input thread, the part that handles your controls.</li>"
                + "<li>It writes once per freeze, and again when the program responds.</li>"
                + "<li>Your controls keep working while the window is frozen. Only what the window shows waits.</li>"
                + "<li>Diagnostic logs is the same setting as in the <b>Live Log Reader</b>, so a change in one shows in the other.</li>"
                + "<li>A change to the logs folder takes effect at the next start.</li>"
                + "</ul>",
            related: ["options-profile-general", "options-profile-log-files", "tools-live-log"]
        },
        {
            id: "options-profile-log-files",
            section: "Options",
            title: "Clear log files",
            body: "<p>The <b>Log Files</b> window lists the program's log files, its Input Tester logs and its crash dumps, so you can see how big they are. You can clear the ones you don't need.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Debug › Log Files…</b> <a href=\"show:menu/Debug/Log Files\">Show me ›</a>.</li>"
                + "<li>You can also choose <b>Log Files…</b> on the <b>Debug</b> tab or the <b>Trace</b> tab of the <b>Live Log Reader</b> <a href=\"open:debug.liveLog\">Open ›</a>.</li>"
                + "<li>Select the files to clear. <b>Suggested</b> selects the older copies, <b>All</b> selects every file you can clear, and <b>None</b> clears the selection.</li>"
                + "<li>Choose <b>Clear N Logs (X MB)</b> (<b>Clear Logs</b> while nothing is selected), or the red <b>Clear All Logs (X MB)</b>, and answer the question. It names the files and their size, and says you can restore them from the Recycle Bin.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The list, \"Log files (N, X MB)\", has the columns Name, Type, Date, Size and Action. Click a heading to sort.</li>"
                + "<li>The groups are <b>In use by the program now</b>, <b>Older copies</b>, <b>Other logs</b>, <b>Input Tester</b>, <b>Crash dumps</b> and <b>Program records (kept: the program reads them)</b>.</li>"
                + "<li>Every row has <b>Show</b>, which opens File Explorer with that file selected.</li>"
                + "<li>A log the program is writing now has no checkbox, because it can't be deleted. Its <b>Empty</b> button asks \"Empty <i>name</i>?\" first (\"Its lines are removed. The program keeps writing to it.\"), then empties it in place, and the program keeps writing to it.</li>"
                + "<li>Under the list: \"N selected, X MB. Cleared files go to the Recycle Bin.\" <b>Open Logs Folder</b> opens the logs folder, and <b>Cancel</b> closes the window.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>Cleared files go to the Recycle Bin, so nothing is deleted outright. The program asks first.</li>"
                + "<li><b>Program records (kept: the program reads them)</b> are files the program reads back, such as the device history and the start environments. They are listed, locked and can't be selected.</li>"
                + "<li>The window opens on <b>Suggested</b>, and the Suggested button has a blue edge while the selection matches it.</li>"
                + "<li>The sizes and the number of copies are set in <b>Options › Logs</b>. See <a href=\"topic:options-profile-diagnostics\">Log settings</a>.</li>"
                + "</ul>",
            related: ["options-profile-diagnostics", "tools-live-log", "getting-started-save-diagnostics"]
        },
        {
            id: "options-profile-auto-load",
            section: "Options",
            title: "Load a profile automatically for a game",
            body: "<p><b>Auto-load</b> loads and runs the profile you chose for a game, or any other program, when that program comes to the front.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>Profiles</b>.</li>"
                + "<li>Turn on <b>Load profiles automatically</b> <a href=\"show:option/Load profiles automatically\">Show me ›</a>.</li>"
                + "<li>Under <b>Programs and their profiles</b>, choose <b>New Entry</b>.</li>"
                + "<li>On the <b>Program</b> line, choose <b>Running Programs…</b> to pick a running program, or <b>Choose File…</b> to pick its file. You can also type the path in the box or click the pencil button to edit it.</li>"
                + "<li>On the <b>Profile</b> line, choose <b>Choose File…</b> and pick the profile.</li>"
                + "<li>Make sure the row's switch shows <b>On</b>.</li>"
                + "</ol>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The program saves rows as you change them.</li>"
                + "<li>The trash button asks before removing a row that has a program or a profile.<ul>"
                + "<li>A <b>Remove auto-load entry?</b> box asks first. Choose the red <b>Remove Entry</b> to remove it, or <b>Cancel</b> or <b>Esc</b> to keep it.</li>"
                + "<li>You can get it back from <b>Tools › History</b> <a href=\"show:menu/Tools/History\">Show me ›</a>.</li>"
                + "<li>An empty row is removed at once.</li>"
                + "</ul></li>"
                + "<li>A full program path matches that program exactly.</li>"
                + "<li>Other text matches any program whose path contains it. Capital letters don't matter.<ul>"
                + "<li>The text is a regular expression (a search pattern), so you can match several programs with one row.</li>"
                + "<li>A blank or invalid pattern matches nothing. Rows turned off are skipped.</li>"
                + "</ul></li>"
                + "<li>When a game comes back to the front and its profile is already open, the program doesn't load the profile again. If the profile was stopped, it runs.</li>"
                + "<li>Auto-load never switches while you have unsaved changes.<ul>"
                + "<li>Instead it stops the running profile and shows an <b>Auto-load Waited</b> notice, once for that profile.</li>"
                + "<li>Save or discard your changes. It switches the next time the program comes to the front.</li>"
                + "<li>Your unsaved changes aren't lost in the meantime. See <a href=\"topic:device-bindings-actions-safety-net\">Unfinished actions and recovery copies</a>.</li>"
                + "</ul></li>"
                + "<li><b>When a program with no profile comes to the front:</b> <a href=\"show:option/When a program with no profile comes to the front\">Show me ›</a> picks what happens then:<ul>"
                + "<li><b>Stop the profile</b>: the running profile stops.</li>"
                + "<li><b>Keep running</b>: the open profile keeps running.</li>"
                + "<li><b>Load the default profile</b>: the profile in the <b>Default profile</b> row <a href=\"show:option/Default profile\">Show me ›</a> loads and runs. You can use the row only with this choice.</li>"
                + "</ul></li>"
                + "<li>When the chosen profile file is missing, a notice says so once. Then the choice above decides what happens.</li>"
                + "<li>When the default profile file is missing, a notice says so once.</li>"
                + "<li>At start the program still opens the last profile, not the default one. Profiles that Auto-load opens still appear under <b>File › Recent</b>.</li>"
                + "<li>Clicking into this program's own window doesn't count as another program.</li>"
                + "</ul>",
            related: ["options-profile-profile-settings", "getting-started-profiles"]
        },
        {
            id: "options-profile-folders",
            section: "Options",
            title: "Change where files are kept",
            body: "<p>The <b>Folders</b> section of Options shows where the program keeps its files.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>Folders</b>.</li>"
                + "<li>Choose <b>Select</b> beside a folder and pick another folder.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The data folder, and the profiles, modules, scripts, export, plugins and history folders. The row for the history folder ends with \"Takes effect on the next start\".</li>"
                + "<li><b>Reset</b> beside a folder puts the default folder back.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The logs folder is no longer here. It is on the <b>Logs</b> page <a href=\"show:option/Logs folder\">Show me ›</a>.</li>"
                + "<li>If the program can't create or open a folder, it uses the default folder instead.</li>"
                + "</ul>",
            related: ["options-profile-options", "getting-started-saved-where"]
        },
        {
            id: "options-profile-profile-settings",
            section: "Profile",
            title: "Profile Settings",
            body: "<p><b>Profile Settings</b> holds the settings stored in the profile. Save the profile to keep them.</p>"
                + "<h4>How to</h4>"
                + "<ul>"
                + "<li>Choose <b>Tools › Options</b> <a href=\"open:tools.options\">Open ›</a>, or <b>Options</b> on the toolbar.</li>"
                + "<li>On the left, under <b>This profile</b>, pick <b>Startup and macros</b> <a href=\"show:optionpage/startup-macros\">Show me ›</a> or <b>vJoy</b> <a href=\"show:optionpage/vjoy\">Show me ›</a>.</li>"
                + "<li>The strip under the title names the open profile and says \"Saved with the profile (Save Profile)\".</li>"
                + "</ul>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li><b>Startup and macros</b>:<ul>"
                + "<li><b>Startup Mode</b>: the mode the profile opens in, also when auto-load loads it.<ul>"
                + "<li><b>Last Active</b> (the usual choice): the mode the profile last ran in.</li>"
                + "<li>A profile that has never run, or was moved or renamed, opens in the top mode of the Manage Modes list.</li>"
                + "<li>A mode by name: always opens that mode.</li>"
                + "</ul></li>"
                + "<li><b>Macro Default Delay</b>: the pause between macro steps.<ul>"
                + "<li>While <b>Use the Options default (Options › Actions › Macro)</b> is selected, the profile uses <b>Default delay</b> <a href=\"show:option/Default delay\">Show me ›</a> from Options.</li>"
                + "<li>The box is then grayed and shows that value.</li>"
                + "<li>Clear the checkbox to give the profile its own delay.</li>"
                + "</ul></li>"
                + "</ul></li>"
                + "<li><b>vJoy</b>:<ul>"
                + "<li><b>vJoy Behavior</b>: treat each vJoy device as an output (the default) or as an input.<ul>"
                + "<li>A vJoy device set to input is listed with your physical devices.</li>"
                + "<li>The program doesn't offer it in vJoy Initial Values.</li>"
                + "</ul></li>"
                + "<li><b>vJoy Initial Values</b>: the axis values the program sets each time the profile starts. Once you move a physical axis that sends to that vJoy axis, it takes over.<ul>"
                + "<li>Each vJoy device has its own card, with its axes in two columns and values shown to two decimals.</li>"
                + "</ul></li>"
                + "</ul></li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The pages follow the open profile when you load another one.</li>"
                + "<li><b>Run</b> starts in the mode shown in the <b>Mode</b> box. To start somewhere else, change it there. See <a href=\"topic:modes-mode-box\">Choose the mode you edit and run</a>.</li>"
                + "</ul>",
            related: ["modes-mode-box", "modes-manage", "getting-started-profiles"]
        },
        {
            id: "options-profile-scripts",
            section: "Profile",
            title: "Add scripts to a profile",
            body: "<p>Scripts are Python files that run with the profile. They are saved with the profile. Profile Settings holds the profile's other settings; see <a href=\"topic:options-profile-profile-settings\">Profile Settings</a>.</p>"
                + "<h4>How to</h4>"
                + "<ol>"
                + "<li>Choose <b>Tools › Options</b>, then <b>Scripts</b> under <b>This profile</b> <a href=\"show:optionpage/scripts\">Show me ›</a>. The list <b>Scripts in this profile</b> is on the left, and the chosen script's variables are on the right.</li>"
                + "<li>Choose <b>Add Script</b> and pick a .py file. The chooser opens in the folder you last picked a script from.</li>"
                + "<li>Rename the script if you like.</li>"
                + "<li>Set its variables under <b>Variables of</b> and the script's name.</li>"
                + "</ol>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>Each row shows the script's file name, with the script's name in small text under it. Rest the pointer on a row to see its full path, and on its three buttons to see what they do. With no scripts, the list reads \"No scripts yet.\"</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>A script runs on the input thread, the part that handles your controls, so don't touch the program's windows from a script. Use the <code>joy</code>, <code>vjoy</code>, <code>keyboard</code> and <code>osc</code> objects the script is given instead.</li>"
                + "<li>Each script you add gets its own name. You can add the same file more than once.</li>"
                + "<li>The trash button asks first, in a <b>Remove script</b> box.<ul>"
                + "<li>The red <b>Remove Script</b> removes it from the profile; the script file itself isn't deleted.</li>"
                + "<li><b>Cancel</b> or <b>Esc</b> keeps it. You can't undo removing a script.</li>"
                + "</ul></li>"
                + "<li>A script runs only when you've set the variables it requires. The program loads it again each time you choose <b>Run</b>.</li>"
                + "<li>A script inside the scripts folder is saved by its place in that folder. Others keep their full path.</li>"
                + "<li>A script's <code>vjoy</code> object can only use the vJoy outputs selected in their output modules.</li>"
                + "<li>A Keyboard variable reacts to exactly the key you chose. Numpad 1 isn't End, and Numpad Enter isn't Enter.</li>"
                + "<li>A script can use OSC inputs like stick inputs. A new OSC input variable starts with no input chosen.</li>"
                + "<li><code>osc.send</code> sends only to an OSC target by its name, never to a typed host and port.</li>"
                + "<li>It sends nothing and returns False when:<ul>"
                + "<li>OSC output is off, or the profile isn't running;</li>"
                + "<li>there's no target with that name (capitals ignored);</li>"
                + "<li>the address isn't a plain OSC address.</li>"
                + "</ul>The last two also write a warning to user.log.</li>"
                + "<li>A script can change the mode, as the <b>Change Mode</b> action does:<ul>"
                + "<li><code>user_script.switch_mode(name)</code> switches to a mode by its name;</li>"
                + "<li><code>user_script.previous_mode()</code> goes back to the previous mode;</li>"
                + "<li><code>user_script.cycle_modes(names)</code> moves to the next mode in the list.</li>"
                + "</ul>A mode the profile doesn't have isn't switched to.</li>"
                + "</ul>",
            related: ["options-profile-scripts-cant-load", "getting-started-profiles", "home-devices-vjoy-output"]
        },
        {
            id: "options-profile-scripts-cant-load",
            section: "Profile",
            title: "When a script can't load",
            body: "<p>A profile still opens when one of its scripts can't load. For example, the file or a module it needs may be missing, or the script may have an error. The profile won't run until the script loads.</p>"
                + "<h4>What you see</h4>"
                + "<ul>"
                + "<li>The script and its saved settings are kept.</li>"
                + "<li>The <b>Scripts</b> page of Options shows the reason under the script, starting \"Can't load:\".</li>"
                + "<li>When the profile starts, the program tries the script once more. If it still can't load, the profile doesn't run, and an error box names the script and the reason, for example <i>The profile couldn't start. Script 'trim.py' couldn't load: ...</i></li>"
                + "<li>A script whose required settings aren't filled in isn't broken. The program leaves it out, and the rest of the profile runs.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>The reason also goes to the log.</li>"
                + "<li>Fix the script, or remove it from the profile, then choose <b>Run</b> again.</li>"
                + "</ul>",
            related: ["options-profile-scripts", "options-profile-folders"]
        },

        {
            id: "options-profile-q-find-setting",
            section: "Common questions",
            title: "How do I find a setting?",
            body: "<p>Type part of its name in <b>Search options</b> (<b>Ctrl+F</b> in Options). See <a href=\"topic:options-profile-options\">Options</a>.</p>",
            related: ["options-profile-options"]
        },
        {
            id: "options-profile-q-tray",
            section: "Common questions",
            title: "How do I keep the program running when I close the window?",
            body: "<p>Turn on <b>Minimize to tray</b>. See <a href=\"topic:options-profile-tray\">Keep the program running in the tray</a>.</p>",
            related: ["options-profile-tray"]
        },
        {
            id: "options-profile-q-start-with-windows",
            section: "Common questions",
            title: "How do I start the program when Windows starts?",
            body: "<p>Turn on <b>Start Gremlin-Platforms when Windows starts</b> in Options, or select <b>Start with Windows</b> in the tray menu. See <a href=\"topic:options-profile-start-with-windows\">Start the program with Windows</a>.</p>",
            related: ["options-profile-start-with-windows"]
        },
        {
            id: "options-profile-q-auto-load-waited",
            section: "Common questions",
            title: "Why didn't my profile load when my game came to the front?",
            body: "<ul>"
                + "<li>The open profile has unsaved changes. Save or discard them, then bring the game to the front again.</li>"
                + "<li>The profile file is missing.</li>"
                + "<li><b>Load profiles automatically</b> is off, or the game's row is turned off.</li>"
                + "</ul>"
                + "<p>See <a href=\"topic:options-profile-auto-load\">Load a profile automatically for a game</a>.</p>",
            related: ["options-profile-auto-load"]
        },
        {
            id: "options-profile-q-settings-lost",
            section: "Common questions",
            title: "Why didn't my Profile Settings stay?",
            body: "<p>Profile Settings are stored in the profile. Save the profile to keep them. See <a href=\"topic:options-profile-profile-settings\">Profile Settings</a>.</p>",
            related: ["options-profile-profile-settings", "getting-started-saved-where"]
        }
    ]
}
