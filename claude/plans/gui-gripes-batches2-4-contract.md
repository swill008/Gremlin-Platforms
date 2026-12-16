# Batches 2 to 4 of the gripe list: rules and contract for the agents

2026-12-15 evening, user: "do all of the batches first". Plan and spec texts: `gui-gripes-build-plan.md` (section 5, batches 2 to 4: approved with
that word, except 26, which waits for a picture). The user's words per number: `claude/audits/2026-12-15-gui-evaluation/README.md` (find your
line with `grep -nE "^(N)\. "`; testers' steps in the files beside it). Where the plan and the list differ, the list's LAST user answer on the
line wins.

## Rules for every agent

1. Read `.claude/CLAUDE.md` sections "Change control", "Unreleased program", "Temporary code" and "Working standard"; follow them. You pass
   them on if you start anyone (you should not need to).
2. Work ONLY in your own worktree and branch (named in your brief). Never touch the main checkout
   `E:/Users/Stacie/Documents/GitHub/Gremlin-Platforms` or `Gremlin-Platforms-sharing`, never push, never install, never start or stop the
   user's Gremlin, never run a program `.exe`. Never read or write `C:/Users/Stacie/Gremlin Platforms`.
3. **Never run `find /`, `find /c` or any `find`, `ls -R`, `grep -r`, `du`, `tree` from `/`, `/dev`, `/proc`, `/cygdrive` or a whole drive**
   (it blue-screens this PC through the vJoy driver). Search named folders, or use Glob/Grep. Don't touch the vJoy driver.
4. Write code and tests. **No cargo, no build** (one batch builder builds once). Nothing large on C:.
5. Pipe shell commands that do work through the log, with the MAIN checkout's tool:
   `<command> 2>&1 | python E:/Users/Stacie/Documents/GitHub/Gremlin-Platforms/tools/agent_log.py <AGENT>`
   and write one line "<AGENT>: <step> - why" there before each stage.
6. Trace the fault end to end before you change anything; fix it at its shared owner, for the whole class, not for the one case.
   If the cause is not what your brief says, or a fix would change behaviour the list or section 5 doesn't approve: STOP that number, go on
   with the others, and report it.
7. Every fix has a test that drives the real path and fails on the old code; say in the report, per test, why it fails there. Update the
   tests that pin the old behaviour (grep for them). Tests never use real ports, the real clipboard, network or the user's folders.
8. No legacy or temporary code; delete what your change makes unused. No extra text or notes in windows beyond what the list says.
   On-screen words follow `claude/glossary.md`.
9. Don't edit `claude/` or `qml/help/` (the batch's S agent does). Put the map lines, Help lines and spec points you need in your report.
10. Only your own files (below). If you need a line in another agent's file, make the smallest possible edit and name it in the report.
11. Commit on your branch when done: one commit, message with `Spec: <page> <S refs>` (or `Spec: none (no behaviour change)`) and the last
    line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
12. Past about 250k tokens: commit, write your handover and stop.
13. Report (short): start and end time (`date +%H:%M`), per number what was wrong, what changed (file:line), tests and why they fail on old
    code, edits outside your files, map/Help/spec lines, what is NOT verified.

14. No new decisions: the user is asleep. What the list, section 5 or the approved picture doesn't settle, and that a user would notice: leave
    that item out and report the question with your recommendation.
15. Approved pictures are in `claude/audits/2026-12-15-gui-evaluation/approved-pictures/` (`<number>*_after.png`): open yours with Read and
    build what they show, at the sizes and colors the theme already has.
16. Keep the freeze fix's lesson: never read the profile's bindings or ask a driver inside a per-row or per-control loop.
17. The version number stays 2.0.2; What's New lines go into your report, not into a file.

Paths below are under `native/crates/` unless they start with `qml/` or `theme/`.

## Batch 2

| Agent | Numbers | Files | Model |
|---|---|---|---|
| 2A | 15 (Device Library's line), 17, 44, 51, 70, 87, 88, 108, 109 | `qml/Main.qml`, `qml/DismissibleDialog.qml`, `qml/ErrorDialog.qml`, `ui/src/window_placement*`, `ui/src/debug_mode_model.rs`, `app/src/shell/program.rs`, the command palette, the status bar | Sonnet |
| 2B | 18, 48, 49, 52, 68, 78, 89, 113 | `qml/StatusPage.qml`, `qml/StatusCard.qml`, `qml/OptionProfileAutoLoading.qml`, `app/src/options_host.rs`, `ui/src/backends/options_window*`, `core/src/settings_registry/table.rs` | Sonnet |
| 2C | 50, 86 | `core/src/profile_model/modes.rs`, `ui/src/profile_qml/modes.rs`, `qml/DialogManageModes.qml` | Opus (new undo steps) |
| 2D | 15 (HidHide, Device Information), 19, 20, 21, 47, 58, 59, 66 | `qml/DialogHardwareHide.qml`, `qml/DialogDeviceInformation.qml`, `helper/src/drivers.rs`, `ui/src/input_viewer_model.rs`, `qml/InputViewerCard.qml`, `ui/src/xbox_device_model.rs` | Sonnet |
| 2S | spec, map, glossary, decisions, Help | `claude/program-map/`, `claude/glossary.md`, `claude/decisions.md`, `qml/help/` | Sonnet |

- **70:** 2A owns all "Saved" boxes, Module Setup's and OSC's too (one line in `DialogConfigureModule.qml` / `OscPage.qml`).
- **113:** 2B deletes the page, its link model, the row and the tests that pin it; 2S the Help mentions.
- **86:** one step each for add, rename, Inherits from and delete; refused during a Run; Undo steps of bindings follow a mode (04 S44, number 112).
- **20:** one shared reader, `helper::drivers::installed_version`, for HidHide, Xbox Setup and Drivers; the file's version only when there is none.
- **19:** the switch-off sentence loses its second half; nothing else. The Input Tester remark on that line is not decided: leave it.

## Batch 3 (first part, written alongside batch 2)

| Agent | Numbers | Files | Model |
|---|---|---|---|
| 3A | 30, 31, 33, 65, 71, 73, 74 (mapping editor) | `qml/DialogDeviceMappingEditor.qml`, `qml/RigPointerArea.qml`, `qml/RigPropsPanel.qml`, `ui/src/device_map/*` | Sonnet |
| 3B | 32, 34, 72 | `core/src/module_pictures*`, `qml/PrintExportWindow.qml` | Sonnet |
| 3C | 36, 37, 38, 40, 54, 55, 56, 67, 74 (Device Library), 111 except the Home card | `qml/WindowDeviceLibrary.qml`, `qml/DialogLibrary*.qml`, `qml/DialogHistory.qml`, `core/src/library_copy.rs`, `app/src/library_wiring.rs` | Sonnet |
| 3E | 41, 43, 60, 96 | `qml/DialogHealth.qml`, `qml/DialogLiveLog.qml`, `qml/LiveLogTrace.qml`, `core/src/search_index.rs`, the result list of `qml/DialogSearch.qml` | Sonnet |

After batch 2 is merged: 3D (42, 105, 115: the shared search box), the Home card part of 111, 3S (texts). `qml/Main.qml` is 2A's: a line there goes into the
report instead. 3D owns `SearchBox.qml`: batch 3's first agents leave it alone.
