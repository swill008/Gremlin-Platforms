# NEW-BUILD: live checks of the new build (start flash, idle connection, tray memory) (2026-12-22, 22:36 to 22:53)

Checked by NT-LIVE on test copies of the new dev 2.0.7 build, `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe` (file dated 2026-12-22 22:23). Every copy used a copy of `E:\RustBuild\backup-2026-12-22-devinstall` as its data. The build contains the fixes for START-FLASH (main window made hidden and shown once by the start), FX2-PIPE (a connection the program ends closes its handle at once) and the three memory cuts (segment heap manifest, GDI text, smaller script stacks). Nothing in the program or the deployed folder was changed, and nothing was committed. Units are MiB (1,048,576 bytes). "Private" is committed private bytes (Windows' `PrivateUsage`). "privWS" is the private working set (the part held in RAM). "n" is the number of copies; ranges are lowest to highest.

## Answer in short

| Check | Result | Before the fix |
|---|---|---|
| 1. Start flash, 3 normal starts on DISPLAY5 | **Pass.** In all 3 copies, the main window's first shown rect is its placed rect (3241,2178 to 4884,3175 on DISPLAY5). It never moved while shown, and no shown frame of any window touched DISPLAY1. The logger never had to move a window. | Shown at Qt's automatic place on DISPLAY1 for 232-267 ms, then moved (`START-FLASH.md`) |
| 1. Start flash, `--start-minimized` with Minimize to tray on | **Pass.** In 2 copies, the main window was never shown. It was created hidden at its placed rect and stayed hidden. The tray icon was shown, and `test.read_tray` said trayed. | Shown un-minimized for 315 ms first |
| 2. Idle connection (130 s with no call) | **Pass.** The next send on the idle connection failed as `closed` in 0.0 s. A client without reconnect got its error in 0.0 s. The default client reconnected and answered in 0.004 s, and a new connection answered in 0.002 s. | The request went into a pipe nobody read, and the client waited its full 40 s (`PIPE-IN-TRAY.md`) |
| 3. Tray memory, fresh (60 s in the tray) | **64.6** (64.4-64.8), n=3 | 105.8 today's default; 66.4 in the study's combination copies (`SEGMENT-HEAP.md`) |
| 3. Tray memory, after a session (60 s in the tray) | **87.6** (87.2-88.1), n=3 | 146.8 today's default; 88.4 in the study's combination copies |
| GDI text in use | Confirmed in all 6 memory copies' `system.log` and in every flash copy's | |
| Script stacks set | Confirmed in all 6 copies from the process environment, read with the debugger: `QV4_JS_MAX_STACK_SIZE=1048576`, `QV4_GC_MAX_STACK_SIZE=524288`. **`system.log` has no line for them**, by design (see section 5). | |
| Segment heap | Confirmed in all 6 copies: `PEB.ProcessHeap` + 0x10 = `ddeeddee` | `ffeeffee` (NT heap) on the old default exe |

**Found on the way:** `--test-screen DISPLAY5` matches no screen on this PC. Every copy wrote "Test mode: no screen is called DISPLAY5; windows open at their saved places". The reason is that Qt names the screens by monitor ("CF15T (1)"), not by Windows' device name (section 6). The checks above are not affected, because their tools write the window place into the copy's settings themselves.

## 1. Method and safety

- **Starting copies.** Copies were started only through `tools/test_copy.py`, with `--test-home` and `--test-screen`:
  - the flash runs through `flashlog.py`;
  - the idle check and the memory copies through `tools/memory_parts.py` `Run`.
- **Test homes.** Each copy had its own marked test home under `E:\RustBuild\mem\night\NT-LIVE\` (`flash\<run>`, `idle\idle-1\home`, `mem\runs\<tag>\home`).
- **Folder checks.** `program.paths` was checked before any step: every folder was inside the copy's home or the deploy folder. `test_copy.RealDataGuard` fingerprinted `C:\Users\Stacie\Gremlin Platforms` before and after every copy, and it raised nothing.
- **Screens.** Windows were only on DISPLAY5 and DISPLAY6, never on the main screen. In the memory copies, the screen guard (`memory_parts.ScreenGuard`) moved 0 windows at every read. In the flash runs, the logger moved 0 windows.
- **Load.** At most 2 of my copies ran at once. Free RAM was 36.5-37.0 GB at every start. Every copy was ended with `program.exit` (exit code 0). None had to be killed, and none was left running.

## 2. Start flash (check 1)

`E:\RustBuild\mem\night\NT-LIVE\flashlog.py` is `E:\RustBuild\mem\answers\INV-FLASH\flashlog.py` with two changes:
- its output folder is `E:\RustBuild\mem\night\NT-LIVE\flash`;
- the run also calls `test.read_tray` after `window.list` (used by `min2`).

It was run the same way as before, `flashlog.py <run> DISPLAY5`, with `FLASH_ARGS=--start-minimized` for the minimized runs. How it works:
- It writes the main window's saved place onto DISPLAY5 (logical 3240,2200, 1200 x 760, as `memory_parts.placement` writes it).
- It logs every top-level window of the copy's process every ~4.5 ms: class, title, rect, visible, iconic and owner, on every change, in physical pixels.
- It would have moved any shown window on DISPLAY1 at once (it never needed to).

The mouse was left where it was: at 532,3054 on DISPLAY6 for every run. With the old build, that position put the window at -11,-585 to 1761,596, which is on DISPLAY1. The summary is from `flash_check.py`; times are ms after the process was created.

| Run | Main window created (hidden) | First shown | First shown rect | Rect while shown | Shown frames touching DISPLAY1 | Logger moves |
|---|---|---|---|---|---|---|
| run1 | 1240, 3241,2178 to 4884,3175 (DISPLAY5) | 1254 | 3241,2178 to 4884,3175 | the same one rect throughout | 0 | 0 |
| run2 | 1167, same rect | 1176 | same | the same one rect | 0 | 0 |
| run3 | 1194, same rect | 1204 | same | the same one rect | 0 | 0 |
| min1 (`--start-minimized`) | 1186, same rect | never | none | never shown | 0 | 0 |
| min2 (`--start-minimized`) | 1224, same rect | never | none | never shown; tray `shown: true, trayed: true` | 0 | 0 |

- The placed rect is the program's own place for the saved settings. It is logical 3240,2200, 1300 x 760 after the minimum width, which is 3250,2210 and 1625 x 950 at 125 %, plus the frame. The window is created there while hidden and shown 9-14 ms later without any change.
- `min1` `system.log`: "Start: the main window starts in the tray". In `window.list` the main window is `visible: false`.
- The run1-run3 window lists hold one message popup in the main window. The INV-FLASH runs of the old build had the same popup, so it is not new.

## 3. Idle connection (check 2)

`E:\RustBuild\mem\night\NT-LIVE\idle.py`, copy `idle-1`:
- The main window was placed on DISPLAY6 and minimized to the tray (the long memory runs' case); `test.read_tray` said trayed.
- At T0 three connections each made one `state` call, and all answered in 0.002-0.003 s. The three were a bare pipe connection with no reconnect (`raw`), an `mcp_ctl_client.Client` with `reopen=None` (`plain`), and a normal `mcp_ctl_client.connect` client (`dflt`).
- After 130 s with no call on any connection (22:41:39 to 22:43:49):

| Connection | After 130 s idle | Time |
|---|---|---|
| raw | the send failed: `PipeError` code `closed`, "the other end closed the pipe" | 0.0 s |
| plain (no reconnect) | `StoppedAnswering` | 0.0 s |
| dflt (reconnects once when a send fails as closed) | answered | 0.004 s |
| a new connection | connected in 0.001 s, `state` answered in 0.002 s, `threads.list` in 0.027 s | |

`system.log` has every call (`state -> ok` at 22:43:49 for dflt and the new connection) and no error line. `program.exit` on a fresh connection ended the copy (exit 0).

## 4. Tray memory of the new build (check 3)

`E:\RustBuild\mem\night\NT-LIVE\live_mem.py` is M-SEG's `seg.py` method (`SEGMENT-HEAP.md` section 1), run on the deploy exe as built.
- No Qt switch was set from outside: `QT_QPA_PLATFORM`, `QV4_*` and `QT_LOGGING_RULES` were removed from the environment, so the program's own values apply.
- **Fresh:** start, 30 s settle, read ("shown"), minimize to the tray, 60 s, read.
- **Session:** start, 30 s settle, read. Then the Device Library and the Device Mapping Editor were each opened for 5 s and closed, 30 s settle, read ("shown after session"). Then the tray, 60 s, read.
- Reads are process counters only, with no `perf.memory` breakdown call.
- Rounds, two copies at a time:

| Round | Copies |
|---|---|
| 0 | fresh-1 (DISPLAY5) beside the idle check (DISPLAY6) |
| 1 | ses-1 (DISPLAY5) and ses-2 (DISPLAY6) |
| 2 | ses-3 (DISPLAY5) and fresh-2 (DISPLAY6) |
| 3 | fresh-3 (DISPLAY5) alone |

The rounds ran from 22:41 to 22:50.

| Copy | Shown at start | Shown after session | Tray 60 s (private) | Tray privWS | Threads in tray | Processor in tray (30 s, one core) |
|---|---|---|---|---|---|---|
| fresh-1 | 305.5 | | **64.4** | 13.7 | 21 | 0.26 % |
| fresh-2 | 305.2 | | **64.7** | 18.2 | 22 | 0.94 % |
| fresh-3 | 308.2 | | **64.8** | 13.9 | 22 | 0.47 % |
| ses-1 | 307.2 | 329.6 | **87.6** | 19.8 | 19 | 0.57 % |
| ses-2 | 308.9 | 331.7 | **88.1** | 19.9 | 19 | 0.57 % |
| ses-3 | 306.7 | 329.5 | **87.2** | 14.6 | 19 | 0.47 % |

Against today's figures (mean, with the range in brackets):

| Column | New build (n=3) | Old default exe (`SEGMENT-HEAP.md`) | Study's combination copies (manifest + switches from outside) | New build minus old default |
|---|---|---|---|---|
| Tray fresh | 64.6 (64.4-64.8) | 105.8 (102.8-107.5) | 66.4 (65.3-67.6) | **-41.2** |
| Tray after session | 87.6 (87.2-88.1) | 146.8 (142.5-153.4) | 88.4 (88.0-88.6) | **-59.2** |
| Shown, fresh copies | 306.3 (305.2-308.2) | 339.7 (336.3-341.6) | 308.9 (304.3-317.7) | -33.4 |
| Shown after session | 330.3 (329.5-331.7) | 397.4 (393.7-401.5) | 327.6 (326.9-328.2) | -67.1 |
| privWS in the tray, fresh / after session | 15.3 (13.7-18.2) / 18.1 (14.6-19.9) | 14.9-15.2 / 12.0-12.9 | not given / 18.9-20.4 | |
| Processor in the tray | 0.6 % (0.26-0.94) fresh, 0.5 % (0.47-0.57) session | 0.5 % (0.4-0.6) | 0.7 % (0.4-1.2) | no difference that 30 s windows can show |

- **The built-in cuts give what the study measured.** The tray is 64.6 fresh and 87.6 after a session, against the expected "about 66 and 88". Both are within or just below the combination copies' ranges.
- The debugger attach did not change the figures: the "after_cdb" read was within 0.1 of the tray read in all 6 copies.
- In the tray, privWS is still somewhat higher after a session than the old default (18.1 against 12.0-12.9). The segment-heap study saw the same (its section 3). The committed total is what fell.
- In all 6 copies, `system.log` has 27 lines (fresh) or 49 lines (session). It has no ERROR line and no stall, "not responding", panic or crash line.

## 5. The three cuts, confirmed in each copy

- **GDI text.** Every copy's `system.log` (6 memory copies, 5 flash copies, the idle copy) has "INFO Drawing text with Windows GDI: Options › Interface › Draw text with Windows GDI (uses less memory) is on (Qt platform windows:fontengine=gdi)", followed by "Qt platform: windows". The platform is given as Qt's `-platform` argument, not as `QT_QPA_PLATFORM`: the environment has no `QT_QPA_PLATFORM`.
- **The script stacks.** `native/crates/app/src/script_stacks.rs` (01 S247) sets the two variables without a log line. It writes a line only when a value set from outside wins. So `system.log` cannot confirm them, and none of the copies has a `QV4` line.
  - Instead, the debugger's `!peb` (non-invasive attach, after the tray read) shows the process environment. All 6 copies hold `QV4_JS_MAX_STACK_SIZE=1048576` and `QV4_GC_MAX_STACK_SIZE=524288`.
  - The program sets them through `_wputenv_s` (`gremlin_os_win::process_env::set`), which updates the operating system's block that `!peb` reads, as well as the C runtime's copy that Qt reads.
- **Segment heap.** Each copy was attached with `cdb.exe -pv -p <pid>`, using symbols only from the local cache `C:\ProgramData\Dbg\sym`, with no downloads. The commands were `dt ntdll!_PEB @$peb ProcessHeap` and `dd <heap>+0x10 L1`, then `qd`.
  - All 6 read `ddeeddee` (segment heap). The heaps were at 0x00000165`e2000000, 0x000001c5`9e000000, 0x000002b3`04000000, 0x000001b5`c8000000, 0x0000026f`c4000000 and 0x00000279`b2000000.
  - There is no `gremlin_app.exe.manifest` beside the exe, so the setting comes from the manifest embedded by the build.

## 6. Found on the way: `--test-screen DISPLAYn` never matches a screen here

- **What the copies say.** Every copy (flash, idle and memory) wrote "WARNING Test mode: no screen is called DISPLAY5; windows open at their saved places" (DISPLAY6 for the DISPLAY6 copies).
- **Why.** The names the program has for the screens are Qt's: `screens.list` in `idle-1` gave "LG ULTRAGEAR+", "CF15T (1)", "CF15T (2)" and "LG TV SSCR2", and `start-environments.jsonl` gives the same names. `test_mode/test_home.rs` `is_named` compares the wanted name with the screen's name after stripping `\\.\`. That only works if Qt's name is the device name (`\\.\DISPLAY5`). On this PC, Qt 6 names screens by monitor, so no screen matches. The two side screens are the same model, so the names only differ by "(1)" and "(2)".
- **What it means.** The test-copy part of commit bcb6a77af ("test copies place their windows on the named screen", 13 S136) has no effect on this PC.
  - The tools used here write the place into the copy's settings themselves (`memory_parts.prepare_home`, `flashlog.py`), so their windows were on the side screens.
  - A copy started with `test_copy.start(home, screen="DISPLAY5", copy_from=<user data>)` gets nothing written. Its main window would open at the user's saved place, on DISPLAY1 (the OLED main screen), which is the situation `START-FLASH.md` ("Found on the way") described. Not run here.
  - The new tests in `test_home/tests.rs` pass because they name their fake screens `\\.\DISPLAY1` and `\\.\DISPLAY5` themselves (lines 225-226). The live names never take that form here.
- **Not decided here.** The fix (for example, matching the device name through the screen's native handle) and its spec wording are for the lead.

Two smaller notes:
- When a send fails as `closed` and there is no reconnect, `mcp_ctl_client.Client` reports `StoppedAnswering`, "The program stopped answering; the call may have run". In that case the request never left, so the call did not run. Only clients made with `reopen=None` see this. The normal `connect()` client reconnects (section 3). This is wording in `tools/gremlin_mcp/mcp_ctl_client.py`, not program behaviour.
- One other `gremlin_app.exe` (pid 36836, started 22:45:54, not one of mine) ran for a few minutes during round 1. It was not touched. My copies' pids are in the raw files.

## 7. Unverified points

- The mouse was on DISPLAY6 for every flash run. The mouse-on-DISPLAY1 case was not run (the brief said to leave the mouse where it was). The window is now created at its placed rect before it is shown, so the mouse position should not matter; that is inferred, not measured.
- A maximized saved place was not tested: every run had a normal saved place. Neither was a start with Minimize to tray off and `--start-minimized` (which should show the window minimized).
- The memory figures are for test copies with the backup data and a short session, not the user's own copy after a day of use.

## 8. Raw files (not in git)

All under `E:\RustBuild\mem\night\NT-LIVE\`:
- Scripts: `flashlog.py`, `flash_check.py`, `idle.py`, `live_mem.py`, `rounds.sh`, `summ.py`.
- Flash runs: `flash\<run>.events.jsonl` and `flash\summary.json`.
- Idle check: `idle\idle-1\idle.json`.
- Memory copies: `mem\runs\<tag>\rows.jsonl`, `calls.json` and `cdb.txt`, plus `summary.txt`.
- Copy output: `<tag>.out`.
- Each home's `Gremlin Platforms\logs\system.log`.
