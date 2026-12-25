# To-do

Only valid concerns are tracked here (user, 2026-12-11: "I want to track only valid concerns"). Every item was checked against the code on 2026-12-11; finished, stale and invalid items were removed, each with its verdict and proof, to `claude/audits/2026-12-11-todo-audit/` (the old list is `todo-before-audit.md` there).

**Format** (checked by `test/unit/test_todo_items_have_proof.py`): each item starts `N. STATUS (checked YYYY-MM-DD) concern`, STATUS one of OPEN, PARTLY, PLANNED, PARKED, HANDS-ON; OPEN and PARTLY items have an indented `Proof:` line (file:line, commit or failing test); PLANNED, PARKED and HANDS-ON items have an indented `Kept:` line saying whose choice it is. Numbers are never reused; a new item takes the next number after the highest. When an item is done, remove it and say in the commit what fixed it.

| Status | Items |
|---|---|
| OPEN | 20 |
| PARTLY | 2 |
| HANDS-ON | 9 |
| PLANNED | 21 |
| PARKED | 10 |
| Total | 61 |

## Open concerns

18. PARTLY (checked 2026-12-16) There is no screenshot test suite across UI scales (70 to 200 %).
    The Python fit tests went with the Python program; the one fit test found is native/crates/ui/src/layout_qml_tests.rs:591, which runs at one scale. The window audit opens every window at one scale.
    Proof: no test file for scales in test/ or native/crates/ui/src; range in native/crates/ui/src/option_models.rs:16 SCALE_MAX.

20. OPEN (checked 2026-12-16) qml/action_kinds.js keeps its own hand-written table of action names and kinds instead of taking them from the action table (gap GL-257).
    A new action not added to it falls under "Other" in the Add menu and in Options › Actions. The fix is a kind in native/crates/actions/src/plugin_table.rs (PLUGINS), with GL-217.
    Proof: qml/action_kinds.js:10; plugin_table.rs:13 has no kind.

137. OPEN (checked 2026-12-16) There is no guard test for the glossary's words any more, so new wording slips go unnoticed.
    test/unit/test_glossary_words.py was deleted with the Python program (17603e9ab). The slips it left ("centre" in Help and the Input Tester) were fixed 2026-12-16. Rebuilding it over qml/ and action_plugins/ is a test-only job.
    Proof: `git ls-files test/unit` has no glossary test, 2026-12-16.

146. OPEN (checked 2026-12-16) Help explains how to add a script to a profile but has no topic on writing one (decorators, the gremlin imports, an example).
    The script API is native/crates/scripting/src/decorators.rs, with examples in native/crates/scripting/examples/.
    Proof: qml/help/options_profile.js has only "Add scripts to a profile" and "When a script can't load".

147. OPEN (checked 2026-12-16) The vJoy script variable's `label` still returns the placeholder "Bla 123"; no window reads it, so it can be removed.
    qml/ScriptConfiguration.qml reads `label` only for the Keyboard and the physical input variables.
    Proof: native/crates/ui/src/scripts_window.rs:532.

150. PARTLY (checked 2026-12-16) We use upstream's dill2.dll (renamed dill.dll) but don't call a shutdown before the program ends, as upstream does since 5958aed8.
    It touches the device-input layer, so it needs the user's go and a live device test. Whether our DLL exports the call is not verified.
    Proof: native/crates/drivers/src/dill.rs:42-55 resolves 10 functions, none of them shutdown.

165. OPEN (checked 2026-12-16) Help leaves out facts that the 2026-11-22 Help rewrite could not confirm.
    (Numbered 0o before 2026-12-11.)
    What Bidirectional and Prefer Center do; whether keys added on the Keyboard page are selected automatically; the Appearance sections Shown, List and Text; whether Esc keeps an edited Library description; the HidHide technical table against HidHide 1.5.230; whether TouchOSC replies on its sending port.
    Each needs a check in the code or the running program before Help can state it.
    Proof: qml/help/device_bindings_actions.js:725 only says "Bidirectional and Closest to Center are also offered", with no explanation.

196. OPEN (checked 2026-12-16) The OSC page's "last seen" time follows the PC's uptime in test mode (09 OSC-LAST-SEEN-UPTIME-TEST-MODE). Test copies only; the real program is right.
    The rest of FULLCHECK-FIX-BATCH was built and tried on the installed build on 2026-12-14 (952c62caf).
    Proof: claude/program-map/09-osc-sound-misc.md, gap OSC-LAST-SEEN-UPTIME-TEST-MODE.

202. OPEN (checked 2026-12-19) A configuration's vJoy counts are read back out of the stored display line, so a change of the line's words silently changes what `library.json` stores (gap LIB-VJOY-READBACK).
    Audit: claude/audits/2026-12-19-library-configurations/pack.md section 6, item 2. The counts should come from the wires.
    Proof: native/crates/core/src/device_zip.rs:2162 (`text.split_once('→')`, then a search for "vjoy N").

203. OPEN (checked 2026-12-19) `input_word` is written three times with the same words (gap LIB-DUP-INPUT-WORD).
    Proof: native/crates/core/src/device_zip.rs:1111, native/crates/core/src/library_copy.rs:1062, and `input_words` at native/crates/core/src/library_contents.rs:638.

204. OPEN (checked 2026-12-19) A device file always says `version` 1 while the program's `PACK_FORMAT` is 2, so the check for a file from a newer program can never trigger from a real file (gap LIB-GMAP-VERSION).
    Proof: native/crates/core/src/device_zip.rs:43 (`GMAP_VERSION` 1) against native/crates/core/src/device_pack.rs:48 (`PACK_FORMAT` 2).

206. OPEN (checked 2026-12-19) The Home page holds the window for about a second after a big change of the open profile: its cards walk the whole profile again for every notice (gap HOME-CARDS-REWALK).
    Measured with 1024 bindings right after Make Active: cantSendChanged handled 5 times at about 75 ms each, moduleFilesChanged 273 ms, bindingsChanged 151 ms, and after them a card reload and one walk per `bound_line`. Each walk is cheaper since (core/src/usages/ask_once.rs, not measured in the program). One walk per burst of notices, shared by the cards, would do.
    Proof: native/crates/ui/src/module_model.rs:965 (one walk per cantSendChanged); native/crates/app/src/modules_world.rs:246 (`wires`) and 273 (`cant_send_bindings`) each copy and walk the profile; ui/src/module_window/cards.rs:404 (`bound_line`). Timing log and stack samples of the built program, 2026-12-19.

207. OPEN (checked 2026-12-19) Pictures are compared by name only for "edited since saved": a picture replaced under the same name does not make a configuration edited (gap LIB-PICTURE-NAME). Found by the core review of D-LIB-CONFIGS.
    Audit: claude/audits/2026-12-19-library-configurations/REVIEWS.md.
    Proof: native/crates/core/src/library_contents.rs about :835 (`stick_digests`: "a picture's bytes are not in them"); `picture_digest` in `library_contents/compare.rs:409` does use the bytes for Compare, so only the edited check is blind.

209. OPEN (checked 2026-12-19) After Make Active (and Restore) the Device Library's message line shows internal file names: "Saved Share Stick\module.json for Share Stick. The previous file was kept as Share Stick\imported\module 2026-12-19_06_33_32.json. ..." It wraps to 2-4 lines and squeezes the pane in a narrow window; the message of the last change also stays while a page is open. Older than D-LIB-CONFIGS (ported 2026-12-11). Found by the look check of the D-LIB-CONFIGS build.
    Proof: native/crates/core/src/device_pack.rs:4175 (`The previous file was kept as {folder_name}\imported\{backup_name}.`); pictures E:\RustBuild\cfg-shots\final\s100_7fold.png, s100_8narrow.png, s100_2save.png.

210. OPEN (checked 2026-12-19) In the installed program at the user's screen scale the Device Library pane's first tab reads "Overvi…": the tab is narrower than its word (D-LIB-CONFIGS, S78). The off-screen look check at 100 % and 150 % did not show it.
    Proof: screenshot of the installed 2.0.6 build, E:\RustBuild\cfg-shots\installed-library.png (2026-12-19 06:56); the tab row at qml/LibraryDetails.qml:310 (objectName "libraryTab_" + the tab id).

233. OPEN (checked 2026-12-21) The control-tool pipe test `test_received_nan_or_infinity_text_refused_as_bad_frame[{"a":Infinity}]` failed once with "no frame arrived in time" (its 5 s limit) while all 6 unit parts ran together during the 2.0.7 release checks; it passed in 9 runs alone. Test code only (tools/gremlin_mcp), not the program.
    Proof: test/unit/test_pipe_wire.py (the NaN/Infinity parametrize); tools/gremlin_mcp/pipe_wire.py:624 (the timeout raise); run log E:\Claude\gremlin-test-run.log 2026-12-21 20:00.
265. OPEN (2026-12-24, trial 9) Words round 2: every new on-screen or control-API sentence added after the user's question-30 approval (E:/RustBuild/tmp/check-stage1/WORDS-T9b.md: the grid's refusals and action labels, "That gate is part of a central box.", "Select a box, a connection or a frame to delete.", and others) goes to the user for approval, then into the glossary.
266. OPEN (2026-12-24, trial 9) Three no-bands display gaps to fix at the final merge: WORLD-ABOVE-ORIGIN (an item moved above or left of the map's start can't be scrolled to); a found path brought to the view's top cuts its mode tag; box culling ignores the tag's room.
267. OPEN (2026-12-24, trial 9) The end-to-end behaviour tests' assumptions to confirm on the first trial 9 run (box/e2e: profile.get {part: "xml"}'s key; the frames test's empty canvas point; the inherited chip's dim not covered); real mouse gestures on dimmed boxes, a real Ctrl-drag and a Library drop stay with QML tests.
270. MATCHED TO THE PROGRAM (user 2026-12-24, ~18:38: "lets leave the current program as it is and update the spec to match it ... I will change it later anyway after i test it. so for now lets match the current program."; ~18:40 "agreed", questions 47, 49 b, 50 a, 51 a, 52 a). The spec was changed to say what the program does today; after testing, the user may want each back or changed. Statements changed this way: (1) 16 S164 and S189 and 13 S179: the Action Library window has no Use in Flow Editor button, menu item, double-click or Enter, and no `actionLibrary.useInFlowEditor`; Use in Flow Editor stays on the editor's docked Library panel menu, and dragging a row onto the chart inserts it (question 49 b). (2) 16 S194: the "Other actions of this profile use vJoy N too" warning is shown for an output the profile already sends in any mode, while the flow's output stays on that vJoy, and for a vJoy chosen that the flow's own actions already use; it does not check the profile's use of a chosen vJoy (question 47). (3) 16 S99: an item gets its first place when any view first lays it out, shown or not (question 51 a). (4) 16 S209: Hold to repeat a key is one Macro box (answer 10 a); the S2-E-PICTURES gap is closed (pictures approved about 10:23). (5) New decision D-16-PROGRAM-IS-THE-STANDARD on page 16 section 12: the program's screens are the picture standard; later differences pause the install for the user's side-by-side (question 50 a). Status: open, until the user has tested and answered. (6, added ~19:30) Show Only a Mode: a frame drag carries every box fully inside it, dimmed or not (the user's 28 a said only the normal boxes; that part was never built, so the Help says what the program does); the mode choice clears when the profile no longer has that mode, deleted or renamed.

## Hands-on checks (the user)
268. OPEN (2026-12-24, trial 9 live check) With the user after the trial 9 install: item 50 (double-clicking a Claim gate leaves the main window behind), item 53 (Stage 2's Action Library drag, live), FIX-LIST 6/56 (Keyboard Shortcuts' keys on one line on the real window).

5. HANDS-ON (checked 2026-12-16) The person-only checks from the 2026-10-07 hands-on run are still to be done by the user.
    They are the "Needs a person" sections of each file in claude/hands-on-results/ (real sticks, sound, native dialogs, network and update, a fresh exe). The program-run part (247 rows) and its fixes and decisions (old 5a, 5b) were done 2026-10-07.
    They were written for the Python program; which of them still matter for the Rust program is not checked.
    Kept: only the user can run them on real hardware.

197. HANDS-ON (checked 2026-12-16) Voice Settings (and the Device Map options built in the same batch) are still marked "live check pending" on the map; the user will test them.
    Voice Settings (01 S202 rows, 05 S182, 09 S181-S193, 14 voice rows) and the Device Map Options sub-options Press to find / Filter the pool (07, near line 72), built 2026-12-13 (NF-BUILD). Only the Kokoro download and playback is recorded as tried. User, 2026-12-14: "Ill test the voice settings later. put on the to do". When tested, the lead clears the "live check pending" marks on those pages.
    Proof: claude/audits/2026-12-14-prerelease-map-check.md lists the pages still marked "live check pending".
    Kept: only the user can test the voices by ear (user's choice, 2026-12-14).

225. HANDS-ON (checked 2026-12-21) **HANDS-ON-CHECKLIST** One list of every gap the 2026-12-21 gap audit left for a check on the user's own PC, grouped by window or area; each line names the program-map page and the gap id (section 10 of that page says "on the hands-on checklist (todo 225)").
    Work down it and tell me what you saw; each result closes its gap. Everything here is built and tested only with fake sticks, fake Windows answers or off-screen windows.
    Main window and tray: 01 tray after a monitor reconnect (real tray window); 01 WINDOW-BLANK-AFTER-WINDOWS-SHOW (window blank after the displays were powered off); 01 START-MINIMIZED-NESTED-HIDE (Start minimized); 03 AU-56 and 07 AU-56 (Save Module, Save All and the Device Mapping Editor cut off at 200 % on a small screen); 03 #44 (tray memory release frees the large card pictures); 04 #0 (Options > This profile pages seen live); 04 four [U] checks (HELP-BUG, SAFE-4, MACRO-DELAY, WORKFLOW-HANDS-ON; Macro Default Delay, vJoy switch and initial values).
    Drivers and setup: 01 DRV-1 (driver setup in the installer, real drivers); 06 DRV-2 (Tools > Drivers, the HidHide two-half update); 12 DRV-3 (the helper's driver jobs); 14 RUST-PKG-PYD-DLLS (the end build runs from its folder).
    Devices and input: 02 SWITCHED-ON-LIVE (Switched on with real buttons); 02 G13 (HidHide device list timing); 02 B5 (default profile choice); 02 APP5/APP13 (OSC listener port, parked); 02 DILL2-HANDS-ON (button 128, hat 4, plug and unplug); 02 DX-HANDS-ON (a real Xbox pad changing layout, Reset Devices list on real plug and unplug); 02 RESET-HANDS-ON (the Windows prompt on Reset Devices); 02 IT-HANDS-ON, IT-RESTART-HANDS-ON, TW-HANDS-ON (Input Tester with HidHide Block and Allow, Restart Input Tester, twin pads matched by device path); 14 HANG-FIX (the 07:33 hang does not return); 14 J1-I-MDNS-UNMEASURED (OSC discovery on the real network).
    Sensitivity and Response Curve: 05 AXIS-SENSITIVITY-LIVE (real sticks); 05 RESPONSE-CURVE-END-POINTS-STOP (drag all the end points, with Window trace on).
    Run and outputs: 06 KEEPALIVE-OPTION (vJoy keep-alive on and off); 06 TRACE-ADDITIONS-06 (the keep-alive and last-write trace lines).
    Device Mapping Editor: 07 G54 (handles, pointers, readout, Alt+drag copy, crop keys, side skew, several-item resize at several UI scales); 07 G56 (the link button's icon); 07 G59 (readout beside the pointer during drags); 07 G63 (Alt+drag copy of chips packed in a table); 07 G65 (the device's background picture on Home cards, Module Setup, HidHide, Xbox page, Device Library, Export and Import previews).
    Screen Saver Mode: 12 SSM-MAIN-THREAD-PAUSE (the window stays responsive while the displays are kept off); 12 SSM-HELPER-EDGE-UNTRIED (recovery after a kill, retry for an unplugged device); 12 SSM-TV-FIX-UNTRIED (the TV connected); 12 SSM-WAKE-PC-UNTRIED (the Wake PC tab on real rows); 12 SSM-PARENT-IN-USE-UNTRIED (in use now lights up); 12 SSM-HARDWARE (the two countdown actions, elevated Refresh Programs and Ignore this program); 12 SSM-SERVICE-UNTESTED (a [SERVICE] power request); 12 SSM-BATCH3-UNCONFIRMED (friendly device name and foreground program name); 12 SSM-WAKE-CAUSE (displays kept off); 12 CONTROLLER-HOLD-LIVE (with the sticks); 14 RUST-SSMWIN-LIVE (a real raw input press, a wake by a selected device, AC/DC switch).
    Device Library: 10 gripe batches 2 to 4 (what was not verified on the real program: gripes 54, 36, 37, 55, 56, 67, the message bar height, the Undo and Redo gap).
    Auto Mapping: 14 RUST-AUTOMAP-MAPPER (one run against the real Qt program).
    Plugins (Elite Dangerous, in the game): 15 PLG-INGAME (a binding Gremlin made, vJoy button, hat and half axis, modifier keys, vJoy Order, Make Active and Rebind writing Elite's files); 15 PLG-STICK-NAMES (one Rebind on a stick, Elite's stick naming); 15 PLG-ELITE-REWRITE (Elite rewriting or dropping a patched keybinds file); 15 PLG-BINDLOG-WORDING (the wording of Elite's BindingLoadingErrors.log lines).
    Control API: 13 CTL-TEST-MODE-VERSION (state and hello report the installed version).
    Kept: only the user can run these on the real PC, sticks, screens and game (user, 2026-12-21, question 33 l: one hands-on checklist).

## Planned features and ideas (need the user's decisions)
251. AFTER STAGE 1 (user 2026-12-24 04:50, "ok, all are approved as recommended") One shared "compare with the stored answer, or write it with a switch" helper, one owner in core behind a test-only feature; the switch reports what it rewrote and fails, a guard stops it in CI; the difference-checking scripts shipped as a shared tool with it. Study: the lead's IDEAS-STUDY (IDEA-GOLDEN); about 40-45 min for the tests the next stage changes.
252. AFTER STAGE 1 (user 2026-12-24 04:50) A fixed key on every window (one name per window: align the root objectName; window.list reports keys; one lookup; a guard for missing or duplicate keys; 13 S6 reworded to "title or key", the MCP text too). About 15 min.
253. AFTER STAGE 1 (user 2026-12-24 04:50) One owner for which box settings hold mode names (declarations carry rename and forget; the six hard-coded readers go), only AFTER item 255. About 20-40 min.
254. AFTER STAGE 1 (user 2026-12-24 04:50) View > Device Bindings with no INPUT card: open the Logical Device page instead, and showPage("bindings") answers false (a spec line, a QML test). About 5-10 min.
255. AFTER STAGE 1 (user 2026-12-24 04:50) A kind lookup on an empty kinds table fails loudly (tests first; the program installs the table first since 2026-12-24's start-order fix), and the tests that go red get the shared install. About 15-60 min plus a full run.
256. AFTER STAGE 1 (user 2026-12-24 04:50) One "describe" per box kind feeding the chart line, the row chips and the summary (four per-kind word lists become one); new words for the 12 kinds with no line need the user's approval. About 30-60 min.
257. AFTER STAGE 1 (lead, 2026-12-24; for the user's next list) A box whose settings can't be read names the reason in Health and the Run's log (e.g. "A property named 'button-inverted' is missing"): the kinds' WriteHook returns Result<Element, String> instead of Option<Element>, in every kind's registration. Tonight it is a fixed text (D3b).
258. OPEN (lead, 2026-12-24; BEH-FIX-3-GAP, pf8/beh fragment section 10) window.open names a device by its shown name; a name two devices share is refused, but the refusal reaches the caller as not_ready, not 13 S124's bad_args, because the bridge that carries the answer back from QML has no refusal reason. Give the open bridge a reason and answer bad_args "Two devices are called <name>; name the device by its id." (words for the user's list); add the shared-name behaviour test, which the harness can't set up today (two cards with one name get one slug, module_window/cards.rs:735).
259. OPEN (lead, 2026-12-24; TMP-1244, box GP) The binding pages' tests run over a fake backend whose FakeUndo copies 16 S91's mode-delete rule (TMP-1244, test-only). Replace the pages' fake backend with the real ProfileModel in the page tests, so the one Undo list's own rule runs; then remove TMP-1244 and its row in claude/plans/rust-port-temporary-code.md. Blocks the J3 gate (test_temporary_code) with TMP-1243.
260. PARKED (user 2026-12-24 09:40: "save this we wont persue it for now. maybe later, save as a todo") More places for the central box (the Binding Flow Editor's one-box-per-shared-gate with numbered ports, approved for Mode/Claim/Pause at 09:26). From the scan in claude/audits/2026-12-24-central-box-more-places.md: (1) fits well: Health's Why panel for "Used twice" draws the output once with a port per input that sends to it (with contract G's used_twice_groups, Stage 3; rough guess 60-90 min); could fit with a catch: (2) a shared output box in the editor when two or more controls set one vJoy/Logical Device/Xbox output (the lines are real connections today; overlaps hint 3, S263/S264/S327; a picture first, about 1-2 min with the kit; rough guess 3-4 h to build), (3) the inherited-lane chip numbers its controls like the parent's Mode box (Stage 2; rough guess 30-45 min), (4) an OSC target's "used by" list (OSC Module Setup, a grouped list; rough guess 60 min). Upstream has no Health window or OSC module (git, upstream/develop). Not pursued now; raise only when the user returns to it.
264. NEW FEATURES BATCH (user 2026-12-24 ~13:50: "approved", question 4 a of claude/plans/2026-12-24-questions-1350-fix-round.md) State words on lit boxes in the Binding Flow Editor: while a path is lit, a Smart Toggle says "now on" / "now off" and a Map to vJoy says "vJoy 1 Button 5 = on" / "= off" (the check loop's V-3). Not in the approved spec (16 S107 lights the path; the status bar names the output). No timing data yet; rough guess 15-25 min (a new statement, a picture, a writer). Built only on the user's word.
261. NEW FEATURES BATCH (user 2026-12-24 ~10:30: "not now for the live numbers on axis lines") Live axis values on the Binding Flow Editor's lines: while an axis moves, its value rides each lit line (e.g. 0.50 into Response Curve, 0.42 out), as drawn in claude/plans/2026-12-24-edit-on-screen-mockups/proposal-AX-1 and AX-2. Not in the approved spec (16 S107 lights the path; the status bar says "Last move"). Rough guess 20-40 min (a lights change, the drawing, tests). Built only on the user's word.
262. OPEN (user 2026-12-24) A fixing session over claude/plans/2026-12-24-deferred-fixes.md (DF-1 to DF-84), items by ID, each marked FIXED in <commit>. Items marked "needs the user" are asked before any code. Linked from claude/README.md. Effort: no timing data; the list gives rough guesses per item.
263. OPEN The words round, claude/plans/2026-12-24-words-round.md (W1-W92: every draft word or sentence waiting for the user), waits for the user's answer ("approved as recommended" or the IDs to change).


234. PLANNED (checked 2026-12-22) Future debugging tools: the picked diagnostic and memory tools not in the current build, to choose from later.
    The list of record is claude/plans/2026-12-22-choices.md, section "THE LIST": rows with Status "Future (picked)" (38) and "Future (to decide)" (5); "Build now" rows are the current build. Each goes through the spec first.
    Kept: the user's toolbox decision (2026-12-22, "lets put a link to the living documents as future debugging tools").
237. HANDS-ON (checked 2026-12-22) Smaller QML script-engine stacks (memory cut 3): `QV4_JS_MAX_STACK_SIZE=1048576` (script stack, Qt's usual 4 MB) and `QV4_GC_MAX_STACK_SIZE=524288` (clean-up stack, about 2 MB) at start; about -4.5 MiB committed in the tray and shown (script stack about -3.3, clean-up stack about -1.5).
    Checked 2026-12-22 (claude/audits/2026-12-22-memory/tray/SMALL-STACKS.md, PRIVATE-DATA.md, CHECK.md): two test copies through every window and the largest profile showed identical logs; deep recursion stops at the same call-depth limit (about 1455); a single call given 500,000 values fails with a catchable RangeError (the program has one such call, with tens of values, qml/rig_groups.js:278); a full clean-up stack ends the program at once (Qt's qFatal), not reached with 5,000,000 linked objects. Options when it comes back: both stacks (-4.5), the script stack only (-3.3, no crash risk), neither.
    Update 2026-12-23: the smaller stacks ARE in the installed 2.0.7 build (NT-POST read both variables from the process environment), so the reason "not in the installed build" no longer holds.
    Kept: the user, 2026-12-22 ~19:16: "with the stacks, lets not do that right now either. document it for later as well".
    Changed: the user, 2026-12-22 ~19:20: "go ahead with the smaller stacks, as planned. I changed my mind." Both stacks (-4.5 MiB), built in the Future batch (01 S247, branch mem/fa-stacks).
    Built 2026-12-22 night: in the deployed build and confirmed in 6 of 6 test copies; not yet in the installed build (to-do 244).

238. PLANNED (checked 2026-12-22) Draw the 14 symbols Segoe UI lacks from the program's icon font (memory cut 4): ⚠ ✓ ✕ ✗ ★ ☆ ✦ ⓘ ▦ ⌄ ▾ ▸ ▶ 🛡 in 65 program-text, 29 Help, 3 plugin and 21 Rust lines; the first one met makes Qt's DirectWrite font database load all 179 installed fonts (15-19 MiB, claude/audits/2026-12-22-memory/tray/FONTS-CAUSE.md, CHECK-FONTS.md; the Device Mapping Editor's 'px sans-serif' canvas fonts set off the same load and would need a named font too).
    Pictures (today against the icon font, five files): claude/plans/2026-12-22-memory-cut-pictures/ (symbols-today-vs-icon-font.png and four before/after windows). Looks that change: ⚠ turns one colour (red on Device Bindings), 🛡 loses its colour, ✦ has no four-pointed star (closest: 'stars'), ✗ becomes a plain x. With GDI text on (approved 2026-12-22, on by default) the saving is expected to be 0 to a few MiB (not measured); it matters for anyone who turns GDI text off. Rough guess 30-60 min of agent work (no timing data).
    Kept: the user, 2026-12-22 ~19:16: "4, not now, document it incase we decide to later".

6. PLANNED (checked 2026-12-16) Idea: a Problems panel that shows the rule checks' findings in the app (unused actions, missing Logical controls, damaged module files, two inputs on one vJoy output), each with Go to.
    The checks exist in native/crates/core/src/rules.rs, for tests only (profile, device folders, Run leftovers) but no window or page uses them today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

10. PLANNED (checked 2026-12-16) Idea: copy a mode, or an input's bindings, from another profile.
    Nothing like it exists in the program today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

15. PLANNED (checked 2026-12-16) Idea: a test coverage report, then tests for the riskiest uncovered code.
    Neither continuous integration (CI) nor test/run_tests.py measures coverage today.
    Kept: the user's improvement idea (2026-10-07; each goes through the spec first).

29. PLANNED (checked 2026-12-16) **GL-186** New draw shapes for the Device Mapping Editor: Plus, Radial ring and Named Card.
    They are not in the Draw shape list today (`qml/rig_menu.js` `_SHAPES`); the map describes them as SH1-SH3 on page 07.
    Kept: a planned feature waiting for the user's go and decisions (map 07 SH1-SH3, "planned").

106. PLANNED (checked 2026-12-16) Should a Layers kind filter in the Device Mapping Editor also hide the folded Background row, which today always shows?
    Today qml/rig_layers.js:899-900 pushes the Background row in Foreground mode whatever kinds the filter has selected (spec 07 S120 describes the row but not its filter behaviour).
    The rest of item 106 (device folders, planes, questions a, c, d, e, and the spec wording) is built or closed; the one-time code OT-2 and OT-2b is tracked in item 109.
    Kept: the user's decision (one of the "Planes, open for the user" questions from 2026-10-11).

166. PLANNED (checked 2026-12-16) Idea: a "Racing wheel" vJoy device type with Steering, Accelerator and Brake, so driving games accept vJoy as a wheel.
    (Numbered 0g before 2026-12-11.)
    Needs vJoy 2.2.2.0 and the axes on the Simulation Controls page, which only the unmerged njz3/vJoy pull request #30 does (vJoyConf GUI only; vJoyConfig still swaps throttle and aileron). We would write the descriptor ourselves or ship the fork's unsigned vJoyConf.exe.
    First step when wanted: a test-machine check that Windows reports it as a wheel. Details: claude/audits/2026-11-22-vjoy-new-axes/issue30.md, users.md, njz3.md.
    Kept: the user's idea (2026-11-22: 1a, idea only).

167. PLANNED (checked 2026-12-16) Force feedback: games would send effects to vJoy and the program would pass them to a real device.
    (Numbered 0f before 2026-12-11.)
    The program has no force feedback today (the only mention is vJoyConfig's report format, the old Python driver_jobs). vJoy 2.2 supports several effects at once (100 slots).
    Kept: the user's choice (2026-11-22: 16c, to-do only).
191. PLANNED (checked 2026-12-16) **MODE-VIEW** Showing what a mode or modifier button does (discussion 2026-12-13, future feature). Today a modifier is Change Mode › Temporary (or a Condition); while a Run is on, the Mode box, Device Bindings and the Device Mapping Editor's labels (Follow the Program) follow the running mode (04 S51, 07 S71). Ideas: (1) preview another mode's labels on the stick picture without running (hold a preview key or hover the modifier's binding); (2) show the shifted action as a small second line under each label, like a keyboard's shifted legend; (3) a live "now active" strip or Home card with the current mode and the held modifier; (4) a behaviour test that holds a Temporary Change Mode during a Run and checks the views swap (not yet checked live in the Rust program).
    Kept: the user's choice (2026-12-13: "lets put it on a todo list"; record only, no spec or code until the user starts it).

211. HANDS-ON (checked 2026-12-20) **VIEWER-COMPLAINT** BUILT 2026-12-20 and merged into plugins/base (8f4d72684); INSTALLED 2026-12-20 12:08 (still 2.0.6), after Rust 67 groups / 5,313 tests, Python unit, window suite 289 passed and behaviour 214 passed; the end-to-end test on a copy of his setup (4 vJoys through GREMLIN_TEST_VJOYS, 13 S114) passes all 11 checks (HANDS-ON: the user's check of the installed build is next; his data is kept for this test on the user's word, in E:\RustBuild\testdata\vjoy-complaint-2026-12-20 (not committed)). The approved batch from another person's complaint (vJoy Viewer, Output View, Auto Mapping Tool, mode changes). Decided 2026-12-20: vJoy Viewer rows follow the active mode, a Change Mode chip, a hats row, the quick-tap fix (closes UP-VIEWER-OUTPUT-POLL); Output View "bound but not claimed" section with Claim; red vJoy Home card; Auto Mapping Tool lists every vJoy; one Auto Mapping run = one Undo step and one History entry; module files in Save Diagnostics; mode-change pill ("Run → Power · Boost (EVO R Button 5)", "Mode: Power (held)") on the three viewers, the Mode box and the Device Mapping Editor (Follow the Program), carried by a mode-change record from the runtime. Added 2026-12-20: Change Mode chip in its place in the button list; other-vJoy chips read "v2 30"; a row that sends nothing in the active mode stays dimmed; every vJoy axis sent to gets a full axis row (and the viewer reads outputs by their own kind). All decided.
    All questions, answers, code proof and pictures: claude/audits/2026-12-20-vjoy-viewer-complaint/README.md (mockups/ beside it). Overlaps item 191 (MODE-VIEW): the pill and the viewer following the mode cover part of it.
    Built in the batch (spec and map pages 01-04, 07, 08 and Help updated): the mode record and the shared mode badge (`mode_notice.rs`, `change_mode.rs`, `wiring.rs`; `ModeBadge.qml` on the vJoy Viewer, the Output Views, the Mode box and the Device Mapping Editor's menu bar); vJoy Viewer rows that follow the mode with inheritance, Change Mode chips, hats row, dimmed rows, cross-kind axis rows and "v2 30" chips; the quick-tap mark in the output module (`vjoy_taps`); the Output View's not-claimed section with Claim (`bound_unclaimed.rs`) and Tile buttons only; the Home vJoy card's three states with Claim / Set up; the Auto Mapping Tool listing every vJoy, one run = one Undo this run step and one History group entry; Save Diagnostics with the nine-part selection list, sizes and the trace-first countdown (item 212 pulled in). Branches merged into vw/merge: viewer, viewfix, quicktap, runtime, pill, outputview, homecard, outwire, automap, autoundo, diagdialog, diagcollect, diagwire.
    Open: (a) the batch build, full tests and lint; (b) the end-to-end check on a copy of the person's exported devices in a test home (not committed); (c) install, then the user's hands-on look at each screen against the pictures in mockups/; (d) `gremlin_core::pairing::mapped_rows` is unused outside its tests and is removed in this batch; (e) the new Rust tests were written without a build, so each is proven on the old code only at the batch build.
    Kept: the user's check of the built program; the decisions are the user's, 2026-12-20 ("approve all as recommended", "approved as recommend", "all as recommended"); installed only on the user's word.

212. HANDS-ON (checked 2026-12-20) **DIAG-EXPORT** BUILT 2026-12-20 inside item 211's batch (nine-part selection list, sizes, trace-first countdown; 01 S132, S212, S213), installed 2026-12-20 12:08. Reworked by the tour build (to-do 250: the file tree with Suggested, T14; merged, not built yet). New feature (New features batch): Save Diagnostics lets the user pick what goes in, with more in it, so a problem is gathered in one go instead of piece by piece (this complaint needed a bundle, three stick exports, four vJoy exports and screenshots).
    Candidate parts to select (to be designed with the user): logs (with level), settings, the open profile, every module file, every device as an export file (.gmap, all modes), History files, trace, Input Tester files, window state, a vJoy driver report (each device's axes, buttons, hats).
    Kept: the user's request, 2026-12-20 ("we need to be able to select what to export and have more fidelity to the export so we can gather things at once, not piecemeal like I had to"); built with item 211 on the user's word ("do it now with this build. add all"); the user checks it in the installed build. Question 2 of item 211 (module files in the bundle) is a first step of it.

170. PLANNED (checked 2026-12-16) **J3-GATE-DIFFERENCES** Show the user the remaining Python/Rust differences once (claude/audits/rust-port-differences.md, table 2: D104, D106 and the rest).
    The gate has passed. The user accepted D29, D31 to D33, D74, D87 and D105 on 2026-12-13.
    Kept: the user's choice (2026-12-13, answer 13: the removable rows first, then the rest shown once).

200. PLANNED (checked 2026-12-16) **AUTO-HELP** New feature (New features batch): automatic help on the Device Bindings page and in the action editors.
    Came up with gripe 116: in a Reference, picking an action isn't enough, you must also press Share or Duplicate, and nothing on screen says so. For now that is in Help only (topic Reference). What "auto help" shows, where and when is not designed yet: bring the user a plan with pictures first, and keep their earlier wish in mind that no notes are added to windows.
    Kept: the user's idea, 2026-12-15 ("log as a new feature an auto help in the bindings and action editor. but for now we will document it in the help"); to be built only on the user's word.

205. PLANNED (checked 2026-12-19) **PROGRAM-PLUGINS** Step 1, step 2, Rebind in Elite and gripe lists 1 and 2 built 2026-12-19 on branch plugins/base; gripe lists 1 and 2 were installed on the user's PC (18:43 and 20:12). The same night the control API batch 1 (S58-S84, 13-control-api) and batch 2 (S85-S113) were built and merged on plugins/base, with the program.exit, test-mode animation, wait.idle, test.restore and Plugins window size fixes; final build installed 2026-12-19 21:51 after a clean run: Rust all pass, window suite 261 passed, Python 1,943 passed (not merged into rust-port, not pushed; next: the user's in-game test PLG-INGAME, then the merge). New feature (New features batch): plugins for other programs, one per application (such as DCS, Star Citizen and Elite Dangerous), that read the program's keybind files, so its commands can be picked and mapped to our controls.
    Built in the combined 2.0.7 (2026-12-20): Conflicts rule S34, Missing devices current check S43, list scroll S44, adjustable columns S45 and list drag bar S46.
    Built for 2.0.7 (2026-12-20, branches act/stage, rclick, unbound, snapdel, vjorder, merged on act/stage2; counts unchanged): S47-S49 sticks behind vJoy (Missing devices cards, numbered vJoy choices), S50 Keybinds Properties and friendly names (own keybinds too), S51 keybinds right-click menu, S52 Dismiss on the report banner, S53 accepted unbound commands, S54 Browse… for the two folders, S33 snapshot Delete with local time and file count, S19 vJoy order folded into Hardware's vJoy rows, 441 Elite commands.
    Step 1 built 2026-12-19 on the user's go ("approve as recommended"): the plugin system, the Plugins window and menu, the Elite Dangerous: Commands window, Map to vJoy hat direction and half axis from a button (05 S185, S186), the guide and the example. Spec: claude/program-map/15-plugins.md (S1-S21 built; S22-S27 step 2, not built). Elite command table made from EliteIntel's catalogue 2026-12-19 (PLG-CATALOGUE closed). Plugins are enabled / disabled, not turned on / off (D-PLUGINS-ENABLE-WORD, 2026-12-19). Open: the in-game checks with the user (PLG-INGAME), the user trying it, then merge into rust-port; the other open gaps are in page 15 section 10. Where it stands: claude/plans/handover-2026-12-19-program-plugins.md.
    Kept: the user's idea, 2026-12-19 ("Program plugin support - we can take in other programs keybinds and then map our controls by reading their keybind files. the plugins would be one per application, such as: DCS, Star Citizen and Elite Dangerous."); designed 2026-12-19 ("lets save that a feature we will implement"); to be built only on the user's word ("dont start the actual build until I approve it").
    Found and fixed in the combined 2.0.7 (2026-12-20, built on act/merge, not yet installed or pushed): the Elite Commands window closed when a group heading was clicked, and command names were squeezed out of every row (map 15 section 10, PLG-ELITE-HEADING-CRASH, PLG-ELITE-SQUEEZED-NAMES); the Missing devices box now gives the full not-found message (15 S43: kind, your matching device, command count, Show in Hardware); new tests: the user's real keybinds as fixtures (`test_elite_real_keybinds.py`, `commands.rs`) and `test/parity_ui/test_every_window_opens.py`, which opens every window.

213. HANDS-ON (checked 2026-12-20) **AUDIT-FIXES** The code audit's fixes on plugins/base (D-AUDIT-FIXES): H1-H4, M1-M19, the low items, the spec drift (13 S7, S10, S59-S65, S68-S73, S83, S88-S113; 15 S3-S41) and the Device Library Overview tab label cut off ("Overvi...", 10 S78). Spec and Help written 2026-12-20 on branch fx/docs; code agents HOST, APICORE, DATA, INFO, TESTWIN, ELITE, QML, CTL and PIPE on branches fx/*; BUILT 2026-12-20 07:50 and merged on fx/merge, then plugins/base: Rust fmt/clippy clean, 64 groups / 5,237 tests pass; Python unit pass; window suite (test/parity_ui) pass. Follow-ups 2026-12-20 10:22: the 2 test_scripts.py failures were stale tests (they fail on the 2026-12-19 build too; 06 S10/S12, D-06-SCRIPT-LOAD-ERROR stops the Run), rewritten to expect the refusal; the pytest stall watch no longer counts a control call waiting in pipe_wire as a stall (the program's window-call limit is also 10 s; the call's own timeout still ends a hung call); behaviour suite 214 passed, 7 skipped. Still open: why earlier tests in the combined run got StoppedAnswering before the stall (not reproduced); the comments in native/crates/app/src/scripts.rs on a failed script's folder and sys.path are out of date now that a failed script stops the Run (tidy at the next Rust batch). Waiting for the user: install and try it. Plan: claude/plans/2026-12-20-audit-fixes/ (CONTRACT.md, RECOMMENDATIONS.md).
    Kept: the user's choice, 2026-12-20 07:05 ("all as recommended and lets add the overview tab being cut of as a fix"); closes when the batch is built, tested and installed.

214. HANDS-ON (checked 2026-12-20) **CTL-TEST-READS** BUILT and INSTALLED 2026-12-20 17:54 in the combined 2.0.7 (release + action list; window 317, behaviour 214, Python 1,978, CI's Rust steps clean); published as 2.0.7. Control API test improvements found while testing the vJoy Viewer batch (to-do 211), for the next release. Approved to build: `window.read` lists named items that have no text (the vJoy Viewer's mode badge box was invisible), one state field per item type (a check box's state is under `checked` while `selected` is always false, which misled a test), and popups named by type so a test can tell a message box from a leftover tooltip. Proposed, waiting for the user's approval: `mode.state` (the current mode record: mode, held, pill text), `viewer.rows {device}` (the vJoy Viewer's rows as data), `output_view.open {device}` (no dependence on how a card is clicked), `modules.reload` (test mode: re-read module files changed outside the program, 03 S127), and the further ideas listed in the chat on 2026-12-20 (support.bundle parts, modules.unclaimed, automap.run/undo_run, test.answer_dialog for the binding-output box, mode.history). Direction approved 2026-12-20: one action list declared by the pieces themselves: every button, menu item and link names its action (id, arguments); `action.list {window}` lists them and `action.run {window, action, args}` runs one with no click; a guard test fails on any control without an action; data calls stay a separate small set. Audit done 2026-12-20 (claude/plans/2026-12-20-action-list-audit/AUDIT.md: 672 controls, 363 reachable today); the user answered its six questions "all as recommended" (section 7); next, the plan with times.
    Kept: the user's choices, 2026-12-20 ("go ahead and build it for the next release. lets finish this one first"; "we should have an api call for every button or menu ability. clicks should not be needed"; "do the one action list, audit first"); building waits for the audit's plan and the user's OK.
    BUILT 2026-12-20 on act/merge (not yet installed; hands-on test pending): the action list. `action.list` / `action.run` (13 S118-S128), `gremlin-ctl actions` / `action`, MCP `gremlin_actions` / `gremlin_action_run`; every window and page declares its actions in its own code (commands.js registry, 640 pinned ids in `native/crates/app/tests/data/action_ids.txt`); the guard `action_guard.rs` fails a control with no action or reason; `window.read` lists named empty texts, one state field per type, `popupKind`, and each row's `action` (13 S115-S117); plugin windows declare theirs (15 S42). Tests: Rust guard and call tests, `test/parity_ui/test_action_list*.py`, `test_setup_window_actions.py`, `test_device_map_actions.py` (map page 13 section 11, ACT-LIST-TESTS). Help topic `getting-started-control` has the new commands. The control API reference is regenerated by the lead after the build.
    Open: (1) the Input Tester gets its own action list later (it is a separate program; its controls stay `noAction` with the reason, 13 S127) [Kept: user 2026-12-20, "approved"]. (2) `drivers.restartNow` (restarts Windows) is destructive: `action.run` refuses it unless the call passes `confirm: true`, and logs it (13 S123; agent RESTART is coding it) [Kept: user 2026-12-20, "approved", answer a]. (3) The sweep items left in `claude/plans/2026-12-20-action-list-audit/SWEEP.md`, then the build, install and a hands-on check before any push.

215. PLANNED (checked 2026-12-20) **TESTS-BY-ACTION** Convert the window tests from clicks to actions: 54 files under test/parity_ui and test/behaviour press or click controls by name (383 calls) instead of running the action list (action.run), so they depend on screen layout (today's "click the card picture" test faults). Start with the Output View, Home cards and Device Library tests; one agent per group of files, then one window run.
    Kept: the user's choice, 2026-12-20 ("convert the tests after this release").
216. PLANNED (checked 2026-12-20) **ACTION-GAPS** Controls that still have no action, so a test must click them (found by the to-do 215 conversion agents): the Device Library row select; the Discard button of the "Save changes?" box (main window and Module Setup); the Device Pack export-mode and import-section checkboxes and its device drop-down; the Live Log's Log and Show boxes; Help's search "?" mark; the example-slow plugin's sleepButton. Also not pinned in action_ids.txt: library.page.accept and library.page.cancel. The window audit's rule (actionId or noAction) did not catch these, so check why. And: screenSaver.saver.clearWait run while the wait box still holds typed text (no Enter) leaves that text showing; a click clears it because it moves focus first (found by T2).
    Kept: found while converting the tests; to-do 214 asked for an action for every button ("clicks should not be needed").
217. PLANNED (checked 2026-12-20) **ELITE-VJOY-ROW** The Elite device check (native/crates/plugin_elite/src/device_check.rs) gives a vJoy device the bare row name "vJoy"; make it unique at the source (e.g. "vJoy 2") so Show in Hardware needs no workaround. Tonight's fix maps it in plugins/elite-dangerous/ui/Main.qml instead.
    Kept: found tonight while fixing Show in Hardware; the user agreed to record the follow-ups (2026-12-20, "yes, record the follow-ups").
218. PLANNED (checked 2026-12-20) **ELITE-LOG-CLEAR** A live test: does Elite delete, empty or leave BindingLoadingErrors.log after a clean load? Break one Device= name, start Elite, note the log's time and text, fix it, start Elite again, look again. Needs the user to start Elite. Research: claude/audits/2026-12-19-plugins-gripes/research/missing-devices-R2.md.
    Kept: the user agreed to record the follow-ups (2026-12-20); needs the user to start Elite.
219. PLANNED (checked 2026-12-20) **PIN-HELPER-ACTION-IDS** Action ids declared by helper files (not by a window's own defineActions) are not in native/crates/app/tests/data/action_ids.txt (e.g. library.page.accept, library.page.cancel); pin them so the guard catches a rename.
    Kept: the user agreed to record the follow-ups (2026-12-20).
220. PLANNED (checked 2026-12-20) **INPUT-TESTER-ACTIONS** The Input Tester (a separate program) has no action list of its own; give it one like the main program's (13 S119-S123).
    Kept: the user agreed to record the follow-ups (2026-12-20).
221. PLANNED (checked 2026-12-20) **OLD-WORKTREES** Remove the many merged worktrees under E:\RustBuild\wt (and their test copies E:\RustBuild\act-deploy-*) once 2.0.7 and the next local build are merged.
    Kept: the user agreed to record the follow-ups (2026-12-20).
223. PLANNED (checked 2026-12-20) **SET-RANGE-SLIDER** window.set can't set a two-handle range slider (NumericalRangeSlider; native/crates/ui/src/window_plumbing set_kind knows only QQuickSlider); its two number boxes work through window.type. Also window.set on a decimal box takes whole steps (25 = 0.25); consider taking the decimal value. Found by V216-REST.
    Kept: found by V216-REST while naming value boxes (to-do 216, user's choice "make every value box reachable, as recommended", 2026-12-20).

## Spec statements with no test (user 2026-12-21, question 2 a)

Program behaviour on the spec pages with no Rust or Python test (audits AUDIT-TAGS-A/B). Tagged `[test: none]`; no new tests now.

- 01 S15: a main window that fails to load reports its QML errors - write a test if it ever breaks
- 01 S31: no Qt app means an immediate write - write a test if it ever breaks
- 01 S76: Cancel at any step calls off quit, restart and install - write a test if it ever breaks
- 01 S107: a file over 512 KB shows the last 512 KB - write a test if it ever breaks
- 01 S172: Search only reads - write a test if it ever breaks
- 02 S7: hot-plug failure shown in the error dialog - write a test if it ever breaks
- 02 S20: vJoy device with discrete hats, unlisted or set up alike is left out - write a test if it ever breaks
- 02 S23: vJoy released only at start or on a vJoy change - write a test if it ever breaks
- 02 S30: Module Setup saves while the stick is unplugged - write a test if it ever breaks
- 02 S87: no reload when its own program regains focus - write a test if it ever breaks
- 02 S89: profile file missing: say so once, then follow the S90 choice - write a test if it ever breaks
- 02 S92: a hook stopped right after start doesn't hang - write a test if it ever breaks
- 03 S27: a pressed unlisted key is added selected as one Undo step - write a test if it ever breaks
- 03 S45: a physical stick saved is always an input; repairs old "dest" files - write a test if it ever breaks
- 03 S75a: Driven by follows every change - write a test if it ever breaks
- 03 S89: Calibration and Auto Mapping open on the card's file - write a test if it ever breaks
- 03 S117: Output View Appearance saved in the file - write a test if it ever breaks
- 04 S6: a new profile is "Untitled" with one mode "Default" - write a test if it ever breaks
- 04 S8: only real edits count as unsaved - write a test if it ever breaks
- 04 S22: when the last profile won't open: Forget It or Keep - write a test if it ever breaks
- 04 S31: action order kept, library actions first - write a test if it ever breaks
- 04 S36: the profile file for auto-load is missing: say so once and stop the run unless Keep running is on - write a test if it ever breaks
- 04 S39: the last mode can't be deleted - write a test if it ever breaks
- 05 S25: removing every action then OK clears the input - write a test if it ever breaks
- 05 S31: Delete hidden and refused for the open input - write a test if it ever breaks
- 05 S36: Undo waits while a pane is open - write a test if it ever breaks
- 05 S37: opening another device clears steps - write a test if it ever breaks
- 05 S39: "That change couldn't be put back." - write a test if it ever breaks
- 05 S58: the "+" makes a new instance - write a test if it ever breaks
- 06 S18: a failed Run's connections disconnected at Stop - write a test if it ever breaks
- 06 S44: vJoy devices not released when only a stick plugs or unplugs - write a test if it ever breaks
- 06 S80: Assign Hardware lists and the Map to Logical Device add or remove - write a test if it ever breaks
- 09 S48: profile versions 14-16 read, old OSC section ignored - write a test if it ever breaks
- 09 S86: help topic per action, valid menu paths, nothing removed - write a test if it ever breaks
- 09 OSC-LEGACY: old OSC converters stay removed - write a test if it ever breaks

## Parked (the user's choice)
271. PARKED (user 2026-12-24 ~19:08: "lets save it as a todo.") Saving profiles with unfinished boxes. The user (~19:05): "I want the box to save profiles with errors etc. any that work, work. thoese that dont, dont. suggestons? thoughts?" then "lets discuss it, dont just change it or code it." Today: Save lists unfinished boxes and asks Cancel or "Save without them", which deletes them from the file and the open profile (04 S11, 13 S20/S61, the user's 33 a); the control API's profile.save refuses unless without_unfinished. Upstream: R13 writes only valid containers (gremlin/profile.py, entry.is_valid()); develop drops invalid actions and their links on save (gremlin/profile.py to_xml). Ours would be the first to keep them. Touches: save and load (some kinds are dropped at load today, e.g. Load Profile with no file), the Run, the screen, Device Pack export, Save as Flow, the Swap backup, History snapshots (04 S73), the Run's copy, the control API's save, and the tests that pin today's rule (incl. the e2e G17 tests). Open questions, lead's recommendations: 53 while running an unfinished box a) does nothing and its path stops there / b) is skipped and the press passes on; 54 seeing them a) the red error mark + first problem in the tip + Health, Save says nothing / b) also a status bar note when the Run starts; 55 when a) the first job after the trial 9 build / b) in trial 9. Rough guess 60-90 min (no timing data). Nothing coded; the spec stays as it is until the user returns to it.
269. PARKED (user 2026-12-24 ~17:59: "keep it as is for now.", question 44 b) A press-to-find zoom floor in the Binding Flow Editor: today a press zooms out just enough to fit the found paths (16 S105), and below 60% the chart's chip look (S102) hides the boxes' settings and a central box's state, count and words. The option set aside: never zoom below 60% on a press, and show the control box and the start of its path when the rest doesn't fit (about 6-13 min). Raise it only if the user returns to it.

198. PARKED (checked 2026-12-16) **LABELS-TIMER-RACE** When an action is changed while the program is busy, the Device Mapping Editor's labels can refresh one extra time; the final labels are correct.
    An unfinished fix from 2026-12-12 (with its tests) is kept in claude/plans/patches/device-map-labels-timer.patch, made against 1f5bef580. It changes the labels timer in native/crates/ui/src/hardware_profile_model.rs (`bindings_changed`) so a late timer tick is dropped; its Python test file no longer exists, so the test must be written in Rust.
    Kept: the user agreed on 2026-12-15 to keep the fix as a patch and not build it now, when the old worktrees were deleted.

- **Open gaps in section 10 of the program-map pages** (user, 2026-12-11: "we will do it after the port is complete"): the port is complete and `reference/python` is deleted, so these gaps are now open work for Rust. The map README counts 99 open on 2026-12-21 (pages 01-10 and 12-15). To triage now: per gap the page, the effect and the effort from timings.md, then fix the chosen ones.

13. PARKED (checked 2026-12-16) Startup time: load rarely used pages on first open, with a startup-time test.
    Measured before shelving (off-screen): window built and drawn about 0.9 s after start-up begins, the whole process about 2.0 s with an empty profile; the user's 386 KB profile about 0.92 s / 2.1 s. Removing single parts of Main.qml changed it by less than run-to-run noise. HidHide and the keyboard and mouse hooks were not measured.
    Kept: the user's choice (shelved by the user 2026-10-07).

39. PARKED (checked 2026-12-16) PySide6 is held below 6.12 because 6.12.0 crashed 24 off-screen program tests on CI (access violation) and changed menus; the cause is not fixed.
    `pyproject.toml` pins `PySide6 = ">=6.8, <6.12"` (717f5420). The study in claude/audits/2026-10-12-pyside-612.md points at Qt 6.12's separatorsCollapsible for the menus and lists Keyboard-page crash candidates. CI runs 37754952665 show the failures.
    Today PySide6 is used only by Python test code (test/conftest.py, test/hang_trace/stall_watch.py and the Python tests that drive Qt in the test process); the program itself is Rust, built with Qt 6.11.2.
    Kept: the user's choice of 2026-10-12 ("2a": stay pinned below 6.12, no 6.12 trial now).

143. PARKED (checked 2026-12-16) Should History record only devices and their configuration (profiles, modules, Device Library, Device Maps, HidHide device settings), with program preferences saved but not recorded?
    The sorted list was given in the chat of 2026-11-20 07:35. No spec or code until the user decides.
    Kept: the user's choice (2026-11-20: "lets go back one step. Im not ready to sort though this.").

149. PARKED (checked 2026-12-16) Upstream moved to Python 3.14; study our move from Python 3.13 after the upstream batches (PySide6 6.11.2, the other half of the original item, is already what we use).
    Today: pyproject.toml:15 `python = ">=3.13, <3.14"`; poetry.lock:898 PySide6 `version = "6.11.2"`.
    Background: claude/audits/2026-11-24-upstream-since-fork/.
    In the Rust program Python 3.13 runs only the user's scripts.
    Kept: the user's choice to record it for later (2026-11-23: "26 and 27 can be added to the todo").

151. PARKED (checked 2026-12-16) A converter for old Joystick Gremlin R13 scripts (imports, decorator names, user_plugin argument order and .value, hat pairs to HatDirection; comments on lines it cannot convert; never changes the original).
    Upstream has none (only three documented edits). Plan background: claude/plans/older-scripts-compat.md.
    Kept: the user's choice (2026-11-23: "we wont add a converter for now, put that as a todo").

155. PARKED (checked 2026-12-16) Screen Saver Mode could switch devices off automatically, with no choosing of devices.
    It would check which devices never go quiet right before each power-off and switch them off; the list would be read-only; virtual devices and Wake PC-selected devices never. It also covers Refresh Devices dropping a listed device it can't find (S27, S35).
    It would change page 12 statements S12, S21, S25, S27, S35, S37 and S40. Owner: page 12.
    Kept: the user's choice (2026-11-24: "lets park it for now.. we will keep it as it is").

161. PARKED (checked 2026-12-16) In setup, the required Visual C++ Runtime row shows as not selected because Inno's check list derives a parent's selection from its unselected child row.
    (Numbered 0b before 2026-12-11.)
    The runtime is still installed when missing; only the checkbox looks wrong. The layout is in installer/gremlin_platforms.iss (FillDriverList, the two AddCheckBox calls at levels 0 and 1; KeepRuntimeTicked does not change what Inno shows). Gap RUNTIME-ROW-1, program map 01.
    Offered fix: two separate rows, the runtime selected and greyed, the child's text indented.
    Kept: the user's choice (2026-11-21: "no" to fixing it now, leave it for now).

162. PARKED (checked 2026-12-16) Three vJoy 2.2.2.0 points from the compatibility study are kept in mind, not scheduled.
    (Numbered 0d before 2026-12-11.)
    Devices made outside the program with 2.2's new axis types may be left out, because start-up matching (gremlin/device_initialization.py, the axes/buttons/hats triple) uses dill's axis count, which may not match what Windows counts (not checked on hardware).
    vJoyConfig.exe is optional in vJoy's installer; when it is missing, native/crates/helper/src/drivers.rs returns an empty list and setup and Tools › Drivers give no clear reason.
    vJoy 2.2.2.0's own open issues: installer hangs on some Windows 11 PCs (#1, #9, #10), the DllX64Location registry value not written (#7), all devices sharing one hardware ID (#4).
    Study: claude/audits/2026-11-21-vjoy-22-compat/.
    Kept: the user's choice (2026-11-22: 15a, record only).

163. PARKED (checked 2026-12-16) Support for vJoy 2.2's 8 new axis types (Wheel, Accelerator, Brake, Clutch, Steering, Aileron, Rudder, Throttle) is parked after study.
    (Numbered 0e before 2026-12-11.)
    Sixteen axes on one vJoy device don't reach games (DirectInput has 8 places), no other remapper offers them, and driver 2.1.9 can't make them. The program's axis table (gremlin/axis_names.py, used by gremlin/drivers.py VJOY_AXES) has the 8 original axes only.
    Study: claude/audits/2026-11-22-vjoy-new-axes/ (README.md first) and claude/audits/2026-11-21-vjoy-22-compat/.
    Kept: the user's choice (2026-11-22: 1a, parked after study).

235. OPEN (checked 2026-12-22) test/parity_ui/test_plugins_window.py::test_an_older_report_says_elite_only_writes_it_on_rejects failed once in the Build now batch run ("Waited 10 s for Use This Folder enabled") and cannot be reproduced; it looks flaky under load, not broken by the batch.
    Proof: on the batch build (E:\RustBuild\j3\release, merge 3bee3e905), the single test passed 3 of 3 runs and the whole file passed (27 passed, 12.8 s); `git diff 2bb6f06a3..HEAD` touches no Elite plugin window file (no qml/Elite*, no plugin crate; only qml/DeviceMapCard, DialogDeviceMappingEditor, LibraryListPane, LiveLogTrace, MainWindows, PageLoader, StatusCard, helpers.js). The wait is set_elite_folder at test/parity_ui/test_plugins_window.py:472 (use_folder). To find the cause: rerun while the PC is loaded.
236. OPEN (checked 2026-12-22) Save Diagnostics at the user's size (600x600, UI scale 100) cuts off its Close button: only its top 5 px show (seen by PIC-A while making the Future pictures). The approved Future picture shows the dialog taller (1091 px) with the new file list and privacy check; the fix belongs with that row (01 S239-S240).
    Update 2026-12-23: the Save Diagnostics rebuild (the file tree, T14; to-do 250) is merged on mem/tools and not built yet; whether Close is whole at 600x600 is not yet checked on a build.
    Proof: seen by PIC-A at 600x600, UI scale 100: only the top 5 px of Close show; the dialog is qml/DialogSaveDiagnostics.qml (window in native/crates/ui/src/diagnostics_window.rs).

240. OPEN (checked 2026-12-23) The Input Tester picture (input-tester-qml-debug-sign.png) draws the whole window larger than the build at the same 1475x950 client on a 125 % screen (sign glyphs 17 px tall and 167 px wide against 15 and 141); the picture may have been shot at another scale and its README line about 125 percent may be wrong. Cause unverified.
    Proof: measured by the NT-CL fix agent on DISPLAY6 (120 dpi, UI scale 100) against the picture; NT-PICS measured the text scale as 150 percent at 983x633 logical, which disagrees with the README.

241. OPEN (checked 2026-12-23) `--test-screen DISPLAYn` matches no screen on this PC: Qt names the screens by monitor ("CF15T (1)"), and test_home.rs matches only names of the form \\.\DISPLAYn, so a test copy started with copy_from the user's data would open at the user's saved place on the main screen (gap FT-SCREEN-NO-NAME).
    Also found 2026-12-23 (NT-POST): --test-screen with Qt's own screen name ("CF15T (1)") works, so only DISPLAYn names fail; and a test window larger than a small screen spills onto the main screen (not yet fixed).
    Proof: system.log of every NT-LIVE copy says "Test mode: no screen is called DISPLAY5; windows open at their saved places"; screens.list gives "CF15T (1)", "CF15T (2)", "LG ULTRAGEAR+", "LG TV SSCR2"; fake names only in native/crates/*/src/test_home/tests.rs:225.

242. OPEN (checked 2026-12-23) tools/pyright_baseline.py reports 571 new errors, all in files of other agents (for example tools/ui_scale_sweep.py: E501 x17, F401).
    Proof: run by the NT-CL fix agent on 2026-12-22 night (E:\RustBuild\mem\night\NT-CL-FIX); none of the errors are in the files changed that night.
249. OPEN (checked 2026-12-23) Stage 1 started on the user's word "go" (17:20): the build contract first. Designed and approved, the 13 final pictures approved (user 2026-12-23: "the images are approved"), corrected against the code map (design section 12); not built: next the spec pages, then three stages on the user's word. The spec questions and answers (84 questions, 64 proposals, the user's final answers 2026-12-23: all as the lead recommended, 8 a, 51 only when a choice is needed, 37 proposals taken) are in [drafts/2026-12-23-binding-flow/QUESTIONS.md](drafts/2026-12-23-binding-flow/QUESTIONS.md), with the ten spec drafts and the Opus check beside it; the final spec pages are written from them. **BINDING-FLOW** New feature (New features batch): the **Binding Flow Editor**. Design: [claude/plans/2026-12-23-binding-flow.md](plans/2026-12-23-binding-flow.md) (every decision A-L made with the user; working notes and pictures beside it; approved look `plans/2026-12-23-binding-flow-pictures/flow-dme-style.png`; the final screen set for the user's review, 13 pictures of the new program, in `plans/2026-12-23-binding-flow-pictures/final/`, awaiting the user's critique). In short: bindings become boxes joined by connections in the profile (format version 17, one memory per box, loops only through a new Wait box, a Condition mode test), edited in their own window in the Device Mapping Editor's look; the binding pages show small pictures of each binding and the tree editor is removed; an Action Library of ready-made actions and flows; a live layer while running; Preview (the real engine with fake outputs) while stopped; a logic checker that only hints; a one-time converter that zips the originals and offers a clean-up. Idea from the user during the 2026-12-23 feature tour (tour list T30). The user (2026-12-23 11:45) wants the tour build (to-do 250) finished and checkpointed before the design is discussed again. The build contract is committed (claude/plans/2026-12-23-binding-flow-stage1-contract.md, 18e6efa91, two review and fix rounds); its 18 questions were answered at 19:08 ("all are approved as recommended": every a)); wave 0 started at 19:02-19:09 (FLOW, UNDO, then REG, FORMAT, TESTKIT, HELP).
    Next: Stage 1 (foundation, editor, converter) is being built on the user's word (2026-12-23 "go"); Stages 2 (Action Library and flows) and 3 (Preview and the logic checker) follow, each checked by the user before the next.
    Kept: the user's choice (2026-12-23); planned as a new feature, separate from the tour-list build.
    Proof: none yet; the feature is not built. Stage 1 builds to claude/plans/2026-12-23-binding-flow-stage1-contract.md and page 16's stage-1 statements, each with a test that fails on today's code.
250. HANDS-ON (checked 2026-12-23) **TOUR-BUILD** The feature-tour changes T1-T29 (list: claude/audits/2026-12-23-feature-tour-list.md; contract: claude/plans/2026-12-23-tour-build-contract.md) are MERGED on mem/tools and in the local checkpoint tag `checkpoint-tour-2026-12-23` (2026-12-23 14:42, user answer 10 a): quick tests green (fmt, 4 clippy lines, workspace 5,867, ui 1,529, app 1,605, Python unit 1,593, lint baseline, the helper box's Windows check), ONE release build deployed to E:\RustBuild\act-stage2-deploy, and every window opened off-screen (36 ok, 0 failed). Not yet: the window audit, parity_ui, the picture compare, an install, a push; the trace fix (tour/trace-fix3) merges first after the checkpoint. Hand-over section 11; after-checkpoint plans in claude/plans/2026-12-23-after-checkpoint-fix-plans.md. Spec: D-TOUR-2026-12-23 on pages 01-15, glossary rows and Help were updated in the build.
    State by item. Done without code: T3 (the old Python crash.log went to the Recycle Bin), T9 (no fault), T13 (both filters stay), T18 (a problem picker is not wanted), T27 (four test-run paths removed from the user's configuration.json, backup kept). Merged, not built yet: Save Diagnostics T1, T14-T17, T19, T22 (the file tree with Suggested / All / None, the description box, the trace countdown rows, the Running now file, the size, Show Zip File) and T2 (the privacy check); the Trace tab T7, T10-T12, T23-T25 (rows found by id, the list folds to a tab, State as one folded line, one device count, Points count button); T8 and T26 (a list always shows its scroll bar; long names cut with a tool tip); T4 (the device-name rule) and T5 (the doctor names what it looked at); T20 and T28 (the Log Files window and Options › Logs); T21 and T29 and T6's message (select / clear / checkbox, "the profile is running").
    New guards: test_help_show_links.py (Help Show me links), test_checkbox_words.py, test_naming_rule.py, test_row_lookup.py, test_scroll_bars_and_growing_text_qml.py.
    Open: one build of the merged branch, the full Rust and Python suites, the window audit, the picture compare against the approved pictures (claude/plans/2026-12-23-tour-pictures/, 2026-12-23-log-settings-pictures/), then the user's look; install only on the user's word; then a local checkpoint. The lead's list of follow-ups (wiring, what to show the user, what was recorded but not built) is claude/plans/2026-12-23-tour-build-followups.md. Gaps tagged "not built yet: tour build" on the program map are flipped after the picture compare.
    Kept: the user's check of the built program; installing is the user's word (user, 2026-12-23: "I want this current build to finish and to be a check point").
