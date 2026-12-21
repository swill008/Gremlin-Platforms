# Undo Import: one owner (page 08 gap #22, user decision 2026-12-21 question 33 e)

Status: design written 2026-12-21 (agent GF-UNDO); the user answered 2026-12-21 ("all approved as recommended", questions 35-39 a: Module Setup's Undo takes Restore Import's file rules for differences 1-4; difference 5: one Undo per window, as today). BUILT 2026-12-21 on branch gf-undo (not yet compiled or run); the build follows the design, with Restore Import's own steps left in `device_pack/undo.rs` as an `impl ImportUndo` block (no `import_undo/pack.rs`) and the file half in `import_undo.rs` itself.

## What there is today (read from the code, act/stage2 at 4322b97f6)

Two separate Undo Import systems, each with its own record, store and words.

| | Module Setup "Import from" Undo | Export / Import Device "Restore Import" |
|---|---|---|
| Code | `native/crates/core/src/module_import.rs` (`ModuleImport`, `UndoBook`, `UndoRecord`, `undo_key`, `can_undo`, `drop_undo`, `undo`) | `native/crates/core/src/device_pack/undo.rs` (`ImportUndo`, `LastImport`, `UndoOutcome`, `undo_import`, `changed_since_import`, `add_to_last_import`, `apply_recorded`) |
| Kept by | the app: `StoreParts.imports` (`app/src/modules_world/store_calls.rs`) | the window's backend: `RustPackBackend.undo` (`ui/src/backends/device_pack.rs`) |
| Reached from | `ModuleListModel.importCanUndo / dropImportUndo / undoLastImport` (QML `DialogConfigureModule.qml`, the message line's Undo link) | `DevicePackModel` `canUndoImport / dropImportUndo / undoImport(force)` (QML `DialogDevicePack.qml`, the Restore Import button and link) |
| How many | one record per device and window (several at once); with no device named, the latest | one record: the last import |
| What it records | one file: the module file and its previous bytes (None: it was new) | every file written (module files, pictures, sounds) with previous bytes, what the import wrote in each, the folders it made, each device folder's id (to follow a rename), the wires, the Logical Device / OSC inputs and OSC targets it made, the profile's token |
| What Undo puts back | the module file (or removes the new one) | the files, the wires in the replaced modes, removes made modes, Logical Device / OSC inputs and OSC targets not used since, sounds not played since, the folders it made |
| Asks first | never | when a file changed since the import (08 Q5) |
| While a Run is going | runs | does nothing when it would put wires back (04 S49) |
| Ends | the next message, the line's ×, closing the Module File window (03 S59) | an import that changes something, another file opened, closing the window (08 S81, S82) |
| Words | "Undone. The previous module file was put back." / "Undone. The new module file was removed." / "Undo failed. The previous module file couldn't be put back." / "There's nothing to undo." | "Restored the device as it was before the import." / "Not everything could be put back. You can choose Restore Import again." + notes / "These files changed after the import: X. Restore Import discards those changes." / "There's no import to restore." |
| On a failure | the record stays (Undo can be tried again) | what failed stays in the record (Restore Import can be tried again) |
| Spec | 03 S59, 08 S85 | 08 S79-S84a, Q5, Q21 |

Today a Device Pack import does not touch Module Setup's Undo, and a Module Setup import
does not touch Restore Import: the two records are independent.

A third, related copy: the Device Library's Copy / Make Active Undo (`core/src/library_made.rs`,
10 S41) applies "Restore Import's rules" (what is used by now stays) with its own code. It is
not an Undo Import and is not in this task; noted for a later look. Folded in 2026-12-21 (user, question 6 a; questions 8 a-11 a, branch gf-copyundo): its record stays in `library.json` and becomes a `LastImport` at Undo (`core/src/library_made/files.rs`); it asks first ("Undo the Copy?") about a file saved again since, removes the pictures it added, a folder it made and an emptied `sounds` folder, names a file whose folder is gone, and uses Restore Import's "these stay" sentences; a partial failure still becomes Redo and what is used is still read from every profile of the change (10 S41).

## Differences the spec may not intend (for the user; not chosen here)

1. **Module Setup's Undo leaves the copied pictures behind.** "Import from" copies the picture
   chips the file names into this device's folder (03 S133), but its Undo record holds only the
   module file, so after Undo those picture files stay, named by nothing. Restore Import removes
   the pictures it wrote (08 S80). 03 S59 / 08 S85 speak only of the module file.
2. **Module Setup's Undo leaves a folder it made.** Importing onto a device with no folder makes
   one (`ensure_device_dir`); Undo removes the module file but not the folder. Restore Import
   removes a folder it made (08 S80). (Seen in code; how often a device has no folder yet is not
   checked.)
3. **Module Setup's Undo never asks.** A module file saved again after the import (Device Mapping
   Editor, Module Setup's own ticks) is overwritten by Undo without a question; Restore Import
   asks (08 Q5). Module Setup's Undo usually ends at the next message, so this is rare.
4. **Module Setup's Undo doesn't follow a renamed device folder;** Restore Import does.
5. **Two "last imports" side by side.** If both windows import onto the same device (Module Setup
   first, then Export / Import Device), Module Setup's Undo still stands and would put back the
   file from before both imports, without asking; then Restore Import finds the file changed and
   asks. The spec says nothing about one window's import ending the other's Undo.

## The design (keeps every word and result as today unless the user answers otherwise)

One owner, `gremlin_core::import_undo` (new folder `core/src/import_undo/`), owns "undo the
last import" for both kinds:

- `import_undo/mod.rs`: `ImportUndo` (the one book of records), `Slot` (`Pack` — the one
  Restore Import record — or `Module { device, window }` — Module Setup's, one per device and
  window, as `undo_key` today), `LastImport` (one record shape for both: files with previous
  bytes, what was written, homes, made folders, wires, profile token, serial), `UndoOutcome`.
- `import_undo/files.rs`: the shared file half: recording (`written_of`, `homes_of`), `resolve`
  (renamed folder), `put_file_back`, `changed_since`, `remove_made_dir`, `drop_empty_sounds`,
  over one small trait `UndoFiles` (`replace(path, bytes, who, force)`, `delete_path(path, who)`,
  `dir_of_id`, `dirs_changed`, `folder_gone`) that both `PackStore` and `ImportEnv` callers
  reach through two small adapters in the module (no app change for the trait).
- `import_undo/pack.rs`: Restore Import's own steps moved from `device_pack/undo.rs` (Run
  refusal, the ask, wires, Logical Device / OSC / targets, sounds, its words). Same code, moved.
- `import_undo/module.rs`: Module Setup's steps moved from `module_import.rs` (record, can,
  drop, undo, its four sentences).
- `device_pack/undo.rs` keeps only `apply_recorded`, `has_actions` and `restore_inputs`
  (import-side); `device_pack.rs` re-exports `ImportUndo, LastImport, UndoOutcome` from
  `import_undo` (its `pub use` line only), so every caller and test path stays.
- `module_import.rs` keeps the import itself; `ModuleImport` holds no book of its own: it is
  given the one `ImportUndo` (`ModuleImport::new()` makes a private one for tests; the app
  passes the shared one). `UndoBook`, `UndoRecord` and `undo_key` go.
- **Where it is stored: one instance.** The app makes one `Arc<Mutex<ImportUndo>>` in
  `library_wiring.rs` and gives it to `StoreParts` (Module Setup) and `AppPackOwners`
  (`PackOwners::import_undo()`, used by `RustPackBackend` instead of its own `Mutex`).
- Each slot keeps its own rules and words exactly (table above), so nothing visible changes.

New test (pins today): one `ImportUndo`; a Module Setup import onto device A, then a pack
import onto device A: Restore Import undoes the pack import only (the module file holds what
the Module Setup import wrote); Module Setup's Undo is still offered and its words are
unchanged. Existing tests in `module_import/tests.rs`, `device_pack/tests/*` (undo, new_device,
share_in, import_core_fixes, library_port_import_undo) and `app/src/modules_world/tests.rs`
stay unchanged.

## Estimate

No timing data for a merge of two owners; rough guess 1.5-2.5 h for the build (moves ~650
lines, writes ~150 new, one new test, map pages 03/08, no compile here), plus the lead's
compile. If the user answers "a" to any of differences 1-4, each is a spec change + failing
test + fix: rough guess +15-30 min each. Difference 5 answered "one shared last import": rough
guess +30 min (and a spec change to 03 S59 / 08 S81).
