# Window-to-picture map. Run: python picture_map.py  -> writes pairs.json (status ready) and MAP.md (all rows).
# status: ready = a default-state (or Elite-test) shot exists in test_piccmp_shots.py; needs-state = copy the named test's setup.
import json, os
R = "E:/RustBuild/wt/act-stage2/claude"
GE = R + "/audits/2026-12-15-gui-evaluation"
MD = R + "/audits/2026-12-20-missing-devices/mockups"
VJ = R + "/audits/2026-12-20-vjoy-viewer-complaint/mockups"
LC = R + "/plans/2026-12-19-library-configurations"
PG = R + "/plans/2026-12-19-program-plugins/gripes/pictures"
SH = "E:/RustBuild/plg-shots"
OUT = "E:/RustBuild/tmp/piccmp-run"
E = lambda n: f"{OUT}/PICCMP-{n}.png"
W = lambda c: f"{OUT}/WIN-{c}.png"
P = "test/parity_ui/"
# (name, approved picture, window / command id, state, status, shot or test-to-copy, note)
rows = [
 # --- Elite window, 2026-12-20 set (built from approved pictures) ---
 ("E01-top-missing-hardware", MD+"/missing-devices-proposed.png", "Elite window (plugins.window > Elite)", "real keybinds, vJoy 2 not plugged in", "ready", E("01-top-missing-hardware"), "picture 900x1010 = the Missing devices box; also missing-sticks-proposed.png"),
 ("E02-missing-details", MD+"/missing-sticks-proposed.png", "Elite window", "Details pressed", "ready", E("02-missing-details"), ""),
 ("E03-hardware-vjoy-order", MD+"/hardware-vjoyorder-proposed.png", "Elite window", "real keybinds, wide window", "ready", E("03-hardware-vjoy-order"), "also hardware-vjoy-proposed.png"),
 ("E04-keybinds-properties", MD+"/keybinds-properties-proposed.png", "Elite window", "imported keybinds, Properties box", "ready", E("04-keybinds-properties"), ""),
 ("E05-keybinds-menu", MD+"/keybinds-menu-proposed.png", "Elite window", "right-click on the imported entry", "ready", E("05-keybinds-menu"), "also keybinds-button-proposed.png"),
 ("E06-conflicts", MD+"/conflicts-proposed.png", "Elite window, Conflicts tab", "real keybinds", "ready", E("06-conflicts"), "also conflicts-tab-proposed.png, conflicts-accepted-proposed.png (needs accepted rows)"),
 ("E07-accepted-two-sections", MD+"/accepted-two-proposed.png", "Elite window, Accepted", "3 unbound commands accepted", "ready", E("07-accepted-two-sections"), "also accepted-tab-proposed.png"),
 ("E08-report-yellow", MD+"/banner-dismiss-proposed.png", "Elite window", "load report, not dismissed", "ready", E("08-report-yellow"), "picture is the banner strip only"),
 ("E09-report-grey", MD+"/banner-grey-proposed.png", "Elite window", "load report dismissed", "ready", E("09-report-grey"), "picture is the banner strip only"),
 # --- default-state windows ---
 ("G54-device-library", GE+"/batches-2-4-pictures/54_device_library.png", "tools.deviceLibrary", "default (at 150% UI scale in the picture)", "ready", W("tools.deviceLibrary"), "the picture shows 150%: scale not settable on a running program"),
 ("G55-history", GE+"/batches-2-4-pictures/55_history.png", "tools.history", "default (150% / smallest size in the picture)", "ready", W("tools.history"), "history empty in test mode"),
 ("G115-history", GE+"/approved-pictures/115_history.png", "tools.history", "default; search box", "ready", W("tools.history"), ""),
 ("G58-hidhide", GE+"/batches-2-4-pictures/58_hidhide.png", "tools.hidhide", "default", "ready", W("tools.hidhide"), ""),
 ("G59-device-information", GE+"/batches-2-4-pictures/59_device_information.png", "tools.deviceInfo", "default (Test Stick)", "ready", W("tools.deviceInfo"), ""),
 ("G77-calibration", GE+"/approved-pictures/77_after.png", "tools.calibration", "default", "ready", W("tools.calibration"), "also batches-2-4-pictures/77_calibration.png"),
 ("G86-manage-modes", GE+"/batches-2-4-pictures/86_manage_modes_undo.png", "tools.manageModes", "default; Undo/Redo after an edit needs a mode edit", "ready", W("tools.manageModes"), "default-state layout only"),
 ("G105-search", GE+"/approved-pictures/105_after.png", "tools.search", "default (the picture clicks in the box)", "ready", W("tools.search"), "also 115_search.png, 43_115_search.png"),
 ("G102-export-import-device", GE+"/approved-pictures/102_after.png", "tools.devicePack", "default (tab look)", "ready", W("tools.devicePack"), "picture also shows Live Log Reader tabs: debug.liveLog"),
 ("G102-live-log", GE+"/approved-pictures/102_after.png", "debug.liveLog", "default (tab look)", "ready", W("debug.liveLog"), ""),
 ("P1-plugins-window", SH+"/1-plugins-window.png", "plugins.window", "default, Elite Off", "ready", W("plugins.window"), "also pictures/g2-3-plugins-window.png"),
 ("G66-vjoy-viewer", GE+"/batches-2-4-pictures/66_vjoy_viewer_long_names.png", "tools.vjoyViewer", "needs a card with long names", "needs-state", "", "copy: "+P+"test_vjoy_viewer_modes.py / test_vjoy_viewer_complaint.py"),
 ("G80-module-setup", GE+"/approved-pictures/80_after.png", "Module Setup (Home card menu > Module Setup, or tools.configureInput)", "a card with a module", "needs-state", "", "copy: "+P+"test_setup_window_actions.py, card_helpers.py (open_menu/choose)"),
 ("G78-auto-load", GE+"/approved-pictures/78_after.png", "tools.options, Auto-load page", "an auto-load entry", "needs-state", "", "copy: "+P+"test_options_window.py"),
 ("G79-scripts", GE+"/approved-pictures/79_after.png", "tools.options.scripts", "two or more scripts added", "needs-state", "", "copy: "+P+"test_options_window.py"),
 ("G64-osc-module-setup", GE+"/batches-2-4-pictures/64_osc_module_setup.png", "Input Module Setup of the OSC card", "OSC card (test_screen_saver/osc tests)", "needs-state", "", "copy: "+P+"test_setup_window_actions.py"),
 ("G101-osc", GE+"/batches-2-4-pictures/101_osc_fixed.png", "main window, OSC page", "OSC module", "needs-state", "", "copy: "+P+"test_every_window_opens.py (page 'osc')"),
 ("G62-macro", GE+"/batches-2-4-pictures/62_macro.png", "main window, macro editor", "a profile with a Macro action", "needs-state", "", "copy: "+P+"test_actions_219.py / test_action_list.py"),
 ("G83-key-record", GE+"/approved-pictures/83_after.png", "macro / key recorder", "recording a key", "needs-state", "", "copy: "+P+"test_actions_219_more.py"),
 ("G84-pane-title", GE+"/approved-pictures/84_after.png", "main window, editor pane", "profile with 2 modes, mode changed", "needs-state", "", "copy: "+P+"test_action_list_view.py"),
 ("G85-device-list", GE+"/approved-pictures/85_after.png", "main window, Device Bindings page", "profile + devices", "needs-state", "", "copy: "+P+"test_home_cards.py, card_helpers.py"),
 ("G65-73-71-mapping-editor", GE+"/approved-pictures/71_after.png", "Device Mapping Editor (tools.deviceMappingEditor via a Home card)", "a plugged-in stick with a profile", "needs-state", "", "copy: open_editor() in "+P+"test_device_map_actions.py; also 65_properties_bar, 73_edit_menu, 72_export_failed"),
 ("G109-paused", GE+"/approved-pictures/109_after.png", "main window status bar", "Run started then paused", "needs-state", "", "copy: "+P+"test_mode_badge.py"),
 ("G108-error-box", GE+"/approved-pictures/108_after.png", "an error box", "a load error", "needs-state", "", "copy: "+P+"test_leave_text.py / test_every_window_opens.py"),
 ("G76-reason-tooltip", GE+"/batches-2-4-pictures/76_reason_tooltip.png", "a greyed control", "e.g. Options during a Run", "needs-state", "", "copy: "+P+"test_options_window.py"),
 ("G47-xbox-output", GE+"/batches-2-4-pictures/47_xbox_output.png", "main window, Xbox output view", "Xbox module on", "needs-state", "", "copy: "+P+"test_output_view_not_claimed.py"),
 ("G37-copy-preview", GE+"/batches-2-4-pictures/37_copy_preview.png", "Device Library, Copy preview", "plugged-in stick, copy chosen", "needs-state", "", "copy: "+P+"test_library_copy_undo_names.py"),
 ("G115-library-tag-off", GE+"/approved-pictures/115_library_tag_off.png", "tools.deviceLibrary", "a tag filter off", "needs-state", "", "copy: "+P+"test_library_tab_labels.py"),
 ("G110-input-tester", GE+"/approved-pictures/110_after.png", "Input Tester (separate program)", "-", "needs-state", "", "not a window of this program: skipped in test_every_window_opens; compare by hand"),
 # --- library configurations 1-9 ---
] + [
 (f"L{i}-library-config", f"{LC}/{n}", "tools.deviceLibrary (configurations)", "a device with configurations", "needs-state", "", "copy: "+P+"test_library_configurations.py")
 for i, n in enumerate(["1-library.png","2-save.png","3-import.png","4-make-active.png","5-autosaved.png","6-device-pane.png","7-bindings.png","8-device-map.png","9-compare.png"], 1)
] + [
 # --- plugins window and Elite import ---
 ("P1b-plugins-on", SH+"/1b-plugins-window-on.png", "plugins.window", "Elite turned On", "needs-state", "", "copy: elite_ready() in "+P+"test_plugins_window.py"),
 ("P2-turn-on-question", SH+"/2-turn-on-question.png", "plugins.window", "Turn On pressed (question open)", "needs-state", "", "copy: turn_on() in "+P+"test_plugins_window.py"),
 ("P3-elite-commands", SH+"/3-elite-commands.png", "Elite window", "folder set (elite_ready)", "needs-state", "", "copy: "+P+"test_plugins_window.py (the E01 shot is the same window)"),
 ("P4-map-a-command", SH+"/4-elite-map-a-command.png", "Elite window, Press to Bind", "a command's Map to Control opened", "needs-state", "", "copy: "+P+"test_plugins_window.py"),
 ("P6-theirs-vs-mine", PG+"/6-theirs-vs-mine.png", "Elite window, import", "imported keybinds", "needs-state", "", "copy: "+P+"test_elite_keybinds_properties.py ensure_imported"),
 ("P6c-swap-in-main", PG+"/6c-swap-in-main-window.png", "Elite window, Their hardware", "imported keybinds", "needs-state", "", "copy: "+P+"test_elite_sticks_behind_vjoy.py"),
 ("P7-in-use", PG+"/7-in-use.png", "Elite window, in-use box", "a bound control reused", "needs-state", "", "copy: "+P+"test_elite_real_keybinds.py"),
 ("PG2-1-columns", PG+"/g2-1-columns.png", "Elite window command list", "real keybinds", "needs-state", "", "copy: "+P+"test_elite_list_scroll_columns.py"),
] + [
 # --- vJoy complaint pictures: PROPOSAL mock-ups, to-do 211 decided, not necessarily built ---
 (f"V{n}", f"{VJ}/{f}", "tools.vjoyViewer / Home cards / Output View", "profile with vJoy modes", "needs-state", "", "proposal mock-up: expect differences unless built; copy: "+P+"test_vjoy_viewer_complaint.py, test_vjoy_viewer_modes.py")
 for n, f in enumerate(["1-mode-normal.png","2-mode-switching.png","3-mode-held.png","4-mode-release.png","5-mode-switching-with-trigger.png","6-mode-switching-renamed.png","7-action-renamed-boost.png","8-home-vjoy-not-claimed.png","9-home-vjoy-no-module.png","10-home-vjoy-no-module-unused.png","11-output-view-not-claimed.png","12-viewer-hats-and-mode-chip.png","13-q9-row-kept-in-run.png","14-q9-row-lit-in-extra.png","15-q10-button-to-axis.png","16-q10-axis-row-for-button.png","17-his-setup-evo-r-in-power.png","18-all-recommended-run.png","19-all-recommended-extra.png","20-save-diagnostics.png"], 1)
]

# ---- 2026-12-21 round 3: shots added for the needs-state rows. name -> (status, shot, note). ----
LIB = lambda n: f"{OUT}/LIB-{n}.png"
PLG = lambda n: f"{OUT}/PLG-{n}.png"
VJ_ = lambda n: f"{OUT}/VJ-{n}.png"
ST = "needs his data E:/RustBuild/testdata/vjoy-complaint-2026-12-20 (kept)"
over = {
 "G101-osc": ("ready", f"{OUT}/WIN-main-osc-page.png", "tools.oscMonitor shows the OSC page"),
 "G66-vjoy-viewer": ("ready", VJ_("viewer-run"), "APPROXIMATE: picture is a Test Stick axis row 'vJoy 2 X (no output module)'; the shot is his viewer with long device names (" + ST + ")"),
 "G80-module-setup": ("ready", f"{OUT}/WIN-module-setup.png", "Test Stick card > Module > Module Setup; window title 'Input Module Setup'"),
 "G78-auto-load": ("ready", f"{OUT}/WIN-options-auto-load.png", "Options > Profiles with a new entry"),
 "G79-scripts": ("ready", f"{OUT}/WIN-options-scripts-with-script.png", "profile script_callbacks.xml loaded; UNVERIFIED that its scripts list shows two instances"),
 "G64-osc-module-setup": ("ready", f"{OUT}/WIN-module-setup-osc.png", "OSC card > Module > Module Setup (menu entry name unverified for the OSC card)"),
 "G109-paused": ("ready", f"{OUT}/WIN-main-paused.png", "main window after run.pause"),
 "G85-device-list": ("ready", f"{OUT}/WIN-main-device-bindings.png", "view.deviceBindings with a wired Test Stick"),
 "G47-xbox-output": ("ready", f"{OUT}/WIN-main-xbox-output.png", "view.xboxOutput; empty if no Xbox module in test mode (may differ from the picture on purpose)"),
 "G65-73-71-mapping-editor": ("ready", f"{OUT}/WIN-mapping-editor.png", "default editor state; 71 message strip and 65 Properties bar only if visible by default"),
 "G37-copy-preview": ("ready", f"{OUT}/WIN-library-copy-preview.png", "Copy to Another Stick window; picture is the 'copy preview' for a plugged-in stick"),
 "G115-library-tag-off": ("ready", f"{OUT}/WIN-library-search-tag-off.png", "search typed 'Test', Tag unchecked"),
 "P1b-plugins-on": ("ready", PLG("P1b-plugins-window-on"), ""),
 "P2-turn-on-question": ("ready", PLG("P2-turn-on-question"), ""),
 "P3-elite-commands": ("ready", PLG("P3-elite-commands"), ""),
 "P4-map-a-command": ("ready", PLG("P4-map-a-command"), "control pressed, before Map to Control"),
 "P6-theirs-vs-mine": ("ready", f"{OUT}/PICCMP-10-imported-their-hardware.png", "imported keybinds, Their hardware section"),
 "P6c-swap-in-main": ("ready", f"{OUT}/PICCMP-10-imported-their-hardware.png", "same shot as P6"),
 "PG2-1-columns": ("ready", f"{OUT}/PICCMP-11-command-list-columns.png", "command list scrolled 500 px; picture is the list crop"),
 "V1": ("ready", VJ_("viewer-run"), "his EVO R card in Run; "+ST),
 "V3": ("ready", VJ_("viewer-extra-held"), "Extra held; "+ST),
 "V5": ("ready", VJ_("viewer-extra-held"), "pill with the trigger: same held shot; "+ST),
 "V12": ("ready", VJ_("viewer-extra-held"), "Extra held, hats row, button 5 chip; "+ST),
 "V13": ("ready", VJ_("viewer-run"), "kept dimmed row in Run; "+ST),
 "V14": ("ready", VJ_("viewer-extra-held"), "row lit in Extra; "+ST),
 "V17": ("ready", VJ_("viewer-power-held"), "EVO L button 5 holds Power; "+ST),
 "V18": ("ready", VJ_("viewer-run"), "all recommended, Run; "+ST),
 "V19": ("ready", VJ_("viewer-extra-held"), "all recommended, Extra; "+ST),
 "V8": ("ready", VJ_("home-V8-not-claimed"), "Home vJoy 2 card, button 30 unclaimed; "+ST),
 "V9": ("ready", VJ_("home-V9-no-module-fed"), "Home vJoy 2 card without module; "+ST),
 "V10": ("ready", VJ_("home-V10-no-module-unused"), "Home vJoy 1 card without module; "+ST),
 "V11": ("ready", VJ_("output-view-V11-not-claimed"), "Output View not-claimed section; "+ST),
 "V20": ("ready", f"{OUT}/WIN-help.diagnostics.png", "Save Diagnostics window (command help.diagnostics)"),
}
for n in range(1, 10):
    over[f"L{n}-library-config"] = ("ready", {1: LIB("L1-library-overview"), 2: LIB("L2-save"), 3: LIB("L3-import"), 4: LIB("L4-make-active"), 5: LIB("L5-autosaved"), 6: LIB("L6-device-pane"), 7: LIB("L7-bindings"), 8: LIB("L8-device-map"), 9: LIB("L9-compare")}[n], "simple generated library; the picture's data (EVO R, Alex) differs, compare layout")
SKIP = {
 "G62-macro": "needs selecting an input row and opening its Macro editor in the main window; no existing test drives that (test_actions_219.py only runs actions)",
 "G83-key-record": "needs the macro key recorder open mid-recording; no test drives it",
 "G84-pane-title": "needs an input selected with the editor pane open after a mode change; no test drives it",
 "G76-reason-tooltip": "a tooltip shows on mouse hover; the control API has no hover call",
 "G108-error-box": "needs a profile load error shown; loading a bad profile blocks on the question (ph.load_profile answers it); not safe to script blind",
 "G110-input-tester": "a separate program (skipped in test_every_window_opens); compare by hand",
 "P7-in-use": "needs pressing a control that an existing binding already uses, then the in-use box; no test sets that up",
 "V2": "transient pill state during the mode switch; cannot be held still",
 "V4": "transient pill state at release; cannot be held still",
 "V6": "needs a renamed Change Mode action ('renamed' pill); profile edit not scripted",
 "V7": "needs the Device Bindings screen with a Change Mode action renamed 'Boost'; not scripted",
 "V15": "his profile has no button-to-axis row; covered by V19 (chip 7 names S2) on his setup",
 "V16": "same: covered by V19",
}
import sys
new = []
for r in rows:
    if r[0] in over:
        st, shot_, note = over[r[0]]
        r = (r[0], r[1], r[2], r[3], st, shot_, note)
    elif r[0] in SKIP:
        r = (r[0], r[1], r[2], r[3], "skipped", "", SKIP[r[0]])
    new.append(r)
rows = new

ready = [r for r in rows if r[4] == "ready"]
json.dump([[r[1], r[5], r[0]] for r in ready], open(os.path.join(os.path.dirname(__file__), "pairs.json"), "w"), indent=0)
with open(os.path.join(os.path.dirname(__file__), "MAP.md"), "w", encoding="utf-8") as f:
    f.write("| Name | Approved picture | Window / command | State | Status | Shot or test to copy | Note |\n|---|---|---|---|---|---|---|\n")
    for r in rows:
        f.write("| " + " | ".join(str(x).replace("|", "/") for x in (r[0], r[1].replace(R+"/", "claude/"), r[2], r[3], r[4], r[5] or "-", r[6])) + " |\n")
sk=[r for r in rows if r[4]=="skipped"]
print(len(ready), "ready,", len(sk), "skipped,", len(rows)-len(ready)-len(sk), "still needs-state,", len(rows), "total")
