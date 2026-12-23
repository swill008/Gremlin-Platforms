# Feature tour list (2026-12-23 morning)

The tour of the new tool features on the user's installed copy (dev 2.0.7, built 02:02:48) brought up these items. The list is for discussion with the user. Nothing has been researched or changed yet, and "Checked" says how far each item has been verified.

**Sources**
- "Tour" items were found by the lead during the tour, through gremlin-ctl and read-only control calls. The answers are in E:\RustBuild\mem\tour.
- "User" items are the user's own gripes.
- "Picture" items were seen in the user's screenshot of the Trace tab. The user has not yet confirmed them as gripes.

The IDs, columns and order stay fixed while the user decides.

| ID | Where | What | Source | Checked |
|---|---|---|---|---|
| T1 | Save Diagnostics | The file list and the privacy check take about half a minute to appear. Meanwhile the list reads "Files in the zip (...)" above an empty box, there is no privacy box, and nothing says it is working. | Tour | Seen live; the time is from repeated window reads (between about 20 and 35 s), not measured exactly |
| T2 | Save Diagnostics, privacy check | The first "Full path" hit is configuration.json line 616, the Input Tester's path in the program's own install folder. Spec 01 S240 leaves the install folder out. The check reports 1,225 full-path lines, but only 20 plain log lines name the install folder, so most hits are still unexplained. | Tour | The hit was seen in the dialog; its cause and the rest of the 1,225 are not checked |
| T3 | Control call `crash.list` | The answer lists no crash.log lines, although crash.log holds 1,329 lines. They are all crashes of the old Python version, so leaving them out may be by design. | Tour | The answer and the file were read; the code is not checked |
| T4 | Device history (`devices.history`) | Device names keep their padding, for example ' VKBsim Gladiator EVO R  ' and ' VKBSim NXT  SEM THQ FSM.GA '. The Trace tab trims the ends. | Tour | Answer read; not checked against the naming rule 02 S151 |
| T5 | Doctor (`doctor.run`) | Each check is named by its healthy state, so a warning reads "Log When Not Responding is off" with the detail "Log When Not Responding is on". | Tour | Answer read |
| T6 | Control call `binding.explain` | Refused with "No profile is running: start the Run first." This is a question for the user: should it explain the open profile without a Run? | Tour | Answer read; spec 13 S147 not compared |
| T7 | Trace tab | The **Out-of-step check** tick under VKBsim Gladiator EVO R is stuck on (blue) and cannot be ticked or unticked. All three sticks are plugged in: device history has the two Gladiators arriving at 05:11:28 and 05:11:36, and `trace.controls` says connected. EVO R is the only device whose Out-of-step check is on (`oos: true`). | User | Reported by the user; the state was read with `trace.controls`; the cause is not checked |
| T8 | Trace tab, left list | The list is cut off at the bottom: the Qt categories row's "Speed" is half hidden, and the seven new rows (API, Redraws, Path, User actions, System, Plugin activity, Files) are out of sight. No scroll bar shows. | Picture | Seen in the screenshot only |
| T9 | Trace tab | At 04:57 the tab showed the NXT stick "131 of 131" ticked, the HidHide, Screen Saver Mode, Window, OSC (5 of 5) and Timing rows ticked, and Response Times "7 of 9". The screenshot shows everything unticked except EVO R's Out-of-step check, and the status bar says "0 devices · 0 controls ticked". Either the user unticked them, or the ticks were lost. | Picture | The 04:57 state is from a window read; whether the user unticked them is not known |
| T10 | Trace tab, left list | Long names are cut with "...": "Screen Saver Mode (listening, countdow...", "Window (shown, hidden, tray, pages, dis...", "VKBSim NXT  SEM THQ FS...". | Picture | Seen in the screenshot only |
| T11 | Trace tab, lines | Each time Tracing is switched on, it writes a block of about 25 "State" lines (version, profile, settings, every device, Screen Saver Mode). The block appeared twice in seven minutes (05:10 and 05:17). | Picture | Seen in the screenshot only |
| T12 | Trace tab, lines and status bar | The 05:17 state line says "Trace rows ticked: 1 device(s)", while the status bar says "0 devices · 0 controls ticked". The wording "rows ticked: ... device(s)" also mixes rows and devices. | Picture | Seen in the screenshot only |
| T13 | Trace tab, filters | Two filters sit side by side, "Show [All]" and "Points: All ▾". At 04:57 a window read reported the Show box as turned off. | Picture | Seen in the screenshot and the 04:57 window read |

Already known (not repeated above): program.ping ignores its time limit during an input stall (2026-12-23-night-fixes-check.md), to-do 240 (the Input Tester picture's scale) and to-do 241 (the `--test-screen` screen names).
