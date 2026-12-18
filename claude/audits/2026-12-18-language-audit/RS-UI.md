# RS-UI: language audit
Files: native/crates/ui/src (non-test code). Read closely: device_library_window.rs, device_library_ops.rs, device_pack_window.rs, delete.rs (device_map), drivers_window.rs, main_window/backend.rs, module_window.rs, calibration.rs, update.rs, window_plumbing/tray.rs, screen_saver_window.rs, osc_server_window.rs, osc_feedback_window.rs, binding_pages/osc_layout.rs, search_window.rs, hidhide_window.rs, voice_settings.rs, main_backend.rs. Scanned by pattern only: the rest of backends/, the *_model.rs files, options_window/layout.rs  ·  Started about 09:03  ·  Ended 09:14
Counts: about 990 string literals scanned (most are log lines, trace lines, glossary words or internal errors, left out) · 65 findings (messages 33, errors 25, status 4, labels 2, tooltips 0, warnings 0) · 0 new texts proposed

Coverage note: the quick pattern scan covered the whole crate, but only the files listed above were read around each string. Text in `*_model.rs` files that is built from several pieces, and text that lives in QML, is not covered here (QML belongs to another agent).

## Findings
| # | Where (file:line) | Kind | Today | Proposed | Guide rule |
|---|---|---|---|---|---|
| 1 | device_library_window.rs:62 | message | Another change is still running: wait for it to finish. | Another change is still running. Wait for it to finish, then try again. | Colon used as a joint; what to do now |
| 2 | device_library_ops.rs:720, :737 | message | There is nothing to undo. / There is nothing to redo. | There's nothing to undo. / There's nothing to redo. | Contractions welcome |
| 3 | device_library_ops.rs:985 | error | A name can't be empty. | The name can't be empty. Type a name and try again. | What to do now |
| 4 | device_library_window.rs:1104 | label | Autosaves: newest {} per stick | Autosaves: the newest {} per stick | Keep the little words |
| 5 | device_pack_window.rs:252, :336 | error | Export failed. | The export didn't finish. Try again, or choose a different file or folder. | Says what to do next |
| 6 | device_pack_window.rs:324 | message | An export is still being written. | An export is still being written. Wait for it to finish, then try again. | What to do now |
| 7 | device_pack_window.rs:654, :812, :930 | error | File not found. | The program couldn't find that file. Check the file name and try again. | Names the problem, says what to do |
| 8 | device_pack_window.rs:669 | error | Cannot write that path. | The program can't save to that location. Choose another folder. | Plain words, what to do now |
| 9 | device_pack_window.rs:755 | error | Export failed: it could not be started. | The export couldn't start. Try again. | Colon used as a joint; contractions |
| 10 | device_pack_window.rs:821 | error | This file can't be read ({why}). | The program can't read this file ({why}). Check that it's a device file (.gmap). | Says what to do next |
| 11 | device_pack_window.rs:836, :925 | error | The selection could not be read. / The file or the selection could not be read. | The program couldn't read your selection. Choose it again and try again. / The program couldn't read the file or your selection. Choose them again and try again. | Reader's terms; what to do now |
| 12 | device_pack_window.rs:995 | error | Export failed. {} could not be written. ({} = file path) | The export failed. The program couldn't write {}. Choose another folder and try again. | Whole sentences; what to do now |
| 13 | device_pack_window.rs:596 | message | This device has no module file yet. | This device has no module file yet, so there's nothing to export. | Says why |
| 14 | drivers_window.rs:36 | error | Gremlin Device Helper did not finish within 30 minutes. | Gremlin Device Helper didn't finish within 30 minutes. Try again. | Contractions; what to do now |
| 15 | drivers_window.rs:37 | error | Gremlin Device Helper ended before it finished. | Gremlin Device Helper stopped before it finished. Try again. | Plain verb; what to do now |
| 16 | drivers_window.rs:38 | error | Administrator permission was refused. | Windows didn't get administrator permission. Choose **Apply** again and allow it when Windows asks. | Reader's terms; what to do now |
| 17 | drivers_window.rs:39 | message | Drivers can be installed only from the installed program. | You can install drivers only from the installed program. | Reader as subject; active voice |
| 18 | drivers_window.rs:787 | message | If a driver needs a restart, you are told when the steps end. | If a driver needs a restart, you'll see a message when the steps end. | Active voice; contractions |
| 19 | drivers_window.rs:783 | message | HidHide update, step 1 of 2: a restart follows. After it, the program installs HidHide {new} and asks for one more restart. Devices aren't hidden until then. | HidHide update, step 1 of 2: Windows needs a restart. After it, the program installs HidHide {new} and asks for one more restart. Your devices aren't hidden until then. | Reader as subject; whole sentences (`{new}` = version number) |
| 20 | drivers_window.rs:1002 | error | The job file could not be written: {why} | The program couldn't prepare the steps for Gremlin Device Helper: {why}. Try again. | No internal word ("job file"); what to do now |
| 21 | drivers_window.rs:1020 | error | Gremlin Device Helper did not start: {why} | Gremlin Device Helper didn't start: {why}. Try again. | Contractions; what to do now |
| 22 | main_window/backend.rs:997 | error | The profile wasn't saved: it has no file. | The profile wasn't saved because it has no file yet. Save it with a file name first. | Says why and what to do |
| 23 | main_window/backend.rs:1024 | error | The profile wasn't saved: {exact}. | The profile wasn't saved. {exact} Check the folder and try again. (`{exact}` = the reason; end it with a full stop) | Three parts, no colon joint |
| 24 | main_window/backend.rs:1036 | error | The profile wasn't saved: '{path}' isn't there after writing. | The profile wasn't saved: the file '{path}' isn't there after saving. Try saving again. | Plain verb; what to do now |
| 25 | main_window/backend.rs:1222, :1376 | message | The file isn't there any more. | That file isn't there anymore. | Plain spelling; one clear sentence |
| 26 | main_backend.rs:507 | error | The unsaved edits could not be read. | The program couldn't read your unsaved edits. | Reader's terms; contractions |
| 27 | module_window.rs:60 | status | Module file damaged – inputs blocked | This module file is damaged, so its inputs are blocked. | Whole sentence, joined with "so" |
| 28 | device_map/delete.rs:16 | error | Stop the profile first. A device can't be deleted while the profile is running. | Stop the profile to delete this device. You can't delete a device while the profile is running. | Positive wording; reader as subject |
| 29 | device_map/delete.rs:125 | error | The autosave could not be kept: {error} | The autosave couldn't be kept: {error} | Contractions |
| 30 | device_map/delete.rs:123 | error | it could not be written or read back. | it couldn't be written or read back. | Contractions |
| 31 | device_map/delete.rs:149 | error | The module file was not deleted. {failed} | The module file wasn't deleted. {failed} | Contractions |
| 32 | device_map/delete.rs:197 | error | The device was not deleted. {failed} | The device wasn't deleted. {failed} | Contractions |
| 33 | device_map/delete.rs:212 | error | The wires were removed, but the module file could not be deleted. {file_error} | The device's actions were removed, but the module file couldn't be deleted. {file_error} | No internal word ("wires") |
| 34 | calibration.rs:129 | message | Not saved. The lowest value is above the highest. Calibrate the full range again, then save. | This isn't saved because the lowest value is above the highest. Calibrate the full range again, then save. | Fragment made whole; says why |
| 35 | calibration.rs:134 | message | Not saved: the axis's lowest and highest values are the same. Move it through its full range, then save. | This isn't saved because the axis's lowest and highest values are the same. Move the axis through its full range, then save. | Fragment made whole; "it" is unclear |
| 36 | calibration.rs:138 | message | Not saved: the axis's center is outside its lowest and highest values. Calibrate the center and the full range again, then save. | This isn't saved because the axis's center is outside its lowest and highest values. Calibrate the center and the full range again, then save. | Fragment made whole |
| 37 | update.rs:590 | error | Could not save the download to {}: {e} ({} = folder) | The program couldn't save the download to {folder}: {e}. Nothing was installed. | Contractions; matches the sibling line at :644 |
| 38 | update.rs:598 | error | Could not write to {}. ({} = folder) | The program couldn't write to {folder}. Check that you can save files there, then try again. | What to do now |
| 39 | window_plumbing/tray.rs:69 | message | It is in the system tray. Exit from the tray icon's menu. | It's still in the system tray. To exit, use the tray icon's menu. | Contractions; whole sentence |
| 40 | screen_saver_window.rs:1302 | status | On hold: the PC is locked. Windows looks after the screens while it is locked. | On hold: the PC is locked. Windows looks after the screens while it's locked. | Contractions |
| 41 | screen_saver_window.rs:1350 | message | The keyboard and mouse can't be listened to, so Screen Saver Mode does nothing. | Screen Saver Mode can't listen to the keyboard and mouse, so it does nothing. | Reader/program as subject; active voice |
| 42 | screen_saver_window.rs:1360 | message | Windows never starts the screen saver: type a time to use this timer. | Windows never starts the screen saver. Type a time to use this timer. | Colon used as a joint |
| 43 | screen_saver_window.rs:1368 | message | Windows never turns the display off: type a time to use this timer. | Windows never turns the display off. Type a time to use this timer. | Colon used as a joint |
| 44 | screen_saver_window.rs:1725 | message | Windows turned the displays back on {times}: devices that never go quiet (see Refresh Devices). | Windows turned the displays back on {times}, because of devices that never go quiet. See **Refresh Devices**. (`{times}` = e.g. "3 times") | Colon used as a joint; says why |
| 45 | screen_saver_window.rs:2317 | message | The change wasn't made. | The change wasn't made. Try again. | What to do now |
| 46 | osc_feedback_window.rs:368 | message | Page is a whole number, 1 or more. | Use a whole number for the page, 1 or higher. | Clipped; says what to do |
| 47 | osc_feedback_window.rs:374 | message | Row and column are whole numbers, 0 or more. | Use whole numbers for the row and column, 0 or higher. | Clipped; says what to do |
| 48 | osc_feedback_window.rs:553 | message | Messages per second is a whole number, 1 or more. | Use a whole number for messages per second, 1 or higher. | Clipped; says what to do |
| 49 | osc_feedback_window.rs:738 | message | The number is a whole number, 1 or more. | Use a whole number, 1 or higher. | Says it once |
| 50 | osc_feedback_window.rs:788 | message | Min and Max are numbers, e.g. 0 or 1.5. | Use numbers for Min and Max, for example 0 or 1.5. | Plain words instead of "e.g." |
| 51 | osc_feedback_window.rs:295, osc_layout.rs:680 | message | An OSC address starts with / and has no spaces, e.g. /fire. | An OSC address starts with / and has no spaces, for example /fire. | Plain words instead of "e.g." |
| 52 | osc_feedback_window.rs:355 | message | A variable name has no spaces, e.g. gremlin_mode. | A variable name can't have spaces, for example gremlin_mode. | Plain words; positive/clear |
| 53 | osc_feedback_window.rs:392 | message | A color is #rrggbb, e.g. #2a7a46. | Type a color as #rrggbb, for example #2a7a46. | Says what to do |
| 54 | osc_server_window.rs:23-25 | message | A port is a whole number from 1 to 65535. / The delay is a whole number of milliseconds (0 to 10000). / The rate is a whole number of messages a second (1 or more). | Use a whole number from 1 to 65535 for the port. / Use a whole number of milliseconds, 0 to 10000, for the delay. / Use a whole number of messages a second, 1 or higher, for the rate. | Same pattern as 46-49: say what to do |
| 55 | osc_layout.rs:1051 | error | No group named '{old_name}' exists | There's no group named '{old_name}'. | Contractions; full stop |
| 56 | osc_layout.rs:1054 | error | A group needs a name | Give the group a name. | Says what to do; full stop |
| 57 | osc_layout.rs:1061 | error | A group named '{clash}' already exists | There's already a group named '{clash}'. Choose another name. | What to do now; full stop |
| 58 | osc_layout.rs:1973, :2049 | message | That input no longer exists. / Those inputs no longer exist. | That input isn't there anymore. / Those inputs aren't there anymore. | Plain words |
| 59 | osc_layout.rs:2408 | message | That feedback row no longer exists. | That feedback row isn't there anymore. | Plain words |
| 60 | osc_layout.rs:1987, :2077 | message | The profile is running. | The profile is running, so this can't change. Stop it first. | Says what to do now |
| 61 | osc_layout.rs:2366 | message | No feedback row is open. | No feedback row is open, so there's nothing to change. | Says why |
| 62 | search_window.rs:137 | error | The binding could not be changed. The log has the details. | The program couldn't change the binding. The log has the details. | Reader's terms; contractions |
| 63 | hidhide_window.rs:37 | error | HidHide driver call failed. | HidHide's driver couldn't do that. Try again, and check **Tools › Drivers** if it keeps happening. | No code word ("call"); what to do now |
| 64 | voice_settings.rs:120 | label | Online: every phrase is sent to Microsoft. If it fails, a Windows voice speaks. | Online: sends each phrase to Microsoft. If that fails, a Windows voice speaks instead. | Active voice; matches glossary row "online: sends each phrase to Microsoft" |
| 65 | hidhide_window.rs:273 | status | Nothing to compare | There's nothing to compare yet. | Whole sentence (shown where the Input Tester result is compared) |

Note: rows 2, 5, 7, 11, 51, 58 and 60 each cover several places in the code, so the real number of lines to change is a little higher than 65.

## New text proposed
None. This area has no empty-list or first-time text of its own (those are in QML and the Home/Library window models, which are another agent's).

## Pinned by tests
| String (row) | Test file |
|---|---|
| "The unsaved edits could not be read." (26) | test/unit/frozen_backend.py:857 |
| "Gremlin Device Helper did not finish" (14) | test/unit/test_installer_drivers.py:435 |
| "Could not write to {}." (38) | native/crates/ui/src/update.rs, inline test near :1182 (same file) |
| "Not saved. The lowest value is above the highest." (34), and the center / same-value reasons (35-36) | native/crates/ui/src/calibration.rs, inline tests near :1216-1222 |
| "Nothing to compare" (65) | native/crates/ui/src/hidhide_window/tests.rs:295 |
| "Can't change the binding" (title, left as is) and "The binding could not be changed" (62) | native/crates/ui/src/search_window/tests.rs:567 (title only confirmed) |
| "The program will do these steps" (left as is) | native/crates/ui/src/drivers_window/tests.rs:254 |
| "No profile is open." (left as is) | native/crates/ui/src/backends/health/tests.rs:375 |
| Several Device Library, Export / Import and main-window strings are probably also fixed in the golden files test/golden_files/library_backend_expected.json, main_backend_expected.json, input_tester_link_expected.json and frozen_osc_feedback_model.py. I did not read them line by line, so rows 1-13, 22-25 and 46-61 may be pinned there too. Re-grep the exact text before changing it. | test/golden_files/* |

## Glossary questions
1. Row 44's glossary pair (rows 1725 and the "Wake-ups" row) is fine, but "devices that never go quiet" is a glossary phrase. If the user wants this sentence kept exact, drop row 44.
2. Glossary line 164 gives the OSC Feedback text "not in the current profile" in lower case with no "is". osc_layout.rs:39 reads "This action is not in the current profile". Proposed "This action isn't in the current profile." follows the guide's contractions; ask whether the glossary phrase is allowed to take a contraction.
3. Glossary line 324 fixes "The profile is running." as the Export / Import note. Row 60 (osc_layout.rs) uses the same words with a next step. Same pattern, different window. Confirm it's fine to differ.
4. The word "Wire" is in the glossary's Core terms but the guide bans "wires" on screen unless the reader sees it. Row 33 replaces it with "actions". Confirm that is right.

## Unsure (shown to the reader or not?)
- window_plumbing/tools.rs (about 27 strings: "No item {} in {}.", "window.key needs keys.", "The point [{}, {}] is outside ...", "No call called ..."). These are answers of the control API, read by gremlin-ctl and scripts, not by a person at a window. Left out.
- backends/modules.rs:169-216 option descriptions ("Ignored Status card slugs (comma separated).", "Status card order (comma separated slugs).", "Status split: none, vertical, or horizontal.", "Status compact cards: text only, no device image."). If these appear in Options or History they use internal words (slugs, Status, vertical/horizontal). If they are shown, they need a rewrite; if they are only the settings file's own notes, leave them.
- hidhide_window.rs:33 "The Input Tester isn't built. From the program folder run: python tools/build_input_tester.py". It is a developer message. If it can reach a reader of the installed program, it should read: "The Input Tester isn't available in this copy of the program. Reinstall Gremlin-Platforms to get it back." (that adds an instruction the code may not support; wording only if the user agrees).
- backends/layout_profile.rs:150 "No input {} in the open profile" and :567 "That action editor copy is closed." Probably internal errors for QML edits. If shown: "There's no input {key} in the open profile." / "That action editor was closed, so the change wasn't made."
- backends/sensitivity/write.rs:265 "The program's facts are not ready" ("facts" is an internal word) and :296 "The input has no binding". If shown, they need a rewrite.
- backends/osc_monitor.rs:158 "Monitor paused: {address} not shown" (looks like a status or trace line).
- window_plumbing/tray.rs:428 "Failed to add the system tray icon" looks like a log warning, not reader text.
- main_window/device.rs and the *_model.rs "Invalid type in lookup", "Invalid role ... in LogicalDeviceSelectorModel", "Unexpected exception: list index out of range" are Python-compatible internal errors; left out.
- screen_saver_window.rs trace lines ("Try again pressed", "Devices: {}, removed", "Hold now: ...") are Trace tab lines, defined by the glossary and spec; left out.
- update.rs: "Could not reach GitHub: no reply" and the checksum text come from the updater crate (another agent's area) and are pinned by update.rs tests.
