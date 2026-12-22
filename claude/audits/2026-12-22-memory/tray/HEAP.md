# Tray memory: which code holds the native heap (M-HEAP, 2026-12-22)

Measured by M-HEAP, 08:20 to 08:56. Program: dev 2.0.7 test copies (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`), each in its own test home under `E:\RustBuild\mem\measure\M-HEAP\<run>\home` with a copy of `E:\RustBuild\backup-2026-12-22-devinstall` (made by `tools/memory_parts.py` `prepare_home` / `tools/test_copy.py` `copy_user_data`; program.paths checked before any step; the real data folder was fingerprinted before and after each run and did not change). Windows on DISPLAY5 or DISPLAY6 only.

Session in every run: start, Home page, Device Library opened (5 s) and closed, Device Mapping Editor opened (5 s) and closed, 30 s settle, "shown" row; minimize to the tray (Minimize to tray on), "tray60" row 60 s later, "tray180" row 2 min after that. MiB = 1,048,576 bytes. "Private" = committed private bytes (PrivateUsage); "privWS" = private working set as `memory_parts.measure` counts it.

Raw files (not in git): `E:\RustBuild\mem\measure\M-HEAP\` — `N1..N3\` plain copies (run.jsonl, VMMap `.mmp`, `cdb !heap -s` text), `W1\`, `W2\` heap-snapshot copies (`heap.etl`, `snap-data.txt` from `xperf -a heapsnapshot -data`, `sum.txt`), `themes.json` (grouping below), `A\`, `B\`, `P\` the failed UMDH runs; scripts `run_heap.py`, `heap_wpr.py`, `plain2.py`, `snap_sum.py`, `themes.py`.

## 0. Method, and why UMDH was not used

- UMDH with GFlags `+ust` (set for `gremlin_app.exe` only, each time for about 3 s around one copy's start, then removed) did not work on this Windows build (10.0.26200): every dump said "UMDH didn't find any allocations that have stacks collected ... Stack Trace Database is full", also with a 512 MB and a 4096 MB trace database and with ntdll's public symbols from the local cache `C:\ProgramData\Dbg\sym` (no download was made). `cdb !heap -s` showed the process heap with the low-fragmentation front end (LFH) active and "stack back traces" on; UMDH listed only about 2,500 back-end blocks, all but 7 with no trace. Its own cost was large: private 439-447 MiB in the tray against 153-155 plain (runs A, B).
- Used instead: Windows Performance Recorder heap snapshots (`wpr -snapshotconfig heap -pid <pid> enable` right after the copy started, process lifetime only, no IFEO entry; `wpr -start HeapSnapshot`, `wpr -singlesnapshot heap <pid>` at shown, tray60, tray180; `xperf -a heapsnapshot -data`). Every live heap allocation made after tracking began is listed with its requested size and call stack. Limits: (a) allocations made in the first 1-3 s of the start, before `-pid enable` ran, are not seen; (b) sizes are requested bytes, without heap block overhead; (c) Qt has no .pdb on this PC, so Qt functions are named by the nearest exported symbol (written "~Name"; usually right for Qt's exported classes, approximate for internal functions); our code is named from `gremlin_app.pdb`. Tracking itself costs memory: tracked copies sit at 206-209 MiB private in the tray against 153-155 plain, so process totals come from the plain copies N1-N3.
- GFlags clean-up (required): `gflags /i gremlin_app.exe -ust` and `/tracedb 0` at the end; `GlobalFlag` read back 0x0, then the now-empty `Image File Execution Options\gremlin_app.exe` key (it did not exist before the run) was deleted; read back: gone. Nothing was set for `gremlin_platforms.exe`. WPR: not recording at the end; both `-pid` snapshot configs disabled.
- Side effect to know: during the first +ust attempt (08:22:56 to 08:23:18) another agent's copy started, **M-PRIV `r2` (pid 27684, started 08:22:58)**, so it ran with stack tracing on and its private bytes are inflated (by about +150 to +300 MiB judging by runs A and B). Its figures should be discarded or re-run. Later flag windows were cut to about 3 s and no other copy started inside them (checked by process start times).

## 1. Process figures (plain copies, no tracking)

| What | Private MiB | privWS MiB | n | Spread (private) | Source |
|---|---|---|---|---|---|
| Shown, 30 s after the Editor closed | 389.4 (mean) | 208.8-212.1 | 3 | 387.7-391.4 | N1-N3 `run.jsonl` |
| Tray, 60 s after tray-in | 153.9 (mean) | 15.7-16.2 | 3 | 153.0-155.0 | N1-N3 `run.jsonl` |
| Tray, 30 s after `_heapmin` (HeapCompact of the process heap, run on a thread in our own test copy) | 153.6, 153.0 (no change) | 17.1, 16.6 | 2 | change 0.0 | N2, N3 |
| VMMap Heap (all heaps), shown | 174.8 (mean) | not separable | 3 | 172.7-176.4 | N1-N3 `shown.mmp` |
| VMMap Heap, tray60 | 96.9 (mean) | not separable | 3 | 95.9-98.2 | N1-N3 `tray60.mmp` |
| VMMap Private Data, shown / tray60 | 156.7 / 34.8 | not separable | 3 | 156.0-157.1 / 34.6-34.9 | same |
| Free blocks inside the process heap, tray60 (cdb `!heap -s` "Free") | 49.5 (mean) | n/a | 3 | 47.8-51.3 | N1-N3 `tray60.heap_s.txt` |
| Same, shown | 28.3 (mean) | n/a | 3 | 26.1-30.3 | N1-N3 `shown.heap_s.txt` |

Notes: cdb's own "Commit" for the process heap (125-133 MiB) does not match VMMap's Heap figure (96-98 MiB) and I did not reconcile the two, so the free-block figure is a strong indication, not an exact share of the 97 MiB. `_heapmin` lowered cdb's "Commit" (by 13.6 and 4.2 MiB) but not the process's private bytes or VMMap's Heap, so as a fix it is shown not to work (n=2). For comparison only (other agents, different settle): a fresh start straight to the tray is 105-106 MiB (README); this session (Library and Editor opened once) leaves about 48 MiB more in the tray.

## 2. Live heap allocations by owner (heap snapshots, requested bytes)

Tracked total: shown 68.0-68.2 MiB (156,040-159,064 allocations); tray60 23.1-23.6 MiB (124,807-128,053); tray180 23.1-23.5 (n=2, W1 and W2). Tray60 and tray180 are the same within 0.05 MiB: nothing more is freed after the first minute. Private WS per owner cannot be measured from allocations (n/a in every row).

### 2a. By module (the first module above the C runtime that is not Qt6Core's container code; Qt6Core strings and lists count for the module that asked for them)

| Owner module | Shown MiB (W1 / W2) | Tray MiB (W1 / W2) | Tray frees | n | Source |
|---|---|---|---|---|---|
| Qt6Gui (pictures, fonts, RHI) | 29.9 / 29.4 | 5.9 / 6.0 | about 24 | 2 | `W1\sum.json`, `W2\sum.json`, `themes.json` |
| Graphics drivers / D3D (nvwgf2umx, amdxx64, d3d11, dxgi) | 18.1 / 17.8 | 0.2 / 0.2 | about 18 | 2 | same |
| Qt6Qml (QML engine, types, JavaScript) | 10.2 / 10.0 | 9.5 / 9.4 | about 0.6 | 2 | same |
| gremlin_app (our Rust and C++ code) | 6.7 / 7.0 | 6.5 / 6.7 | about 0.2 | 2 | same |
| Qt6Quick (scene graph, items) | 1.6 / 1.6 | 0.5 / 0.5 | about 1.1 | 2 | same |
| Other Windows DLLs (DirectWrite, combase, ...) | 1.4-1.8 | 0.2-0.6 | about 1.2 | 2 | same |
| Python (python313.dll) | 0 seen | 0 seen | - | 2 | same (its start-up allocations fall in the untracked first seconds; its object memory is not in the heap) |
| C runtime itself | 0 (always attributed to its caller) | 0 | - | 2 | same |

### 2b. By what the memory is (first matching frame anywhere in the stack)

| What | Shown MiB (W1 / W2) | Tray MiB (W1 / W2) | Allocations in tray | n | Source |
|---|---|---|---|---|---|
| Pictures (QImage data, QQuickPixmap) | 18.3 / 18.9 | 0.3 / 0.3 | about 150 | 2 | `themes.json` |
| Graphics driver / D3D | 18.0 / 17.8 | 0.2 / 0.2 | about 600-900 | 2 | same |
| Fonts (an app font file read by QML FontLoader, DirectWrite font data, font engines, kerning) | 7.2 / 7.7 | 5.5 / 5.9 | 2,400-5,500 | 2 | same |
| QML type system and compiled units (QQmlType, property caches, imports, AOT) | 6.0 / 5.6 | 5.4 / 5.0 | 27,000-33,000 | 2 | same |
| Qt RHI / scene graph | 5.3 / 4.2 | 0.4 / 0.4 | about 1,700 | 2 | same |
| Our stall-report export-name cache (`os_win::stall_report`) | 3.6 / 4.3 | 3.6 / 4.2 | 55,000-61,000 | 2 | same; see note 1 |
| QML JavaScript engine (QV4, malloc'd parts; its GC heap is Private Data) | 3.6 / 3.9 | 3.4 / 3.7 | about 2,500 | 2 | same |
| Our library and device data (`gremlin_core` library, device pack, stores) | 1.5 / 1.4 | 1.6 / 1.3 | about 2,700 | 2 | same |
| Our profile XML tree (`gremlin_core::profile_xml`) | 1.3 / 1.3 | 1.2 / 1.2 | 15,000-16,400 | 2 | same |
| Our search index and usages | 0.7 / 0.5 | 0.6 / 0.3 | 4,000-4,600 | 2 | same |
| QML object creation and bindings | 0.6 / 0.6 | 0.3 / 0.4 | about 3,100 | 2 | same |
| Rest of our code | 0.4 / 0.4 | 0.3 / 0.3 | about 2,500 | 2 | same |

Note 1: the export-name cache is filled only when the watchdog writes a stall report (`watchdog.rs:425` → `stall_report::thread_stacks_block` → `sample_native_stack` → `name_address` → `module_exports`, `stall_report.rs:428-497`): the export names of every module on a sampled stack go into the static `EXPORTS` map and stay for the life of the process (about 55,000-61,000 strings, 3.6-4.2 MiB requested, plus about 1 MiB of heap block overhead, estimate). Both tracked copies stalled at start because tracking slowed them (W1 and W2: "stall began: no main-loop tick for 5 s", 4 lines with "stall" each in `system.log`); the plain copies N1-N3 had no stall line, and the user's own `system.log` has no "stall" line either, so in the user's copy this cache is probably absent (unverified). `module_exports` also clones the whole table on every lookup (`found.clone()`, line 439), which makes heap churn during a report.

### 2c. The 15 biggest stacks left in the tray (W1 tray60; W2 matches within 0.1 MiB per stack)

| # | MiB | Allocations | What it is (stack, innermost first) |
|---|---|---|---|
| 1 | 2.34 | 52,816 | Our stall-report cache: `String` clones in `stall_report::name_address` ← `sample_native_stack` ← `thread_stacks_block` ← `watchdog::Shared::watch` (note 1) |
| 2 | 2.00 | 1 | An app font file held in memory: `QIODevice::readAll` ← `QFontDatabase::addApplicationFont` ← `QQuickFontLoader::setSource` (a QML `FontLoader`) |
| 3 | 1.06 | 1 | A system font file's data: `QByteArray` ← `QWindowsFontDatabaseBase` ← DirectWrite `FontFileReference::ReadIntoBuffer` (Qt names approximate) |
| 4 | 0.71 | 15 | Our stall-report cache: the export tables' `Vec`s (same chain as 1) |
| 5 | 0.36 | 1 | Our profile XML reader buffer: `profile_xml::parse_element` ← `read_input` (← `write_filtered`) |
| 6 | 0.35 | 16 | Our stall-report cache: name vectors (same chain as 1) |
| 7 | 0.25 | 1 | An icon pixmap: `QImage` → `QPixmap::convertFromImage` ← `QPixmapIconEngine` (window/tray icon) |
| 8 | 0.23 | 1 | Our library load: `pyjson::json_error_text` ← `pyjson::parse` ← `stores::parse_object` ← `Library::load` (a `Vec<char>` of the text, 4 bytes per character, still held) |
| 9 | 0.20 | 1 | Our search index: `usages::item_usages_in` ← `search_index::profile_rows` |
| 10 | 0.16 | 1,226 | Our profile XML nodes cloned by `test_mode::main_run::read_snapshot` (test mode only; not in the user's copy) |
| 11 | 0.16 | 2,261 | Our profile XML nodes: `profile_xml::Node::clone` ← `read_with_warnings` ← `profile_xml::read` |
| 12 | 0.13 | 1 | Our device library: `device_pack` pictures list ← `library_contents::Contents::read` ← device library work |
| 13 | 0.13 | 1 | QML JavaScript identifier table: `QV4::IdentifierTable::addEntry` |
| 14 | 0.13 | 1 | The same table regrown by the tray release's garbage collection: `IdentifierTable::sweep` ← `MemoryManager::tryForceGCCompletion` ← `gremlin_ui_tray_release` |
| 15 | 0.12 each, 7 stacks (0.84) | 7 | Font engines' metric and kerning arrays: `QFontEngine::loadKerningPairs` / `QWindowsFontEngineDirectWrite::collectMetrics` |

Most of the tray heap is not in big stacks: the QML type system (27,000-33,000 small allocations, 5.0-5.4 MiB) and our profile/library data (about 20,000, 3 MiB) are spread over thousands of stacks of under 0.1 MiB each.

## 3. Shown against tray: what the tray frees and what it keeps

| | MiB | n | Source |
|---|---|---|---|
| Live tracked allocations, shown → tray60 | 68.1 → 23.3 (frees about 45) | 2 | W1, W2 |
| ... freed: pictures 18, graphics drivers 18, scene graph/RHI 3.8-4.9, fonts 1.7, other Windows 1.2, QML types 0.6 | about 44 | 2 | `themes.json` |
| ... kept: fonts 5.5-5.9, QML types 5.0-5.4, stall cache 3.6-4.2 (only after a stall), JavaScript engine 3.4-3.7, our data 3.2-3.8, rest about 1.4 | 23.1-23.6 | 2 | same |
| VMMap Heap, shown → tray60 | 174.8 → 96.9 (gives back about 78) | 3 | N1-N3 |
| Free blocks inside the process heap, shown → tray60 | 28.3 → 49.5 | 3 | N1-N3 cdb |
| VMMap Private Data, shown → tray60 | 156.7 → 34.8 | 3 | N1-N3 |

How the tray heap of about 97 MiB splits (estimate from the rows above, two measuring methods combined): about 50 MiB of free blocks the heap keeps committed after the shown state's pictures, driver and scene-graph allocations are freed (fragmentation: the cdb "external fragmentation" rises from 20-23 % shown to 38-39 % in the tray); about 23 MiB of live allocations made after the first seconds (section 2); the remaining about 24 MiB is allocations made in the first 1-3 s of the start (not tracked: Qt and Python start-up, early program set-up) plus block overhead for about 125,000 blocks (about 2 MiB, estimate). The user's old copy had Heap 77.5 MiB in the tray; it was not measured here.

## 4. What this points to (not approved; for the lead and the user)

1. The largest tray item is heap space that is free but still committed (about 50 MiB of about 97), left after the shown state. HeapCompact (`_heapmin`) does not return it (n=2). Ways to test, each a measuring run, no code change: start a copy with an external manifest that turns on the segment heap (gremlin_app.exe has no embedded manifest, so a `gremlin_app.exe.manifest` with `<heapType>SegmentHeap</heapType>` in a copied app folder would apply; unverified) and compare tray private bytes; or keep the big transient allocations smaller (pictures decoded with `sourceSize`, README option C) so less is freed into fragments. No timing data for either; rough guess 15-25 min per measuring run.
2. Fonts held for the life of the process (5.5-5.9 MiB): the app font loaded by a QML `FontLoader` (2.0 MiB file bytes) and DirectWrite font data (1.1 MiB) are the two biggest single allocations kept in the tray.
3. The stall-report export-name cache (3.6-4.2 MiB, kept forever, plus a full clone per lookup) appears only after a stall; dropping the static cache after each report, or naming addresses without copying whole tables, would remove it. Only matters when a stall happened.
4. Small items in our code: the `Vec<char>` kept from `pyjson::json_error_text` during the library load (0.23 MiB) and the profile XML node clones (about 1.2 MiB) are kept in the tray.
