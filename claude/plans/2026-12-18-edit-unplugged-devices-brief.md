# Brief: editing a device that isn't plugged in (D-OFFLINE-EDIT)

Shared brief for the build agents. Read first, in full: this file;
`2026-12-18-edit-unplugged-devices-plan.md` (audit, answers); spec
`claude/program-map/03-modules.md` S46, S57, S88, S96, S109, S150, S151; the
other statements your job names; `claude/writing-guide.md` for any text.
The spec is approved. If your work would contradict it, stop and report.

## Contract (already in your worktree)

- `gremlin_core::modules::KnownControls { axes, buttons, hats: Vec<u32>,
  complete }`, `known_controls(folder)`.
- `crate::known_controls::DeviceControls` (app), the one owner (S151):
  `of(guid, name) -> Option<KnownControls>` (live list, else the device's
  folder; None: not plugged in and no module) and `connected(guid)`.
  Make it with `engine.device_controls(Arc<DeviceList>)` where your world is
  built. Don't write a second fallback anywhere, and don't change these files:
  if you need something from them, say so in your report.
- `qml/NotConnectedNote.qml`: the line at the top of a window
  (`NotConnectedNote { shown: … }`, objectName `notConnectedNote`). Don't
  write that sentence anywhere else in QML or Rust.
- Whether a device is plugged in stays S90a's question. Live values, recording
  and Run keep asking the live device list.
- "Can be edited" = not plugged in AND has a module (`of` is Some).
- Text: "Connect this device to view its full controls." (Module Setup, when
  `complete` is false). List entries of a device that isn't plugged in end in
  " (Not connected)".

## Never

- Save a claim from an empty list (DEV10: it wiped a stick's ticks).
- Write under another id than the device's own, or under the zero id.
- Drop unsaved work when a device is plugged in or unplugged.
- Change what a connected device shows or does.

## Who owns what

| Agent | Files |
|---|---|
| O-BIND | qml/DeviceBindingsPage.qml, Main.qml, SensitivityWindow.qml, sensitivity_open.js; ui: binding_pages/hardware_layout.rs, backends/hardware_layout*, backends/sensitivity/*, main_window/ui_state.rs, main_window/device.rs; app: layout_pages*, main_facts.rs |
| O-MODULE | qml/DialogConfigureModule.qml; ui: driver_input_window*, module_model.rs, module_window.rs (not its card menu tests), backends/modules.rs; app: modules_world* |
| O-CARD | qml/StatusCard.qml, StatusPage.qml, DialogAutoMappingTool.qml; ui: module_window/tests.rs (card menu tests), auto_mapping |
| O-MAP | qml/DialogDeviceMappingEditor.qml and its helpers; ui: device_map/*, input_viewer_model.rs; core: module_pairing*; app: device_map_world.rs, viewer_owners*, hardware_world.rs |
| O-LIB | qml/WindowDeviceLibrary.qml, DialogLibraryCopy.qml, DialogDevicePack.qml; core: library_copy.rs, module_import*, device_pack*; ui: device_library_*, device_pack_*; app: library_store*, library_owners*, library_wiring.rs |
| O-E2E | test/parity_ui/test_edit_unplugged.py (new), test/parity_ui/test_home_cards.py |
| O-DOCS | qml/help/*, claude/glossary.md, release-notes/DRAFT-next.md, claude/program-map sections 2-5, 10, 11 (not section 8) |

`app/src/program_screens.rs`: O-MODULE and O-MAP each change only their own
constructor call. A change you need in another agent's file: put it in your
report, don't make it.

## Tests

Write Rust tests that fail on the old code, through the real owner, not only
the rule; say in the report why each fails on the old code. Update tests that
pinned the refusals. Golden files made from the old Python (its program is
gone): where the new behaviour differs, take that case out of the comparison
with a comment naming D-OFFLINE-EDIT and cover it with a Rust test; never
change a case that did not change behaviour.

## Rules (user's CLAUDE.md)

- Work only in your worktree; every shell command starts with `cd <it> &&`.
  Never edit E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms. Never touch
  Gremlin-Platforms-sharing, the user's running program or
  `C:\Users\Stacie\Gremlin Platforms`.
- No cargo, no builds: one batch build follows. Read your code twice instead:
  it has to compile. Match signatures by reading them.
- Never run `find`, `ls -R`, `grep -r`, `du` or `tree` from `/`, `/c`, `/dev`,
  `/proc` or a whole drive: it blue-screens this PC. Named folders or the
  Grep/Glob tools only. Write nothing on C:. No artifacts.
- Pipe shell commands through
  `python /e/Users/Stacie/Documents/GitHub/Gremlin-Platforms/tools/agent_log.py <AREA>`.
- No temporary code, no dead code: delete what your change makes unused.
- Files are CRLF in the worktree: keep it.
- One commit on your branch: summary, what changed,
  `Spec: <page> <S refs> (D-OFFLINE-EDIT)`,
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No push, no merge.
- Report (under 500 words): start and end time (`date +%H:%M`), what you did,
  new tests and why they fail on the old code, anything another agent must
  change, anything you could not settle, commit id.
