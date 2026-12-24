# Tools

Scripts for building, packaging, measuring and checking the program. They are
for development, not part of the installer. Run any of them with `--help` to see
its options. Anything that starts the program starts a **test copy**, never
your own copy (see "Test copies" below).

## Build and package

| Script | What it does |
|---|---|
| `package_native.py` | Builds the four programs and lays out the install folder. It keeps the Qt `qmltooling` plugins, so the QML debug server works in every install. |
| `deploy_batch.py` | Makes one batch's program folder and resources folder from the build folder. Never make that folder by hand. |
| `qt_fetch.py`, `fetch_drivers.py`, `collect_licences.py` | Download Qt and the pinned drivers (checked by hash), and write the licence texts. |
| `release_body.py` | Writes the release text from `release-notes/<version>.md`. |
| `pyright_baseline.py` | Checks the Python type errors against the saved baseline. |
| `ci_test_times.py` | Saves how long each test file took in a CI run. |

## Reports and records

| Script | What it does |
|---|---|
| `agent_log.py` | Pipes a command's output to `.agent-logs/<AGENT>.log` and `all.log`. |
| `latency_report.py` | Reads trace.log and system.log and reports input delay per hop. |
| `resolve_freeze.py` | Turns `module+0xoffset` frames in a freeze report into function names and lines, using the matching `.pdb` files. It also reads `.dmp` crash dump files and lists the threads, their stacks named from the symbol files and the wait chain, with no debugger. |
| `bundle_report.py` | Reads a Save Diagnostics zip (`python tools/bundle_report.py <zip>`) and prints a one-page summary: the doctor's list, the previous run, the versions, the environment, the errors and the memory. It can search the zip, and compare two zips. |
| `control_api_reference.py` | Writes `claude/control-api-reference.md` from the saved `help` list, the MCP tool descriptions and the spec. Run it with `--refresh` after a build that changed the calls. |
| `osc_send.py` | Sends OSC messages to the program, for testing. |
| `apply_map_fragments.py` | Applies the program-map fragment files (`claude/program-map/fragments/`) to the pages after a merge, then recounts S and Q. `--check` writes nothing. |
| `count_s_q.py` | Counts the unique S and Q ids per map page and compares them with the README table; `--update-readme` rewrites the table cells. |

## Test copies

`test_copy.py` is the one way to start a test copy and talk to it. A test copy:

- keeps everything in a folder you name, with a test-home marker in it, and never touches your real data folder;
- runs offline, in test mode, with fake drivers, so no real vJoy, HidHide, key or mouse output happens;
- is off-screen unless you name a screen.

```
import test_copy
with test_copy.start(r"E:\RustBuild\mem\me\home") as copy:
    print(copy.call("perf.memory"))
```

- `start(home, *, exe, screen, qt_env, args, copy_from, timeout_s)` starts it with `--test-home`.
- `copy.call(name, args)` makes a control call, and `copy.stop()` ends the copy. The tool only ever stops the copy it started.
- `real_data_fingerprint(folder)` records every file's path, size and time before the start and after the stop. A difference raises `RealDataChanged`. It leaves out what your own running program writes, such as the `logs` folder.
- Put test homes on E:, never on C:.

## Checks and runners

These start a test copy through `test_copy.py`, so they never touch your real data folder. Run any of them with `--help` for its options.

| Script | What it does |
|---|---|
| `open_every_window.py` | Opens and closes every window and page by its open id (`commands` lists them). It fails on a window that doesn't show, a QML error, or a program that stops answering. Run it before the long checks. |
| `ui_scale_sweep.py` | Opens every window at every UI scale on an off-screen test copy and reports text that is cut off. It reads each window with `window.read` details and takes screenshots. |
| `soak.py` | Runs a test copy for hours (opening and closing windows, a Run, inputs). Each round it reads `perf.memory`, `threads.list` and `qml.objects`, and at the end it reports what grew. It is a load run: announce it first, as for any load test. |
| `flake_hunt.py` | `python tools/flake_hunt.py <test> <n>` runs one test n times, alone and under load, and prints the pass rate and the slowest run. |
| `load_guard.py` | Refuses a heavy job when free memory is low or test copies are already running. `run_tests.py` and `flake_hunt.py` use it. |

`test/run_tests.py` also gives each test its part count, so time limits scale with the number of parts.

## The MCP server's self-check

`python -m tools.gremlin_mcp.server --selftest` prints which Python it runs on, its import path and whether the program answers. Use it first when Claude's Gremlin tools stop working. The server also has the tools `gremlin_call` (any call by name), `qt.log`, `hello` and `help`. See `tools/gremlin_mcp/README.md`.

## Measuring memory

| Script | What it does |
|---|---|
| `memory_parts.py` | Starts one test copy, runs a list of steps (open a window, go to the tray, wait, fake input) and records its memory after each step, one JSON line per step. It waits 30 seconds before each reading. It takes `--qt-env NAME=VALUE` sets, and the two graphics start options, and prints one table of savings per set. |
| `qml_leak_check.py` | Opens and closes each window several times and compares. It reports the first round apart, because the program keeps windows hidden after the first open. Says per window which QML types stay alive and whether memory grows each round (a leak) or stays flat (a cache). |
| `qml_profile.py` | Wraps Qt's `qmlprofiler`. It always uses the profiler set alone, with a time limit, and always writes an output file. Presets: `memory`, `speed` and `all`. |
| `qtd_summary.py` | Reads a `.qtd` recording (the qmlprofiler 6.11.2 layout) without Qt Creator: pictures by decoded size, the cost per QML file, the JavaScript heap, and `--diff a.qtd b.qtd` for before and after. |

Recipe for "what stays after I close a window":

1. Start a test copy with `--qml-census` (or select **Memory › QML objects** on the Trace tab).
2. `gremlin-ctl call qml.objects '{"mark": true}'`.
3. Open and close the window a few times, then wait 30 seconds.
4. `gremlin-ctl call perf.memory '{"release": true}'` gives memory before and after a memory release.
5. `gremlin-ctl call qml.objects` lists the types that are still alive since the mark. `qml.objects.now` counts every QML object that exists now.

Memory and speed figures are taken with the profiler set alone, because the other debug services slow the program down. `qml.debug.status` says so in `measuring_note`.

### Script memory, before and after a clean-up

The program's script engine keeps memory until it runs a clean-up. To see how much of the memory is script memory:

1. `gremlin-ctl call perf.memory` and keep the `process.private_bytes` figure.
2. `gremlin-ctl call perf.memory '{"release": true}'`. It runs the memory release and answers `before` and `after`.
3. The difference is what the clean-up gave back. A figure that stays high after the release is held by something else, so use `qml.objects` or the Breakdown next.

To keep a reading, use `gremlin-ctl call facts.keep '{"name": "before"}'`, then `facts.keep` again after your change, and `facts.compare` lists the differences field by field.

## The QML debug server and Qt's own tools

The program can run Qt's QML debug server, with all its services or a named set. It is off at first and never remembered.

- Start a test copy with `--qml-debug` or `--qml-debug=profiler`, or call `qml.debug.start` (a restart; a test copy refuses it).
- It listens on 127.0.0.1 only, at a port the program picks. `qml.debug.status` answers the address. A tool that starts the copy itself can use a local socket with `--qml-debug-transport=local:<name>` instead.
- While it's on, the program writes a warning in system.log and the Live Log, and freeze reports say "QML debugger on".
- A plain `program.restart` starts the program without it.
- Qt's own `-qmljsdebugger` argument is ignored unless `--qml-debug` is given.

`--qt-env NAME=VALUE` (or `qt_env` on `program.restart`) sets one of a checked list of Qt settings for that start only: the render loop, depth and stencil buffers, sampling, the texture atlas and its overlay, sub-allocation, frame latency, the graphics leak check, the disk cache, aggressive script clean-up, import tracing and glyph-cache logging. Any other name is refused. The slow ones are for test copies only.

## The outside kit

Download each one yourself and put it on E:, never on C:. The program doesn't need any of them.

| Tool | Use it for |
|---|---|
| Qt Creator | The only client for the QML debugger, the engine debugger and the inspector. Its profiler also opens `.qtd` recordings: Pixmap Cache, Memory Usage and Scene Graph. Attach to a test copy that runs `--qml-debug`, on the address `qml.debug.status` gives. |
| RenderDoc | Textures and screen buffers per window, which is the biggest cost. Start the test copy from RenderDoc, or inject into it, press F12 for a capture, then read the Resource Inspector. Each window has its own Direct3D 11 device. |
| VMMap | Splits a running process's memory by type (private, heap, stack, image, mapped file). Open it on your running copy, with no restart. |
| RAMMap | Shows system-wide memory by use, so you can tell the program's private memory from shared and cached memory. |
| WinDbg | Memory split from a dump. See the recipe below. |
| Windows Performance Recorder and Analyzer | Heavy. Recorder is part of Windows. Record the Heap and VirtualAlloc profiles for the test copy, then read the `.etl` in the Analyzer. Use it after VMMap and WinDbg. |
| UMDH and GFlags | Native heap snapshots with call stacks. `gflags /i gremlin_app.exe +ust` turns on the stack database, then `umdh -p:<pid> -f:a.txt` twice and `umdh a.txt b.txt` for the difference. GFlags changes a Windows setting, so use it on a test copy and only if a leak survives the census. Then undo it with `gflags /i gremlin_app.exe -ust`. |
| `qmlpreview` | Try a QML fix live. See the recipe below. |

Injection tools (RenderDoc) load their own DLLs into the program. Use them on a test copy only.

### Recipe: try a QML fix live with qmlpreview

For example, a picture that is decoded bigger than it's shown.

1. Start a test copy with `--qml-debug=preview,profiler`.
2. Make a copy of the QML file with the change, such as a smaller `sourceSize` on the picture.
3. Run `qmlpreview.exe` from the Qt `bin` folder (`C:\Qt\6.11.2\msvc2022_64\bin` on this PC), pointing at the copy and the address from `qml.debug.status`. The program loads your file in place of its own.
4. Read `gremlin-ctl call perf.memory '{"windows": true}'` before and after. The window's picture lines show the new decoded size.

You measure the saving before any build. Nothing is written to the program's own QML files.

### Recipe: split the memory from a dump with WinDbg

1. Make a dump of a test copy: Task Manager, **Details**, right-click the process, **Create dump file**.
2. Open the dump in WinDbg (`WinDbgX.exe`), with the `.pdb` files beside the build.
3. `!address -summary` splits virtual memory into heap, mapped and image. `!heap -s` lists each heap's total.
4. Compare with `perf.memory '{"breakdown": true}'`, which gives the same split from inside the program.

Neither tool can name QML objects. For those, use `qml.objects`.
