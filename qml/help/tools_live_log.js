// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Live Log Reader topics of the Tools chapter (01 S128). A helper library of
// tools.js: it has no chapter, so index.js leaves it out of the book and tools.js
// joins its topics in reading order.

.pragma library

function topics() {
    return [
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
                + "<li>Below the sticks that are plugged in, the list shows sticks that aren't plugged in but still have trace settings. They are grayed and marked <b>Not connected</b>, and a tool tip gives the last time the program saw each one.</li>"
                + "<li>Clear their checkboxes to remove them. A stick leaves the list when every setting for it is cleared.</li>"
                + "<li>The notes of a heading, such as \"(calls, changes, sticks not hidden)\", are in its tool tip, so the names stay short.</li>"
                + "<li>The list of trace lines has its own scroll bar, in a lane of its own beside the lines.</li>"
                + "<li>The <b>State</b> block shows as one folded line, \"State (N lines) ▸\". Click it to read the lines. trace.log keeps every line.</li>"
                + "<li>The bar at the bottom counts the sticks, \"N plugged in · M not plugged in\", then the controls selected, the lines and \"trace.log X MB of N MB\".</li>"
                + "<li><b>Clear View</b> empties the view but never the file. The tab keeps the last 5000 lines.</li>"
                + "<li><b>Options ▾</b>, at the right end of the tab bar, holds the trace options:<ul>"
                + "<li><b>Axis lines</b> sets how many lines an axis writes a second, from 0.1 to 50 (10 at first). Type a value, then press <b>Enter</b>.</li>"
                + "<li>The sizes of trace.log and its older copies, and the line \"Log file settings: see Options › Logs\". The size trace.log may grow to is <b>Trace file (trace.log) up to (MB)</b> on that page.</li>"
                + "<li><b>Clear Log</b> empties trace.log in place after asking you, and clears the view. It leaves the older copies, trace.log.1 and the rest, alone. It is grayed out while trace.log is empty.</li>"
                + "</ul></li>"
                + "<li><b>Log Files…</b> opens the Log Files window. See <a href=\"topic:options-profile-log-files\">Clear log files</a>.</li>"
                + "</ul>"
                + "<h4>Good to know</h4>"
                + "<ul>"
                + "<li>You can close the Live Log Reader, and tracing keeps running. The red frame shows that it's on.</li>"
                + "<li>Keys on the keyboard aren't traced.</li>"
                + "<li>When you let go of an axis, it always writes its last value. If the file fills too fast, lower <b>Axis lines</b>.</li>"
                + "<li>Tracing is off when the program starts, unless you select <b>Keep tracing on after a restart</b>. The program keeps your selections.</li>"
                + "<li>The lines go to trace.log in the Logs folder. trace.log has its own size. Set it with <b>Trace file (trace.log) up to (MB)</b> on <b>Options › Logs</b> <a href=\"show:option/Trace file (trace.log) up to (MB)\">Show me ›</a>. When it is full, the program keeps as many older copies as \"Older copies to keep of each log\" says on that page; trace.log.1 is the newest older copy.</li>"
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
        }
    ]
}
