# Editing a device that isn't plugged in (audit and plan, 2026-12-18)

Status: APPROVED 2026-12-18 ("Approved, build it"), D-OFFLINE-EDIT; BUILT 2026-12-18, released in 2.0.6. User: "be able to edit device configurations that
are not connected ... you could not run them."

Audit: four read-only agents at 7aac84bfa (bindings, Module Setup, mapping
editor and calibration, library and import); the lead re-read the code marked
[checked]. Nothing was run.

## What is stored

- Bindings: in the profile, keyed by the stick's Windows id. Kept while unplugged.
- Ticks, names, map, calibration: `modules/<device>/module.json`.
- Control counts: `device.json` "controls" (buttons, axes, hats) [checked:
  core/modules.rs stored_controls]. Counts only: WHICH axes exist is not stored.
- User's PC: both Gladiators 128/8/1 with 6 axes, 29 buttons, 1 hat claimed;
  HID Remapper has no stored counts, only its claim (axis 3, 4 buttons).

## What stops it

1. Home's card menu greys the items (qml/StatusCard.qml `_needsDevice`,
   `_openBindings`).
2. Device Bindings lists no inputs: rows are made only `if let Some(device)`
   from the connected list (ui/binding_pages/hardware_layout.rs `load`;
   app/layout_pages.rs `AppHardwareDevices::device`) [checked].
3. The page leaves an absent stick at the next device or profile change
   (ui/main_window/ui_state.rs `device_change`, 02 S33) [checked]. An open
   action draft is dropped then (inferred).
4. Module Setup has an empty list and refuses Save (03 S46,
   ui/driver_input_window.rs, module_model.rs) [checked]. Reason: tracker
   DEV10, an empty list would save an empty claim (data loss). Not a decision
   against offline editing. When the stick comes back it reloads, which would
   drop offline edits (`DeviceListAction::Reload`) [checked].
5. Device Mapping Editor: the File list leaves absent sticks out
   (core/module_pairing.rs) and a cover hides the map (07 S5). The map is read
   and saved by file.
6. Device Library: Copy to and Restore refuse by rule only
   (core/library_copy.rs `copy_target_ok`). Swap reads both sticks' live
   controls. Export, Import, Change vJoy Output and Save to Device Library
   already work from inside their windows.

Fault found: Sensitivity… on an unplugged card (05 S126, S155 say it works)
reads its axes from the same store as Device Bindings, so it should open with
no axes. Confirmed on screen 2026-12-18 (2.0.5, VKBsim Gladiator EVO R): empty
axis list, ": not found." at the bottom, Save greyed.

## Design

One owner answers "what controls does this device have": the live stick when
plugged in, else the stored list, else the ticked controls. Every window asks
it. "Is it plugged in" stays a separate question (03 S90a), used only for live
things and Run. Axis ids join the counts in `device.json` whenever a stick is
seen.

Stages (one batch):
1. Base: store axis ids; the one owner; `device_change` keeps a device that
   has a module; a guard against writing under the zero id.
2. Device Bindings, Sensitivity, Auto Mapping Tool, Search this device.
3. Module Setup: rows from the owner, Save allowed when the list is not empty,
   offline edits kept when the stick comes back.
4. Device Mapping Editor: in its File list, no cover, saving.
5. Export, Import, Change vJoy Output, Copy to and Restore.

Stays off: Run for that stick, Calibration, Device Information, vJoy Viewer,
Swap, Record Input (needs a press).

Known limit, as today: bindings belong to the stick's Windows id. If Windows
gives it a new id, its module folder can be matched again (03 S109) but its
bindings stay under the old id.

Spec to change: 02 S33; 03 S46, S57, S88, S96, S109; 05 S126, S155; 07 S5,
S46; 10 S22, S47, S48 (and D-10-COPY, D-10-RESTORE).

Tests: ui/module_window/tests.rs:1049-1103 (greyed items),
driver_input_window golden (S46), hardware_layout/tests.rs "unplugged at a
reload: no rows", library_copy.rs refusals. New: each window opened, edited
and saved unplugged, then the stick plugged in, through the real path.

## Answers (user, 2026-12-18)

1a All the windows in one batch. 2a Show the ticked controls, editable, with
"Connect this device to view its full controls." 3a Keep unsaved changes when
the stick comes back. 4a One line at the top of each window: "This device
isn't connected. You can edit it, and your changes will take effect when it's
reconnected." (The user's wording, spelling tidied.)

Pictures sent 2026-12-18: card menu, Device Bindings, Module Setup with the full
list, Module Setup with only the ticked controls. The line uses the amber frame
of the Device Mapping Editor's own notice. Waiting for the user's approval.
