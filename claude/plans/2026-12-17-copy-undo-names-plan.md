# Plan: three faults found at the end of the Export / Import fixes (2026-12-17)
**DONE 2026-12-17.** Approved by the user: 1 and 2 ("the rest of the fixes are ok"), 3 ("Build all three"), and a fourth found while checking: Undo of a Swap leaves a file alone the swap was never saved in ("1a").

1. **Copy to Another Stick, many modes** (10 S23, gap LIB-COPY-MODES-CUT). `qml/DialogLibraryCopy.qml`: the modes wrap; above about four lines they scroll in a box of their own, as `packModeBox` in `DialogDevicePack.qml`. Picture approved: `claude/audits/2026-12-17-export-import-check/copy-window-proposed.png`. Test: 40 modes, nothing wider than the window, every mode reachable; on screen with 2 and 38 modes.
2. **Undo after Save Profile As** (10 S33, S41, gap LIB-UNDO-SAVE-AS). The Device Library notes old name, new name and time at Save Profile As (also a first save); Undo and Redo of Copy, Swap and Change vJoy Output, from the window and from History, follow it to the new name, also after several renames or a restart. The old file is put back too. The message names the profiles; when none could be changed it says so. Restoring an autosave by hand is unchanged. Shared place: `core/src/library_copy.rs` `undo_inner`, `undo_swap`.
3. **Two sticks with one name** (02 S13-S15, 03 S5, S6, S132, gap TWIN-NAME-NEW-FOLDER). See `claude/audits/2026-12-17-export-import-check/audit-same-name-sticks.md`.

Agents: one per item (they share no program file) and one for spec, Help and What's New; then one build, all tests, screen checks.
