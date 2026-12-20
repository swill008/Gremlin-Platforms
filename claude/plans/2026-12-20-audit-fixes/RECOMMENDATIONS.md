# Audit fixes: recommendations (2026-12-20)

The user: "we are going to fix them all, so write up the recomendations and explanations as usual."
Source: `claude/audits/2026-12-20-plugins-base-code-audit.md` (H1-H3, M1-M18, the low items, the
spec drift). Status: APPROVED 2026-12-20 07:05 (user: "all as recommended and lets add the overview tab being cut of as a fix"): every Part B choice a), Part C as recommended, plus the Device Library "Overview" tab label being cut off ("Overvi..."). Building.

Part A lists the fixes that have one obvious way to do them: they are done as written. Part B asks
about the ones with a real choice. Part C is the spec drift table: for each mismatch, which side
changes. Spec changes are made only after the user's answers (change control).

## Part A: fixed as written (no choice)

| Ref | Fix |
|---|---|
| H2 | `window.wait` declared as a waiting call (lets other calls through, S59), limit 30 s, each look clipped to the time left. |
| H3 | The API copies the main-thread runner and lets go of its lock before waiting for the window thread, so `program.ping` answers while the window is frozen. |
| M3 | Sensitivity window gets `hasUnsavedWork()`; a guard test fails on any window that asks before closing but doesn't say so to `program.exit`. |
| M4 | `window.wait {gone: true}` with nothing named waits until the window is closed. |
| M5 | A plugin window or `plugins.call` can't send the program's own methods (`start`, `stop`, `tick`, `files_changed`, `event`): `refused`. |
| M7 | The folder watch lists folders without holding the lock, so Disable and Apply never wait for a slow folder. |
| M8 | Plugin Apply (and Undo) run their file work off the window thread and answer the window when done. |
| M10 | `scripts.list {wait_started}` waits on the API thread in short steps, never on the window thread. |
| M12 | `log.since` notices a rotation by the file itself, not its size, and reads the rotated file's tail before the new one. |
| M13 | `perf.latency` stops at its time limit and always releases what it pressed. |
| M14 | `hidhide.state` takes the program's own HidHide lock while it reads. |
| H4 | Find why the client sometimes never gets an answer the program says it sent (pipe server write or Python client read), fix it at its owner, with a load test of fast calls that fails on the old code. |
| M19 | `LibraryDetails.qml` description area gets `Layout.preferredWidth: 0`, like the Device Library fix. |
| M16 | The three new scrolling areas get the width setting (`contentWidth: availableWidth`). |
| M17 | The Elite command list keeps its place when a group is folded or Find changes. |
| Low, API | Pack Undo forgets the API's Undo steps; `device.import` needs a full path; a timed-out main-thread job is dropped if it hasn't started; `modes.add` with a parent undoes the new mode if the parent fails; `module.set` checks vJoy claims against the driver's limits; `modules.get` accepts a guid in any form; `support.bundle` refuses CON/NUL-style names and never overwrites; `history.restore` waits for the window to be up; `wait.until` keeps to its own `timeout_s`; `program.ping` keeps to its limit; the `is_read` lock order fixed; `library.save/copy/swap` accept only real profile files (checked, refused otherwise). |
| Low, plugins | A wrong-version DLL gets no shutdown; a late load stays loaded (never unloaded mid-run); `bridge.pluginId` is read-only; two waiting device events are merged, not replaced; the call time limit stops using one thread per call; `plugins.call` uses the program clock and a timed-out call is dropped if it hasn't started. |
| Low, test/window | `test.clock.set` refuses out-of-range times (`bad_args`); `dialogs_pending` answers 0 when the program is closing; `fades_off` only on new objects, and forgets deleted ones. |
| Low, Elite | Preset names refuse Windows' forbidden names and characters; "made active as" is recorded only after the write is confirmed; `write_atomic` flushes and cleans up; snapshot files written by temp-then-rename; a planned hash is forgotten once seen. |
| Low, QML/Help | Elite's empty-list message centred in the list; FoldingList sets `row` before the row is made; `JSON.parse` guarded in Elite and the example plugin; Help "greyed out" -> "grayed out" (glossary). |

## Part B: choices (recommended is always a)

1. **H1 Re-enabling a plugin while its old copy still runs.** Today Enable starts a new copy at once while the old one may still be inside the plugin. a) Enable waits (up to the plugin's own time limit) for the old copy to stop; if the old copy is stuck in the plugin (not answering), Enable is refused with "<name> is still busy from before. Restart Gremlin to enable it again." b) Always refuse Enable after Not answering until a restart, even when it has stopped.
2. **M6 A normal quit marks a plugin as crashed.** a) On quit, queued plugin calls are dropped (not sent), each plugin gets `stop` and up to 2 s, and a clean exit is noted; at the next start an in-call marker counts as a crash only when the last exit wasn't clean. b) Keep the 2 s wait but ignore every marker after any quit.
3. **M9 Remove while the DLL is loaded.** a) Remove waits (bounded) for the plugin to stop; if Windows still holds the folder, the plugin is marked "removed at the next start" and the folder goes to the Recycle Bin when Gremlin starts. b) Refuse Remove until a restart when the folder is in use.
4. **M1 `test.restore`'s check for your real folder.** a) Snapshots work only in a home the test harness marks (a marker file it creates in the temporary USERPROFILE); anything else is refused. b) Refuse unless USERPROFILE is under the temp folder.
5. **M2 `profile.export` targets.** S69 already refuses the program's own folder. a) Also refuse the Gremlin Platforms user folder and the open profile's own file (that one would be a Save without History). Spec S69 gets those two words. b) Only the program folder, as S69 says now.
6. **M11 `program.exit` / `program.restart` inside `api.batch`.** a) Allowed only as the batch's last call, and the quit starts after the answer is written. b) Refused inside a batch.
7. **M15 Elite Make Active on large files.** a) All changes made against one read of the file and checked once at the end (same result, many times faster). b) Keep as is and refuse files over a size.
8. **M18 The `wait: true` flag.** S64 lists window.open/close, command.run, option.set, plugins.enable/disable, bindings.* and modes.switch; only 3 have it, and the answer says `idle` where S64 says `settled`. a) Add it to every call S64 lists and use `settled`. b) Change S64 to the 3 calls that have it.
9. **S7 "by API" in History.** Today an API edit is marked "(by API)" only when the API also saves. a) The model remembers which inputs the API changed; their History entries are marked "(by API)" whoever saves. b) Change S7: only an API save is marked.
10. **`bindings.add` ticks the vJoy claim; Undo doesn't untick it.** a) The API's Undo also unticks a claim it ticked (if nothing else uses it). b) Leave the claim (harmless) and say so in S72.
11. **Elite snapshots.** a) The first snapshot of each file (your original keybinds) is never pruned; snapshots are ordered by a creation number; a changed file counts only when it reads whole and is the same on two ticks in a row. b) Only keep the first one; leave the rest.
12. **Elite: a slot that can't be moved to the new device** (no name for that control, or two identical sticks). a) The slot stays as it was and the plan lists it under "Not moved" with the reason. b) The whole move is refused.
13. **Elite: moving binds onto controls the new device already uses.** a) The plan lists each clash ("Button 3 is also bound to X") but still lets you go ahead. b) Refuse until there's no clash.
14. **Elite folder fields.** A background reload overwrites a folder path you are typing. a) A field you are editing is never overwritten; the saved value comes back only if you leave without Apply. b) Pause reloads while the Settings section is open.
15. **Elite menu word.** The command menu says "Bind Control…"; the glossary and Help say "Map to Control…". a) Menu says "Map to Control…". b) Change Help and the glossary to "Bind Control…".
16. **Elite window title.** The window is titled "Elite Dangerous"; the Plugins menu, glossary and Help call it "Elite Dangerous: Commands". a) Title "Elite Dangerous: Commands". b) Rename it "Elite Dangerous" everywhere.
17. **Plugin windows' view of the program.** Plugin QML hides six of the program's objects; others are still reachable. a) Plugin windows get a context that hides every program object (built from the list at open time), with a guard test. b) Keep the six and add a guard test listing them.
18. **`ssm.test` (morning item 2).** S103 says switch Screen Saver Mode on with `option.set`, but that switch isn't an Options setting. a) Reword S103 to the window route the refusal already names. b) Let `option.set` reach that one setting.
19. **`window.list` shows hidden windows (morning item 3).** a) Keep them, with `visible: false` (tests use it to see a window was made), and say so in S10. b) Leave hidden windows out.
20. **The search window's "?" (morning item 4).** It's a help mark outside the shared HelpMark, exempt from the guard. a) Move it onto HelpMark (with a rich-popup option) and drop the exemption. b) Keep the exemption.

## Part C: spec drift (code and page 13 disagree)

Rule used: where the spec promises something useful the code lacks, add it to the code; where only
names or limits differ and the code is safe, change the spec to the code (the MCP server, tests and
the reference already use the code's names).

| Spec | Mismatch | Recommended |
|---|---|---|
| S60 | `program.paths`: `endpoint` vs `endpoint_file`; `commit` null vs empty | Spec to code |
| S62 | events feed lacks Run start/stop, device plugged/unplugged, window opened/closed, plugin events; keys `n`/`t_ms` vs `seq`/`t` | Add the missing events to the code; spec takes the code's key names |
| S65 | `log.mark` answers `{mark, n, file}` vs `{marker}`; `log {which: errors}` lacks the Health count and marker | Spec to code for log.mark; add the Health count and marker to the errors answer |
| S68 | `profile.get` has no `settings` or `scripts` part | Add both parts to the code |
| S69 | `profile.import` merge: any clash refuses all; devices never left out | Code to spec: each clash and each missing device listed as left out with its reason; also clean up added library actions when an import fails |
| S72 | binding args `action`, `behavior`, `to`/`parent` vs `type/settings`, `treat_as`, `mode/input/index` | Spec to code names; add `treat_as` (with confirm) to the code |
| S73 | `modes.list` has no `startup` | Add it to the code |
| S83, S113 | gremlin-ctl lacks `batch <file>`, `trace read`, `support bundle`, `ping`, `help get/search` | Add the commands to gremlin-ctl |
| S88-S103 names | perf.latency (default 5/max 20, `answered/missed/samples_ms`), support.bundle (`name` only, `scrubbed`), help.get/search (`body/format`, `topics`), claims (`twin_name`, `left_out`), hidhide (`hid_devices`) | Spec to code (the code is stricter or clearer) |
| S91 | `threads.list` input lacks `dropped_events` | Add it to the code |
| S96 | updates download lacks `total` | Add `total` when the server gives a size |
| S97 | `whatsnew.list` lacks `banner {shown, versions}` | Add it to the code |
| S101 | hidhide lacks `settings_error` | Add it to the code |
| S103 | `ssm.status` lacks `helper` and `devices.pending_off`; has `running` | Add both to the code; spec adds `running` |
| S111 | `scripts.set` lacks `rename`, isn't in the API Undo, skips the action-pane check | Add all three to the code |
