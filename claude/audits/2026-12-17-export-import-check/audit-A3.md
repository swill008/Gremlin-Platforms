# Audit A3: the Export / Import Device window (2026-12-17)
Area: qml/DialogDevicePack.qml, FilePicker.qml, RunningNote.qml, the openers in StatusPage.qml / StatusCard.qml / main_commands.js, ui/src/device_pack_window.rs, device_pack_model.rs, backends/device_pack.rs, device_pack_window/paths.rs. Read only; nothing was run. Start 10:51, end 11:08.
Line numbers: DialogDevicePack.qml is "QML:n". Visual findings (layout) are PLAUSIBLE: no window was opened.

## Findings, worst first

### A3-1 FAILURE, CONFIRMED (code), the question before Import can hide what it says
QML:712-720 (`_warnText`). The Replace / Import question is one Label with `Layout.maximumHeight: _win.height * 0.6` and `elide: Text.ElideRight`, in a Dialog with no scroll. A long text is cut with "..." at 60 % of the window height, and the cut part is the END: the "profile changes on disk only when you save it" and Restore Import lines, and any "driver", "left out" or "missing Logical Device inputs" lines after the modes. `warningText` writes one line per ticked mode ("The wires and actions of X in M: n here, m from the file"), so 43 modes alone are about 50 lines against about 25 that fit at 860x780 (fewer at 720x640).
Why: the answer to a destructive question is the part the user can't read; Replace stays enabled. Spec 08 S64 lists these items as required in the warning.
Fix: put the text in a ScrollView (or a Flickable with a bar) with a max height, no elide; keep the buttons fixed below it.
Tests miss it: they read `_warnText.text`, not what is drawn.

### A3-2 FAILURE, PLAUSIBLE, a double click on Replace / Import can import twice
QML:734-742 and 372-394. `onClicked: { _warn.close(); runImport() }`. `runImport` has no "busy" flag, and `_warn` has a close transition, so the button is still under the pointer for a moment; a second click runs `runImport` again. As a new device the second run makes "<name> (2)" (S59a, 03 S132); onto an existing device it applies again, and the second `apply_recorded` replaces the one Restore Import record, so the first import can no longer be restored. Also `Helpers.closeActionPanes` may ask "Unsaved Changes" and meanwhile the window stays usable, so Import can be started again.
Settle with: double click Replace on a 128-input file, count the folders and look at Restore Import.
Fix: a `_importing` flag set in `runImport`, cleared in the callback; disable Import / Replace while it is set.

### A3-3 FAILURE, CONFIRMED (code), the output name fields can show another file's names
QML:262-265, 1186. `loadPack` sets `sections = rows` BEFORE `targets = names`. The Repeater builds its delegates at once, and each TextField does `Component.onCompleted: text = _win.targets[modelData.id] || modelData.target`, so it reads the OLD file's `targets`. Then `targets = names` replaces the map with the new file's defaults. Result: when the second file has the same output slug (e.g. both have a "vJoy 1" module) the box shows the first file's name (even a name the user typed), while `selectionJson` sends the new file's default. The box and what is imported differ.
Effect is PLAUSIBLE (needs two files with the same slug and different targets); the order is certain.
Fix: assign `targets` (and `checks`) before `sections`.

### A3-4 FAILURE, CONFIRMED (code), the window never learns that the world changed (exact cause and reach of README 2)
`reloadDevices()` runs only in `Component.onCompleted` and after an import or Restore Import (QML:394, 416, 643). `refreshExport()` runs only on a device or tab change. There is no Connections to a profile, device-list, alias or module-file signal. So with the window open: another profile opened (modes stale; Export writes without wires), a device plugged in or out (list stale), a device renamed on Home (labels stale), a module file edited or restored in another window (size, photo, modes stale), and a device deleted: `Main.closeDeletedDevice` (Main.qml:1211) closes the Device Mapping Editor and Module Setup but not this window, so the deleted device stays in both lists, Export stays enabled, and Export answers "This device has no module file yet." only when clicked (the plan is refused then).
Wider reach than README 2: the same stale list is used by `openFor` (A3-5), by the "Put it on" row and by the twin lookup (`rowFor`).
Fix: one `refreshAll()` on window activation (`onActiveChanged`) plus a refresh when the profile or device list changes; call it from `openFor` too.

### A3-5 FAILURE, CONFIRMED (code), a Home card's Export Device... can show a different device
QML:608-630, StatusPage.qml:708-714. The Tools command and the card menu share ONE window (`Helpers.createHere` returns the open one and applies `{mode}`; no second window is made, which is right). `openFor("export", name, guid)` then does `rowFor(...)`, and `if (row >= 0 && ...)` changes the choice. When the row is not found (list stale after a plug-in or rename, A3-4; or the vJoy case of README 3) the old device stays chosen and nothing says so: the user clicked Export Device... on card X and sees Y, then exports Y. No `reloadDevices()` is done before the lookup.
Fix: reload the list in `openFor`; when no row matches, say "X has no module file yet." instead of keeping the old choice.

### A3-6 FAILURE, CONFIRMED (code), the Put it on combo loses its choice after every import (exact cause of the README "falls back" point)
QML:123-153. `reloadDevices` clears the ONE `_deviceModel` that both ComboBoxes use. It restores only `_exportDevice` (by `rowKey`). `_importDevice.currentIndex` goes to -1 and stays, so after an import or Restore Import it shows "(the name typed below)" while `importGuid` and the name box still hold the target. The box and the combo disagree; the import still goes to the guid, so the user can't see which twin gets the next import.
Fix: restore `_importDevice` by `importGuid` / name after the reload (the same way as the export combo).

### A3-7 GRIPE (data), CONFIRMED, the Import button stays live after a successful import and a second click makes another device
QML:389-392 and 1288-1291. After "As a new device" succeeds, the name box, file and ticks stay; Import is enabled. A second click goes through the warning ("Import as a New Device?") and makes "<name> (2)". Only Restore Import for the LAST one is left. Nothing marks the file as done (`_importedUrl` only protects Restore Import).
Fix: after a successful new-device import, switch to "Onto an existing device" with the new device chosen, or grey Import with a reason until something changes.

### A3-8 FAILURE (rare), PLAUSIBLE, `packExporting` can stay true forever; a closed window loses the result
backends/device_pack.rs:435-448 and device_pack_window.rs:654-668. `threads::start` catches a panic and logs it (core/threads.rs:178-184) but the worker's `finish(...)` is after `write_pack`, so a panic in `write_pack` never calls `done`, `pack_done` never runs, `exporting` stays true: Export is greyed and "Exporting..." shows until the window closes. Also: closing the window during an export gives no result at all (the queued text is dropped, device_pack_model.rs:279); a window reopened at once has `exporting=false` and can start a second export to the same file in parallel (the flag is per model, not per backend).
Fix: run `write_pack` under `catch_unwind` inside the worker so `done` is always called; keep the flag in the backend (or ask before closing during an export).

### A3-9 FAILURE (memory), CONFIRMED (code), a refused Export leaks its plan
device_pack_window.rs:641-668 (and 610-622). `plan_pack` / `assemble` hold the plan (`held`, backends/device_pack.rs:152-158) BEFORE `pack_dest` is checked. When the destination is refused ("Save the file outside the module folder.", "Cannot write that path.") or `start_export` fails, the held plan is never `take`n. Each such try leaves the whole wires JSON (up to many MB for 43 modes) in the map until the program ends. `export_pack` (sync) holds the built zip bytes the same way (not used by the window, only by tests).
Fix: check the destination first (or drop the handle on every early return).

### A3-10 GRIPE, CONFIRMED, wrong error for a blank name
QML:1290 checks `_saveAs.text.length > 0` (not trimmed). A name of spaces enables Import; then `previewPackImport` collapses it to "" and core says "This file has no device name." (new_device.rs:269-271, 124-126). The file has a name; the box is empty. In Onto-existing mode the same blank name goes through as an unknown device (A3-16).
Fix: `.trim().length`, and a reason on the greyed button (A3-12).

### A3-11 GRIPE, CONFIRMED, greyed buttons give no reason (01 S206)
Export (QML:924), Import (1288), Open All / Close All (1099, 1105) are greyed with no `DisabledReason`. Import has five reasons (no file, file unreadable, name empty, nothing ticked, and the README 5 case where the name stays empty), Export has four (no device, no module file, damaged file, an export running). S206 says a greyed control shows its reason as a tooltip; this window is not in its "built so far" list. Export does at least put the reason on the message line (`refreshExport`); Import never does.
Fix: DisabledReason beside both buttons with the first true reason.

### A3-12 GRIPE, CONFIRMED (code), keyboard users can't press the buttons
Export..., Choose File..., Import, Restore Import, Open All, Close All, Show Folder all have `focusPolicy: Qt.NoFocus` (QML:919, 942, 958, 1098, 1103, 1287, 1296), and the window swallows Enter and Esc with no-op Shortcuts (QML:33-35). Tab reaches the combos, check boxes and text fields only, so the whole flow can't be done from the keyboard, and Enter in the name box does nothing. (Esc and Enter in the DIALOGS work, per the live test.)
Fix: allow focus on the main buttons; make Enter in the name box press Import when enabled.

### A3-13 GRIPE, CONFIRMED (code), the "kept for later files" target
QML:64, 590-597, 609-616. `suggestedTarget` is set by Import Device... on a card and cleared only by `openFor("export")` or an openFor("import") with no name. Every later file opened in that window, whatever device it is for, is forced onto "Onto an existing device" and that card's device; the file's own `suggestedName` and `deviceHasFolder` (S59a) are ignored, and switching the radio to "As a new device" is undone by the next Choose File. Spec S49a/S62 only say the window opens set to the card's device.
Fix: use the hint for the first file only (clear it in `openFile`), or when the file's device is the same.

### A3-14 GRIPE, CONFIRMED, typed name, row id and twins
QML:1072-1090, 561-565. `onTextEdited` clears `importGuid`, so the typed name always beats the row (as S62 says), but that includes a harmless edit: pick "Gladiator (2)", type a space and delete it, the guid is gone and the name now means the FIRST twin (`importRowOf` and the backend `match_known_device` take the first). The question (`warningText`, preview `device`) names only the plain name ("replaces these on VKBsim Gladiator EVO"), so with twins the user can't tell which stick. `importRowOf` is also an exact, case-sensitive match, while the backend collapses spaces: "osc" shows "(the name typed below)" but imports onto OSC.
Fix: show the row label (with "(2)") in the question; keep the guid while the typed text equals the chosen row's name.

### A3-15 GRIPE, PLAUSIBLE, Onto an existing device accepts a name that is no device
QML:1288-1291 has no test that the name is a row. The question then is red "Replace with This File?" and lists "replaces these on <typed name>" for a device that doesn't exist. What the core does then I did not trace (apply_zip with no known device). Settle: type a new name under Onto an existing device and press Import.
Fix: when no row matches, say so in the question or switch to As a new device.

### A3-16 GRIPE, CONFIRMED, text that names the wrong thing
- QML:997 "Windows name in the file. The device you choose below is the one that is written." is shown for both targets; under "As a new device" no device is chosen below, the typed name is the new folder.
- QML:777: "Export sends the whole device" while the same page lets the user untick modes (wires left out).
- QML:34 (RunningNote): README 9 exact cause: `RunningNote {}` (QML:775) uses the default text "Changes here take effect the next time it starts."; 04 S49 wants only "The profile is running." and the window refuses the import silently (`info.silent`, QML:385). The fix is `RunningNote { onlyRunning: true }` plus a reason for the refusal; Export during a Run is fine and the default text is wrong there too (an Export applies at once).
- Glossary: "Restore Import", "Import Ignored", "Device image", "Export...", "Show Folder", "wires" follow claude/glossary.md. "Put it on" and "Made by" are not in it (S62 says "the device row"; the old text was "Put this pack on"). "chips" in the question ("those chips will have no image") is Device Mapping Editor wording; fine, but the image row is called "Device image" elsewhere.

### A3-17 GRIPE, CONFIRMED, results are wiped by changing tab
QML:188-217, 788-792. `refreshExport()` always sets `exportFolder = ""` and `say("", false)`. Going Export, Import, Export again removes "Wrote ..." and the Show Folder button; coming back from the Import tab removes an import result and its Restore Import link from the message line (the button on the Import page stays). Made by / Note are never cleared, so a note typed for one device is exported with the next one.
Fix: only reset when the device changed; clear Note (keep Made by) on device change.

### A3-18 GRIPE, CONFIRMED (code), the suggested file name ignores twins and Home names
QML:516-527 calls `_hw.defaultExportUrl(name)` and the window never calls `setDeviceGuid` (grep: only Configure Module and the Mapping Editor do), so `shown_name_of(name, "")` (core/modules.rs:999) gets no id and returns the plain Windows name: two identical sticks both suggest "VKBsim Gladiator EVO.gmap", and a stick renamed on Home is suggested under its Windows name, not its Home name (S111 "named after the device"; the combo shows the Home name). The header name (`exportName`) is also the raw name, not the combo label.
Effect on a renamed stick is PLAUSIBLE (depends on `shown_name_of` for a known id; the empty-id path is certain).
Fix: `_hw.setDeviceGuid(exportDeviceGuid())` before `defaultExportUrl`.

### A3-19 GRIPE, CONFIRMED (code), errors thrown away or replaced by "Bad response"
- `_parse` (QML:108-114) turns an empty answer into "Bad response". A slot that raised (`raised(...)`, device_pack_model.rs:153, the model returns `String::new()`) or "no backend installed" gives "Bad response" in Export, Import, the question and Restore Import, with the cause only in the log.
- README 6 exact cause: QML:584 builds "<file> can't be read. Nothing is open." and never reads `info.error`, although `peek_pack_zip` (device_pack_window.rs:575-583) returns the core's reason ("Update the program...", "too big...", "This isn't a device file."). Second place: none in this window (askImport and refreshExport do show `error`).
- QML:574-576: `keepPackImport()` runs BEFORE the file is read, so a file that fails to open still ends Restore Import (S82 says "opening another file"; S115 says nothing about it). Plausibly intended; mention for the report.

### A3-20 GRIPE, PLAUSIBLE, shared staged previews
backends/device_pack.rs:388 and app/library_store.rs:230, 775-784. The staged picture folder is ONE per store (`preview`): every `stage_images` drops the previous folder, and the window's close calls `dropPackPreview`. If the Device Library's import also stages through the same store (not traced), opening a file there removes this window's open previews (broken images in the list), and closing either window removes the other's. Also a folder `gremlin-pack-<pid>-<n>` is left in %TEMP% when the program ends without `Drop` running. Settle: open a file with images here, open another in the Device Library, look at the preview rows.

### A3-21 GRIPE, PLAUSIBLE, layout at the smallest size and large scale
The Export and Import pages are plain ColumnLayouts inside a StackLayout with no scrolling; only the section list scrolls. At 720x640 (the minimum) the Export right-hand column needs about 370 px (name 36 px type, size 24 px, mode check boxes in a Flow that wraps in about 380 px, Made by / Note, a 44 px button, Show Folder) in about 330 px, so Export... (and Show Folder) are pushed over the message line or off the window; README 7 is the same fault with many modes at the default size. The Import page: the 200 px image box, radio row, Put it on, name box, Open All row, list (min 60) and the Import row add up to more than the 560 px left, so the buttons overlap the message line. At 150-200 % scale the min size is capped to the screen but the dp sizes grow, so it is worse. Long device names wrap on the Export page (fine) and elide in the combos. Settle: open at 720x640 with 4+ modes.
Fix: one ScrollView per page; or let the right-hand column scroll.

## Checked and right
- One window only: `Helpers.createHere` reuses the open window, `_applyProps` + `openFor` run on it; the two entry points (Tools, card menu) share state. Opening a card while open does not make a second model.
- `openFor` sets `suggestedTarget` and the name and guid together, so name and guid agree on entry; `onActivated` and `setTarget` keep them in step; edits clear the guid so the typed name wins (S62).
- Export goes by the chosen row's id (`exportDeviceGuid()` in `exportOptions()`), and `peekPackDeviceById` takes the guid first (S106a). Export is single-flight in the Rust rules (`busy`), and the QML greys it and shows "Exporting...".
- The Save dialog: `.gmap` filter, default suffix, destination inside the modules folder refused (`pack_dest`), name without `.gmap` gets it.
- `selectionJson` sends `targetGuid`, `target` and the output names; the question's `chosen` is copied before the panes close, so a later change can't alter what is imported.
- Failed open empties the list and turns Import off (`loadPack({})`, S115); a file chosen again after an import keeps Restore Import (`_importedUrl`); the staged picture folder is dropped on close.
- Rust side: slot raises are logged with the slot name and never panic into QML; the worker's log lines go out from its own thread; a queue to a gone model is ignored.
- Dialog Esc/Enter, file names, overwrite etc. were covered by the live test (README "Works").

## What would settle the PLAUSIBLE ones
A3-2 double click Replace; A3-3 two files with the same output slug; A3-14/15 type a space / an unknown name; A3-18 export a Home-renamed or twin stick and read the suggested name; A3-20 open files in both windows; A3-21 open at 720x640 with modes; A3-8 needs a forced panic in `write_pack`.
