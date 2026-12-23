# Smaller QML stacks: what could go wrong (STACK-CHECK, 2026-12-22, 19:04-19:11)

The change: `QV4_JS_MAX_STACK_SIZE=1048576` (1 MiB, Qt's usual 4 MB) and `QV4_GC_MAX_STACK_SIZE=524288` (512 KiB, about 2 MB), about 4.5 MiB less committed in the tray.

## Short answer

- Ordinary recursion: no change. Both builds stop at the same depth (about 1455 calls, a call-depth limit, not the stack size).
- The one thing that fails earlier: a call that passes a huge list of arguments (`Math.min.apply(null, list)` with 500,000 entries): small stacks throw a catchable `RangeError: Array too large for apply()`, default stacks run it. 100,000 entries work with both. Our QML has exactly one such call (`qml/rig_groups.js:278`, a rig group's id list, tens of entries).
- Garbage-collector (GC) stack: Qt does `qFatal` (the program ends) when its mark stack is full, but it first drains in steps near the limit. A 5,000,000-object linked list and a 1,000,000-entry array of nested objects did not reach it with the 512 KiB stack.
- The two test copies, run through every window, showed no difference in any log.

## 1. Our QML and JavaScript (static, qml/, qml/*.js, theme/, comments stripped, braces matched)

Functions that call themselves (6 found):

| Function | File | Depth it can reach |
|---|---|---|
| `styleDefault` | `qml/rig_style.js:94` | 2 |
| `defineFromMenu` | `theme/Gremlin/Menus/commands.js:182` | menu nesting, a few levels |
| `_readMenu` | `qml/ShortcutList.qml:59` | menu nesting, a few levels |
| `_find` | `qml/RigLayersPanel.qml:789` | depth of the item tree |
| `_loading` | `qml/RigRenderer.qml:363` | depth of the item tree |
| `startExport` | `qml/DialogDevicePack.qml:295` | not recursion: it passes itself as a confirm callback, runs later |

Item trees are tens of levels. Nothing walks a profile recursively in JavaScript. The only `apply`/spread of a list: `Math.min.apply(null, ids)` (`qml/rig_groups.js:278`). `JSON.parse`/`stringify` appear 121 times; they run in Qt's C++ (their recursion uses the C++ stack, not the script stack; this is Qt's design, not checked here).

## 2. Runs (dev 2.0.7, `E:\RustBuild\act-stage2-deploy`, data copy of `backup-2026-12-22-devinstall`, test homes in `E:\RustBuild\mem\answers\STACK-CHECK\`)

Heaviest path: `test profile Gremlin Platforms.xml` (257 KB, the larger of the two profiles) loaded; then, twice in a row, every menu command in the window audit list opened (not the NOT_RUN ones: file pickers, Explorer, updates, Input Tester, Save Diagnostics = `help.diagnostics` is a native save picker, so Save Diagnostics was NOT run), including Device Mapping Editor, Device Library, Options, Help, History, Health, Search, Plugins; each window read with details, then closed; then Run start and stop. Small copy: both variables set; default copy: neither set. The driver is `drv.py` there (`small-steps.log`, `default-steps.log`).

Result: identical. `system.log` has 604 lines in each and the diff after removing times and paths is empty; `qt.log` has the same two lines in each (the start marker and a `hasUnsavedWork` message at exit that both builds print); no RangeError, "stack", "overrun", crash or warning in either; same 10 harmless API errors in both (closing hidden windows that are not separate windows). The real-data check passed on every stop.

Not run: Save Diagnostics (native picker). A profile larger than 257 KB was not available.

Proof that the variables take effect: a patched copy of the QML (`res-probe`, a copy of the deploy `res`, only `qml/Main.qml` changed, with a timer running probes) on both settings:

| Probe | Default stacks | Small stacks |
|---|---|---|
| Plain recursion until Qt stops it | 1455 calls, `RangeError: Maximum call stack size exceeded.` | 1457 calls, same error |
| Recursion with 4 locals and 4 arguments per call | 1455, same error | 1457, same error |
| `Math.min.apply(null, list)`, 10,000 / 100,000 entries | ok / ok | ok / ok |
| same, 500,000 entries | ok | `RangeError: Array too large for apply().` |
| Linked list 100,000 / 1,000,000 / 5,000,000 objects, then `gc()` | ok | ok |
| Array of 1,000,000 objects, each holding another, then `gc()` | ok | ok |

These probes ran off-screen (no screen named, so no window drew anywhere); the script stack does not depend on drawing. The error is thrown inside QML, so a JavaScript `try/catch` sees it; uncaught it is a QML warning in `qt.log` and the handler stops.

## 3. What Qt does when the GC stack is full

`qv4mmdefs_p.h` (Qt 6.11.2, `MarkStack::push`): when the stack passes a soft limit, `push` drains the stack recursively (up to 64 steps over the space between soft and hard limit). Only when the stack reaches the hard limit does it call `qFatal("GC mark stack overrun. Either simplify your application or increase QV4_GC_MAX_STACK_SIZE")`, which ends the program at once (no catch, no log line from us, a crash).

The script stack is different: `hasJsStackOverflow()` (`qv4engine_p.h`) turns into the catchable `RangeError`.

## What could go wrong, how likely, how it would show

1. A QML call with an enormous argument list (tens of thousands or more) fails: `RangeError: Array too large for apply()` in `qt.log`. Likelihood: very low; one `apply` in the program, with a short list. Shows as that one handler not finishing.
2. The GC mark stack fills: the program ends at once, no message in our logs (the text goes to Qt's output). Needs a huge pointer graph at once (the probes with 5,000,000 linked objects and a 1,000,000 wide array did not reach it with the 512 KiB stack). Likelihood: very low for a joystick-mapper UI; our largest models are hundreds of rows. Not proven impossible: the limit was not found.
3. Deep script recursion: unchanged, the call-depth limit (about 1455) hit first in both.

Not verified: the Qt default sizes (4 MB and about 2 MB) are the task's figures; the headers do not state them. The default call-depth limit is the same in both settings, so the sizes were not the binding limit in the recursion probes.
