# Lead: the user's real installed 2.0.2 and a test copy on a copy of the user's data (2026-12-15, 08:13-08:20)

Real program: every window opened, read, pictured (E:\GuiCheck\LIVE\shots) and closed; 22 of 22 opened; no ERROR log line.
Run on the real vJoy driver: 5 starts (145-184 ms) and 5 stops (52-74 ms), all clean. Nothing changed or saved.
Data copy: E:\GuiCheck\REAL (paths rewritten to E:). Backup of the user's data: E:\GuiCheck\user-data-backup (337 MB).

Candidate gripes
- LIVE-1 Mapping editor: choosing the NXT throttle takes 3.3-3.9 s on the real program (4 of 4); Keyboard and OSC maps 0.1 s. The same map in an off-screen copy opens in 0.25-0.34 s (3 of 3), so it belongs to the real PC setup (screen, graphics or real devices); cause not known. Whether the window freezes meanwhile: not proven (Screen Saver Mode had switched the throttle off before the test).
- LIVE-2 vJoy Viewer shows unplugged sticks (Gladiator L and R) with normal centered bars, no "Not connected".
- LIVE-3 Tabs not selected are nearly invisible (Export / Import Device "Import"; Live Log Reader "Config", "Input Monitor", "Trace"): look disabled.
- LIVE-4 Driver versions disagree: HidHide window 1.4.181.0 vs Drivers 1.5.230; Xbox Setup ViGEmBus 1.21.442.0 vs Drivers 1.22.0.
- LIVE-5 HidHide lists the three vJoy devices as "Shaul Eizikovich vJoy - Virtual Joystick" x3; only the path differs.
- LIVE-6 HidHide "HIDDEN" stamp covers the device's name and path.
- LIVE-7 Module Setup says names are set in the Device Mapping Editor, yet each row has a Friendly name box.
- LIVE-8 Module Setup: "Axis 1" while Calibration, Health, Bindings say "X Axis"; "Add Image…" (stick) vs "Import Image…" (vJoy) though both have a picture; "Save Module" vs "Save Module and Profile".
- LIVE-9 Health: 79 rows for two unplugged sticks; identical rows repeat (X Rotation 4 times, Button 1 twice); Search repeats the same.
- LIVE-10 Search box turns bright white when focused; every other field stays black.
- LIVE-11 Device Information: opens too narrow, name cut and Device ID off-window; Joystick ID is -1 for every device.
- LIVE-12 Mapping editor and Device Library start empty (no device chosen), even with one stick plugged in; the mapping editor says it twice.
- LIVE-13 Library status bar: wide gap between Undo and Redo.
- LIVE-14 Home cards cut the name ("VKBSim NXT SEM THQ F…", "VKBsim Gladiator EVO …") with room left; L and R cannot be told apart when both cut.
- LIVE-15 Xbox card says "0 buttons 0 axes 0 hats" for a pad in use.
- LIVE-16 Scroll bars show full height where nothing scrolls (Auto Mapping, Manage Modes, Help, Calibration style grey slab).
- LIVE-17 Drivers: "Tick the drivers to install" with nothing to tick, and Apply enabled with nothing to do.
- LIVE-18 Screen Saver Mode: the "x" between the minutes and Windows' time has no explanation.
- LIVE-19 Device Bindings: "Clear" sits between the three filter boxes; two page bars before the list starts.
Not a gripe (checked): Start with Windows is really on (the entry exists in the real registry).
- LIVE-20 vJoy Viewer: the label "vJoy 2 X (no output module)" runs under the blue bar and can't be read (E:\GuiCheck\REAL\shots\viewer.png).
- LIVE-21 After the Device Mapping Editor has been opened once, Options > General gains an "Other" heading with "Device map picture folder", an internal memory, not a setting. Seen in the user's real program (read_Options.txt, 08:14) and the test copies. Yesterday's item 11, withdrawn because it was not seen before the editor had been opened; opening the editor is the trigger.

Input Tester on the real PC (08:31, 08:33; picture E:\GuiCheck\LIVE\shots\tester.png): starts, reads all devices, verdict "Pass: 1 hidden, 3 shown" is right (NXT hidden, vJoy 1-3 visible), writes its result back; closed again both times.
- LIVE-22 Input Tester: "vJoy Device 1 ... not in use / no profile output" although the open profile sends to it; its stick is only unplugged (expected.json fed_by is empty then).
- LIVE-23 Input Tester looks and reads unlike the main program: green switch (blue elsewhere), clear tabs (faint elsewhere), "Gremlin" alone ("In Gremlin", "GREMLIN'S VIRTUAL JOYSTICKS", "Gremlin's list"), second lines not lined up with the names (NXT and Xbox rows).
- LIVE-24 Input Tester lists 4 Xbox pads with no state at all (off? unseen?).
- LIVE-25 What's New shows no release date for 2.0.2 although the notes file has "Released 2026-12-14" (picture What_s_New.png; the cause is with GC-TOOLS-2).

Esc on popups (08:39): in a visible copy a real Esc closes the error box (2 of 2) and so does the control tool's (1 of 1); off-screen copies ignore Esc on it (3 of 3). So "Esc / Enter does nothing" seen off-screen is a test artefact until shown in a visible copy: GC-RUN-14, GC-ACTIONS "already known" Esc, GC-DEVICES-12, GC-TOOLS-6 need a visible re-check.
