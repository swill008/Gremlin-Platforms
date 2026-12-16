# Batch 1 of the gripe list: rules and contract for the agents

2026-12-15. Plan and spec texts: `gui-gripes-build-plan.md` (section 5, Batch 1: APPROVED). The user's words per number:
`claude/audits/2026-12-15-gui-evaluation/README.md` (find your line with `grep -nE "^(N)\. "`; testers' steps in the files beside it).
Where the plan and the list differ, the list's LAST user answer on the line wins.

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
9. Don't edit `claude/` or `qml/help/` (agent S1 does). Put the map lines, Help lines and spec points you need in your report.
10. Only your own files (below). If you need a line in another agent's file, make the smallest possible edit and name it in the report.
11. Commit on your branch when done: one commit, message with `Spec: <page> <S refs>` (or `Spec: none (no behaviour change)`) and the last
    line `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
12. Past about 250k tokens: commit, write your handover and stop.
13. Report (short): start and end time (`date +%H:%M`), per number what was wrong, what changed (file:line), tests and why they fail on old
    code, edits outside your files, map/Help/spec lines, what is NOT verified.

Paths below are under `native/crates/` unless they start with `qml/` or `action_plugins/`.

## Who owns what

| Agent | Numbers | Files |
|---|---|---|
| A1 | 1, 6, 22, 23, 24 | `ui/src/main_window/backend.rs`, `ui/src/backends/main_backend.rs`, `app/src/main_run.rs`, `app/src/main_window.rs`, `app/src/scripts.rs`, `actions/src/load_profile.rs` |
| B1 | D1, 114 | `core/src/wiring.rs`, `core/src/modules.rs` (vJoy write part), `core/src/output.rs`, `drivers/src/vjoy_output.rs`, `actions/src/map_to_vjoy.rs`, `actions/src/condition*.rs` |
| H1 (after B1, on B1's branch) | 5, 10, 25 | B1's files, `core/src/module_folders.rs`, `actions/src/merge_axis.rs`, the Dual Axis Deadzone action, `app/src/runtime/devices.rs` |
| C1 | D3, 7, 27, 28, 29, 117, 118, 53 (tie of Maximum Deflection; log error lines when Merge Axis "+" is pressed) | `actions/src/smart_toggle.rs`, `actions/src/math.rs`, `actions/src/validity.rs`, `ui/src/action_editors/*`, `ui/src/action_editor_models*`, `ui/src/action_editor_backend*`, `qml/LabelValueComboBox.qml`, `qml/ActionNode.qml`, `action_plugins/*/*.qml` |
| D1x | 8, 12, 112, 53 (failed Delete File leaves a History line; one pad-count change writes five History lines) | `core/src/profile_model/mod.rs`, `ui/src/binding_pages/control_layout.rs`, `core/src/module_pictures*`, `ui/src/device_map/edit.rs`, `core/src/library.rs`, `core/src/history.rs` |
| E1 | 2, 11, 13, 14 | `core/src/device_pack*`, `ui/src/device_pack_*`, `ui/src/backends/device_pack.rs`, `qml/DialogDevicePack.qml`, `qml/DialogConfigureModule.qml`, `qml/ConfigGroup.qml`, `qml/OptionProfileAutoLoading.qml` |
| F1 | 9, 45 (trace text only), 46, 82 | `core/src/osc*`, `os_win/src/osc_manager.rs`, `app/src/osc_host.rs`, `ui/src/binding_pages/osc_layout.rs`, `qml/OscPage.qml`, `qml/OscAddDialog.qml`, `qml/Osc*.qml` |
| G1 | 16 (the Response Times trace row only, NOT the slow map itself), 53 (trace lacks mouse output) | `core/src/trace.rs`, `ui/src/trace_*`, `qml/LiveLogTrace.qml`, one new file for the timed steps |
| T1 | end-to-end tests | `app/src/test_mode/main_run/tests/` (new file `gripes1.rs`), tests only |
| S1 | spec, map, glossary, Help | `claude/program-map/`, `claude/glossary.md`, `claude/decisions.md`, `qml/help/` |

## Contracts

- **22 (A1).** `scripts::load` already knows which scripts failed. A Run with a failed script of the profile doesn't start; the error box text
  is `Could not run the profile. Script '<file name>' couldn't load: <reason>`. Each is tried once more at Run first. A script whose
  required settings aren't filled in isn't failed: it is left out and the rest runs.
- **1, 24 (A1).** Order in Load Profile: unsaved changes? notice "Load Profile Waited", nothing else happens. Then read the new file; a missing
  or unreadable file shows its error and the current Run goes on. Only then stop, load and run.
- **6 (A1).** Only the release after a MODE CHANGE reaches the script (once). Nothing changes for Pause.
- **23 (A1).** "Profile stopped: <device> was unplugged." or "... was plugged in.", only when Device change behavior stops the Run.
- **D1 (B1).** Only Map to vJoy counts holds, per vJoy button and per source (the action on its input). The button lets go when the last
  source lets go. Macro steps and scripts write the button directly, as now: their release lets go at once and forgets the holds, and a
  later release by an input that held it changes nothing. Stop and Run start clear every hold. An inverted Map to vJoy holds while its
  output is on. Axes and hats: no change.
- **114 (B1).** Only a failing vJoy driver counts (can't be opened, or a write it refuses). Met by a script, or by a Condition that checks
  a vJoy output: error box "Error encountered with vJoy." with the reason, and the profile pauses, once, not per event. Map to vJoy and
  macro steps only log it. A missing or unticked output reads as neutral (06 S48), and a device in use by another program keeps its message.
  If a Condition's read can't meet a driver failure in our design, say so in the report instead of inventing one.
- **5 (H1).** At the moment a stick is unplugged during a Run, every Merge Axis and Dual Axis Deadzone that reads it works its output out
  again with that axis centred, on the input thread.
- **10 (H1).** By name only when the count of buttons, axes and hats matches and the folder's own stick isn't plugged in.
- **25 (H1).** Message: "1 action is missing from this profile and was left out: Button 3 (Default)." (plural: "N actions are missing from
  this profile and were left out: ..."). Once per load.
- **16 (G1).** As in the list's line 16: row "Response Times" under Timing with ticks Device maps, Windows and pages, Profiles and files,
  Devices; point RESPONSE; a step of 100 ms or more writes one line with its parts; a freeze is always written with its length and the last
  step before it; the last 200 stay in memory with Tracing off and go into Save Diagnostics; next to no work when off. The steps are declared
  in ONE list with a guard test. Time at least every step of opening and leaving a device's map (`loadLive` in
  `qml/DialogDeviceMappingEditor.qml` and what it calls), so that a 3 s opening names its slow part.
