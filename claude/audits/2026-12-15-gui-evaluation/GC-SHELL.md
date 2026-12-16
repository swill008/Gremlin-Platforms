# GC-SHELL: app shell, Options, tray and look (Gremlin-Platforms 2.0.2)

Start 08:13, end 08:33 (clock of the test PC). Own copy `E:\GuiCheck\GC-SHELL`, off-screen 2560x1440, fake devices.
Area: `01-app-shell.md` section 8 from "Start-up" to "Shared facts", and `09-osc-sound-misc.md` groups "Tray", "Look: dark/light, colours", "Look: UI scale and Windows scaling".
Screenshots: `E:\GuiCheck\GC-SHELL\shots\`.

Counts (statement level, 01 S1-S95 + S154, S155, S180-S182, S199, S201, S202 + 09 S62-S84 = 135 statements):
PASS 55 (several only partly, marked "partly"), FAIL 4, NOT TESTABLE 53, NOT REACHED 23 (list at the end).

## Gripes, worst first

**GC-SHELL-1 | Bug | high | Options > Folders (Select), Options > Profiles (Select Profile, Select Executable, Default profile Select)**
What a user sees: picking a folder or file whose path has a space stores the path with "%20" in it. The setting then points at a folder that does not exist.
Steps: Options > Folders > Export folder > Select, choose `...\My Export Folder`. The row and `option get global/files/export-folder` read `E:\GuiCheck\GC-SHELL\home\My%20Export%20Folder`. Same for Profiles > New Entry > Select Profile on `...\Gremlin Platforms\profiles\p1.xml`: the field and `configuration.json` hold `Gremlin%20Platforms`. Reproduced twice. The user's own data folder, `C:\Users\Stacie\Gremlin Platforms`, has a space, so every picker in their program is affected (Data, Profiles, Modules, Scripts, Export, Logs, History folder, auto-load profile and program).
Expected: the path as Windows shows it (S46: Select should open a picker and keep the chosen folder).
Cause (read, not a test artefact: the test hook hands the same QUrl a real dialog does): `qml/ConfigGroup.qml:261` and `qml/OptionProfileAutoLoading.qml:59` and `:75` use `String(selected).substring("file:///".length)`, which keeps the percent-encoding; the code at `ConfigGroup.qml:209-215` builds URLs the other way round without encoding.
Screenshots: `shots\auto3.png`, `shots\folders_sel.png` (the Select result was read with `option get`).
Certainty: high for the stored string; the real Windows dialog is expected to give the same encoded URL (not proven with a real dialog).
Fix: decode with `decodeURIComponent` or use `selected.toLocalFile()` in these three places.

**GC-SHELL-2 | Bug | medium | Options > Home and the Home page**
What a user sees: Compact view, Show devices without a module and Show disconnected are changed in Options, but the open Home page keeps showing the old look, and its own "Compact view" tick box shows the old state. Closing Options does not help (S49), and leaving Home and coming back (View > Device Bindings, View > Home) only updates the tick box, not the cards.
Steps: Home open, Options > Home > Compact view on. `option get` says yes, the cards stay full size and the Home bar box stays unticked. Clicking that bar box then does nothing visible (the model already says yes), a second click turns it off and the cards change. Reproduced twice, also in the other direction (Options off while the page is compact).
Expected: S44 "take effect when changed", S49 "closing Options tells the program that settings changed".
Cause: `module_window.rs:1378-1390` only raises `PanesChanged` from Home's own setter; Options writes the setting straight to the store.
Screenshots: `shots\main_compact2.png`, `shots\main_compact5.png`, `shots\main_c7c.png`.
Certainty: high. Fix: make the Home model listen for the settings-changed notice for these three keys.

**GC-SHELL-3 | Bug | medium | main window, File > Exit, tray Exit, restart**
What a user sees: the window size and place chosen in a session are forgotten when the program is left with File > Exit (or the tray's Exit, or a restart). Only closing with the X saves them.
Steps: resize the main window to 1500x850, File > Exit (`file.exit`), look at `configuration.json`: `window-width` is still 1400, `window-height` 900; a restart opens 1400x900.
Expected: S79 "saved when it closes and restored at start", S75 (all three ways follow one order).
Cause (read): `Main.qml:2489` saves the place in `onClosing`; the quit path `deactivateThenQuit()` (`Main.qml:1355-1357`) sets `_quitting` and calls `Qt.quit()`, which does not fire `onClosing`.
Certainty: medium: observed config not updated; the X path itself cannot be driven here (the API refuses to close the main window), so the X is not compared. Not a test artefact for File > Exit as far as the code shows.
Fix: call the placement save in `deactivateThenQuit()` as well.

**GC-SHELL-4 | Awkward | medium | Command Palette (Ctrl+K)**
What a user sees: typing "macro", "scripts" or "startup mode" shows one result, just "Options" (Tools), with nothing saying why it matched. Enter opens Options on General, not on the page the words belong to (Actions > Macro, This profile > Scripts, Startup and macros).
Steps: Ctrl+K, type `scripts`, Enter. Repeated for the other two words.
Expected: S65 "the palette finds Options by their words too"; opening the matching page is what the user searched for.
Screenshots: `shots\pal_macro.png`, `shots\pal_q_opt.png`.
Certainty: high. Fix: one palette row per matching Options page ("Options: Scripts") that opens that page.

**GC-SHELL-5 | Awkward | medium | Options > Profiles > Programs and their profiles (New Entry)**
What a user sees: New Entry adds a row of three buttons ("Select Profile", "Browse Executable", "Select Executable"), a switch that reads "Off", a red delete square and two empty text fields with no label and no hint. It is not clear which field is the program and which the profile, nor how "Browse Executable" differs from "Select Executable". The new entry is Off, so it does nothing until the switch is found.
Steps: Options > Profiles > Load profiles automatically on, New Entry.
Expected: labelled fields (placeholder text such as "Program path or pattern", "Profile") and one clear program chooser.
Screenshot: `shots\auto1.png`. Certainty: high.

**GC-SHELL-6 | Awkward | low | Options > Interface > Input highlighting**
What a user sees: with Input highlighting switched off, the Slow / Medium / Fast buttons stay fully lit and still show "Fast" as chosen.
Expected: S201 says a setting that only matters while another switch is on is greyed out under it, with the (i) description still answering.
Screenshot: `shots\highl_off.png`. Certainty: high. Fix: disable and indent the speed row while the switch is off.

**GC-SHELL-7 | Awkward | low | Options > Interface > Ignore Windows display scaling**
What a user sees: after ticking the box and choosing Later, the UI scale slider is still grey, and nothing says it needs a restart to come on. The row also repeats its title inside the control (a lone tick box titled the same) and is the only check box among switches.
Steps: tick the box, Later. Screenshot `shots\after_later.png`. Cancel and Esc on the Restart box work (Esc = Cancel). Certainty: high.
Fix: add to the slider's description "Available after a restart" while the change is pending; use a switch with the title as the row name.

**GC-SHELL-8 | Wording | low | Options descriptions**
Menu paths are written three ways: "Help › What's New" (Show What's New), "File > Exit" and "Tools > History" (Minimize to tray, History rows), "Tools → Device Setup → HidHide" and "Options → Folders" (HidHide and Diagnostic logs rows). The rest of the program, and the Options pages' own "Options › Actions › Macro", use "›".
Expected: one separator ("›", as the glossary rows write menu paths). Certainty: high.

**GC-SHELL-9 | Wording | low | Options > OSC and Options > Actions > Text to Speech**
Each redirect card says the same sentence two or three times: OSC shows "Module setup" / "OSC settings are in OSC › Module Setup." / the same sentence again next to the button; Text to Speech shows "Voice" / "Voice settings are in Voice Settings." / again. Screenshots `shots\opt_OSC.png`, `shots\actions_bottom.png`. Spec S40a/S202 ask for one line with a button. Certainty: high.

**GC-SHELL-10 | Looks | low | Options > Actions number boxes**
The spin boxes have different widths and left edges (0.05 box, 0.10 Threshold box 8 px narrower, 0.01 box wider, History's "20" box tiny). Arrow steps are 0.1 for every box, so the 0.01 "Axis minimum time interval" jumps to 0.11 and the 0.05 "Axis minimum change amount" to 0.15. The profile page shows the same delay with 3 decimals (0.000) against 0.00 in Options, and its title is "Macro Default Delay" against "Default delay". An emptied number box silently becomes 0.00. Screenshots `shots\actions_bottom.png`, `shots\search_macro.png`. Certainty: high.

**GC-SHELL-11 | Awkward | low | Options > Actions > Other**
"Axis minimum change amount" and "Axis minimum time interval" are macro recording settings (their keys are `action/macro/...`) but sit under a catch-all "Other" group below Text to Speech, not under Macro. S41 says unplaced settings go to "Other", so this is a placement gap. Certainty: high.

**GC-SHELL-12 | Looks | low | start-up notices ("Settings Reset", "Folder Not Found")**
The boxes are only 320 px wide, so long paths wrap in the middle of a name (`...configuration.json.bad-202612` / `15-082528`), the folder notice uses an ASCII "->" and runs two entries together without a gap. There is no Copy button for the path (the error box has one). Screenshots `shots\reset_notice.png`, `shots\folder_nf.png`. Certainty: high.

**GC-SHELL-13 | Looks | low | dialogs with a chosen default**
The Restart box paints "Restart" red (the danger colour used for delete and Clear) and the start-up box "Last Profile Didn't Open" makes "Forget It" the default, so Enter forgets the profile. Screenshots `shots\ignore_scaling.png`, `shots\lastbad.png`. A restart and a keep are the safe choices. Certainty: medium (a taste call).

**GC-SHELL-14 | Looks | low | Home cards, "Output View" button**
In dark mode the button is a barely lighter band with no border, so it reads as text and not as a button; in light mode the same button is a heavy black bar. Screenshots `shots\main0.png`, `shots\light_main.png`. Certainty: high.

**GC-SHELL-15 | Looks | low | toolbar, Health button**
The Health icon and caption are drawn dim grey like a disabled button next to white ones; there is no tooltip reason in the read (state `healthToolbarButton`). It is also not in S58's list of toolbar buttons (see Spec drift). Screenshot `shots\main0.png`. Certainty: medium.

**GC-SHELL-16 | Missing | low | Debug > Save Window State**
The menu item does nothing the user can see: no file, no message. The result goes only into system.log ("Window state (asked for):"). The word "Save" suggests a file. Certainty: high. Fix: say where it went, or call it "Write Window State to Log".

**GC-SHELL-17 | Looks/Missing | low | keyboard in Options**
Tab order is sensible (sidebar, search, then rows) and Space toggles a switch, but the focus mark on a switch is a thin dotted outline that is hard to see on the dark card (`shots\tab1c.png`). The Add Action Menu can only be reordered by mouse drag; there is no keyboard way. (The drag itself could not be proven here: the test drag did not reorder, probably because it sends no intermediate moves.) Certainty: medium.

**GC-SHELL-18 | Bug | low | qt.log noise from Options rows**
Cancelling the Restart box logs `qt.qml.binding.removal ... OptionWindowsScale.qml:65` (`_box.checked = _before` replaces the binding at :31), and filling the auto-load fields logs the same for `OptionProfileAutoLoading.qml:58` (replaces the binding at :155). Evidence: stdout of the first run (`out.txt` before the restart). After the binding is gone the field/box no longer follows its model. Certainty: high for the warnings, low for any visible effect.

**GC-SHELL-19 | Looks | low | Options after a UI scale change (seen once)**
After dragging the UI scale slider from 200 % to 70 % the "Input names" drop-down stretched past the right edge of the window (`shots\sl2.png`); it was fine at 70 % when reached from 150 %. Could not repeat it with a second drag, so certainty is low.

**GC-SHELL-20 | Looks | low | Options search**
While search results show ("5 found") the sidebar still highlights the section that was open before (Home, in `shots\search_macro.png`), and the title says "Search". Certainty: high.

**GC-SHELL-21 | Awkward | low | Options window, reopening**
Options always reopens on General, not where the user left it, after the size is remembered. Low; the Home toggles pair badly with it (see GC-SHELL-2). Certainty: high.

### Spec drift (code ahead of the page, no user harm; for the page update)
S58 lists the toolbar without Health, but Health sits between Search and Mapping Editor. S65 lists menus without Tools > OSC Monitor, Drivers…, Health…, Xbox Setup…, What's New…, Debug > Save Window State. The "Help" item is called "Help" where S65 says User Guide (the glossary wins). Options > Interface shows "Input highlighting" speed buttons that no spec line names.

### Could not prove (not listed as gripes)
- What's New and the error box showed text in a condensed display font in the second start of my copy; qt.log of that start holds thousands of "QFontEngineFT: Failed to create FreeType font engine" lines, so it is the off-screen font set-up. Separately `WindowWhatsNew.qml:262-265` sets no `font.family` on its TextEdit (S78 says fonts come from Style only); not seen on a real display.
- With a hand-edited `configuration.json` a UI scale of 9999 or a drop-down value "Explode" is read and kept (bad number and bad tick values fall back to the default). Only the UI scale is clamped when used (window came up at 200 %). A typed file edit only; S25 holds for wrong types.

## What was tested through the real screen
Main window: all 5 menus and 3 sub-menus, 11 toolbar buttons, Command Palette (open, search, no match, Enter, Esc), Mode box (opens), Manage Modes (opens), status bar (Stopped, Running, unsaved while running, save line), About, What's New, Check for Updates, Save Diagnostics (zip written, no user name inside), Live Log Reader (open), History (from Options).
Options: all 8 sections plus the 3 "This profile" pages, every setting changed with the mouse and checked with `option get` and `configuration.json` (switches, selections, number boxes, segmented buttons, folder Select and Reset, Add Action Menu tick and Reset, auto-load entries), search (30 queries incl. odd and 400-character text), Escape, size memory, History button, one-window rule, restart (settings read back unchanged except Start with Windows, see NOT TESTABLE).
Look: dark and light on main, Options, History, Live Log Reader, Health, error box; UI scale 70, 100, 150, 200 % with the real slider, smallest sizes: main 910x490 / 1300x700 / 1950x1050 / 2520x1380, Options 630x420 / 900x600 / 1350x900 / 1800x1200.
Wrong-user tries: Save-quit and Cancel at Save As, Exit while running with unsaved changes (Cancel keeps running), New with unsaved (Cancel, Discard), restart with unsaved changes (Cancel), damaged, empty and half-bad settings file, a last profile that will not open (Keep, Forget It), an unwritable data folder, a bad profile file, unplug while running with Options open, Options opened twice.

## Coverage: 01 App shell section 8
| S | Result | Evidence |
|---|---|---|
| S1 | PASS (partly) | Ignore scaling kept across restart: slider on, window 2520x1380 at 200 % from the file |
| S2 | PASS (partly) | after an unreadable file the flag reads no |
| S3 | NOT TESTABLE | restart is blocked in test mode ("Restart failed: real ports are off", system.log) |
| S4 | NOT TESTABLE | module order is not visible from the screen |
| S5 | PASS | fresh home gets api, device library, export, history, logs, modules, profiles, scripts, recovery, tester |
| S6 | PASS | window size of Options and other remembered choices survived a start |
| S7, S8 | NOT REACHED | start.sh cannot pass `--profile` |
| S9 | PASS | unreadable last profile: empty profile + Keep / Forget It box; Esc = Keep; Forget It cleared last and Recent |
| S10 | NOT REACHED | needs `--enable` / `--start-minimized` |
| S11 | PASS | Settings Reset showed once |
| S12 | NOT REACHED | joystick driver start failure cannot be forced |
| S13 | NOT TESTABLE | no user-plugin screen exists |
| S14-S16 | NOT TESTABLE | off-screen logs the box instead of showing it; a forced failure (unwritable folder) gives the Folder Not Found notice, not this box |
| S17-S20 | NOT TESTABLE | second-copy scan is skipped off-screen (S21) |
| S21 | PASS (partly) | notices shown as program dialogs; file dialogs answered by the test hook; read_tray reports an icon "shown" |
| S22 | NOT TESTABLE | platform choice |
| S23 | PASS | update check says "Offline: the update check is turned off here" |
| S24 | PASS | config stays in `%USERPROFILE%\Gremlin Platforms` while the data folder was pointed elsewhere |
| S25 | PASS (partly) | bad number and tick value fell back, others kept; range and drop-down values not checked (see Could not prove) |
| S26 | PASS | kept as `configuration.json.bad-20261215-082528`, notice once, defaults |
| S27 | PASS | empty file: nothing kept aside, no notice |
| S28 | PASS | bad values did not hang the start |
| S29 | NOT TESTABLE | temp-file swap not observable |
| S30 | PASS | config written about 1-2 s after a change; changes survived Exit and Restart |
| S31 | NOT TESTABLE | tools without Qt |
| S32 | NOT REACHED | no unchanged-write probe |
| S33 | PASS | settings-version and last-run-version 2.0.2 in the file |
| S34 | PASS | History lines "Changed <Options names>"; Diagnostic logs, Log When Not Responding not recorded; first-start entries absent |
| S35 | PASS | no first-time entry in History |
| S36, S38 | NOT TESTABLE | |
| S37 | retired | |
| S39 | PASS | Tools > Options, toolbar button, palette all give one window |
| S40 | PASS | General, Interface, Actions, Voice Settings, Profiles, Home, OSC, Folders (+ This profile pages) |
| S40a | PASS | button opens OSC Module Setup (wording: GC-SHELL-9) |
| S202 | PASS | Text to Speech redirect (wording: GC-SHELL-9); Voice Settings section opens |
| S41 | PASS (partly) | rows once; action-priorities hidden; Diagnostic logs and highlight speed missing from `options` list (API only) |
| S42 | PASS | General has Startup and Tray, Devices, vJoy, Control, Diagnostics, History; Actions as listed |
| S43 | PASS | name, description and group searches work; "Other" only hits descriptions |
| S44 | PASS | switches, numbers, drop-downs act at once; number text saves on Enter / leaving; path boxes are read-only |
| S45 | PASS | real names, US spelling |
| S46 | FAIL | Select stores "%20" (GC-SHELL-1); Reset works |
| S47 | PASS | History button opens History filtered to Settings |
| S48 | PASS | Esc closes; size 1000x760 remembered; minimum sizes fit the screen |
| S49 | FAIL | Home keeps old look after Options closes (GC-SHELL-2) |
| S50 | PASS | Restart / Later / Cancel; Cancel and Esc undo |
| S51 | PASS | slider grey while Windows scaling is on, applies on release when off |
| S52 | PASS | Options, History, Live Log Reader, Health, error box all switch at once |
| S53 | PASS (partly) | tick, "25 of 27", Reset to Default (saved); drag NOT TESTABLE |
| S54 | PASS | New Entry, edit, remove saved at once |
| S55 | NOT REACHED | Live Log Reader's own Diagnostic logs control not compared |
| S56 | NOT REACHED | needs an error with logs Off |
| S201 | FAIL | Input highlighting speed is not greyed (GC-SHELL-6); no other main-Options sub-option |
| S57 | NOT TESTABLE | title bar is Windows-drawn; test window title is the profile name ("* Untitled" when unsaved works) |
| S58 | PASS | order Home, Run, vJoy Viewer, Input Tester, Search, Mapping Editor, Device Library, Logical Device, Options, plus Health (drift) |
| S58a | PASS (partly) | bar order and divider seen; narrow behaviour NOT REACHED |
| S58b | PASS (partly) | arrows show on Logical Device and Device Bindings; not clicked |
| S59 | PASS | Run / Stop with accent colour |
| S60 | PASS (partly) | vJoy Viewer opens; close by second click not tried |
| S61 | PASS | Home and Logical Device icons in the accent colour while shown |
| S62 | NOT REACHED | minimum window (1300 at 100 %) is wider than the toolbar, captions never hide |
| S63 | PASS (partly) | Mode list opens with tooltip; follows after New |
| S64 | PASS | Stopped / Running (unsaved changes), last save line "Saved the profile to ..." |
| S65 | PASS (partly) | one list for menus, palette, shortcuts; extra items (drift) |
| S66 | PASS | Home hidden on Home, Xbox Setup hidden, nothing greyed |
| S67 | PASS | Ctrl+N, O, S, Shift+S, K, Shift+F, F1 all act; shown beside commands |
| S68 | PASS (partly) | open, type, Enter, Esc, empty state "No command matches"; Up/Down not pressed |
| S69 | NOT REACHED | |
| S70 | PASS | no Run/Stop in menus or palette |
| S71 | PASS (partly) | Save / Discard / Cancel on New; panels with edits NOT REACHED |
| S72 | PASS (partly) | Ctrl+S on a new profile opens Save As; folder NOT TESTABLE (dialog is a test hook) |
| S73 | NOT REACHED | would open Explorer on the user's screen |
| S74 | PASS | error box wraps, Copy Details, OK; Esc closes it and notices |
| S75 | PASS (partly) | Exit asks Save / Discard / Cancel with Run on; tool-window and panel steps NOT REACHED |
| S76 | PASS | Cancel on Exit and on Restart left the program running |
| S77 | PASS | cancelling Save As from the quit's Save called off the quit |
| S78 | PASS (partly) | Run stopped, settings written on Exit; thread naming not visible |
| S79 | FAIL | not saved by File > Exit (GC-SHELL-3) |
| S80 | NOT TESTABLE | API will not close the main window |
| S81 | NOT TESTABLE | restart blocked in test mode; the save question before it works |
| S82 | NOT REACHED | |
| S154 | NOT TESTABLE | |
| S83 | PASS (partly) | tray tooltip "Gremlin-Platforms"; icon pictures NOT TESTABLE |
| S84-S89, S199 | NOT TESTABLE | `test.read_tray` gives only shown/trayed/tooltip, menu "-"; no window manager to minimize or press the X |
| S90-S95, S180-S182 | NOT TESTABLE | thread and timer rules are not on screen |
| S155 | NOT REACHED | other agents' pages |

## Coverage: 09 Tray, Look
| S | Result | Evidence |
|---|---|---|
| 09 S62 | PASS | icon shown, tooltip "Gremlin-Platforms"; idle/active picture NOT TESTABLE |
| 09 S63-S73a | NOT TESTABLE | no tray menu, left-click, X or minimize in the off-screen copy |
| 09 S74 | PASS | dark mode applies at once |
| 09 S75, S78 | NOT TESTABLE | source rules (colour tokens, fonts); a guard test owns them |
| 09 S76 | PASS | light mode is a grey mode, no white surface (`shots\light_main.png`) |
| 09 S77 | PASS | menus, drop-downs and palette look alike |
| 09 S79 | PASS | error box and notices readable in both themes (light contrast of greyed Live Log tabs is poor, low) |
| 09 S80 | PASS | slider disabled with Windows scaling on |
| 09 S81 | PASS | slider 70-200 applies on release; 150 % window 1950x1050, 200 % 2520x1380, 70 % 910x490 |
| 09 S82 | PASS | Restart / Later / Cancel; restart itself NOT TESTABLE |
| 09 S83 | PASS (partly) | all windows no larger than the 2560x1440 screen from 70 to 200 %; smaller screens NOT REACHED |
| 09 S84 | NOT REACHED | needs a small screen |

## Already known
- "Driven by: [nothing]" brackets and "vJoy 1" names on Home cards (settled).
- Item 11, "Device map picture folder" listed by `options` in the first start of my copy but not shown in Options (withdrawn for the user's program).
- Fixes from 2026-12-14 that HOLD: About reads "R2 2.0.2"; Esc closes the error box and the notices; no "Changed Actions offered" at first start.
- To-do 199 (live updates while hidden) not touched.
- Test-copy limits (not gripes): Start with Windows reads the real sign-in list, so it reads "no" after any restart; the Input Tester is not started ("Input Tester not started (test mode)"); the Restart box ends the copy without a new start; `test.answer_dialog` answers queue up and a stale one was used by a later Save (the profile got saved as `diag.zip`).

## NOT REACHED / NOT TESTABLE, in short
Reasons: (a) the copy cannot be started with `--profile`, `--enable`, `--start-minimized`; (b) off-screen has no tray menu, X, minimize or second-copy scan; (c) restart is blocked by the real-ports guard; (d) Explorer and the real file dialogs would open on the user's screen; (e) thread and timer rules (S90-S95, S180-S182) are not visible from the screen.

## What works especially well
- The Save / Discard / Cancel and Restart / Later / Cancel boxes all answer Esc as Cancel and call off the quit or restart behind them.
- Damaged or empty settings files are handled: kept aside once, one notice, nothing hangs.
- Options search is fast and robust (odd characters, 400 characters, group titles).
- Every Options window and the notices follow dark and light at once; scale 70 to 200 % keeps all pages usable, with scrolling at the smallest size.
- Save Diagnostics leaves a clear "saved to" line and the zip holds no user name.
