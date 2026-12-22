# Memory trace: options and recommended package (planning study)

Study by P-DESIGN, 2026-12-22, read-only, 04:00 onward. Planning only: nothing here is approved, built or in the spec. It is built from the four studies in this folder (`TRACE-ARCH.md`, `QT-APIS.md`, `WIN-APIS.md`, `UPSTREAM.md`) and the measurements in `claude/audits/2026-12-22-memory/` (`README.md`, `M1-graphics.md`, `M2-windows.md`, `GPU.md`, `OWNERS.md`). File and line references come from those studies unless said otherwise; anything not checked is marked "unverified". Paths are under `E:\RustBuild\wt\act-stage2\`; `N` = `native/crates`.

Words used: **private bytes** is the memory only this program has committed (Windows' PrivateUsage). **Private RAM** is the private working set: the part of that memory actually held in RAM (Task Manager's "Memory" column). **Graphics memory** is video memory the graphics card holds for this program; it is mostly not counted in private bytes. **Exact** means a number Windows or Qt counts; **calculated** means arithmetic on exact numbers (for example a difference); **estimate** means it rests on an assumption (for example how many screen buffers a window has).

## 0. Why the tool is needed (the facts it must explain)

- Each top-level window draws with its own Direct3D 11 (D3D11) graphics device, so each open tool window costs 40 to 110 MiB, the Device Mapping Editor 180 to 240 (`README.md` section 2, `M2-windows.md`).
- The main window costs about 240 MiB only while visible (344 visible against 105 in the tray), and a big window on the 5K2K screen starts at 540 against 347 for a smaller one (`M1-graphics.md`).
- About 90-99 MiB is tied to the modules folder only while it is drawn; the cause is unknown (`README.md` section 2, option D).
- The Device Mapping Editor decodes pictures at full size (7.1-7.6 MB each, `OWNERS.md` section 1).
- The user's own copy is 70-100 MiB above any test copy and both graphics drivers (NVIDIA and AMD) are loaded although its window is on an NVIDIA screen; neither is explained (`GPU.md` item 5, `README.md` option E).
- Today the program has no memory reader at all (`WIN-APIS.md`: only `VirtualQuery` for stall reports, `N/os_win/src/stall_report.rs:38`). Every figure above came from an outside tool (`tools/memory_parts.py`) on test copies, never from the user's own running copy.

## 1. Depth tiers (each builds on the one before)

### Tier 1: process level (what the whole program uses, and when it changes)

**What it shows.** One MEMORY line per event and per sample period, for example:

```
04:12:03.120  Device Mapping Editor  MEMORY  window opened · private 586.2 MiB (+212.4) · private RAM 402.0 (+150.1) · graphics NVIDIA 165.0 / AMD 22.7 (+0.0) · threads 179 (+72) · handles 2316 · GDI 54 · USER 61 · drivers NVIDIA, AMD · processor 3 % · up 6 h 31 min
04:12:33.120  Device Mapping Editor  MEMORY  window opened, after 30 s · private 548.0 MiB (-38.2) ...
```

Events: a tool window opened (after its first frame, because the D3D11 device is made at first draw), a tool window closed (after the memory release has run), a page loaded or unloaded, tray in and tray out (after the tray release), and the release itself (before and after). Between events, a sample every N seconds writes a line only when something moved, plus a full line now and then. Each line carries the change since the line before, so "what stays after closing" is read straight off the trace.

**How exact.**
- Private bytes, private RAM, working set, commit charge: exact, from `GetProcessMemoryInfo` with `PROCESS_MEMORY_COUNTERS_EX2` (`WIN-APIS.md` row 1; Windows SDK `um/psapi.h:120`, struct `:501-516`). Private RAM here is Windows' own counter, which replaces the page-count method `tools/memory_parts.py:105-115` used.
- Handles, GDI objects (drawing objects) and USER objects (windows, menus): exact counts, `GetProcessHandleCount` (`um/processthreadsapi.h:912`) and `GetGuiResources` (`um/winuser.h:12521`).
- Threads: exact count from a ToolHelp snapshot (feature already on).
- Graphics memory per card: exact per-process counters, either the Performance Data Helper (PDH) counters "GPU Process Memory" (the same source as Task Manager and as the audit's figures, `WIN-APIS.md` row 5, `um/pdh.h:323-427`) or DirectX Graphics Infrastructure (DXGI) `IDXGIAdapter3::QueryVideoMemoryInfo` (`shared/dxgi1_4.h:1341`). Windows gives this per card, never per window (`WIN-APIS.md` item 9). Question 5 picks the source.
- Graphics drivers loaded (NVIDIA, AMD): exact, from the module list (names starting `nv`, `amdxx`, `atidxx`, as in `GPU.md` item 2). Written only when it changes. This answers the AMD question in `GPU.md` item 5 on the user's own copy.
- Processor use and uptime: exact (`GetProcessTimes`; processor percent is calculated over the period). Added because the speed and processor cost of software drawing were never measured (`M1-graphics.md`, "Unverified").
- The change since the last line: calculated. A window's own cost: calculated, as the difference across its open and close. The audit shows settling takes up to 30 s (`README.md`: tray rows 200-212 at 13 s, 105 at 30 s), so a second "after 30 s" line per event is proposed (question 4).

**Where it hooks in.**
- New Windows reader: `N/os_win/src/memory.rs` (new file), with features `Win32_System_ProcessStatus` and (for PDH) `Win32_System_Performance` added in `native/Cargo.toml:64-100`; it needs the same local unsafe allow as `stall_report.rs` (attribute unverified, `WIN-APIS.md`).
- New Tracer part: `N/core/src/trace_memory.rs` (new file, because `trace_response.rs` is 1,103 lines and `trace_window.rs` 1,099 against the 1,500 limit): the switch, the sampler started and stopped like `timing_sync()` (`N/core/src/trace_timing.rs:328`), the line text and the change threshold. Sampler on `gremlin_core::threads::repeat` (`N/core/src/threads.rs:236,380`), so it shows in `threads.list` and the test clock steps it.
- Row plumbing (the seven places of `TRACE-ARCH.md` section 1): `N/core/src/trace/switches.rs:165-220` (setter), `:338` `categories()` and `:378` `set_category()`; `N/core/src/trace/options.rs:22-75` and `storage.rs:161-205` (saved tick); `N/core/src/trace.rs:44-55` (point `MEMORY`); emit function copied from `N/core/src/trace/lines.rs:377-396`; `N/ui/src/trace_window.rs:22-33` (POINTS) and `:417-470` (tree row); `N/ui/src/trace_model.rs:195-205` (invokable); `qml/LiveLogTrace.qml:484-503` (row kind).
- Event calls, beside the existing window trace calls: `N/ui/src/window_trace_model.rs` WindowTrace slots (~100-170) for windows and pages (`qml/PageLoader.qml:16-24` already reports pages there), `qml/helpers.js:108-116` close handler and `:123` first frame, `N/ui/src/window_trace.cpp:114-130` (`release_unused`) and `:370-375` (tray release done), `N/app/src/tray_host.rs:171-175`.

**Cost.** Ticked: one counter read is an estimated 5-20 microseconds (`WIN-APIS.md` row 1); the PDH collect an estimated 1-10 ms on the sampler thread, never on the window thread; the module list an estimated 1-3 ms, only at events. Unticked: zero. No timer exists, no Windows call is made, no file is touched; each event call is one atomic load and a return (the rule "off means off", 01 S205). All costs are estimates, not timed.

**Risks.** Low. Public Windows calls only; no Qt call. The tracer lock is never held during a Windows read (`TRACE-ARCH.md` section 6). Counter names for PDH must use the English names (`PdhAddEnglishCounterW`), or a non-English Windows breaks them. The DXGI route might load a card's driver into the program just by asking it (unverified), which would distort the very AMD question it should answer; PDH reads no adapter (question 5).

### Tier 2: per window (what each window holds)

**What it shows.** At each window event (and on request), one line per open top-level window, with picture lines under it:

```
MEMORY  Device Mapping Editor: own graphics device · D3D11 on DISPLAY2 (NVIDIA) · drawn 2953x1789 px · screen buffers about 40 MiB (estimate: 2953 x 1789 x 4 bytes x 2) · 3,412 items, 18 pictures, 402 texts · pictures decoded 61.3 MiB, 5 decoded bigger than shown
MEMORY    picture modules/vkb_evo_r/axis_xy.png · decoded 1408x1408 (7.6 MiB) · shown 600x600 · decoded bigger than shown
```

**How exact.**
- Graphics interface in use (D3D11, software): exact, `QSGRendererInterface::graphicsApi()` (`QT-APIS.md` row 5, public).
- Own graphics device or shared: exact, by comparing the device pointer each window returns from `QSGRendererInterface::getResource(window, DeviceResource)` (`qsgrendererinterface.h:84`, public). This is the fact behind the 130-220 MiB per window, and it proves the later "one shared device" fix when it lands.
- Screen and card per window: exact (Qt screen name, mapped to the card with the display list the audit used, `GPU.md` section 1).
- Drawn size in physical pixels: exact (window size x device pixel ratio). Swap chain (screen buffer) bytes: estimate, because Qt has no buffer-count getter (`QT-APIS.md` row 3); size x 4 bytes (8 for high dynamic range) x an assumed 2 buffers, labelled "estimate".
- Item, picture and text counts: exact, a walk of the window's item tree (`QQuickItem::childItems`, `qquickitem.h:191`, public).
- Pictures: file (exact), decoded size (exact: the Image's loaded size; whether reading `sourceSize` returns it when unset is unverified, `implicitWidth/Height` is the fallback), decoded bytes (calculated: width x height x 4, the same method as `OWNERS.md`), shown size (exact: painted size x device pixel ratio), and the flag "decoded bigger than shown" (calculated: decoded more than twice the shown area). A picture used by several items is counted once per file, since Qt's picture cache shares it.
- Textures: not countable as a total (Qt has no list of a device's resources, `QT-APIS.md` row 6). Left out; the picture lines are the useful part.

**Where it hooks in.** A new C++ function beside `gremlin_ui_wt_read` (`N/ui/src/window_trace.cpp:245`), in a new file (for example `N/ui/src/memory_walk.cpp`, name unverified) so `window_trace.cpp` (393 lines) stays one subject; called on the main thread from the same events as Tier 1. The device pointer is read through `getResource`, which Qt documents for the render thread (`QT-APIS.md` row 1); whether reading the pointer on the main thread is safe is unverified, so the first build reads it in a `beforeRendering` callback once per window and keeps it.

**Cost.** Ticked: the item walk is proportional to the number of items; with a few thousand items it is an estimated 1-5 ms on the main thread (unverified), so it runs only at events and on request, never on the period timer, and its own time is written on the line so a slow walk shows itself. Unticked: zero (no walk, no callback connected).

**Risks.** Public Qt APIs only, so a Qt upgrade is low risk. Main-thread work must stay short (S205's 100 ms step limit). Render-thread reads need care (only the device pointer, once).

### Tier 3: inside the engines (what kind of memory, and whose)

**What it shows.** On request only (a "breakdown"), because it costs tens of milliseconds:
- Memory by kind: private, mapped and image (program files) committed bytes, exact, from a `VirtualQuery` walk (`um/memoryapi.h:101`, `WIN-APIS.md` row 3). This is the part that explains the unexplained 447 MiB "mapped" of the user's copy (`GPU.md` section 4).
- Top modules: committed image bytes per loaded file (Qt, NVIDIA and AMD drivers, the Python runtime), exact, with `GetMappedFileNameW` (`um/psapi.h:294`). Optionally the resident part per module with `QueryWorkingSetEx` (exact, 10-40 ms estimated).
- Process heaps: committed and allocated bytes per Windows heap, exact, `GetProcessHeaps` + `HeapSummary` (`um/heapapi.h:181,166`). Heaps have no owner names; only the process heap can be named (the C runtime and the Rust allocator use it, unless a custom Rust allocator is set: unverified).
- QML script heap (used and free): exact, but only through Qt's private `QV4::MemoryManager` (`qv4mm_p.h:247`, `getAllocatedMem` `:396`), reached through `QJSEngine::handle()` (`qjsengine.h:327`) and a member whose name is unverified. One heap for the whole program, not per window.
- Qt's picture cache total and glyph caches: **not readable** in the shipped Qt (`QQuickPixmapCache` is `Q_AUTOTEST_EXPORT`, `qquickpixmapcache_p.h:45`; glyph cache access path unverified, `QT-APIS.md` rows 9, 13). Tier 2's picture sum is the stand-in.

**Where it hooks in.** `N/os_win/src/memory.rs` (walk, modules, heaps; run off the window thread on the sampler's thread); for the script heap, one C++ wrapper file in `N/ui/src/` linked to `Qt6::QmlPrivate`.

**Cost.** Ticked: an estimated 10-60 ms per breakdown, off the window thread; `HeapSummary` locks each heap for an estimated 10-100 microseconds, a brief pause for other threads. Unticked: zero.

**Risks.** The walk, modules and heaps use public Windows calls: low risk. The script heap uses a private Qt header that may change in any Qt minor release; a Qt upgrade could break the build in that one file.

### Tier 4: attribution (what each device module and page costs)

**What it shows.** Per page: the change at each page load and unload, already given by Tier 1's event lines (calculated). Per device module: items, pictures and decoded picture bytes summed for each device, using a tag on the per-device QML pieces (for example a property naming the device on the Home card, the Device Bindings rows and the editor faces), grouped in Tier 2's walk. Counts and picture bytes are exact; MiB per device is only an estimate by difference, because memory is not labelled by owner.

**Where it hooks in.** Tier 2's walk plus a tag in each per-device QML delegate (`qml/StatusCard.qml`, `qml/DeviceThumb.qml`, the Device Bindings rows, `qml/RigDrawItem.qml`; the full list is unverified).

**Cost.** Ticked: as Tier 2. Unticked: zero (a QML property costs nothing measurable).

**Risks.** Wide: it touches many QML files and needs a guard test that every per-device piece has the tag (the "design for change" rule). It answers the modules question only partly (counts, not bytes); the modules investigation being traced now may answer it sooner.

## 2. "While we are here" extras (each its own option)

**E1. `perf.memory` control API read and a Memory section in Save Diagnostics. Recommended.**
`perf.memory {breakdown?, windows?}` answers a fresh read now (Tier 1 numbers, Tier 2's window list if `windows`, Tier 3 if `breakdown`) plus the trace's recent MEMORY lines and `sampling: true|false`, patterned on `perf.response` (13 S89). Save Diagnostics gets a "Memory" section through `tracer.register_snapshot("Memory", provider)` (`N/app/src/trace_program.rs:40-43` pattern, `control.rs:157`). This lets a support bundle from any user carry the numbers. Files: new `N/app/src/shell/diag_calls/perf_memory.rs` (name unverified), `diag_calls/register.rs` (help), `N/app/src/diag_source.rs:266-329` (snapshot is enough; no new zip file), `native/crates/ctl` words, `tools/gremlin_mcp/server.py` (unverified whether the MCP lists perf calls).

**E2. Leak check (open and close each window N rounds, report what stays). Recommended as a client script, not as program code.**
`window.open` / `window.close` and (with E1) `perf.memory` already exist, so the check is a script: `tools/memory_parts.py` rewired to read `perf.memory` from the program instead of measuring from outside, with the safety fix `README.md` asks for (rewrite every real data-folder path) and a 30 s settle. The audit's M2 run did this by hand (`M2-windows.md`). Program code would add a test-mode call for no gain. Upstream added a unit test for one leak (66bb24777, `UPSTREAM.md`); ours would cover every window.

**E3. Memory budget warning line. Not recommended now.**
There is no sound threshold: the same program starts at 347 or 540 MiB depending on window size (`M1-graphics.md`), so a fixed budget would either never fire or fire on a big screen. A "growth" warning (private bytes rising for an hour with no window change) is the useful form, but the 15-minute input test showed no growth (+0.2 MiB, `M4-growth.md`); wait for Tier 1 data from the user's copy first.

**E4. Snapshot and compare (before/after). Recommended, through the API only.**
`perf.memory {mark: "A"}` keeps one read under a name (at most a few, in memory, only while asked); `perf.memory {compare: "A"}` answers the differences field by field, per window, and per module if Tier 3 is on. Also written as a MEMORY line, so it shows in the Trace tab. A Mark button in the Trace tab would need a picture first (image-first rule); not proposed.

**E5. Small graph in the Trace tab. Not recommended.**
The Trace tab is a line view; a graph adds a new drawn piece (itself memory, and a picture to approve first) for numbers the lines and `perf.memory` already give. A graph can be drawn from the lines outside the program when wanted.

**E6. Per-window processor time next to memory. Process total recommended (inside Tier 1); per window not recommended.**
Process processor time is exact and cheap and is on the Tier 1 line. Per window it is not separable: the main thread does every window's QML work, and only the render thread is per window; which render thread belongs to which window is unverified. A per-window figure would mislead.

**E7. "Release now" read. Recommended, through the API only.**
`perf.memory {release: true}` runs the existing `release_unused` (`N/ui/src/window_trace.cpp:114-130`, S199) and answers the read before and after. It shows how much is garbage that can be freed against memory that is in use (the same test upstream's `gc.collect` after a profile change gives, 9fb7147b3). It does not trim the working set (that slows the next use). Small: it reuses the release owner.

**E8. Screen and card per window. Recommended (inside Tier 2).** The facts say windows on an AMD screen load the second driver stack (`GPU.md` item 2); writing each window's screen and card makes that visible at once.

## 3. Per tier and extra: files, spec, tests, effort, upstream

Effort is quoted from `claude/timings.md` "Rules of thumb": agent fix / feature / docs, 3-8 min per agent, Rust fixes without cargo 1-4 min, Opus new shared owner or feature 10-16 min (line 11); merge of N branches ~4 min plus the compile check ~4 min, plus 5-20 min per compile or test fix (line 16, row 3033). Upstream: `UPSTREAM.md` found no memory diagnostics or tracing in upstream develop or R13 (no tracemalloc, memory_info, psutil or per-window counter); "none" below means that.

| Piece | Files (language) | Spec page and draft | Test that fails without it | Effort (kind) | Upstream |
|---|---|---|---|---|---|
| Tier 1 | `os_win/src/memory.rs` new, `Cargo.toml` (Rust); `core/src/trace_memory.rs` new, `trace/switches.rs`, `options.rs`, `storage.rs`, `trace.rs`, `lines.rs` (Rust); `ui/src/trace_window.rs`, `trace_model.rs`, `window_trace_model.rs` (Rust); `window_trace.cpp` (C++); `LiveLogTrace.qml`, `helpers.js` (QML/JS); `app/src/tray_host.rs` (Rust) | 01: new S214 (draft below), S146 row list, S148 point list; 14 map rows for the new files | core: `memory_row_off_reads_nothing` (fake source counts 0 reads while unticked or Tracing off); `ticked_memory_samples_every_period_and_writes_only_changes` (test clock); `window_closed_writes_the_change_since_the_last_line`; `tests.rs:191` and `:787` updated to name the row; os_win: `own_process_counters_are_read` (private bytes over 0, private RAM not over working set) | 4 agents in parallel: core part Opus 10-16 min (new shared owner); os_win reader, row plumbing, event hooks 1-4 min each (Rust without cargo); spec/map/Help 3-8 min | none |
| Tier 2 | new `ui/src/memory_walk.cpp` + header (C++), its ffi (Rust) | 01: S214 second paragraph | Qt off-screen test (assert offscreen first): a window with a 400x400 picture shown at 100x100 lists decoded 400x400, shown 100x100, "decoded bigger than shown", and the exact item count; a second window reports its own device (or "software" off-screen) | 1 Opus agent 10-16 min (new feature, C++) | none |
| Tier 3 walk, modules, heaps | `os_win/src/memory.rs` (Rust) | 01: S214 third paragraph | `breakdown_by_kind_sums_to_the_walk` and `the_program_file_is_in_the_module_list` | 1 agent 3-8 min | none |
| Tier 3 script heap | new C++ wrapper + CMake link to `Qt6::QmlPrivate` | 01: S214 note "private Qt part" | reads a used size over 0 after a script runs | Opus 10-16 min plus likely one compile fix 5-20 min | none |
| Tier 4 | Tier 2 walk + tags in per-device QML (4+ files, unverified list) | 01 S214 + 03 note | tagged-piece guard test; walk groups two tagged devices correctly | 2-3 agents 3-8 min each | none (66bb24777 counts reused selection models, closest idea) |
| E1 | `diag_calls/perf_memory.rs` new, `register.rs`, `diag_source.rs` or `trace_program.rs` (Rust), `ctl` words, `qml/help/tools.js` | 13: new S131 (draft below); 01 S132 one clause | `perf_memory_answers_now_and_says_whether_it_samples`; Save Diagnostics snapshot text has a "Memory" section | 1 agent 3-8 min | none |
| E2 | `tools/memory_parts.py` (Python tool, not program code) | none (a tool) | a dry run against a fake pipe names every window | 1 agent 3-8 min | 66bb24777 adds one leak unit test |
| E4 | same file as E1 | 13 S131 second sentence | `mark_then_compare_answers_the_differences` | 1-4 min (with E1's agent) | none |
| E6 | inside Tier 1 | inside S214 | `processor_percent_is_over_the_period` (fake times) | inside Tier 1 | none |
| E7 | same file as E1 (calls the existing release owner) | 13 S131; 01 S199 one clause | `release_read_answers_before_and_after` | 1-4 min (with E1's agent) | 9fb7147b3 (`gc.collect` after a profile change) |
| E8 | inside Tier 2 | inside S214 | the off-screen test names the screen | inside Tier 2 | none |
| E3, E5 | not proposed | none | none | none | none |

**Draft spec statements (wording for the user to approve; next free numbers unverified).**

- 01 **S214 Memory.** The Trace tab has a **Memory** row under Timing, beside Response Times, with three ticks, all unticked by default: **Process** (every 10 s, a MEMORY line when private bytes or private RAM moved by 1 MiB or more or a count changed, and a full line every minute; and one line at each window opened after its first frame, window closed after the memory release, page loaded or unloaded, tray in and out, and memory release, each with the change since the line before, and again 30 s after the event: private bytes, private RAM, graphics memory per card, threads, handles, GDI and USER objects, the graphics drivers loaded, processor use and uptime); **Windows** (at the same events, one line per open window: own or shared graphics device, graphics interface, screen and card, drawn size, screen buffers (an estimate, so marked), items, pictures and texts, and one line per picture with its file, decoded and shown sizes and "decoded bigger than shown"); **Breakdown** (on request: memory by kind and by program file, and the heaps). Off means off: nothing is read, sampled or kept unless Tracing is on and the tick is on. Point **MEMORY**. It is a reusable measuring tool under S205's rule, permanent, so no TMP entry.
- 13 **S131 `perf.memory {windows?, breakdown?, mark?, compare?, release?}`** (R) answers a memory read made now (the Process numbers; the Windows list and the Breakdown when asked), the recent MEMORY lines and `sampling: true|false`; a one-off read on request is not sampling, so it answers with the row unticked (question 2). `mark` keeps a read under a name; `compare` answers the differences from it. `release: true` runs the memory release (01 S199) and answers before and after. Save Diagnostics (01 S132) has a Memory section with the same read.

## 4. Recommended package

**Tier 1 + Tier 2 + Tier 3's walk, modules and heaps (no private Qt part) + E1 + E4 + E6 + E7 + E8, with E2 as a tool script.** Not now: Tier 3's script heap (private Qt header), Tier 4 (wide, and the modules study may answer it first), E3 and E5.

Why: Tier 1 alone already answers "what stays after closing" and the AMD driver question on the user's own copy; Tier 2 names the per-window device and the oversized pictures, the two biggest known costs; Tier 3's walk explains "mapped" and driver files, the only part of the user's extra 70-100 MiB the audit could not reach. All of it uses public Windows and Qt calls, so a Qt upgrade does not break it.

**How deep it reaches.** Rust core (the Tracer row, sampler and line format), os_win (the Windows reads), the C++ shim in the ui crate (the per-window walk, called on the main thread), three QML/JS call sites plus the Trace tab row (`LiveLogTrace.qml`, `helpers.js`, events through the existing `windowTrace` object), the app crate (tray events, Save Diagnostics snapshot, `perf.memory`), and the spec, map and Help. It does not touch the input thread, the device drivers, vJoy or ViGEm, the outputs, or the action plugins.

**Split (contract first, one owner per file), 7 agents in parallel:**

| Agent | Files | Job | Effort (timings.md kind) |
|---|---|---|---|
| MEM-CORE (Opus) | `core/src/trace_memory.rs`, `trace/switches.rs`, `options.rs`, `storage.rs`, `trace.rs`, `lines.rs`, core tests | row, sampler, lines, `MemorySource` trait (the contract) | 10-16 min (Opus new shared owner) |
| MEM-WIN | `os_win/src/memory.rs`, `Cargo.toml` features | Tier 1 counters, GPU per card, drivers, Tier 3 walk/modules/heaps | 3-8 min (agent feature) |
| MEM-WALK (Opus) | `ui/src/memory_walk.cpp` + header + ffi, off-screen test | Tier 2 + E8 | 10-16 min (Opus new feature) |
| MEM-ROW | `ui/src/trace_window.rs`, `trace_model.rs`, `qml/LiveLogTrace.qml`, ui tests | the three ticks on the tab | 1-4 min (Rust without cargo) |
| MEM-HOOKS | `ui/src/window_trace_model.rs`, `window_trace.cpp`, `qml/helpers.js`, `app/src/tray_host.rs` | event calls | 1-4 min (Rust without cargo) |
| MEM-API | `diag_calls/perf_memory.rs`, `register.rs`, `trace_program.rs`, ctl words | E1, E4, E7 | 3-8 min (agent feature) |
| MEM-DOCS | 01, 13, 14 map pages, `qml/help/tools.js`, `claude/control-api-reference.md`, `tools/memory_parts.py` (E2) | spec, map, Help, tool script | 3-8 min (agent docs) |

**End to end** (sums of `timings.md` rows): agents in parallel 10-16 min (bounded by the two Opus agents) + merge ~4 min and compile check ~4 min (line 16, row 3033) + one likely compile fix 5-20 min (agents do not run cargo; line 16) + end build and checks about 20 min (end build 12 min, row 3157; the 2.0.7 build-and-checks row 3205 took 19 min) + dev install about 2-5 min (row 3195: 2 min; rows 2921/2943: 3-5 min). **Total about 40-70 min**, about 45 min when no compile fix is needed. A first live read on the user's copy afterwards: no timing data yet; rough guess 5 min.

Tier 1 alone (if the user prefers it): agents 10-16 min + merge/compile 8 min + build/checks 20 + install 2-5 = about 40-50 min, so Tiers 2-3 add little wall time because their agents run at the same time.

## 5. Open questions for the user

1. **How deep should the memory trace go?**
   The tiers build on each other; agents run at the same time, so deeper adds little time but more code to keep.
   - a) Tier 1 + Tier 2 + Tier 3's walk, modules and heaps, public Windows and Qt calls only (recommended: answers what stays after closing, the per-window device, oversized pictures, the AMD driver and the "mapped" memory; about 40-70 min).
   - b) Tier 1 only (process numbers at each event; about 40-50 min).
   - c) Everything, including the QML script heap (private Qt header, may break on a Qt upgrade) and Tier 4 per-device tags (many QML files).

2. **Should a one-off read on request work with the row unticked?**
   S205's "off means off" forbids sampling with the row off. A read the user asks for (Save Diagnostics, `perf.memory`) is not sampling.
   - a) Yes: one-off reads on request work unticked; periodic samples and event lines only when ticked (recommended: support bundles carry the numbers without the user having traced first).
   - b) No: nothing at all unless ticked; `perf.memory` answers `sampling: false` and no numbers.

3. **How often should the Process tick sample between events?**
   - a) Every 10 s, a line only when something moved by 1 MiB or a count changed, and a full line every minute (recommended: like Timing's one line per 10 s, S179; keeps trace.log small).
   - b) Every second (closer view of spikes; more lines).
   - c) Events only, no timer.

4. **Should each event get a second line after it settles?**
   The audit found memory still falling 13-30 s after a close or tray change (`README.md` section 2).
   - a) Yes, one more line 30 s after each event, dropped if another event comes first (recommended: the first line shows the spike, the second what stays).
   - b) No, one line per event.

5. **Where should the graphics memory per card come from?**
   - a) Windows' "GPU Process Memory" performance counters (recommended: the same numbers as Task Manager and the audit; they read no graphics card, so measuring cannot itself load the AMD driver; an estimated 1-10 ms per read on the sampler thread).
   - b) DirectX's `QueryVideoMemoryInfo` (cheaper, an estimated 5-30 microseconds, but it opens each card, which might load that card's driver into the program: unverified, and that would spoil the AMD question).

6. **One row with three ticks, or one tick?**
   - a) A **Memory** row with three ticks, Process, Windows and Breakdown, all unticked (recommended: each costs only when ticked, like Response Times' parts).
   - b) One **Memory** tick for everything.

7. **Extras through the control API: which ones?**
   - a) `perf.memory` with a Memory section in Save Diagnostics, mark and compare, and "release now" (E1, E4, E7) (recommended: small, one agent, the same file).
   - b) Only `perf.memory` and Save Diagnostics (E1).
   - c) None now.

8. **The leak check (open and close each window several times, report what stays): how?**
   - a) A tool script (`tools/memory_parts.py` rewired to `perf.memory`, with its data-folder safety fix) (recommended: the control API already opens and closes windows; no program code).
   - b) A test-mode call inside the program.
   - c) Not now.

9. **Per-device attribution for the modules question (Tier 4): now or later?**
   - a) Later, after Tier 1-2 lines and the running modules investigation (recommended: per-page differences come free with Tier 1; tagging touches many QML files).
   - b) Now, with a tag on every per-device QML piece and a guard test.

10. **The budget warning and the Trace tab graph (E3, E5): leave them out?**
   - a) Leave both out for now (recommended: no sound threshold exists, since window size alone moves the start from 347 to 540 MiB; a graph needs a picture first and repeats what the lines show).
   - b) Add a growth warning (private bytes rising for an hour with no window change).
   - c) Add the graph (picture first).

Start 04:00, end recorded in the report (date +%H:%M).
