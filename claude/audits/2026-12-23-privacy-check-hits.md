# Save Diagnostics privacy check: what the hits are (2026-12-23, tour list T2)

The user's dialog said Full path 1225 and Network address 2. Three agents looked into it:
- PRIV-CODE read the code.
- PRIV-RUN ran a test copy without the logs.
- PRIV-RUN2 ran a test copy with a copy of the user's logs: support.bundle, then the check ported to Python (E:\RustBuild\mem\priv\scan2.py), which reproduced the program's count exactly.

## Cause of the false hits (PRIV-CODE)

- The check runs after the scrub (ui/src/backends/diagnostics/preview.rs).
- `neutral()` (os_win/src/privacy_check.rs:263-277) turns placeholders such as <user name> into a control character, and that ends the path scan (:474). So `C:\Users\<user name>\AppData\Local\Programs\Gremlin-Platforms\…` is checked as just `C:\Users\`.
- The allowed install folder is the real, unscrubbed `current_exe().parent()` (:89-94), so it can't match scrubbed text anyway.
- The folder scrub misses paths written with doubled backslashes inside JSON strings (configuration.json:616), so those keep only the name replacement.

## The test copy's counts (with the user's logs)

The test copy counted full_path 6765 and network_address 2. The test copy's user folder is its test home, so the user's own C:\Users\<name> paths were only name-scrubbed there, and every one of them was cut and flagged.
Leaving those out, which is what happens on the user's own PC, the run predicts 1224 hits. The user's dialog said 1225.

| Class | Hits in the test copy | Files | Should S240 flag it? |
|---|---|---|---|
| C:\Users\<user name>\AppData\Local\Programs\Gremlin-Platforms (install folder), path cut to 'C:\Users\' by the control c | 5381 | qt.log.1 2713, qt-before-2026-12-22.log 2588, tester/tester.log 31, system-before-2026-12-22.log.1 26, trace.log.1 15, qt.log 4, vjoy_instal | NO (install folder is allowed). Flagged only because the check runs on the scrub |
| C:\Users\<user name>\AppData\Local\Temp (cut to 'C:\Users\') | 79 | system-before-2026-12-22.log.1 67, configuration.json 6, system.log 4, vjoy_install.log 2 | NO (inside the C: user folder; S240 flags only paths outside <user folder>) |
| C:\Users\<user name>\AppData\Local\Programs\Python\Python313 (old Python crash tracebacks, cut to 'C:\Users\') | 42 | crash.log 42 | NO (inside the C: user folder) |
| C:\Users\<user name>\Gremlin Platforms (the real data folder, not scrubbed to <data folder> because in the test copy the | 38 | logs-before-2026-12-22.txt 32, system-before-2026-12-22.log.1 6 | NO (data folder) |
| C:\Users\<user name>\ other (config line 616, JSON-escaped Input Tester path) | 1 | settings/configuration.json 616 | NO (install folder) |
| E:\Users\<user name>\... (Desktop, Documents\GitHub\Gremlin-Platforms source tree; cut to 'E:\Users\') | 1134 | qt-before-2026-12-22.log 542, qt.log.1 542, crash.log 32, tester/tester.log 15, configuration.json 3 | YES: E: is outside <user folder>, <data folder>, <Device Library folder> and is  |
| E:\Claude\claude\s\...\scratchpad (window.screenshot paths in old system log) | 26 | system-before-2026-12-22.log.1 26 | YES (outside all three folders) |
| E:\GuiCheck\LIVE\shots | 23 | system-before-2026-12-22.log.1 23 | YES |
| E:\RustBuild\mem (Qt pipeline cache paths of earlier test copies) | 15 | qt.log 10, qt.log.1 5 | YES |
| C:\ProgramData\Microsoft\Windows\Start Menu (vJoy installer log) | 8 | vjoy_install.log 8 | YES (outside the three folders and not Windows or Program Files) |
| E:\RustBuild\plg-deploy | 4 | qt-before-2026-12-22.log 2, qt.log.1 2 | YES |
| E:\ExportCheck\shots | 4 | system-before-2026-12-22.log.1 4 | YES |
| E:\RustBuild\act-stage2-deploy | 3 | qt.log.1 2, qt.log 1 | YES |
| E:\RustBuild\off-shots | 3 | system-before-2026-12-22.log.1 3 | YES |
| D:\StarCitizen (game folder inside the Input Tester entry, config line 616) | 2 | settings/configuration.json 616 | YES (D: is outside all three folders) |
| E:\RustBuild\tmp and E:\RustBuild\cfg-shots | 2 | system-before-2026-12-22.log 1, system-before-2026-12-22.log.1 1 | YES |

## Network address (2)

Both are false hits in vjoy_install.log lines 136-137: "Version of our file: 1.0.0.0" and "Version of existing file: 1.0.0.0". The version guard from to-do 243 only knows the words version, ver, v, build and release when they come straight before the number; here the word before it is "file".

## Other notes

- The older copies (.1 and -before- files) give 6600 of the test copy's 6765 hits. Of the user's real ~1225, about 1,140 are in qt-before-2026-12-22.log and qt.log.1 (mostly the user's own E:\Users\<name>\Documents\GitHub paths), so Suggested (T14) removes most of them (an estimate, not measured).
- The program lists at most 200 places (PLACES_CAP), so the dialog and the API can't show them all.
- Bundling took 82 s with the old logs, an 8.8 MB zip, which is more than the control client's 40 s timeout (see T1).
