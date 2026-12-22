# M-USER: the user's own copy (dev 2.0.7, started 08:18), shown then in the tray

Reads only (gremlin-ctl perf.memory {windows, breakdown}, qml.objects.now {top:40}, VMMap). Minimized at 08:21:10 with
ShowWindow(SW_MINIMIZE) on its main window (Minimize to tray: it went hidden). No Trace rows ticked. Copy left in the tray, not restarted.
n = 1 per row (one user copy, one run; the 60 s and 5 min reads are two points on the same run). Spread: not measured (n=1).
Files: E:\RustBuild\mem\measure\M-USER\{shown,tray60,tray5m}{.mmp,-perf.json,-qml.json,-sum.txt}; script reads.sh there.

| What | Private MiB (VMMap) | Private WS MiB | WS MiB | n | Source |
|---|---|---|---|---|---|
| Shown, ~3 min after start (08:21:00) | 371.4 | 183.9 | 304.4 | 1 | shown.mmp, shown-perf.json |
| Tray, 60 s after minimize (08:22:15) | 103.8 | 7.7 | 15.6 | 1 | tray60.mmp |
| Tray, 5 min after minimize (08:26:13) | 104.2 | 43.3 | 59.2 | 1 | tray5m.mmp |
| Old copy in the tray (earlier) | 126.6 | - | - | 1 | user-old-tray.mmp |

perf.memory private_bytes (process.private_bytes) read 376.0 shown, 107.6 at 60 s, 107.9 at 5 min (VMMap and the call agree within 4 MiB).
The private working set rose 7.7 to 43.3 MiB between 60 s and 5 min with no change in private bytes: pages touched again (probably by my own reads and the program's idle work), not new commit.

## By memory type, private MiB (VMMap)

| Type | Shown | Tray 60 s | Tray 5 min | Old tray |
|---|---|---|---|---|
| Heap | 157.8 | 61.0 | 61.4 | 77.5 |
| Private Data | 164.9 | 23.9 | 23.9 | 30.0 |
| Image private | 38.2 | 9.8 | 9.8 | 9.8 |
| Thread Stack | 10.4 | 9.1 | 9.0 | 9.2 |

Tray image private: nvppex.dll 3.7, python313.dll 1.0, gremlin_platforms.exe 0.7, amdxn64.dll 0.6 (same as the old copy; python313.dll is still loaded).

## From perf.memory (breakdown, windows)

| What | Shown | Tray 60 s | Tray 5 min |
|---|---|---|---|
| Process heap committed / allocated (MiB) | 158.5 / 139.6 | 74.2 / 35.3 | 74.2 / 35.2 |
| GPU dedicated (MiB) | 159.7 | 0 | 0 |
| Threads | 90 | 34 | 32 |
| QML objects (qml.objects.now total) | 4863 | 2268 | 2268 |
| Main window | Direct3D 11, own device, 2274x1482, 669 items | not listed | not listed |

## Findings

1. Going to the tray drops private bytes about 268 MiB (371 to 104), and it holds flat from 60 s to 5 min: no creep, no further release.
2. The process heap holds about 39 MiB committed but not allocated in the tray (74.2 committed, 35.3 allocated). That is freed memory the heap has not returned to Windows; it is the largest single piece a release step could reclaim (HeapCompact or a trim). Unverified that it can be returned: fragmentation may prevent it.
3. QML objects in the tray are still 2268 (about 47 % of shown); the leftovers include 156 ThemedMenuItem items x2 and 244 QQuickAccessibleAttached. Something other than the hidden windows keeps them (menus, tool windows hidden not destroyed).
4. Today's copy is 22 MiB lower than the old tray copy (104 vs 126.6): heap 61 vs 77.5, private data 24 vs 30.
5. Thread stacks (9 MiB, 32 threads) and python313.dll are unchanged by the tray.
