# Reviews of the built Device Library configurations (2026-12-19)

What two independent reviews (core and window), the look check, the "freeze" report and the speed check found after the first build of D-LIB-CONFIGS, and the state of each finding. States come from the fix commits, their diffs and the tests they name in cfg/base (6930cee96), 2026-12-19; the core review and pictures rows were read in the code, the window and look rows from the diffs and commit messages (file names are where the diff changed, not a re-read of each line). No test was run for this file. Fix commits: `afb422ff4` (window review), `32d255025` (look check), `238db1382` (model), `c9fa1588d` (Make Active / core review), `70641da89` (speed), `9a5da7079` and `ec0d946e2` (test harness and goldens), `0dcf91258`.

## Core review (edits, Undo, the active mark)

| Finding | State | Where |
|---|---|---|
| Edits saved without their bindings (bindings made after a save with none were lost) | Fixed | `library_copy.rs`; test `bindings_made_after_a_save_without_any_are_edits_and_are_kept` |
| The profile the configuration was saved from is gone: the edits were lost | Fixed (the edits are saved with the open profile's bindings) | test `edits_whose_profile_is_gone_are_saved_with_the_open_ones_bindings` |
| Undo deleted the saved edits | Fixed (Undo leaves them when the stick can't get them back, when the profile was closed and never changed, and when the user described or renamed them) | `library_made.rs` `KeptEdits` (key, name, description, made); three `undo_keeps_the_saved_edits_*` tests |
| The active configuration's autosave was pruned by the limit | Fixed | `Library::holding`, the limit keeps the one that was active before the last change; test `the_autosaved_one_that_was_active_survives_the_limit` |
| Work ran on the window's thread | Fixed (runs through `background()` as every Library change) | `library_copy.rs`, `library_owners.rs` |
| Deleting a stick's setup left the active mark | Fixed (cleared in the same action, History brings it back) | `library.rs` test `deleting_a_sticks_setup_clears_the_active_one_and_history_brings_it_back` |
| Pictures compared by name only | **OPEN** (to-do 207): `stick_digests` (`core/src/library_contents.rs` about :835) leaves a picture's bytes out of the module digest ("a picture's bytes are not in them"), so a picture replaced under the same name is not "edited since saved" | to-do 207, map page 10 section 10 LIB-PICTURE-NAME |

## Window review

| Finding | State |
|---|---|
| Save ran before the profiles were read (the page offered the wrong ones) | Fixed (`afb422ff4`, `LibraryPageSave.qml`) |
| The list was read again on each refresh, even when nothing changed | Fixed: `revision` rises only for a read that brought something new (`device_library_ops.rs` `refresh`, `mark_stale`) |
| Lists jumped to the top on a refresh | Fixed (the lists keep their place; scroll bars, `32d255025`) |
| Make Active dead end (a page with no way on) | Fixed (`LibraryPageActive.qml`) |
| Import onto a stick that was gone made a separate device | Fixed: refused with `STICK_GONE_TEXT` (`refuse_missing_stick`) |
| Save page words wrong for the profile chosen | Fixed (`3940c214d`: what it will hold and whether it becomes active follow the profile chosen) |
| Import page stuck | Fixed (`LibraryPageImport.qml`) |
| An autosave in the active place offered Make Active | Fixed (`LibraryButtons.qml`, `LibraryDetails.qml`) |
| Selection moved before the question was answered | Fixed (`WindowDeviceLibrary.qml`) |
| Another item's map was shown while a new one loaded | Fixed (tickets: only the newest answer of an op is shown; `LibraryMap.qml`) |
| Home's Save check | Fixed (`afb422ff4`) |
| The Menu key worked behind an open page | Fixed (shortcuts are off while a page is open, S77) |
| Double-click on an autosave did the wrong thing | Fixed (`WindowDeviceLibrary.qml`) |
| A separate device was listed under the user's own stick | Fixed (`ownSticks` carries the guid; `device_library_model.rs`) |

## Look check

| Finding | State |
|---|---|
| The description was cut off | Fixed (`LibraryDetails.qml`, `LibraryOverview.qml`) |
| Red message on the internal inputs (Keyboard, OSC, Logical Device: "nothing set up") | Fixed (`32d255025`: nothing set up is shown as such) |
| Keyboard icon | Fixed (`32d255025`) |
| Large UI scales, 150 % and 200 % (bars, wrapping) | Fixed (`32d255025`); not re-looked at on the built program by this file |

## Fresh review of the fixes (third review, 2026-12-19, after cfg/base 6930cee96)

A fresh review of the first fixes found these. Fix commits: `a95d06236`, `63c3ca2cb`, `68806b249`, `9e2fd41bc`, `2ad7a9208`, `df9ba8a7f`.

| Finding | State | Where and test |
|---|---|---|
| A never-saved profile was marked "." and "." matched any never-saved open profile: after File > New the old configuration showed "edited", Replace dropped its bindings, and a first save moved the mark of the wrong profile | Fixed (gap LIB-UNDO-NEW-PROFILE; to-do 208 removed) | `Active.model`, `ProfilePort::open_model`, `library_copy.rs` `bindings_home` (the one shared choice), `Library::note_profile_renamed(from, to, model)`, `profile_renames_since` giving `ProfileRename {from, to, model}`; tests `only_the_never_saved_profile_the_mark_was_taken_in_follows_its_first_save` (`library.rs`), `another_never_saved_profile_is_not_the_one_a_configuration_was_saved_from` (`library_build/tests/active.rs`) |
| Undo of Make Active put the earlier mark back on whichever never-saved profile was open | Fixed (`mark_again` follows a first save only for the same loaded profile) | test `undo_puts_the_earlier_mark_back_on_its_own_never_saved_profile_only` (`library_copy.rs`) |
| The app's caches disagreed: `now_stamp` and `current_pack` gave different answers for a gone profile | Fixed (both go through `bindings_home` / `LibraryHost::named_profile`) | test `memo_tests.rs` `failures_are_not_remembered_pictures_are_bounded_and_a_gone_profile_is_the_open_one` |
| Device-file readings kept stale words | Fixed (cleared on ModuleFilesChanged, DeviceNamesChanged and XboxPadsChanged; only in the Qt program, `df9ba8a7f`) | `program_screens.rs`; test `an_open_library_reads_again_when_a_module_file_changes` |
| Failed reads were remembered | Fixed (not kept) | `memo_tests.rs` same test |
| Remembered pictures had no bound | Fixed (`KEPT_PICTURES` 200) | `memo_tests.rs` same test |
| Speed: lookups were by position scan | Fixed (lookups by id, `usages/ask_once.rs`); to-do 206 stays open | guard `library_contents/speed_tests.rs` |
| The reviewed faults had no test through the real program | Fixed | `test/parity_ui/test_library_edits_kept.py` (8 tests) |

The recorded replays `library_backend_expected.json` and `library_history_expected.json` were re-recorded for the new mark (only hashes and a masked "model" key differ; read against S82).

Look check of the final build: it matches the approved pictures and S72-S82. One older finding, recorded as to-do 209: the message line shows internal file names (older than this feature).

## The "freeze"

Not a program fault. The program's control connection (core `control.rs`, `IDLE`) closes a connection that has been silent for 2 minutes. A behaviour test kept calling on its connection after that. Fixed in the test harness (`test/behaviour/harness.py`: `PIPE_IDLE_S` 110 s, no call on a connection the program already closed; `9a5da7079`).

## Speed (1024 bindings in a profile)

| What | Before | After |
|---|---|---|
| Profile load | 1440-1550 ms | 350-375 ms |
| Save | 150-190 ms | about 550 ms |
| Make Active with edits | about 1 s, plus about 1.3 s while Home updates | not remeasured |

Caches (`70641da89`): `library_owners/configs.rs` `Memo` (saved profiles by file stamp, parsed device files, pictures, photos), `library_host.rs` `saved_profile_row` (one profile per read), the list read once per call (`Rows`). Test: `memo_tests.rs`.
