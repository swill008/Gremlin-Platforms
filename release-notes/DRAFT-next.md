DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

### ✨ New Features

- **Follow the program's memory on the Trace tab.** The new **Memory** row has four ticks: **Process**, **Windows**, **Breakdown** and **QML objects**. It writes a MEMORY line at each window, page and tray change. A line gives private memory, memory in RAM, graphics memory for each card, threads, handles and processor use. Each window's lines show its pictures, and which of them are decoded bigger than they're shown.

- **See what Qt itself says about memory and speed.** The new **Qt categories** row has **Memory** and **Speed** ticks. Ticked, Qt's own lines go into qt.log. If `QT_LOGGING_RULES` is set outside the program, the row's tip says it overrides the ticks.

- **Draw with the processor.** The new **Draw with the processor (software)** setting, under **Options › Interface**, saves memory while windows are shown. It uses more processor, and the program keeps more memory while it's in the tray. It takes effect after a restart.

- **Less memory in the tray.** The new **Draw text with Windows GDI (uses less memory)** setting, under **Options › Interface**, is on at first. It draws the program's text through Windows GDI (Graphics Device Interface) instead of DirectWrite, which saves memory while the program is in the tray. Text looks the same in most windows. It takes effect after a restart.

- **Memory in the diagnostics zip.** **Save Diagnostics** now includes a Memory section, read when you save.

- **Read the program's memory from outside.** The call `perf.memory` answers the program's memory now. It can add each window, a breakdown by kind, or a memory release with the numbers before and after. The calls `facts.keep` and `facts.compare` keep what the program can read and list the differences. The calls `qml.objects` and `qml.objects.now` count QML objects by type and file.

- **Find memory problems with Qt's tools.** The program can run Qt's QML debug server, with `--qml-debug` or `qml.debug.start`. It's off at first and listens on this PC only. It says so while it's on. `program.restart` can take a checked list of Qt graphics settings, for the next start only.

- **Test graphics savings.** The start options `--release-hidden-graphics` and `--shared-graphics-device` let you try giving back a closed tool window's graphics memory, or drawing every window through one graphics device.

- **Start a test copy that can't touch your files.** The start option `--test-home <folder>` starts a copy that keeps everything in that folder and stays offline. The call `test.paths` shows where each file is kept.

- **Seven new rows on the Trace tab.** **API** follows each control call. **Redraws** counts how often each window draws and warns about a window that draws without input. **Path** says why a binding did or didn't run. **User actions** lists the buttons, menu items, ticks, tabs and shortcuts you use. **System** follows sleep and wake, displays, lock and unlock, Remote Desktop and clock jumps. **Plugin activity** follows each plugin's events and calls. **Files** lists each save of a data file. All start unticked and cost nothing while unticked.

- **Two new Response Times parts.** **Calls per window open** splits each window's opening time into steps. **Startup** splits the program's start into its parts, and works with **Keep tracing on after a restart**.

- **A doctor for the program.** The call `doctor.run` runs a checklist of the program: folders, versions, drivers, plugins, logs, the last run, settings, profile findings and more. Each check answers ok, warning or problem, with what to do. The same list is at the top of README.txt in every diagnostics zip.

- **The program remembers how its last run ended.** If a run didn't end cleanly, the next start writes one warning to system.log. The call `crash.list` lists the crash dumps. Ask `state` whether the last run ended cleanly. Use `program.stacks` to see where every thread is now, and `program.dump` to write a crash dump on request.

- **See what changed on this PC.** The program keeps a short record of devices arriving and leaving and of the PC's set-up at each start. The calls `devices.history` and `env.changes` read them, and `env.events` reads a short list of Windows errors.

- **Control more of the windows.** The calls `window.move`, `window.state`, `screens.list`, `tray.set` and `tray.state` move and change the program's windows and the tray. `window.open` now opens any page or editor by its id.

- **Find slow or stuck parts.** The call `threads.list` now gives each thread's processor time, its timers and the input queue. The call `perf.cpu` names the busiest threads. Use `perf.frames` to count redraws. Use `binding.explain` to see why a binding would or wouldn't run. Use `bindings.stats` to count how often each binding ran.

- **Record and replay a session.** The call `session.record` keeps what was pressed and which calls were made. The call `session.replay` plays it back. The calls `profile.diff` and `history.diff` list what differs between two profiles or two History entries.

- **Check OSC.** `osc.diagnose` reads why a game may not hear OSC: the port, what holds it, the firewall rule and the senders seen.

- **Search the logs.** `log.since` can now search all the logs for a pattern.

- **More in Save Diagnostics.** The dialog lists the files in the zip with their sizes. A privacy check counts the lines that may still hold a user name, computer name, email address, network address, serial number or full path. A new **Windows errors** part adds a short list of Windows errors from the last 7 days. Your computer's name is now replaced by `<computer name>`.

- **QML Debug Server in the Debug menu.** The menu item turns the server on or off with a restart. While it's on, a gold line, **QML debug server on**, shows in the main window and in the Input Tester.

- **The Input Tester takes the memory options.** It now accepts `--qml-debug`, `--qml-census` and `--test-home`, and `--memory-lines` writes its memory figures to tester.log. New start options `--qml-debug-ready` and `--trim-after-close` are for testing.

- **Claude's Gremlin tools.** A self-check, `python -m tools.gremlin_mcp.server --selftest`, and a tool for any call by name. New tools check that every window opens, sweep the UI scales and soak a test copy for hours. Others hunt flaky tests, read a diagnostics zip and read crash dump files.
