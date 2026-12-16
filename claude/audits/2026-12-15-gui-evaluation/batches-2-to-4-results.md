# Gripe batches 2 to 4: results and open questions (2026-12-15, 22:35)

Branch `gg4-int` (local only, not in `rust-port`, not pushed, not installed). Pictures: `batches-2-4-pictures/`.

## Results
- Built: every approved item of batches 2 to 4, except 33 (question 2) and 26 (question 1).
- Final run 22:07-22:17, all green: clippy, all Rust suites, window audit 5 of 5, 1,834 Python tests (1 skipped), no new lint errors.
  After two later QML fixes (65, 72) the gremlin_ui suite, the window audit and the Python tests were run again: green.
- Batch 2 was tested alone first; batches 3 and 4 were tested together with it, not each alone. No old-code proof was made.
- Tried out on a hidden test copy, except: 91 (needs the user's unplugged stick), which has tests only.
- Not testable on a copy: the throttle map's opening time and Start with Windows on the user's PC.
- Not checked: whether the Macro recorder records the click on Start/Stop Recording itself; whether some file error shows its reason twice.

## Questions and answers

User, 2026-12-16: "approve all as recommended, then merge it." (D-GG5-ANSWERS). 1 to 7 built 2026-12-16; 8 built the same day after "Put the words in" (D-GG6-WORDS).

1. 26: button "Use This Axis" (Merge Axis and Dual Axis Deadzone), pictures `26_before.png`, `26_after.png`.
2. 33: Background mode folds the Chips panel (07 S130), so the map grows 1.28 times. a) Chips stays open; b) keep the fold, leave a blank strip.
3. 49: "Unnamed device" also in the naming rule's last step (02 S151), which shows the id today.
4. 51: Run started / stopped are written as WARNING lines, so the default level shows them. a) keep; b) INFO with an exception in `log_feed.rs`.
5. 76: grey with a reason: Add Script during a Run, Library Delete, Change vJoy Output, Swap.
6. 86: Ctrl+Z and Ctrl+Y in Manage Modes.
7. 01 S66 says nothing is greyed out in menus; 73 greys the mapping editor's Edit items. S66 gets the exception.
8. 101: slips found while doing the approved texts, listed in the chat.

## Slips found (question 8)
Script variable's "Rec"; "Autosave: before Restore of Autosave:"; "Not Connected" next to "Not connected"; "..." instead of "…" in the Restore title;
Send OSC "Min / Max" next to Fixed; "its action" in the "Treat as Button?" box; no range at Text to Speech Rate and Pitch; OSC's raw bad-packet text and "None";
"Axis N" in Device Pack, Library copy, Module import, Health, Trace and Input Tester; raw JSON error words for a damaged module file.
