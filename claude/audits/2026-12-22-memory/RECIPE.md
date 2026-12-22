# Recipe: Gremlin-Platforms test copies on a side screen, and the memory tool

Written by A-TOOL, 2026-12-22 (03:11-03:25). Tool: `tools/memory_parts.py` (the reusable memory measuring tool; run `python tools/memory_parts.py --help`). Program files used: `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe` (same code as installed 2.0.7). Every figure below was measured; "unverified" marks anything else.

## (a) Exe and environment

- Exe: `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe --test-api`, working folder its own folder.
- Needed, found by the first failed start ("Could not start: qml/Main.qml was not found", `shell/program/paths.rs:16`): `GREMLIN_RESOURCE_DIR=E:\RustBuild\act-stage2-deploy\res` (the deploy folder has `app\` and `res\` side by side, so the search up from the exe never finds `qml\Main.qml`).
- Always: `GREMLIN_TEST_API=1`, `USERPROFILE=<temp home under E:\RustBuild\mem>`, `GREMLIN_OFFLINE=1`, `HTTPS_PROXY=http://127.0.0.1:9`, `QSG_INFO=1` (logs the graphics backend), `TEMP`/`TMP` inside the temp home. Remove `GREMLIN_CTL_ENDPOINT`.
- Off-screen: `QT_QPA_PLATFORM=offscreen` (`platforms\qoffscreen.dll` sits next to the exe, so no `QT_PLUGIN_PATH` is needed). On-screen: `QT_QPA_PLATFORM=windows` (`platforms\qwindows.dll`).
- The control pipe is always on in test mode (`server.rs`, test mode "counts as on"; `endpoint.json` appears in `<home>\Gremlin Platforms\api\`). Client: `tools/gremlin_mcp/mcp_ctl_client.py` `connect(endpoint=...)`.

## (b) Safety, proven from code

Real mode is the one switch that lets real ports act. `core/src/real_mode.rs:25-48`: off by default, `refused()` is true while it is off. `app/src/main.rs:436-443`: `main` calls `real_mode::enable()` only when test mode was NOT requested, so in test mode every real port below refuses. Test mode is on by `--test-api` or `GREMLIN_TEST_API=1` (`test_mode.rs` `requested`).

| Risk | Why it cannot act in test mode (file:line) |
|---|---|
| Second-copy check | skipped, no lock: `shell/instance.rs:60-66`. The user's copy is never asked or closed. |
| Screen Saver Mode display off, screen saver, raw input, hooks | `ssm.rs:55-57` `under_test()` builds the fakes; `NoListener` (`ssm.rs:60`); real calls refuse in `os_win/src/screen_saver_win/win_api.rs:161,180`, `raw_listener.rs:96`, `power_requests.rs:630`, `foreground_watch.rs:25`. |
| Device disable/enable, recover-at-start (`devices.json` journal) | The Device Helper is `NoHelper` (`ssm.rs:85-89`: launch, listen, status all fail "test mode never starts the Device Helper"); `helper_seams.rs:135`, `device_reset.rs:728`, `device_watch_win.rs:319,354` refuse; `Ssm::recover_at_start` (`ssm.rs:522`, `core/src/screen_saver/disabler.rs:349`) therefore has no helper to call. Still deleted from the copy (the user's journal lists devices as "disabled"). |
| Start with Windows (registry Run key) | `tray_wiring.rs:46` uses `ProgramStartup::fake` in test mode; `os_win/src/startup_entry.rs:56` refuses. |
| vJoy | fake driver in test mode (`runtime/mod.rs:387-389`, `Drivers::fakes_with`); `drivers/src/vjoy.rs:99`, `dll.rs:92` refuse the real DLL. |
| ViGEm / Xbox | `xbox_wiring/install.rs:110` (check skipped), `drivers/src/xbox_output.rs:110,131` refuse; desktop opener is a no-op (`xbox_wiring.rs:79-88`). |
| HidHide | start-up apply is skipped for test mode: `shell/program.rs:373-377` passes `off_screen() \|\| test_mode()`, `shell/start_steps.rs:510-514` returns; the driver refuses `drivers/src/hidhide/win.rs:82`; `tool_hosts/hidhide_tool.rs:195,229` use the fake. |
| Tray icon | `tray_wiring.rs:93`: `native = !test_mode && enabled()`, so a tray object exists (read it with `test.read_tray`) but no Windows notification icon is added. |
| Key/mouse output | `os_win/src/sendinput.rs:169` returns when refused; the fake key sender records instead. |
| Network | `os_win/src/http.rs:332,407`, `osc_net.rs:545`, `mdns.rs:253` refuse non-loopback. |
| Plugins | native plugin DLLs refuse (`drivers/src/plugin_dll.rs:137`); plugin file writes go to a test root (`plugin_host/files.rs:225-230`). |
| Restart / launching programs | `shell/startup.rs:149`, `os_win/src/launcher.rs:105,178`, `input_tester_link/real.rs:28` refuse. |

Conclusion: test mode fakes everything dangerous. Nothing found that it does not fake. (Unverified: the exact behaviour of every one of the ~150 control calls; the calls below are the only ones used.)

Never call `ssm.test`, device enable/disable, `pnputil`, `hidhide` tools or anything writing the registry; the tool never does.

Safety steps for a home made from the user's data (done by `--data-from`, `prepare_home` in the tool):
1. Refuse unless the home is inside `E:\RustBuild\mem`, is not on C:, is not the real user profile, and is empty or an old test home (has `gremlin-test-home.marker`).
2. Copy `Gremlin Platforms\*` EXCEPT `api`, `gremlin.lock`, `voices`, `_Old`, `backup`, `logs`, `updates`, `export` and `configuration.json.bak-*`.
3. Delete `screen saver mode\devices.json`.
4. In the copied `configuration.json` set `global/screen-saver-mode/enabled`, `power-off-on`, `screen-saver-on`, `global/general/start-with-windows` and `hidhide-on-start` to False; `global/general/minimize-to-tray` to True (the tray step needs it; an empty home defaults to off); `global/internal/tool-windows` to `{}`. The saved tool-window places in the user's file are on DISPLAY1 (for example x 341 y 587), so they must go.
5. The file stores every value as TEXT ("1105", "False") with `data_type`, `expose`, `properties`. A first try with native JSON values and wrong `expose` made the program ignore them ("Settings with a value that could not be read use their default"). The tool changes only `value` of an existing entry and writes the program's own fields for a new one.
6. Plugins and `scripts` are copied (their native/real parts refuse, see table). Other copied things (profiles, modules, history, tester) are plain data. The user's copy was never touched (pids 28880 and 28072 were running before and after every run).

## (c) Placing the main window on a side screen

- Settings keys in `configuration.json`: `global/internal/window-x`, `window-y`, `window-width`, `window-height`, `window-maximized` (values as text). Proven: the window ended on the chosen screen with the saved size (the minimum is 1300x700 DIP). The coordinates Qt uses for x and y are physical pixel positions of the screen (physical origin plus 40), sizes are device-independent pixels; the tool reads the screens with per-monitor DPI awareness (`monitors()`), so the numbers are not the .NET logical bounds.
- There is NO `window.move` control call; `window.resize` only resizes. `window.set` sets combo boxes, spin boxes and tab bars only.
- Measured, honest limit: the program first shows the main window at Qt's default place (about 1500,360 on DISPLAY1 in physical pixels) and then restores its saved place. The tool's guard thread (polls every 10 ms, `ScreenGuard`) moves any visible window of the copy found on a forbidden screen (default DISPLAY1) to the target screen with `SetWindowPos` on its own pid's windows. In all runs the guard moved one window once; it was at the default place for at most a few tens of ms (the copy's window was never seen on DISPLAY1 in a measurement row). Unverified: that nothing is ever painted there; a flash of a few frames is possible.
- Tool windows (Options, Help, ...) open centred on the main window's screen once `tool-windows` is cleared: every row of every run lists all windows on DISPLAY5 or DISPLAY6 only (`windows[].screen` in the JSON lines).

## (d) Pages and tool windows through the control API

- `commands` lists ids with `"window": true/false`. `window.open {id, wait:true}` opens a window command and `window.list` shows its title (the tool diffs the lists to learn the title); `window.close {window: <title>, wait:true}` closes it (refused for the main window); `window.close_all` closes all but the main window.
- Pages inside the main window (`"window": false`): `command.run {id}` with `view.home`, `view.deviceBindings`, `view.xboxOutput`, `view.layout.*`.
- Window ids used and proven: `tools.options` ("Options"), `tools.deviceMappingEditor`, `help.guide`; others in the list: `tools.vjoyViewer`, `tools.calibration`, `tools.hidhide`, `tools.drivers`, `tools.configureInput`, `tools.configureOutput`, `tools.deviceInfo`, `tools.deviceLibrary`, `tools.devicePack`, `tools.autoMappingTool`, `tools.manageModes`, `tools.search`, `tools.health`, `plugins.window`, `tools.screenSaverMode` (opening the window is safe in test mode; never press its test buttons), `tools.history`, `debug.liveLog`, `help.updates`, `help.whatsNew`, `help.diagnostics`, `help.about`. Only the three above were run.

## (e) Tray in and out, memory release

- No control call enters the tray. In test mode on the windows platform the tool minimizes the copy's own main window (`ShowWindow SW_MINIMIZE` on its pid's window): with "minimize to tray" on, the program hides it and releases the window's graphics (`tray_wiring.rs` `QtTrayMemory`, `release_hidden_graphics`). `test.read_tray` then answers `trayed: true`. Leaving: `ShowWindow SW_RESTORE` on the same window handle; `trayed` becomes false. Both proven (the tool waits up to 10 s for the flag).
- Not possible off-screen (no window handle); the tool prints "tray: not possible off-screen".
- The memory drop on entering the tray is the measured step `tray_in` (figures below).

## (f) Qt 6.11.2 graphics environment

Qt's lines come back through the control call `qt.log` (no `after` = all lines; with `QSG_INFO=1` they include `qt.scenegraph.general` and `qt.rhi.general`), the same lines `logs\qt.log` gets, and the program's output file holds them too. The tool saves them as `<out>.qtlog.txt`.

| Setting | Result (one run each, empty home, DISPLAY6, start row) |
|---|---|
| default | `QRhi with backend D3D11`, adapter 0 `NVIDIA GeForce RTX 4090` |
| `QSG_RHI_BACKEND=d3d12` | D3D12, same adapter; `D3D12Core.dll` loaded |
| `QSG_RHI_BACKEND=opengl` | OpenGL 4.6 `NVIDIA 616.56`; `nvoglv64.dll`, `opengl32.dll` |
| `QSG_RHI_BACKEND=vulkan` | Vulkan; `vulkan-1.dll`, `amdvlk64.dll` loaded (the AMD Vulkan layer) |
| `QT_QUICK_BACKEND=software` | `qt.scenegraph.general: Loading backend software` |
| `QT_D3D_ADAPTER_INDEX=1` (with or without `QSG_RHI_BACKEND=d3d11`) | adapter 1 `AMD Radeon(TM) Graphics` ("using this adapter" follows Adapter 1) |

Adapters on this PC (from the log): 0 NVIDIA GeForce RTX 4090, 1 AMD Radeon(TM) Graphics, 2 Microsoft Basic Render Driver. `Prefer software device: 0` is the default (`QSG_RHI_PREFER_SOFTWARE_RENDERER=1` not tried: unverified). Loaded GPU driver modules are recorded per row (`gpu_modules`).

## (g) Fake stick input at a set rate

`test.plug {name, axes, buttons, hats}` adds a fake stick; the always-present "Test Stick" takes `test.send_input {device:"Test Stick", kind:"axis", id:1, value:-1..1}` (axis ids 1,2,3,6,7,8; buttons true/false; hats [x,y]). The tool step `{"action":"input","rate_hz":60,"seconds":5,"id":1}` sends a sine wave at the given rate (one call per sample; the real rate is limited by the pipe round trip, about 1-2 ms per call). The step runs but was NOT measured in the proof runs (unverified rate achieved; no Run was started).

## Proof runs (repeats and spread)

Settle 3 s (empty home on-screen: 2 s). Figures are MiB; "private" = `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage`; "privWS" = private working set from `K32QueryWorkingSet` pages with share count <= 1.

User data copy, windows platform, DISPLAY5, default D3D11 NVIDIA (n=2 with correct settings; a third earlier run had ignored settings and is not counted):

| Step | Private run 1 / run 2 | privWS run 1 / run 2 |
|---|---|---|
| start | 399.7 / 401.8 | 218.4 / 219.0 |
| open Options | 453.5 / 441.1 | 217.6 / 203.5 |
| open Device Mapping Editor | 693.3 / 696.1 | 373.0 / 374.0 |
| open Help | 748.3 / 752.5 | 400.3 / 396.8 |
| close Options | 702.1 / 713.6 | 384.4 / 391.6 |
| close Device Mapping Editor | 532.2 / 577.1 | 282.9 / 280.6 |
| close Help | 441.0 / 450.4 | 231.4 / 235.3 |
| tray_in | 197.1 / 192.0 | 8.8 / 7.6 |
| tray_out | 450.9 / 450.8 | 187.3 / 189.3 |

Handles 2,303 at start, 5,547 with three windows; threads 107 at start, 323 with three windows (each window adds about 72 threads and 1,080 handles). After closing all three the figures are back near the start row (handles 2,315, threads 108) but private is 41-50 MiB above it.

Empty home, windows platform, DISPLAY6 (n=2, start rows): private 239.2 and 247.1 MiB, privWS 107.1 and 107.4; open three windows 524.5 / 525.7, close all 365.1 / 379.6, tray_in 274.0 / 255.9 (privWS 141.7 / 9.8: the first run had "minimize to tray" off so it only minimized, the second hid to the tray), tray_out 314.1 / 339.1.

Empty home, offscreen (n=2, `home-off`): private 61.1 and 61.2 MiB at start; 107.5 and 107.8 with three windows; 90.3 and 90.5 after closing. Handles 323-327, threads 18 (no GPU, no per-window threads).

Graphics variants, empty home start row only, n=1 each (private MiB): D3D11 NVIDIA about 240 (default, n=2), D3D12 396.5, OpenGL 345.4, Vulkan 445.6, software 94.7, D3D11 AMD adapter 1 184.7-185.4 (two runs: `--rhi d3d11 --adapter 1` and `--adapter 1`). These are single start-row figures; the spread of the repeated default runs is under 4% at start but the open-window rows move by up to 45 MiB between runs (close Device Mapping Editor 532.2 vs 577.1), so differences under about 50 MiB between configurations are not proven.

Raw lines: `E:\RustBuild\mem\A-TOOL\*.jsonl`, Qt logs `*.qtlog.txt`.

## Tool command lines

```
cd /e/RustBuild/wt/act-stage2
PYTHONUNBUFFERED=1 python tools/memory_parts.py --home E:/RustBuild/mem/<NAME>/home --data-from E:/RustBuild/backup-2026-12-21-release --platform windows --screen DISPLAY5 --steps <steps.json> --settle 3 --out E:/RustBuild/mem/<NAME>/run.jsonl 2>&1 | python tools/agent_log.py <NAME>
PYTHONUNBUFFERED=1 python tools/memory_parts.py --home E:/RustBuild/mem/<NAME>/home --platform offscreen --steps <steps.json> --out E:/RustBuild/mem/<NAME>/run.jsonl 2>&1 | python tools/agent_log.py <NAME>
```
Add `--rhi d3d11|d3d12|opengl|vulkan`, `--adapter N`, `--software`, `--keep-open` (leaves the copy running and prints its pid; stop it by that pid). Step files used: `E:\RustBuild\mem\A-TOOL\steps-on.json` (open 3, close 3, tray in, tray out) and `steps-3win.json`.
