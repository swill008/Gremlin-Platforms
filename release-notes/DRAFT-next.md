DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

### ✨ New Features

- **Follow the program's memory on the Trace tab.** The new **Memory** row has four ticks: **Process**, **Windows**, **Breakdown** and **QML objects**. It writes a MEMORY line at each window, page and tray change. A line gives private memory, memory in RAM, graphics memory for each card, threads, handles and processor use. Each window's lines show its pictures, and which of them are decoded bigger than they're shown.

- **See what Qt itself says about memory and speed.** The new **Qt categories** row has **Memory** and **Speed** ticks. Ticked, Qt's own lines go into qt.log. If `QT_LOGGING_RULES` is set outside the program, the row's tip says it overrides the ticks.

- **Draw with the processor.** The new **Draw with the processor (software)** setting, under **Options › Interface**, saves memory while windows are shown. It uses more processor, and the program keeps more memory while it's in the tray. It takes effect after a restart.

- **Memory in the diagnostics zip.** **Save Diagnostics** now includes a Memory section, read when you save.

- **Read the program's memory from outside.** The call `perf.memory` answers the program's memory now. It can add each window, a breakdown by kind, or a memory release with the numbers before and after. The calls `facts.keep` and `facts.compare` keep what the program can read and list the differences. The calls `qml.objects` and `qml.objects.now` count QML objects by type and file.

- **Find memory problems with Qt's tools.** The program can run Qt's QML debug server, with `--qml-debug` or `qml.debug.start`. It's off at first and listens on this PC only. It says so while it's on. `program.restart` can take a checked list of Qt graphics settings, for the next start only.

- **Test graphics savings.** The start options `--release-hidden-graphics` and `--shared-graphics-device` let you try giving back a closed tool window's graphics memory, or drawing every window through one graphics device.

- **Start a test copy that can't touch your files.** The start option `--test-home <folder>` starts a copy that keeps everything in that folder and stays offline. The call `test.paths` shows where each file is kept.
