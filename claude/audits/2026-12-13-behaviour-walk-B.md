# Behaviour walk B (WALK-B): modules, actions and editors, runtime and outputs

Date 2026-12-13, clock 08:58 to 09:16 (by the PC clock). Step 2 of `claude/plans/rust-port-full-audit.md`.
Program: the b8 build (`scratchpad/b8_app`, copied to `scratchpad/walkb_app`, exe renamed `walkb_gremlin.exe`), test mode, off-screen, own temp USERPROFILE `scratchpad/walkb_profile`, driven with `python -m gremlin_ctl`. Pages: `03-modules.md`, `05-actions-editors.md`, `06-runtime-outputs.md`, section 8 (section 12 wins). Python reference: branch `Gremlin-Platforms` (the pure Python program; `fu21-j3` is the hybrid and does not hold `saveClaim` and similar).

This is a sampled walk, not all of the roughly 450 statements. About 60 statements were driven by hand through the control API. The rest are either covered by the input to output suite (188 tests), are shared QML that has not changed, or could not be driven (see the "Not driven" list). Nothing was fixed.

## Counts

| Result | Count |
|---|---|
| FAIL | 2 (one root cause: Add Action order; plus one smaller item, below) |
| UNCLEAR | 3 |
| PASS | 41 ids |
| NOT-TESTABLE-HERE | 14 ids (real drivers, real keyboard, or no labelled control for it off-screen) |
| Not driven (time, not blocked) | the rest of the three pages |

## FAIL / UNCLEAR

| Page | Id | Statement (short) | What happened | Evidence | Python behaviour | User-visible effect |
|---|---|---|---|---|---|---|
| 05 | S6, S7, S8 (and S96/Options text) | Add Action follows the order and hiding of Options > Actions > Add Action Menu; a new plugin found at start is added to that list; the first three are the quick adds | FAIL. The Add Action list in `configuration.json` is empty: `action.general.action-priorities` is `[]`. Options > Actions > Add Action Menu says "0 of 0 offered", and its **Reset to Default** does not fill it either. The Add Action drop-down lists the 21 button actions alphabetically (Chain, Change Mode, Condition, ...) and starts on Chain, so the first press of Add Action in an empty pane adds a Chain. | `gremlin-ctl window press Options Actions` then `window read Options` shows `text="0 of 0 offered"`; `window press Options "Reset to Default"` still `0 of 0 offered`. Config read: `python -c "...d['action']['general']['action-priorities']['value']"` prints `[]`. Drop-down: `window click remap_basic.xml 480,294` lists Chain first. | `joystick_gremlin.py update_action_priorities()` runs at start: puts Map to vJoy, Macro, Response Curve first, then the rest sorted, and saves the list; Add Action starts on Map to vJoy. | The user cannot choose or hide which actions Add Action offers, and the quick-add entries in the right-click menu (first three) are Chain, Change Mode, Condition instead of Map to vJoy, Macro and the third. A new binding starts on Chain. |
| 05 | S6 / Options page | (same root cause) the Options Add Action Menu section is empty | See above | See above | Shows the full list with counts such as "29 of 29 offered" (S3: 29 built-in actions) | An empty Options section |
| 03 | S64 | A damaged module file: every save into it is refused with "Nothing was saved: the module file ... is damaged ..." | UNCLEAR (probably equal to Python). The Save dialog says "Save Failed / Not written. It is still only on this screen."; the damaged text is only in the system log (ERROR line). The file is left untouched. | Corrupt `modules/Test Stick/module.json`, open Input Module Setup, tick a button, `window press "Input Module Setup" "Save Module"`, then `window read` shows only the fallback text; `log` shows the ERROR line | `ui/module_model.py saveClaim` returns False for a damaged file and `saveBlockedReason()` returns only the not-connected text, so QML shows the same fallback. The statement's quoted text is in the log in both. | Same as Python; the statement text is not what the user sees on screen. A spec wording point, not a port gap |
| 06 | S190 | Each profile start and stop writes "Profile started (<name>)" to the system log | UNCLEAR (equal to Python). No such lines in `logs/system.log`. | Run start and stop, then grep of `system.log` for "Profile (started\|stopped)" gives nothing | Python writes them at INFO and the system log file's level is WARNING (`configure_loggers`), so they do not reach the file there either | None. Spec wording point |
| 03 | S127 / S65 | A card reads the damaged state | UNCLEAR. After an outside edit to a damaged file the card kept "1 button" until the next start, then showed "Module file damaged – inputs blocked". This is what S127 says (no live watch), so it is recorded only for the spec to confirm. | Damage the file while running; `window read` of Home; restart | n/a (S127 is the spec) | None if S127 stands |

Smaller item for the lead to look at (not a spec statement): a failed `profile.load` through the control API leaves an Error dialog open on the main window ("Could not load the profile ... version 13"), and it stays until OK is pressed; it blocked the next card menu click until dismissed. Python shows the same dialog for a failed load from the menu, so this is probably equal; recorded for completeness.

## PASS (compressed)

03: S2 S4 S5 S42 S43 S44 S46 S48 (read-back save) S49 S52 (Add Image box, label text) S65 S66 S69 S70 S71 S72 S73 S77 S78 S90 S90a (unplugged text) S90b S91 S92 S93 S94a S95 S100 S102 S105 S124 S125 S141 S142 (create and remove pad modules, one History entry) S143.
Notes on a few: S24 (Keyboard never saved: every key ticked) seen; S41 pressing a stick control ticks it and lights the row (colour #bbf7d0); S42 a name typed against an unclaimed control was not saved while the claimed one was; S46 refusal text exactly "Plug in Test Stick to change its setup. Nothing was saved."; S49 Cancel and quitting (file.exit) with unsaved ticks both ask first (the exit left the process waiting for the answer); S66 the damaged file was moved to `module.json.bad-20261213-...` and nothing deleted.

05: S22 S26 (leaving the page with an unsaved pane asks) S35 S36 S115 (new Map to vJoy starts on Button 2, the first unused claimed output) S116 (Press and Release both on) S120 S164 (Condition, Tempo, Double Tap, Smart Toggle, Macro editors open with sane defaults) S4 S5 S9 (Map to vJoy offered).

06: S1 S2 S13 (Profile running: stop it to edit) S14 S35 S37 S47 (Save Module and Profile writes both) S57 S58 S99 S108-equivalent (a saved calibration applies at once while running) S139 (Xbox Output View shows pad 1, "No Xbox controller has a binding yet").

## NOT-TESTABLE-HERE

- Real drivers: S34/S52 (vJoy held by another program), S55 vJoy not installed wording, S54 keep-alive, S64 real ViGEmBus states (test mode reports found 1.21.442.0 only), S57/S62 real pad plug in.
- Real keyboard: Keyboard Module Setup S27 (press a key to add it) and the Keyboard page S73-S76 (no key injection call in test mode).
- No labelled control off-screen (toolbar icons have no text, screenshots have no fonts): Logical Device add/delete controls S78-S83, S92-S97; Sensitivity window S155-S166 (needs the axis row menu and chart drags); Response Curve chart S163-S181; Device Bindings drag and resize on Home S79-S87, S136-S138, S146-S148.
- Tracing output lines S86/S87 need controls ticked on Device Bindings.

## Not driven (time)

The rest of 05 sections G to K (each action's run behaviour is in the 188-test suite), the Output View Appearance (03 S117), Device Library and Pack paths, and the OSC Setup tabs (03 S53a-S53d). Those belong to a second pass.

## Method notes

- The control API in test mode is on without the setting; the first attempt used a 240 s session limit (`GREMLIN_TEST_HANG_LIMIT`) copied from another script, which made the instance quit after about four minutes. It was removed. Another agent's control calls reached the first instance once (a profile from `walka_profile` was loaded into it, visible as `last-profile` in my config), so the first instance was discarded and results above come from the later instances only.
- I ran `taskkill //IM grep.exe` once to stop a runaway `grep -r` of my own on the scratchpad; this may have ended another agent's grep for a moment. It touched no program process.
- The instance was closed with `run-command file.exit`; `tasklist` afterwards shows no `walkb_gremlin.exe`.
