# Control API reference

<!-- Made by tools/control_api_reference.py; do not edit by hand. test/unit/test_control_api_reference.py fails when it is stale. -->

Every call of the control API (189 calls, test-mode calls included), as the program's own `help` call lists them. The calls are reached with `gremlin-ctl call <name> '<json args>'` (add `--json` for the raw answer), or through the MCP server's tool of the same call (`tools/gremlin_mcp/README.md`). Control from other programs must be on (Options › General › Allow control from other programs).

- Behaviour spec: `claude/program-map/13-control-api.md` (each call's spec lines are quoted below).
- Messages: a request `{"call", "args"}` (it may also carry the optional `client`, the caller's name, 13 S138) answers `{"ok": true, "result"}` or `{"ok": false, "error", "code"}` (S9).
- Error codes (S25): `bad_args`, `unknown_call`, `not_found`, `not_ready`, `refused`, `busy`, `timeout`, `too_large`, `failed`. gremlin-ctl's exit codes: S11.
- `test.*` calls (and the few others marked test mode) exist only when the program runs in test mode (`--test-api`).
- To refresh after the calls change: `python tools/control_api_reference.py --refresh`.

## Contents

- **action**: [`action.list`](#actionlist), [`action.run`](#actionrun)
- **actions**: [`actions.types`](#actionstypes)
- **api**: [`api.batch`](#apibatch)
- **binding**: [`binding.explain`](#bindingexplain)
- **bindings**: [`bindings.add`](#bindingsadd), [`bindings.connect`](#bindingsconnect), [`bindings.disconnect`](#bindingsdisconnect), [`bindings.get`](#bindingsget), [`bindings.list`](#bindingslist), [`bindings.move`](#bindingsmove), [`bindings.remove`](#bindingsremove), [`bindings.set`](#bindingsset), [`bindings.stats`](#bindingsstats)
- **calibration**: [`calibration.get`](#calibrationget), [`calibration.save`](#calibrationsave), [`calibration.set`](#calibrationset)
- **claims**: [`claims.list`](#claimslist)
- **command**: [`command.run`](#commandrun)
- **(single word)**: [`commands`](#commands), [`devices`](#devices), [`hello`](#hello), [`help`](#help), [`log`](#log), [`redo`](#redo), [`state`](#state), [`undo`](#undo)
- **crash**: [`crash.list`](#crashlist)
- **device**: [`device.export`](#deviceexport), [`device.import`](#deviceimport)
- **devices**: [`devices.history`](#deviceshistory), [`devices.info`](#devicesinfo), [`devices.rescan`](#devicesrescan)
- **doctor**: [`doctor.run`](#doctorrun)
- **drivers**: [`drivers.status`](#driversstatus)
- **env**: [`env.changes`](#envchanges), [`env.events`](#envevents)
- **events**: [`events.tail`](#eventstail)
- **facts**: [`facts.compare`](#factscompare), [`facts.keep`](#factskeep), [`facts.read`](#factsread)
- **health**: [`health.list`](#healthlist)
- **help**: [`help.get`](#helpget), [`help.search`](#helpsearch)
- **hidhide**: [`hidhide.state`](#hidhidestate)
- **history**: [`history.diff`](#historydiff), [`history.list`](#historylist), [`history.restore`](#historyrestore)
- **input**: [`input.simulate`](#inputsimulate)
- **inputs**: [`inputs.read`](#inputsread)
- **library**: [`library.apply`](#libraryapply), [`library.copy`](#librarycopy), [`library.get`](#libraryget), [`library.list`](#librarylist), [`library.save`](#librarysave), [`library.swap`](#libraryswap)
- **log**: [`log.mark`](#logmark), [`log.since`](#logsince)
- **logical**: [`logical.read`](#logicalread)
- **menu**: [`menu.read`](#menuread)
- **modes**: [`modes.add`](#modesadd), [`modes.list`](#modeslist), [`modes.remove`](#modesremove), [`modes.rename`](#modesrename), [`modes.switch`](#modesswitch)
- **module**: [`module.set`](#moduleset)
- **modules**: [`modules.get`](#modulesget)
- **option**: [`option.get`](#optionget), [`option.set`](#optionset)
- **options**: [`options.changed`](#optionschanged), [`options.list`](#optionslist)
- **osc**: [`osc.diagnose`](#oscdiagnose), [`osc.recent`](#oscrecent), [`osc.send`](#oscsend)
- **outputs**: [`outputs.held`](#outputsheld), [`outputs.recent`](#outputsrecent), [`outputs.release_all`](#outputsrelease_all)
- **perf**: [`perf.cpu`](#perfcpu), [`perf.frames`](#perfframes), [`perf.latency`](#perflatency), [`perf.memory`](#perfmemory), [`perf.response`](#perfresponse)
- **plugins**: [`plugins.call`](#pluginscall), [`plugins.disable`](#pluginsdisable), [`plugins.dismiss`](#pluginsdismiss), [`plugins.enable`](#pluginsenable), [`plugins.events`](#pluginsevents), [`plugins.list`](#pluginslist), [`plugins.notices`](#pluginsnotices), [`plugins.snapshots`](#pluginssnapshots)
- **profile**: [`profile.diff`](#profilediff), [`profile.export`](#profileexport), [`profile.get`](#profileget), [`profile.import`](#profileimport), [`profile.load`](#profileload), [`profile.save`](#profilesave), [`profile.settings`](#profilesettings), [`profile.state`](#profilestate)
- **program**: [`program.dump`](#programdump), [`program.exit`](#programexit), [`program.paths`](#programpaths), [`program.ping`](#programping), [`program.restart`](#programrestart), [`program.stacks`](#programstacks), [`program.version`](#programversion)
- **qml**: [`qml.debug.start`](#qmldebugstart), [`qml.debug.status`](#qmldebugstatus), [`qml.objects`](#qmlobjects), [`qml.objects.now`](#qmlobjectsnow)
- **qt**: [`qt.log`](#qtlog)
- **run**: [`run.pause`](#runpause), [`run.resume`](#runresume), [`run.start`](#runstart), [`run.stop`](#runstop)
- **screens**: [`screens.list`](#screenslist)
- **scripts**: [`scripts.list`](#scriptslist), [`scripts.set`](#scriptsset)
- **search**: [`search.query`](#searchquery)
- **session**: [`session.record`](#sessionrecord), [`session.replay`](#sessionreplay)
- **settings**: [`settings.flush`](#settingsflush), [`settings.get`](#settingsget)
- **ssm**: [`ssm.status`](#ssmstatus), [`ssm.test`](#ssmtest)
- **support**: [`support.bundle`](#supportbundle)
- **test**: [`test.animations`](#testanimations), [`test.answer_dialog`](#testanswer_dialog), [`test.clipboard`](#testclipboard), [`test.clock.set`](#testclockset), [`test.display`](#testdisplay), [`test.fire_timers`](#testfire_timers), [`test.log_flood`](#testlog_flood), [`test.osc_loopback`](#testosc_loopback), [`test.panic`](#testpanic), [`test.paths`](#testpaths), [`test.plug`](#testplug), [`test.plug_keyboard`](#testplug_keyboard), [`test.power_event`](#testpower_event), [`test.read_outputs`](#testread_outputs), [`test.read_tray`](#testread_tray), [`test.recycle_bin`](#testrecycle_bin), [`test.reset`](#testreset), [`test.restore`](#testrestore), [`test.send_input`](#testsend_input), [`test.set_driver`](#testset_driver), [`test.set_scans`](#testset_scans), [`test.set_windows`](#testset_windows), [`test.snapshot`](#testsnapshot), [`test.stall`](#teststall), [`test.step_clock`](#teststep_clock), [`test.unplug`](#testunplug)
- **threads**: [`threads.list`](#threadslist)
- **trace**: [`trace.controls`](#tracecontrols), [`trace.off`](#traceoff), [`trace.on`](#traceon), [`trace.read`](#traceread), [`trace.set`](#traceset), [`trace.status`](#tracestatus)
- **tray**: [`tray.set`](#trayset), [`tray.state`](#traystate)
- **undo**: [`undo.list`](#undolist)
- **updates**: [`updates.status`](#updatesstatus)
- **vjoy**: [`vjoy.read`](#vjoyread)
- **wait**: [`wait.idle`](#waitidle), [`wait.until`](#waituntil)
- **whatsnew**: [`whatsnew.get`](#whatsnewget), [`whatsnew.list`](#whatsnewlist)
- **window**: [`window.click`](#windowclick), [`window.close`](#windowclose), [`window.close_all`](#windowclose_all), [`window.drag`](#windowdrag), [`window.errors`](#windowerrors), [`window.find`](#windowfind), [`window.key`](#windowkey), [`window.list`](#windowlist), [`window.move`](#windowmove), [`window.open`](#windowopen), [`window.popups`](#windowpopups), [`window.press`](#windowpress), [`window.read`](#windowread), [`window.resize`](#windowresize), [`window.screenshot`](#windowscreenshot), [`window.scroll`](#windowscroll), [`window.set`](#windowset), [`window.state`](#windowstate), [`window.type`](#windowtype), [`window.wait`](#windowwait)
- **xbox**: [`xbox.pads`](#xboxpads), [`xbox.read`](#xboxread)

## Calls

### action.list

A window's actions (buttons, menu items, links): id, text, args, enabled and why not; a closed window is opened first.

- MCP tool: `gremlin_actions`
- Example: `gremlin-ctl call action.list '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `page` | str | no | a main window page to show first: home, bindings, logical, keyboard, osc, outputView, xboxView |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** List the actions of one window: each button, menu item, link and acting check box, with its id, shown text, whether it can be used now and why not. A closed window is opened first. Use the ids with gremlin_action_run; they replace pressing buttons by their text.

**Spec:**

- **S4** **What can be done.** Start and stop the profile; load and save a profile; tracing categories on and off; run any menu command by its id from the menu command list (`qml/main_commands.js`); read and change Options settings (except the switch, S2); window actions (S6); run any button, menu item, link or acting check box of any window by its declared action, with no click (`action.list` / `action.run`, S118-S128 (built 2026-12-20, to-do 214)). [decided 2026-11-23, user: 1c] [changed 2026-12-20, D-13-ACTION-LIST]
- **S17** `commands` lists only the main window's commands (owner "main", 45 today), and `command.run` refuses other windows' commands. An id that isn't one of these commands (unknown, or another window's) is an error: the call fails with "No command called '<id>'" (gremlin-ctl exit 1); a known command that can't be used now answers {"ran": false}. `commands` and `command.run` stay as they are, for the main menu; every other window's buttons, menu items and links (and the main window's own) are reached with `action.list` / `action.run` (S118) (built 2026-12-20, to-do 214). [changed 2026-12-20, D-13-ACTION-LIST] [user confirmed 2026-11-23: a; unknown ids an error: user 2026-11-23, 1a, D-13-SWEEP] [test: rs:ctl::help_vs_python::help_json_lists_the_commands] [test-gap: partly - commands lists only main window's] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `commands` and `window.open` also take the page and editor open ids (S143).
- **S118** **One action list: `action.list` and `action.run`.** `action.list {window, page?}` (R) answers {window, actions: [record, ...]} for one window named by its shown title (S6). `action.run {window, action, args?, confirm?, wait?}` (W) runs one action with no click and answers {ran: true, result?} after the action's own code has returned (a question it opens is answered as S123 says), or {ran: false, reason} for a known action that can't be used now (S121), as `command.run` does (S17). An unknown action id is `not_found` ("No action called '<id>' in <window>."). Both calls follow S58: behind the switch, the same pipe, error codes and declared arguments, one "API: ..." log line (S8), on the main thread, bounded (S9, S28). `action.run` keeps every refusal `command.run` has (the S104 list, a Run going, a box's settings dialog with edits not applied): the refusal list names action ids as well as command ids, in the one place both calls look up. `commands` / `command.run` stay for the main menu (S17). (built 2026-12-20, to-do 214). (tests: `rs:app::shell::action_calls::tests::*` 5, `rs:ui::main_window::backend::tests::action_*` 6, `rs:ctl` e2e `the_action_words_make_action_list_and_action_run_calls`, `test/parity_ui/test_action_list.py`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S119** **Declaration: a live list, each window adds its own** (answer 1). The list lives in `theme/Gremlin/Menus/commands.js` (the menu commands' registry, extended); each window, page, action editor and plugin window declares its actions in its own code when it loads and takes them away when it closes or unloads (its owner). An action's `run` is the same function the control's click calls, so a click and an action cannot drift; the control names its action with `actionId` (a menu item with `command:`, as today). The main window's menu commands are its entries in the same list (one record serves the menu, the palette, a shortcut, a button and the API). `action.list` on a window that is not open opens it first, as `window.open` does, and answers when it has loaded (bounded); a window that opens only for something (Module Setup or an Output View for a device) is opened by its parent's action with that argument, and `action.list` on it while it is closed answers `not_ready` naming that action. With `page` (the main window's pages: home, bindings, logical, keyboard, osc, outputView, xboxView) the page is shown first, as its own menu command does; without it the answer holds the window's own actions and those of the page shown now. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_action_list.py::test_list_on_a_closed_window_opens_it_first`, `test_action_list_view.py::test_window_lists_its_actions`, `test_setup_window_actions.py`, `test_device_map_actions.py`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S121** **What `action.list` says about each action.** A record is {id, text, window, page?, args: [{name, type (string, int, number, bool, choice, object, value), required, choices?, about}], enabled, reason?, destructive, undoable, checked?, shortcut?}. `enabled` is the control's own rule (the same one that greys the button or menu item); when false, `reason` is the sentence that says what is missing, for example "Select a row first." or "Open a profile first." (the Device Mapping Editor's `whyDisabled` is the model). `checked` is given for on/off actions only. An action that needs a selection or a page reads it when it runs; `action.run` of a disabled action answers {ran: false, reason} and does nothing. (built 2026-12-20, to-do 214). The same holds for a page's actions (`bindings.row.*`, `keyboard.row.*`, `logical.row.*`, `osc.row.*`), whose `reason` is the one `action.list` gives for them (written in BINDING-FLOW stage 1, 2026-12-24). (tests: `test/parity_ui/test_action_list.py::test_the_main_window_lists_its_actions_with_ids_of_the_scheme`, `test_a_disabled_action_says_why`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-24, user: "all approved as recommended" (the 25 decisions after 04:50, 04:56)] (was: the rule named no page action) [test: rs:ui::binding_pages::hardware_layout::tests::the_control_api_s_page_calls_are_refused_with_the_same_sentence] [changed 2026-12-24, user: "approved as recommended" (question 23 a), D-13-ARG-VALUE: `object` is a JSON object (a box's `after`), `value` is text, a number, true or false, or an object (`to` of `flowEditor.box.value.set` and `flowEditor.boxes.set`)] (was: "type (string, int, number, bool, choice)")
- **S127** **The guard: no control without an action.** Value controls (text fields, drop-down lists, number boxes, sliders, tab bars) stay on `window.set` / `window.type` and outside the guard; one gets an action only when changing it does more than set a value (tests: `rs:app::tests::action_guard::every_acting_control_has_an_action_or_a_reason`, `every_menu_row_built_in_code_names_its_action`, the live check in `native/crates/app/tests/window_audit.rs`, `test/parity_ui/test_action_list.py::test_window_read_rows_carry_the_action_and_exempt`) [user 2026-12-20: "as recommended", answer a]. Two tests fail on any Button, menu item, link (a mouse area or tap handler that acts) or acting check box that has no action: (1) a source scan, no Qt, over `qml/`, `action_plugins/`, `plugins/*/ui/` and `theme/` uses (not the style's own definitions): each such control sets `actionId` (a menu item `command:`), or sets `noAction` with a reason (only for a control that does nothing on its own, such as a label-like button that only shows a tooltip); (2) a live check in the window audit's style: for every window the command list reaches, each acting row of `window.read` gives an `action` field (the control's `actionId`) that is in that window's `action.list`, and every listed action's id is unique. `window.read` rows give `action` for this (S42 details and the plain answer), and `exempt: true` for a control that sets `noAction`. The pinned id list of S120 is a third test. **The Input Tester is exempt** as a separate program: its controls stay `noAction` with the reason, and it gets its own action list later (to-do 214) [user 2026-12-20, "approved"]. (built 2026-12-20, to-do 214). [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, ACTION-GUARD2, built, awaiting the batch build] The guard also checks the ids, as the section 11 line ACTION-GUARD2 says: every used id is declared, every id-like literal follows S120's pattern and every computed-id prefix names a window (computed suffixes are unchecked). [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; R20)] (not built yet: BINDING-FLOW stage 1) (was: the guard saw controls only; the editor's chart is drawn, not made of controls) Every gesture the Binding Flow Editor's chart takes (a press, a drag, a drop, a right-click item) has a declared action in the window's `action.list`, named in S169-S182, and the code that handles a press, a drag or a drop on the chart sets `actionId` or `noAction` like any other control.
- **S161** **The three new windows are windows of the action list.** The Binding Flow Editor (window key `flowEditor`), the Action Library (`actionLibrary`) and the update window (`convert`, titled **Update your files for the Binding Flow Editor**) declare their actions in their own code when they load, as S119 says. `window.list`, `window.read` and `action.list {window}` name them by the window's own title (S6, 01 S57): "Binding Flow Editor", "Action Library" and "Update your files for the Binding Flow Editor". `action.list` on the first two while closed opens them first (S119); on the update window while closed it answers `not_ready` and says that the window opens only when there are files to update (16 S277). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, L; question 30)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S167** **A box's settings editor opened from the Binding Flow Editor declares its actions under that window.** The `editor.…` ids of the forms (the declared actions of `qml/action_kinds.js`) do not change, but while a form is open from the Binding Flow Editor `action.list {window: "Binding Flow Editor"}` lists them and `action.run` finds them there, not under the main window; the form's **OK** and **Cancel** are its own actions as before. While the profile is running the form can be opened to read (`flowEditor.box.edit`, S174) and its **OK** is `enabled: false` with "The profile is running." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C12, correction 7)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### action.run

Runs one of a window's actions by its id {window, action}, with no click.

- MCP tool: `gremlin_action_run`
- Example: `gremlin-ctl call action.run '{"action": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `action` | str | yes | the action's id, from action.list |
| `args` | object | no | the action's arguments as action.list declares them, e.g. {"row": "Button 5"} |
| `confirm` | bool | no | answer the question a destructive action asks Yes in the same step (logged) |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Run one action of a window with no click (any action, including ones that change or delete things). Answers {"ran": true} when its code has returned, or {"ran": false, "reason"} when it can't be used now. An unknown action id is an error (not_found). With wait true the answer also has settled.

**Spec:**

- **S4** **What can be done.** Start and stop the profile; load and save a profile; tracing categories on and off; run any menu command by its id from the menu command list (`qml/main_commands.js`); read and change Options settings (except the switch, S2); window actions (S6); run any button, menu item, link or acting check box of any window by its declared action, with no click (`action.list` / `action.run`, S118-S128 (built 2026-12-20, to-do 214)). [decided 2026-11-23, user: 1c] [changed 2026-12-20, D-13-ACTION-LIST]
- **S17** `commands` lists only the main window's commands (owner "main", 45 today), and `command.run` refuses other windows' commands. An id that isn't one of these commands (unknown, or another window's) is an error: the call fails with "No command called '<id>'" (gremlin-ctl exit 1); a known command that can't be used now answers {"ran": false}. `commands` and `command.run` stay as they are, for the main menu; every other window's buttons, menu items and links (and the main window's own) are reached with `action.list` / `action.run` (S118) (built 2026-12-20, to-do 214). [changed 2026-12-20, D-13-ACTION-LIST] [user confirmed 2026-11-23: a; unknown ids an error: user 2026-11-23, 1a, D-13-SWEEP] [test: rs:ctl::help_vs_python::help_json_lists_the_commands] [test-gap: partly - commands lists only main window's] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `commands` and `window.open` also take the page and editor open ids (S143).
- **S118** **One action list: `action.list` and `action.run`.** `action.list {window, page?}` (R) answers {window, actions: [record, ...]} for one window named by its shown title (S6). `action.run {window, action, args?, confirm?, wait?}` (W) runs one action with no click and answers {ran: true, result?} after the action's own code has returned (a question it opens is answered as S123 says), or {ran: false, reason} for a known action that can't be used now (S121), as `command.run` does (S17). An unknown action id is `not_found` ("No action called '<id>' in <window>."). Both calls follow S58: behind the switch, the same pipe, error codes and declared arguments, one "API: ..." log line (S8), on the main thread, bounded (S9, S28). `action.run` keeps every refusal `command.run` has (the S104 list, a Run going, a box's settings dialog with edits not applied): the refusal list names action ids as well as command ids, in the one place both calls look up. `commands` / `command.run` stay for the main menu (S17). (built 2026-12-20, to-do 214). (tests: `rs:app::shell::action_calls::tests::*` 5, `rs:ui::main_window::backend::tests::action_*` 6, `rs:ctl` e2e `the_action_words_make_action_list_and_action_run_calls`, `test/parity_ui/test_action_list.py`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S121** **What `action.list` says about each action.** A record is {id, text, window, page?, args: [{name, type (string, int, number, bool, choice, object, value), required, choices?, about}], enabled, reason?, destructive, undoable, checked?, shortcut?}. `enabled` is the control's own rule (the same one that greys the button or menu item); when false, `reason` is the sentence that says what is missing, for example "Select a row first." or "Open a profile first." (the Device Mapping Editor's `whyDisabled` is the model). `checked` is given for on/off actions only. An action that needs a selection or a page reads it when it runs; `action.run` of a disabled action answers {ran: false, reason} and does nothing. (built 2026-12-20, to-do 214). The same holds for a page's actions (`bindings.row.*`, `keyboard.row.*`, `logical.row.*`, `osc.row.*`), whose `reason` is the one `action.list` gives for them (written in BINDING-FLOW stage 1, 2026-12-24). (tests: `test/parity_ui/test_action_list.py::test_the_main_window_lists_its_actions_with_ids_of_the_scheme`, `test_a_disabled_action_says_why`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-24, user: "all approved as recommended" (the 25 decisions after 04:50, 04:56)] (was: the rule named no page action) [test: rs:ui::binding_pages::hardware_layout::tests::the_control_api_s_page_calls_are_refused_with_the_same_sentence] [changed 2026-12-24, user: "approved as recommended" (question 23 a), D-13-ARG-VALUE: `object` is a JSON object (a box's `after`), `value` is text, a number, true or false, or an object (`to` of `flowEditor.box.value.set` and `flowEditor.boxes.set`)] (was: "type (string, int, number, bool, choice)")
- **S122** **Arguments are declared and checked.** `action.run`'s `args` are checked against the record's declared `args` before anything runs (S26): a missing required, unknown or wrong-type argument, or a value not in `choices`, is `bad_args` naming it. Rows and items are named by what the user sees (S124); numbers and values are given as data, never as a point on the screen. (built 2026-12-20, to-do 214). (tests: `rs:ui::main_window::backend::tests::action_run_checks_its_arguments_first`, `rs:app::shell::action_calls::tests::action_run_refuses_wrong_arguments_before_the_window`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S123** **Destructive actions ask the same question** (answer 4). An action whose click asks a question (Delete, Clear, Remove, Reset Devices, Replace, Swap, Restore from History, Exit; `Confirm.ask` and the program's other message boxes) is declared `destructive: true` (and `undoable` as its question says). `action.run` without `confirm` opens the same question a click would and answers {ran: true, asked: "<question title>"}; a test answers it with the question box's own actions (`message.yes`, `message.no`, `message.ok`, declared by the box, S117 `message`) or `window.press`. With `confirm: true` the question is answered Yes in the same step, and the log line says so ("API: action.run <window> <id> confirm: true, answered Yes: <question title>"). `confirm` on an action that is not destructive is `bad_args`. The S58 safety rule still holds: an action that touches the real PC (drivers, HidHide, device resets, displays off) keeps its own refusals outside test mode. **Restart Now** (`drivers.restartNow`, restarts Windows) is destructive: `action.run` refuses it unless the call passes `confirm: true`, and the program logs it [user 2026-12-20, "approved", answer a]. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_action_list.py::test_a_destructive_action_asks_then_runs_with_confirm`, `test_confirm_on_an_action_that_does_not_ask_is_bad_args`, `test_setup_window_actions.py::test_manage_modes_add_and_confirmed_delete`, `test_device_map_actions.py::test_reset_layout_asks_unless_confirmed`, `test_actions_216_ask.py::test_main_window_close_question_answers_discard`, `test_module_setup_leave_question_answers_discard` (message.discard)) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S167** **A box's settings editor opened from the Binding Flow Editor declares its actions under that window.** The `editor.…` ids of the forms (the declared actions of `qml/action_kinds.js`) do not change, but while a form is open from the Binding Flow Editor `action.list {window: "Binding Flow Editor"}` lists them and `action.run` finds them there, not under the main window; the form's **OK** and **Cancel** are its own actions as before. While the profile is running the form can be opened to read (`flowEditor.box.edit`, S174) and its **OK** is `enabled: false` with "The profile is running." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C12, correction 7)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S175** **What is greyed while the profile is running.** While the profile is running only the actions that change the profile are `enabled: false`: those of S172, S174 (except `flowEditor.box.edit`), S190's `flowEditor.box.value.edit` and `flowEditor.box.value.set` (in-place edits, 16 S92), `flowEditor.flow.insert` (S177), `<page>.row.insertItem` (S164) and the insert drags of S180 with the reason "The profile is running." (04 S49), and `action.run` of one answers `{ran: false, reason}` and changes nothing; browsing and looking in the panel (S176), `flowEditor.flow.save`, `flowEditor.flow.import` and `flowEditor.flow.export` (S178; Save as Flow, Import and Export work while the profile is running, 16 S175, S177, S185), the drops onto Mine and the Library (S180), the actions of S169 to S171, `flowEditor.undo` of a move (S168), `flowEditor.box.edit`, `flowEditor.box.value.choices`, `.check` and `.cancel` (S190), `convert.*` and the Library window's own files (S179, except an insert into the profile) stay available. Switching modes through `modes.switch` stays allowed (S73). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3; question 19)] (not built yet: BINDING-FLOW stage 1) [test: to be written] [changed 2026-12-24, lead's call (16 S92's in-place editing is greyed while the profile runs, the user's 08:55 answers gave in-place editing and 16 S92 follows from it; this sentence lists the two calls that edit, S190)] (was: the list had no in-place edit)
- **S190** **Editing a value in place is declared** (16 S324, S329-S334; the calls and answers are the Stage 2 contract's section 4, `E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-binding-flow-edit-on-chart-contract.md`). Each id is a window action declared in QML (S119); a click, a key and `action.run` run one function. A box is named as S170 says (its id, or a label one box has); a value by its declared `key` (the box's own list of values; a key the box lacks is `bad_args` listing its keys). `flowEditor.box.value.edit {box, value?}` (a click on a value, F2; with `value` left out the box's first) opens the editor on screen and answers `{ran: true, result: {value, editor: "list"/"number"/"text"/"card", text, shared?: {item, name, usedBy}}}`; a value that is only a summary (a card) opens the box settings window as `flowEditor.box.edit` does; it is `enabled: false` with "The profile is running." while the profile runs. `flowEditor.box.value.choices {box, value}` answers `{ran: true, result: {choices: [{value, text, note, state, tip, selected}]}}` for a list value (`state` is normal, used, notClaimed or new; `bad_args` for a value that is not a list) and changes nothing. `flowEditor.box.value.check {box, value, text}` answers `{ran: true, result: {ok: true}}` or `{ok: false, reason}` and changes nothing. `flowEditor.box.value.set {box, value, to, confirm?}` (`to` the typed text, a number or a choice's `value`; `box` may be a control box, named by its start's id; `confirm: true` is a yes to the 05 S46 question of a control box's Treat as that removes connections) keeps the value as one Undo step named "Edit <box>: <label>" (a shared item "Edit <item>: <label>", a control box "Edit <control>: <label>"); a value that is as it was answers `{ran: true}` and makes no step (05 S24); a refusal answers `{ran: false, reason}` with the owner's own sentence (a vJoy button the output module doesn't claim: its tooltip, 16 S328; a bad port: the port's sentence; a Treat as without `confirm`: the 05 S46 question's text; a control box whose own window is open: "The control's settings are open."); it is `enabled: false` with "The profile is running." while the profile runs. `flowEditor.box.value.cancel` closes the open editor and changes nothing; with none open it answers `{ran: false, reason: "No box's value is open."}`. `flowEditor.box.ok` and `flowEditor.box.cancel` stay the box settings window's own (S174). [new 2026-12-24, lead's call (the ids, arguments and answers are the contract's, built on the user's 08:55 answers that every box is edited in place, 16 S324; the user was not asked the ids; the words "No box's value is open." [words approved 2026-12-24 ~11:00, words round W63] and "The control's settings are open." [words approved 2026-12-24 ~11:00, words round W61] are new)] (not built yet: BINDING-FLOW stage 2, edit on the chart) [test: to be written] Not written yet, waiting for the user's answers to questions 3 and 4 of the contract: the calls for the several-box window (`flowEditor.boxes.edit`, `flowEditor.boxes.set`, 16 S83) and a `to` for New Mode… (16 S331). Touches: S119, S170, S174, S175, 16 S324.

### actions.types

The action kinds: the inputs each works on, its points, whether it changes the value, and (details) its settings.

- MCP tool: `gremlin_actions_types`
- Example: `gremlin-ctl call actions.types`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `details` | bool | no | Each type's settings. |
| `input` | str | no | Only types for button, axis, hat or key. |

**Answer (MCP description):** The action types the program knows, which inputs take them and (with details) their settings.

**Spec:**

- **S71** **Binding reads.** `bindings.list {device?, mode?, input?, limit?, offset?}` (R, main thread) lists the open profile's bindings (not the Search index, which lags): each row {id (the binding's id: its start, not an action), device, device_name, mode, input {type, id, name, custom_name}, actions (the names of the boxes the binding reaches, in connection order), inherited_from?} (`custom_name` is the name the person gave the control on its page, "" when none; when `mode` is given the list also holds the bindings that mode runs from a parent mode, a control with no binding of its own there (16 S73), each with `inherited_from: <parent mode>`; without `mode`, every binding is listed once, in its own mode); filters narrow; `too_large` past the frame limit. `bindings.get {id}` (R) answers the row plus `boxes` [{id, kind, name, properties (the stored property names), place? {x, y}}] and `connections` [{id, from {box (or the binding's id for its start), point}, to {box}, order}]; there is no `parent`, `selector` or `index`; an unknown id is `not_found`. `actions.types {input?, details?}` (R) lists the action kinds the program has: {type, name, inputs, can_create, why_not, points (the kind's connection points by name; a set that changes in number as `{set: "steps"}`), changes_value, settings (with `details: true`: name, type, note)} [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; API: the code's keys); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1); Wait is listed and Reference is not (it is retired, 16 S15); a Condition's settings include its test "current mode is …"; the settings come from a scratch profile that is never opened, searched or announced. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::add_list_get_undo_redo`, `rs:app::shell::data_calls::tests::action_types_from_the_table_and_a_scratch_profile`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, A.2, C, E; question 8)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 10); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) (was: `custom_name` and `inherited_from` were declared but not built) (was: the `actions.types` rows used the keys `tag` and `fields`; the code's keys are `type` and `settings`) (was: a row's `id` was the root action's id; `bindings.get` answered the whole action tree with `parent`, `selector` and `index`; `actions.types` had no `points` or `changes_value`, and listed Reference) A name an action no longer has (the retired Reference, or a Merge Axis's or Dual Axis Deadzone's instance name) is `bad_args` listing the known names, as S72 says.
- **S164** **A row's Insert is one action on each page.** `bindings.row.insertItem {row, item}`, `keyboard.row.insertItem`, `logical.row.insertItem` and `osc.row.insertItem` are the row menu's **Insert** and, at stage 2, the drop of an Action Library item on a row. `item` is an action kind (an action `type` from `actions.types`) at stage 1, and an Action Library item's shown name (S124) at stage 2. With a kind, the action adds one box of that kind to that control's binding in the page's mode, as one Undo step, without opening the Binding Flow Editor; the row's small path follows; a kind the control doesn't suit is refused with `why_not` from `actions.types`; where the box is connected: 16 S134. With a library item (stage 2, the drop), the action opens the Binding Flow Editor on that control and inserts the item connected to it, as `flowEditor.flow.insert` does (S177), with the same Before box when the item needs a choice and the same refusals (an item the control doesn't suit by its **Fits** answers `{ran: false, reason}`). While the profile is running the action is `enabled: false` with the reason "The profile is running." (04 S49); run while disabled, it answers {ran: false, reason} (S121) and changes nothing. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, E.2; questions 35, 36, 51; P27)] [changed 2026-12-23, lead's decision: one id for the row's Insert on every page, no `insertBox`; 16 S149] (not built yet: BINDING-FLOW stage 1; the drop is stage 2) [test: to be written] [changed 2026-12-24, user: "all approved as recommended" (the 25 decisions after 04:50, 04:56)] (was: the action when disabled had no stated answer) The action tells a kind from a library item by an exact kind tag (a flow named exactly like a kind's tag is taken as the kind); with a library item it opens the Binding Flow Editor at that control and runs the editor's own insert, so a script or test gets the editor's answer, `asked` included when the Before box opened, and the editor's refusals. [changed 2026-12-24, user: "all approved" (Stage 2 question 23 of the readable list, contract D-Q4)] (not built yet: BINDING-FLOW stage 2) (was: how the action tells a kind from a library item not said)
- **S174** **Boxes are declared.** `flowEditor.box.add {kind, x?, y?, after?}` (`x` and `y` are a drawn chart point, S125: any world point, a negative one too, both coordinates below 0 included; "no point" is `x` and `y` both left out (absent or null), never a number, so `-1, -1` is a point like any other; Insert › Action…, a submenu of the kinds that fit, 16 S60; `kind` an action `type` from `actions.types`; a box with no place is laid out automatically, on the next free row below the lowest item, 16 S99; a box at a given point is in the status bar's mode and in no binding until it is connected, 16 S191) [changed 2026-12-24, user: "with no bands" / "approved as recommended", D-16-NO-BANDS] (was: a point the chart couldn't place was refused "That point isn't on the chart."), `flowEditor.box.delete {box}` (the right-click item), `flowEditor.box.duplicate {box}` (Edit › Duplicate, Ctrl+D, and the box's right-click item: an independent copy of the box and its settings, 16 S15; one Undo step), `flowEditor.delete` (Edit › Delete and the Delete key: the whole selection) `flowEditor.box.edit {box}` (Edit Settings…, a double-click away from the box's values, or Enter: opens the box settings window, S167; while one is open it answers that window again and changes nothing, 16 S84; a click on a value edits it in place, S190) and the box dialog's own actions `flowEditor.box.set.label {box, label}`, `flowEditor.box.set.activateOnPress {box, on}`, `flowEditor.box.set.activateOnRelease {box, on}`, `flowEditor.box.ok` and `flowEditor.box.cancel` (the control box dialog uses the same two). Delete asks nothing, is `destructive: false` and `undoable: true`, removes the box and its connections as one Undo step, and the boxes after it stay (16 S82). `flowEditor.box.add`, `flowEditor.box.duplicate` and the two deletes are `enabled: false` with "The profile is running." while the profile is running; `flowEditor.box.edit`, to read, is allowed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; questions 18, 21)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 3 and 4 a)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 12); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 4); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written] [changed 2026-12-24, lead's call (16 S83 changed by the user's 08:55 answers: the click on a value edits in place and Edit Settings… keeps the window; that a double-click away from the values and Enter open the window is 16 S83's lead's call; the ids of the in-place edits are S190)] (was: "`flowEditor.box.edit {box}` (double-click or Enter: opens the box's own settings editor, S167; while one is open it answers that editor again and changes nothing, 16 S84)") [changed 2026-12-24, user: "A box dropped above or left of the map's start goes to the next free row instead of where you dropped it. Everything else lands where you drop it." (NOBANDS-NEG-DROP; the lead's call, from that answer: "no point" is said by leaving x and y out, not by a negative pair)] (was: "except a point with both below 0, which is taken as no point (`-1, -1`) and laid out, map gap NOBANDS-NEG-DROP")

### api.batch

Runs up to 50 calls in order with no other caller in between {calls: [{call, args}], stop_on_error?}: results, failed_at.

- MCP tool: `gremlin_api_batch`
- Example: `gremlin-ctl call api.batch '{"calls": []}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `calls` | list | yes | The calls, each {"call": name, "args": {...}}. |
| `stop_on_error` | bool | no | true: the calls after the first error don't run. |

**Answer (MCP description):** Run several calls one after another in one go. Each keeps its own safety and its own 'API:' log line. Answers results (ok and result, or error and code, per call) and failed_at.

**Spec:**

- **S61** **`program.exit {save?, discard?, without_unfinished?}`** (W, C) closes the program as Quit does (the profile stops, the Device Helper closes, the pipe closes). The answer {exiting: true} is sent first and the program quits after it, so the reply is never lost (the quit is a main-thread job that runs after the connection has answered). Unsaved edits are never lost silently: when the open profile or any shown window (a tool window such as Calibration or Configure module, or the main window's open page or Device mapping editor) has unsaved edits and the call has no `discard: true`, it is `busy` with the text "Unsaved changes in the open profile, "<window title>"; the program is not ended. Save or close them first, or give discard: true to end without saving." naming each, and nothing is saved or closed. `save: true` first saves the open profile as `profile.save` does (History "(by API)", S7; an Untitled profile is `not_ready`, as S20) but never another window's edits, so those still make the call `busy`; `discard: true` quits without saving or asking; both flags together are `bad_args`. The main window's position and size are saved the way every quit saves them (its `aboutToQuit` handler in `Main.qml`, 01 S79), because the quit is the ordinary one. A Run going is stopped first, as Quit does. **`program.restart {save?, discard?, without_unfinished?}`** (W, C) is the same with a restart after the quit (the program starts itself again, from the program, not from a client's shell); it is refused `refused` in test mode ("Test mode doesn't restart: the test starts the program itself.", S50, answer 6a). `save: true` also asks the save's question before it ends (04 S11): while the save would leave unfinished boxes out the call is `busy` with "The program is not ended and the profile wasn't saved: ..." naming each box as `profile.save` does (S20), and nothing is saved, nothing is pruned from the open profile and the program is not ended, unless the call has `without_unfinished: true` (it saves without them, its answer's `left_out` lists them, and it ends) or `discard: true` (it ends without saving). `program.restart` and `qml.debug.start` take the same flag, through the same exit. `without_unfinished` without `save: true`, or together with `discard: true`, is `bad_args` and nothing happens. Every exit answer has `left_out` (empty unless the save left boxes out). [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] (was: `program.exit {save: true}` saved with no unfinished check) [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::program_exit_with_save_names_the_unfinished_boxes_first`, `rs:app::shell::ctl_calls::tests::save_tests::program_exit_busy_on_unfinished_boxes_keeps_all_four_in_the_open_profile`, `rs:app::shell::ctl_calls::tests::save_tests::without_unfinished_without_save_or_with_discard_is_bad_args`] Both log a Warning line "... by API". [user 2026-12-19, "what about program exit? we have been needing that one", answer 6a; answer 2a 2026-12-19: busy naming the windows, discard to override, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`, `rs:ui_shim::window_tools_ffi::tests::a_window_with_unsaved_work_is_named`; live check after the batch build with gremlin-ctl on the test copy] Inside `api.batch` (S66) `program.exit` and `program.restart` are allowed only as the batch's last call, anywhere earlier is `bad_args`; the quit starts after the batch's answer has been written, as for a single call (answer Q6), with no timer: the quit is a job that runs after the answer (`CallSpec::ends_program`, `after_answer`/`answered` in `core/src/control.rs`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] While the update window is converting files (16 S294), `program.exit` is `busy` even with `discard: true`, with the text "The files are being converted.", and the program is not ended. [changed 2026-12-24, user: "approved as recommended" (05:47)]
- **S66** **`api.batch {calls, stop_on_error?}`** (follows each call) runs the calls in order on one connection, one after another: {calls: [{call, args}]} answers {results: [{ok, result} or {ok: false, error, code}], failed_at?}. Each call goes through the same gates as alone: the switch, test mode, its declared arguments, its own limit (clipped to what is left of the batch's 30 s) and its own "API: ..." log line (S8); a nested `api.batch` is `bad_args`; at most 50 calls; the whole request is under the 1 MB limit (S9); `stop_on_error` stops at the first error. A `wait.*` inside a batch waits as in S59. [user 2026-12-19, "add all of them, next batch", D-CONTROL-API-1] [test: `rs:core::control::tests::a_batch_runs_its_calls_in_order_under_one_hold`]

### binding.explain

Whether an input would run each of its bindings now, and why not (another mode, a false condition, paused, out of range): each box that would run, with the connection it came in on and the connections it would take ("Condition → true"), where the press would stop and why, and the outputs. Runs nothing. Needs the profile to be running.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call binding.explain '{"control": "...", "device": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `control` | str | yes | The control: "button 3", "axis 2", "hat 1" or "key 30". |
| `device` | str | yes | The device's id or the profile's name for it. |
| `value` | float | no | The value to ask about: an axis -1 to 1, a button 1 or 0, a hat in degrees (north 0, centre -1). Default: pressed, centred, north. |

**Spec:**

- **S147** **`binding.explain {device, control, value?}`** (R) answers, without running anything, whether that input would run each binding now and what stops it. It uses the same reason record as the Path row (06 S196), which now names each box that ran, with the connection it came in on and the connection it took out ("Condition → true", "Tempo → long"), where the press stopped (the box and the reason), and a box that ran again once for each time, with its round. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [changed 2026-12-23, to-do 244: points at 06 S196] [changed 2026-12-23, taken as recommended (a) at 01:20 under the user's night approval ("you are pre approved to do all things related to what I have asked you to do"; "Yes install the fixes tonight"), the user not answering after 00:58; reversible in the morning, D-NIGHT-FIXES] [test: rs:app::shell::path_calls::tests::binding_explain_answers_the_runs_record_and_its_errors, rs:core::wiring::path_record::tests::explain_answers_another_mode_and_changes_no_output, test_future_calls.py] [changed 2026-12-23, user: keep refusing, but say plainly that the profile must be running ("Needs a Run" reads badly and isn't understood at once), D-TOUR-2026-12-23 (T6, T29)] It still refuses while the profile is stopped (the reason record exists only while the profile is running); its refusal and its help say so in the glossary's words, "the profile is running" (glossary, D-WRITING-GUIDE), not "Needs a Run"; the refusal reads "The profile isn't running. Start the profile, then try again." and the help says that the profile must be running (glossary rows 253 and 361, wave 2). (not built yet: tour build wave 2, after wave 1 is merged) (was: the refusal "No profile is running: start the Run first." and the help "Runs nothing. Needs a Run.") [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G; question 15)] (not built yet: BINDING-FLOW stage 1) (was: the record named the list a Condition ran, "Condition (true actions)" or "Condition (false actions)")

### bindings.add

Adds a binding with one box connected from its start {device, input, action: {type, settings}}; answers the binding's id and the box's; Undo takes it back.

- MCP tool: `gremlin_bindings_add`
- Example: `gremlin-ctl call bindings.add '{"action": {}, "device": "...", "input": {}}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `action` | object | yes | {type: <tag from actions.types>, settings: {name: value}}; Map to Keyboard takes settings.keys [{scan, extended}]; more boxes come with bindings.connect. |
| `behavior` | str | no | button: an axis works as a button. |
| `device` | str | yes | The device's id or shown name. |
| `input` | object | yes | {type: button\|axis\|hat\|key, id, direction?}; a hat direction works as a button. |
| `mode` | str | no | The mode (default: the one shown, else the first). |
| `note` | str | no | The binding's Note. |
| `replace` | bool | no | The input's other bindings go. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Add a binding with one box connected from its start; the answer gives the binding's id and the box's. Settings that carry other actions are refused: more boxes come with gremlin_bindings_connect. Undoable with gremlin_undo. With wait true the answer also has settled.

**Spec:**

- **S187** **`bindings.connect {from, point?, to?, action?, order?}`** (W-U) draws one connection, as the editor does: `from` is a box id, or a binding's id for its start; `point` is the out point's name (left out only for a box with one); exactly one of `to` (a box id) and `action {type, settings?}` (a new box, made as `bindings.add` makes it, in the same step) names the end; `order` is the place among that point's connections (default last). It answers {id (the connection's id), box? (the new box's id), changed, undo: true}, writes one step of the API's journal (S70), and builds through the one builder the plugin Applier shares (S72, 15 S9). It is refused as the binding writes are (no profile, the profile running: S58 (4)); a loop with no Wait box, or a type of input the box doesn't accept, is `refused` with the sentence of S173; an unknown id is `not_found`. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, E; P40)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### bindings.connect

Draws one connection {from, point?, to | action, order?} as the editor does: from a box (or a binding's id for its start) to a box, or to a new box {type, settings} made in the same step; Undo takes it back.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call bindings.connect '{"from": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `action` | object | no | A new box at the end: {type: <tag from actions.types>, settings: {name: value}}. |
| `from` | str | yes | The box's id, or the binding's id for its start. |
| `order` | int, 1.. | no | Its place among the point's connections, from 1 (default last). |
| `point` | str | no | The out point's name (left out only for a box with one). |
| `to` | str | no | The box it goes to. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Spec:**

- **S187** **`bindings.connect {from, point?, to?, action?, order?}`** (W-U) draws one connection, as the editor does: `from` is a box id, or a binding's id for its start; `point` is the out point's name (left out only for a box with one); exactly one of `to` (a box id) and `action {type, settings?}` (a new box, made as `bindings.add` makes it, in the same step) names the end; `order` is the place among that point's connections (default last). It answers {id (the connection's id), box? (the new box's id), changed, undo: true}, writes one step of the API's journal (S70), and builds through the one builder the plugin Applier shares (S72, 15 S9). It is refused as the binding writes are (no profile, the profile running: S58 (4)); a loop with no Wait box, or a type of input the box doesn't accept, is `refused` with the sentence of S173; an unknown id is `not_found`. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, E; P40)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### bindings.disconnect

Removes one connection {id}; the boxes it joined stay, also one nothing reaches any more; Undo puts it back.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call bindings.disconnect '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `id` | str | yes | The connection's id (from bindings.get). |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Spec:**

- **S188** **`bindings.disconnect {id}`** (W-U) removes one connection by its id (as `bindings.get` gives it, S71); the boxes it joined stay, and one that nothing reaches any more is kept (its hint, 16 S265, comes with stage 3; 16 S82). It answers {id, changed, undo: true}, writes one step of the API's journal (S70), shares the builder of S187 and is refused as S187 is. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, E; P40)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### bindings.get

One binding {id} (its start's id): its row, its boxes {id, kind, name, properties, place?} and its connections {id, from {box, point}, to {box}, order}.

- MCP tool: `gremlin_bindings_get`
- Example: `gremlin-ctl call bindings.get '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `id` | str | yes | The binding's id. |

**Answer (MCP description):** One binding: its row, its boxes {id, kind, name, properties, place} and its connections {id, from {box, point}, to {box}, order}. A box's id is not_found.

**Spec:**

- **S71** **Binding reads.** `bindings.list {device?, mode?, input?, limit?, offset?}` (R, main thread) lists the open profile's bindings (not the Search index, which lags): each row {id (the binding's id: its start, not an action), device, device_name, mode, input {type, id, name, custom_name}, actions (the names of the boxes the binding reaches, in connection order), inherited_from?} (`custom_name` is the name the person gave the control on its page, "" when none; when `mode` is given the list also holds the bindings that mode runs from a parent mode, a control with no binding of its own there (16 S73), each with `inherited_from: <parent mode>`; without `mode`, every binding is listed once, in its own mode); filters narrow; `too_large` past the frame limit. `bindings.get {id}` (R) answers the row plus `boxes` [{id, kind, name, properties (the stored property names), place? {x, y}}] and `connections` [{id, from {box (or the binding's id for its start), point}, to {box}, order}]; there is no `parent`, `selector` or `index`; an unknown id is `not_found`. `actions.types {input?, details?}` (R) lists the action kinds the program has: {type, name, inputs, can_create, why_not, points (the kind's connection points by name; a set that changes in number as `{set: "steps"}`), changes_value, settings (with `details: true`: name, type, note)} [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; API: the code's keys); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1); Wait is listed and Reference is not (it is retired, 16 S15); a Condition's settings include its test "current mode is …"; the settings come from a scratch profile that is never opened, searched or announced. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::add_list_get_undo_redo`, `rs:app::shell::data_calls::tests::action_types_from_the_table_and_a_scratch_profile`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, A.2, C, E; question 8)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 10); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) (was: `custom_name` and `inherited_from` were declared but not built) (was: the `actions.types` rows used the keys `tag` and `fields`; the code's keys are `type` and `settings`) (was: a row's `id` was the root action's id; `bindings.get` answered the whole action tree with `parent`, `selector` and `index`; `actions.types` had no `points` or `changes_value`, and listed Reference) A name an action no longer has (the retired Reference, or a Merge Axis's or Dual Axis Deadzone's instance name) is `bad_args` listing the known names, as S72 says.
- **S125** **Shortcuts and drags** (answer 3). A keyboard shortcut that does what a button or menu item does runs that control's action (one action, several ways to start it). A drag that sets a value (a curve handle, a slider-like handle, a deadzone, a chip's size or place in the Device Mapping Editor) has an action that takes the value as an argument (for example `deviceMap.chip.move {row, x, y}`), and a drag that puts one thing on another (a library row onto a control's box, a control onto an open end, a file onto a list) has an action that takes the thing and the place as arguments; the Binding Flow Editor's drags are listed in S180, and a box's place is its saved place everywhere a box is named (`bindings.get` shows it), never a screen point; a point with no box yet (`flowEditor.select.area`, `flowEditor.box.add {x, y}`, a drop) is a drawn chart point, every place in the chart's data is a world point, and a move sends the drawn point (a gate's, less its control box's). [changed 2026-12-24, user: "2a, 3a" (question 3 a), D-16-WORLD-CANVAS] [changed 2026-12-24, lead: follows the user's answer 3a] (was: "(`bindings.get` shows it, `flowEditor.box.move` takes it)") (was: every box in the chart's data carries its `origin`, and the canvas sends the drawn point minus the origin for a move) [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 16); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] `window.key` and `window.drag` stay, for testing the key or the drag itself. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_device_map_actions.py::test_the_editor_lists_its_commands_and_window_actions`, `test_a_greyed_command_says_why_and_runs_after_edit_starts`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2, J; R20)] (not built yet: BINDING-FLOW stage 2) (was: S125 named only drags that set a value) (was: "the chart's places are the saved places"; now a box's place is its saved place and a point with no box yet is a drawn chart point)
- **S170** **Selecting is declared.** `flowEditor.select.box {box, add?}` (a click on a box; `add` is the Ctrl+click), `flowEditor.select.connection {connection}`, `flowEditor.select.area {x, y, width, height}` (the drag on empty chart, in drawn chart points, not in the saved places boxes keep, S125) [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 16); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (was: "the same numbers the boxes' places use"), `flowEditor.select.all` and `flowEditor.select.none`. A box or connection is named by its id as `bindings.get` gives it (S71), or by its shown label when exactly one has it; a label that several boxes share is `bad_args` naming their ids (S124's rule, for boxes). They are allowed while the profile is running. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; R13)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S188** **`bindings.disconnect {id}`** (W-U) removes one connection by its id (as `bindings.get` gives it, S71); the boxes it joined stay, and one that nothing reaches any more is kept (its hint, 16 S265, comes with stage 3; 16 S82). It answers {id, changed, undo: true}, writes one step of the API's journal (S70), shares the builder of S187 and is refused as S187 is. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, E; P40)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### bindings.list

The open profile's bindings, filtered: one row per binding (its start), with the names of the boxes it reaches; with a mode, also the bindings it runs from a parent mode (inherited_from).

- MCP tool: `gremlin_bindings_list`
- Example: `gremlin-ctl call bindings.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | no | A device id or shown name. |
| `input` | object | no | {type: button\|axis\|hat\|key, id}. |
| `limit` | int, 1.. | no | At most this many (default 200). |
| `mode` | str | no | A mode's name. |
| `offset` | int, 0.. | no | Skip this many. |

**Answer (MCP description):** The bindings of the open profile, one row per binding (its start): id, device, mode, input {type, id, name, custom_name} and actions (the names of the boxes it reaches, in connection order). With a mode, the bindings that mode takes from a parent mode come too, each with inherited_from.

**Spec:**

- **S71** **Binding reads.** `bindings.list {device?, mode?, input?, limit?, offset?}` (R, main thread) lists the open profile's bindings (not the Search index, which lags): each row {id (the binding's id: its start, not an action), device, device_name, mode, input {type, id, name, custom_name}, actions (the names of the boxes the binding reaches, in connection order), inherited_from?} (`custom_name` is the name the person gave the control on its page, "" when none; when `mode` is given the list also holds the bindings that mode runs from a parent mode, a control with no binding of its own there (16 S73), each with `inherited_from: <parent mode>`; without `mode`, every binding is listed once, in its own mode); filters narrow; `too_large` past the frame limit. `bindings.get {id}` (R) answers the row plus `boxes` [{id, kind, name, properties (the stored property names), place? {x, y}}] and `connections` [{id, from {box (or the binding's id for its start), point}, to {box}, order}]; there is no `parent`, `selector` or `index`; an unknown id is `not_found`. `actions.types {input?, details?}` (R) lists the action kinds the program has: {type, name, inputs, can_create, why_not, points (the kind's connection points by name; a set that changes in number as `{set: "steps"}`), changes_value, settings (with `details: true`: name, type, note)} [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; API: the code's keys); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1); Wait is listed and Reference is not (it is retired, 16 S15); a Condition's settings include its test "current mode is …"; the settings come from a scratch profile that is never opened, searched or announced. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::add_list_get_undo_redo`, `rs:app::shell::data_calls::tests::action_types_from_the_table_and_a_scratch_profile`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, A.2, C, E; question 8)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 10); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) (was: `custom_name` and `inherited_from` were declared but not built) (was: the `actions.types` rows used the keys `tag` and `fields`; the code's keys are `type` and `settings`) (was: a row's `id` was the root action's id; `bindings.get` answered the whole action tree with `parent`, `selector` and `index`; `actions.types` had no `points` or `changes_value`, and listed Reference) A name an action no longer has (the retired Reference, or a Merge Axis's or Dual Axis Deadzone's instance name) is `bad_args` listing the known names, as S72 says.

### bindings.move

Moves a binding to place {to} among the bindings of its input; nothing else.

- MCP tool: `gremlin_bindings_move`
- Example: `gremlin-ctl call bindings.move '{"id": "...", "to": 0}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `id` | str | yes | The binding's id. |
| `to` | int, 0.. | yes | The new place, from 0. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Move a binding to place `to` among the bindings of its input, and nothing else (undoable). With wait true the answer also has settled.

### bindings.remove

Removes a binding {id} with the boxes only it reaches, or one box with its connections (the boxes after it stay); Undo puts it back.

- MCP tool: `gremlin_bindings_remove`
- Example: `gremlin-ctl call bindings.remove '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `id` | str | yes | The binding's or the box's id. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Remove a binding with the boxes only it reaches, or one box with its connections (the boxes after it stay). Undoable with gremlin_undo. With wait true the answer also has settled.

### bindings.set

Changes a box's settings {id, settings}, or a binding's Note or Treat as {id, note, treat_as}; Undo takes it back.

- MCP tool: `gremlin_bindings_set`
- Example: `gremlin-ctl call bindings.set '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | Needed by a treat_as that removes connections. |
| `id` | str | yes | The box's id (the binding's id for its Note and Treat as). |
| `note` | str | no | The binding's Note. |
| `settings` | object | no | {name: value}, names from bindings.get. |
| `treat_as` | str, one of `button`, `axis`, `hat` | no | The binding's Treat as: button, axis or hat (an axis or hat can work as a button); it removes the binding's connections, so that needs confirm: true. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Change a box's settings, or a binding's Note (undoable with gremlin_undo), or (treat_as) what its input is treated as. Changing treat_as removes the binding's connections (the boxes stay), so it is refused unless confirm is true when there are any. With wait true the answer also has settled.

### bindings.stats

Counts how often each binding ran {start | stop | read}: start counts from now (up to 1 h, or until the profile stops), stop ends it, read (the default) answers the counts, the bindings that never ran and, per device, the events heard and dropped (06 S197). Before a start it answers not counting.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call bindings.stats`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `read` | bool | no | true: answer the counts (the default). |
| `start` | bool | no | true: start counting (a profile must be running). |
| `stop` | bool | no | true: end the count; its numbers stay readable. |

**Spec:**

- **S149** **`bindings.stats {start | stop | read}`** (R; W for start and stop) starts, stops and reads the binding counters (06 S197). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::bstats_calls::tests::*, rs:core::wiring::binding_stats::tests::*, test_future_calls.py]

### calibration.get

A connected stick's axes with their saved curve (low, centre, high), whether one is saved, and any curve staged by calibration.set {device, axis?}.

- MCP tool: `gremlin_calibration_get`
- Example: `gremlin-ctl call calibration.get '{"device": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `axis` | int, 1.. | no | Only this axis. |
| `device` | str | yes | The stick's name, folder or id. |

**Answer (MCP description):** A device's axis calibration: the saved curve per axis (or Not saved) and any curve staged by gremlin_calibration_set.

**Spec:**

- **S100** **`calibration.get {device, axis?}`, `calibration.set {...}` and `calibration.save {device, axis?}`** (R; W). `calibration.get` answers each axis {axis, label, claimed, saved (a saved entry exists in the module file, else "Not saved"), curve: {low, center_low, center_high, high, with_center}, staged?}. `calibration.set {device, axis, low, center_low?, center_high?, high, with_center?, save?}` (W) **stages** one axis curve in a map the program holds (nothing is written), checks it with the curve rule the window uses (03 S103: lowest below highest, the centre inside) and answers {staged, problem}; a value outside the 32-bit range is `bad_args`. `calibration.save` writes the staged axes of the device, or the one `axis`, in **one write through the calibration backend's own writer ("Calibration")**, which is **one History entry**, and reloads the calibration at once with no restart (03 S108); nothing staged is `bad_args`. `set` with `save: true` does both in one call (answer 8a), so a staged map never has to be remembered across callers. Allowed while a Run is going; the write calls run on the main thread, the read on the API's thread. Capturing a centre or extremes from live input is not in this batch. [user 2026-12-19, answer 8a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::calibration_stages_validates_and_saves_in_one_write`, test_control_api_2.py::test_calibration_set_stages_and_save_writes]

### calibration.save

Writes the staged curves of a stick in one save (one History entry) and applies them at once {device, axis?}.

- MCP tool: `gremlin_calibration_save`
- Example: `gremlin-ctl call calibration.save '{"device": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `axis` | int, 1.. | no | Only this axis (default: every staged one). |
| `device` | str | yes | The stick's name, folder or id. |

**Answer (MCP description):** Write the staged calibration curves to the device's module file (one History entry); every curve is swapped in at once, also while running.

**Spec:**

- **S100** **`calibration.get {device, axis?}`, `calibration.set {...}` and `calibration.save {device, axis?}`** (R; W). `calibration.get` answers each axis {axis, label, claimed, saved (a saved entry exists in the module file, else "Not saved"), curve: {low, center_low, center_high, high, with_center}, staged?}. `calibration.set {device, axis, low, center_low?, center_high?, high, with_center?, save?}` (W) **stages** one axis curve in a map the program holds (nothing is written), checks it with the curve rule the window uses (03 S103: lowest below highest, the centre inside) and answers {staged, problem}; a value outside the 32-bit range is `bad_args`. `calibration.save` writes the staged axes of the device, or the one `axis`, in **one write through the calibration backend's own writer ("Calibration")**, which is **one History entry**, and reloads the calibration at once with no restart (03 S108); nothing staged is `bad_args`. `set` with `save: true` does both in one call (answer 8a), so a staged map never has to be remembered across callers. Allowed while a Run is going; the write calls run on the main thread, the read on the API's thread. Capturing a centre or extremes from live input is not in this batch. [user 2026-12-19, answer 8a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::calibration_stages_validates_and_saves_in_one_write`, test_control_api_2.py::test_calibration_set_stages_and_save_writes]

### calibration.set

Stages one axis's curve {device, axis, low, high, center_low?, center_high?, with_center?, save?}; a curve the Calibration window would refuse is refused. save: true also writes it (one History entry).

- MCP tool: `gremlin_calibration_set`
- Example: `gremlin-ctl call calibration.set '{"axis": 1, "device": "...", "high": 1, "low": 1}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `axis` | int, 1.. | yes | The axis number. |
| `center_high` | int | no | The centre's high edge (default: halfway). |
| `center_low` | int | no | The centre's low edge (default: halfway). |
| `device` | str | yes | The stick's name, folder or id. |
| `high` | int | yes | The highest raw value. |
| `low` | int | yes | The lowest raw value. |
| `save` | bool | no | true: write it now. |
| `with_center` | bool | no | false: the curve has no centre (default true). |

**Answer (MCP description):** Stage one axis's calibration curve, checked as the Calibration window checks it (answers problem). Nothing is written until gremlin_calibration_save, unless save is true.

**Spec:**

- **S100** **`calibration.get {device, axis?}`, `calibration.set {...}` and `calibration.save {device, axis?}`** (R; W). `calibration.get` answers each axis {axis, label, claimed, saved (a saved entry exists in the module file, else "Not saved"), curve: {low, center_low, center_high, high, with_center}, staged?}. `calibration.set {device, axis, low, center_low?, center_high?, high, with_center?, save?}` (W) **stages** one axis curve in a map the program holds (nothing is written), checks it with the curve rule the window uses (03 S103: lowest below highest, the centre inside) and answers {staged, problem}; a value outside the 32-bit range is `bad_args`. `calibration.save` writes the staged axes of the device, or the one `axis`, in **one write through the calibration backend's own writer ("Calibration")**, which is **one History entry**, and reloads the calibration at once with no restart (03 S108); nothing staged is `bad_args`. `set` with `save: true` does both in one call (answer 8a), so a staged map never has to be remembered across callers. Allowed while a Run is going; the write calls run on the main thread, the read on the API's thread. Capturing a centre or extremes from live input is not in this batch. [user 2026-12-19, answer 8a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::calibration_stages_validates_and_saves_in_one_write`, test_control_api_2.py::test_calibration_set_stages_and_save_writes]

### claims.list

What the module files claim {device?, kind?, check?}: the inputs each stick passes on, the outputs with the vJoy driver's limits, Xbox (a pass-through, no claims) and, with check, whether one input is claimed and why.

- MCP tool: `gremlin_claims_list`
- Example: `gremlin-ctl call claims.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `check` | object | no | {device, type: axis\|button\|hat\|key, id}: is this input claimed? |
| `device` | str | no | Only this device (name, folder or id). |
| `kind` | str, one of `input`, `output`, `all` | no | input, output or all (default). |

**Answer (MCP description):** What each module file claims (inputs, vJoy outputs; Xbox is pass-through and has none), and with check whether one control is claimed and why.

**Spec:**

- **S98** **`claims.list {device?, kind?, check?}`** (R) answers who claims which controls: {inputs: [{device, slug, guid, plugged, claims: {axes, buttons, hats, keys, all_keys}, names, damaged?}], outputs: [{vjoy, name, claims, driver_limits: {axes, buttons, hats}}], xbox: {claims: null, note: "pass-through"}}, and with `check: {device, type: axis|button|hat|key, id}` also {claimed, by, reason}. It reads the module files through the one module reader and the output side from the claim world the mapper holds (03 S36), so the answer is "what the files say"; a damaged module file shows `damaged` with its reason, not empty claims. **Xbox has no claims** (the Xbox 360 output module is a pass-through to ViGEm), so it is named as pass-through and never given a claim table. Read only, on the API's thread. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::claims_list_shows_inputs_outputs_xbox_damaged_and_answers_a_check`, test_control_api_2.py::test_claims_list_names_the_test_stick]

### command.run

Runs a main window menu command by its id, as the menus do.

- MCP tool: `gremlin_run_command`
- Example: `gremlin-ctl call command.run '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `id` | str | yes | The menu command id, from 'commands'. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Run a main window menu command by its id, as if the user chose it from the menu (any command, including ones that change or close things). Answers {"ran": true|false}: false when the command can't be used now. An id that isn't a main window command is an error (not_found). For a command that opens a window, gremlin_window_open also waits for it. With wait true the answer also has settled.

**Spec:**

- **S17** `commands` lists only the main window's commands (owner "main", 45 today), and `command.run` refuses other windows' commands. An id that isn't one of these commands (unknown, or another window's) is an error: the call fails with "No command called '<id>'" (gremlin-ctl exit 1); a known command that can't be used now answers {"ran": false}. `commands` and `command.run` stay as they are, for the main menu; every other window's buttons, menu items and links (and the main window's own) are reached with `action.list` / `action.run` (S118) (built 2026-12-20, to-do 214). [changed 2026-12-20, D-13-ACTION-LIST] [user confirmed 2026-11-23: a; unknown ids an error: user 2026-11-23, 1a, D-13-SWEEP] [test: rs:ctl::help_vs_python::help_json_lists_the_commands] [test-gap: partly - commands lists only main window's] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `commands` and `window.open` also take the page and editor open ids (S143).
- **S27** **One wording style.** Every message is one sentence ending in a full stop; names of windows, buttons, fields, commands, settings and files are in 'single quotes'; a missing argument reads "<call> needs <argument>."; the same thing has the same argument name in every call (the menu command id is `id` in `command.run` and `window.open`). [user 2026-11-23, 11a, D-13-RESEARCH]
- **S57** **The plugin menu commands are in the command list.** `plugins.window` and one `plugin.open.<id>` for each plugin that is on (owner `plugins`) are in the command list, so `commands`, `command.run`, `window.open` and the window audit reach them (S5; 15 S3). [user 2026-12-19, "approve as recommended", D-PROGRAM-PLUGINS] [changed 2026-12-19, user: "approve as recommended", D-PROGRAM-PLUGINS] [test: planned, QML agent]
- **S104** **Two back doors closed** (answer 6a; changes S4's "Options read and change" and S17's "any menu command by id"). (1) **`option.set` on HidHide's saved setup** (the cloak, the mode, the program list, the hidden devices and "controls HidHide": the settings the program applies at its start or when it controls HidHide) is refused through the API outside test mode (`refused`: "HidHide's setup is changed in the HidHide window."), because S101 refuses to give the same effect directly; `option.get` and `options.list` still read them. (2) **`command.run` of "Turn displays off now"** (the tray and menu command that powers the real displays off, 12 S40) is refused through the API outside test mode (`refused`), every other menu command unchanged; the check is on the command's declared id in the one place `command.run` looks commands up, so another menu command that turns displays off must declare itself and be added to the same refusal list (design for change: a guard test fails for a displays-off command that is not on the list). In test mode both go to the fakes as before. [user 2026-12-19, answer 6a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_hidhide_saved_setup_and_displays_off_are_refused_outside_test_mode]
- **S118** **One action list: `action.list` and `action.run`.** `action.list {window, page?}` (R) answers {window, actions: [record, ...]} for one window named by its shown title (S6). `action.run {window, action, args?, confirm?, wait?}` (W) runs one action with no click and answers {ran: true, result?} after the action's own code has returned (a question it opens is answered as S123 says), or {ran: false, reason} for a known action that can't be used now (S121), as `command.run` does (S17). An unknown action id is `not_found` ("No action called '<id>' in <window>."). Both calls follow S58: behind the switch, the same pipe, error codes and declared arguments, one "API: ..." log line (S8), on the main thread, bounded (S9, S28). `action.run` keeps every refusal `command.run` has (the S104 list, a Run going, a box's settings dialog with edits not applied): the refusal list names action ids as well as command ids, in the one place both calls look up. `commands` / `command.run` stay for the main menu (S17). (built 2026-12-20, to-do 214). (tests: `rs:app::shell::action_calls::tests::*` 5, `rs:ui::main_window::backend::tests::action_*` 6, `rs:ctl` e2e `the_action_words_make_action_list_and_action_run_calls`, `test/parity_ui/test_action_list.py`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S143** **Every page and editor has an open id.** Each page (Keyboard, Output View, Logical Device, OSC, a device's Device Bindings) and each editor (a binding's action editor, Sensitivity) declares an open id, with the arguments it needs (device, binding), in a list of open ids beside the one command list; the menu, shortcuts and command palette never read it (setting 28). The Backend answers them with two calls of its own, `open_id_list` and `run_open_id`; open ids are not rows of the command list, so `command.run` with an open id answers `not_found`. The Device Mapping Editor and Calibration keep their existing window ids (`tools.deviceMappingEditor`, `tools.calibration`). `window.open {id, args?}` takes both kinds and answers when the page shows. An argument that names a device (a page's `device`) may be the device's id (any case, with or without braces, 04 S109) or its shown name, as S124 allows for rows; a name that several devices share is `bad_args` listing their ids. [changed 2026-12-24, user: 'all approved as recommended' (question 12 a of the 07:45 list)] (was: how a device argument is named not said; the program accepted both) [lead's reading, not in question 12 a's words: the several-devices rule copies S124's rule for rows, "matches several is `bad_args` listing them"] This changes the ui crate's `Commands` and `open_call`, Main.qml's handed-over list, and `commands` (S17) and `window.open`'s `not_found` (S29). A guard test fails on a page or editor with no open id. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [changed 2026-12-22, user: "7 thru 18 approved as recommended", D-FUTURE-ANSWERS] [test: test_open_ids.py, rs:ui::window_plumbing::tools::window_calls::tests::*, rs:app::shell::window_calls::tests::*, rs:app::shell::ctl_calls::tests::commands_lists_the_open_ids_beside_the_menu_commands, test_future_calls.py]

### commands

The main window's menu commands (commands: id, text, group) and the ids of its pages and editors (open_ids: id, kind, args) that window.open takes.

- MCP tool: `gremlin_commands`
- Example: `gremlin-ctl call commands`

No arguments.

**Answer (MCP description):** The main window's menu commands: id, shown text and group. Use the ids with gremlin_run_command and gremlin_window_open. Also lists open_ids: the page and editor ids gremlin_window_open takes with args.

**Spec:**

- **S17** `commands` lists only the main window's commands (owner "main", 45 today), and `command.run` refuses other windows' commands. An id that isn't one of these commands (unknown, or another window's) is an error: the call fails with "No command called '<id>'" (gremlin-ctl exit 1); a known command that can't be used now answers {"ran": false}. `commands` and `command.run` stay as they are, for the main menu; every other window's buttons, menu items and links (and the main window's own) are reached with `action.list` / `action.run` (S118) (built 2026-12-20, to-do 214). [changed 2026-12-20, D-13-ACTION-LIST] [user confirmed 2026-11-23: a; unknown ids an error: user 2026-11-23, 1a, D-13-SWEEP] [test: rs:ctl::help_vs_python::help_json_lists_the_commands] [test-gap: partly - commands lists only main window's] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `commands` and `window.open` also take the page and editor open ids (S143).
- **S57** **The plugin menu commands are in the command list.** `plugins.window` and one `plugin.open.<id>` for each plugin that is on (owner `plugins`) are in the command list, so `commands`, `command.run`, `window.open` and the window audit reach them (S5; 15 S3). [user 2026-12-19, "approve as recommended", D-PROGRAM-PLUGINS] [changed 2026-12-19, user: "approve as recommended", D-PROGRAM-PLUGINS] [test: planned, QML agent]
- **S118** **One action list: `action.list` and `action.run`.** `action.list {window, page?}` (R) answers {window, actions: [record, ...]} for one window named by its shown title (S6). `action.run {window, action, args?, confirm?, wait?}` (W) runs one action with no click and answers {ran: true, result?} after the action's own code has returned (a question it opens is answered as S123 says), or {ran: false, reason} for a known action that can't be used now (S121), as `command.run` does (S17). An unknown action id is `not_found` ("No action called '<id>' in <window>."). Both calls follow S58: behind the switch, the same pipe, error codes and declared arguments, one "API: ..." log line (S8), on the main thread, bounded (S9, S28). `action.run` keeps every refusal `command.run` has (the S104 list, a Run going, a box's settings dialog with edits not applied): the refusal list names action ids as well as command ids, in the one place both calls look up. `commands` / `command.run` stay for the main menu (S17). (built 2026-12-20, to-do 214). (tests: `rs:app::shell::action_calls::tests::*` 5, `rs:ui::main_window::backend::tests::action_*` 6, `rs:ctl` e2e `the_action_words_make_action_list_and_action_run_calls`, `test/parity_ui/test_action_list.py`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S143** **Every page and editor has an open id.** Each page (Keyboard, Output View, Logical Device, OSC, a device's Device Bindings) and each editor (a binding's action editor, Sensitivity) declares an open id, with the arguments it needs (device, binding), in a list of open ids beside the one command list; the menu, shortcuts and command palette never read it (setting 28). The Backend answers them with two calls of its own, `open_id_list` and `run_open_id`; open ids are not rows of the command list, so `command.run` with an open id answers `not_found`. The Device Mapping Editor and Calibration keep their existing window ids (`tools.deviceMappingEditor`, `tools.calibration`). `window.open {id, args?}` takes both kinds and answers when the page shows. An argument that names a device (a page's `device`) may be the device's id (any case, with or without braces, 04 S109) or its shown name, as S124 allows for rows; a name that several devices share is `bad_args` listing their ids. [changed 2026-12-24, user: 'all approved as recommended' (question 12 a of the 07:45 list)] (was: how a device argument is named not said; the program accepted both) [lead's reading, not in question 12 a's words: the several-devices rule copies S124's rule for rows, "matches several is `bad_args` listing them"] This changes the ui crate's `Commands` and `open_call`, Main.qml's handed-over list, and `commands` (S17) and `window.open`'s `not_found` (S29). A guard test fails on a page or editor with no open id. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [changed 2026-12-22, user: "7 thru 18 approved as recommended", D-FUTURE-ANSWERS] [test: test_open_ids.py, rs:ui::window_plumbing::tools::window_calls::tests::*, rs:app::shell::window_calls::tests::*, rs:app::shell::ctl_calls::tests::commands_lists_the_open_ids_beside_the_menu_commands, test_future_calls.py]

### crash.list

The crash dumps (crash-*.dmp in the logs folder), the lines of crash.log, the panic lines in system.log and the on-request dumps in the diagnostics folder, each newest first (13 S140).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call crash.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `limit` | int, 1..100 | no | How many entries of each list (20 if not given). |

**Spec:**

- **S140** **`crash.list {limit?}`** (R) answers, newest first, the crash dumps (`crash-*.dmp` in the logs folder, name, time, size), the lines of `crash.log`, the panic lines in system.log, and the on-request dumps in the diagnostics folder (S156). `state` gains `previous_exit` {clean, last_start, dump?, crash_line?} (01 S233), read from the same places. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::crash_calls::tests::*, test_future_calls.py] [changed 2026-12-23, D-TOUR-2026-12-23 (T28)] It also reads crash.log's older copies (01 S249), and lists only the crash dumps still kept (the newest N, 01 S248). (written 2026-12-23: tour build wave 1, LOGS-CORE, branch tour/logs-core; built at the batch build) [test: rs:app::previous_run::tests::the_lists_take_the_older_copies_too]

### device.export

Writes a device file (.gmap) {device, path, modes?, author?, note?, overwrite?, peek?, status?}. The file holds the device's setup, map, calibration and the profile's bindings for it; keys, addresses and sounds are cleaned out as in the window. Refused with busy while the Export Device window is open; peek: true only measures; status: true reads a running export's result.

- MCP tool: `gremlin_device_export`
- Example: `gremlin-ctl call device.export`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `author` | str | no | Written in the file. |
| `device` | str | no | The device's shown name, or its id. |
| `modes` | list | no | Only these modes' bindings (all if not given). |
| `note` | str | no | Written in the file. |
| `overwrite` | bool | no | Replace the file if it is there. |
| `path` | str | no | The file's full path (.gmap is added); never inside the module folder. |
| `peek` | bool | no | Only measure: bytes, size text, modes. Writes nothing. |
| `status` | bool | no | Read a running export: running and its result. |

**Answer (MCP description):** Export a device as a pack file (keys, addresses and sounds travel in it). The open profile is not changed. Refused (busy) while the Export Device window is open.

**Spec:**

- **S105** **`device.export {device, path?, modes?, author?, note?, overwrite?, peek?}`** (W; R with `peek`) writes a device's `.gmap` Export Device file through the Export window's own rules (08, the pack backend; no second pack writer). `peek: true` answers {device, bytes, sizeText, modes: [{name, count}]} and writes nothing; otherwise the answer is {path, bytes, device, modes}. `path` must be a full path to a new file (an existing one is `refused` unless `overwrite: true`; a path inside the module folder is refused as the window refuses it); a device with no module file yet, a damaged module file and "Choose a device" are the window's own refusals. The open profile, History and the Library are not touched (a new file only). It starts the export on the program's export thread and waits, bounded (the long limit); on a timeout it answers {started, running} and `status: true` reads the result later. **It is `busy` while the Export Device window is open** (answer 3a), because the window and the call would share one result. The `.gmap` carries keys, addresses and sounds (08 S138 cleans what leaves the PC), which the call's sentence says. [user 2026-12-19, answer 3a, D-CONTROL-API-2] [test: `rs:app::shell::pack_calls::tests::export_is_busy_while_the_export_window_is_open_and_starts_nothing`, `rs:app::shell::pack_calls::tests::export_peek_measures_and_writes_nothing`, `rs:app::shell::pack_calls::tests::export_waits_for_the_file_and_answers_its_result_with_the_path`, `rs:app::shell::pack_calls::tests::export_still_running_after_the_wait_says_so_and_status_reads_the_result_later`, `rs:app::shell::pack_calls::tests::export_refusals_map_to_codes`, test_control_api_2.py::test_device_export_then_import_preview_changes_nothing]

### device.import

Reads a device file {path, device?, target?, selection?, confirm?}. A preview (the plan) unless confirm: true; it can replace a device's setup, maps, appearance and calibration and add bindings and modes to the open profile. Refused while a profile runs. `undo` with scope pack takes it back; a later import replaces that undo.

- MCP tool: `gremlin_device_import`
- Example: `gremlin-ctl call device.import '{"path": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: import. Without it only the plan is answered. |
| `device` | str | no | The target device's shown name. |
| `path` | str | yes | The .gmap file's full path. |
| `selection` | object | no | {items, outputs, createLogical, targetGuid, links}: which pieces to take (every piece if not given). |
| `target` | str | no | new (a separate device), or the target device's id. |

**Answer (MCP description):** Import a device pack. Without confirm it only answers the plan (what would change, what Replace would overwrite) and changes nothing. With confirm it imports; undo with gremlin_undo scope pack. Refused while the profile runs.

**Spec:**

- **S106** **`device.import {path, target?, device?, selection?, confirm?}`** (W, C, U) is the Import Device window's two steps. **Without `confirm: true` it is the preview only** (answer 1a): the window's plan as data (counts, what is left out, moves, drivers, what Replace would overwrite, warnings; 08 S64, S137, S139) and `applied: false`, and nothing is written. With `confirm: true` it runs the window's import: the refusal check, the autosave of a source device, then the new device or Replace onto `target`; a missing `selection` takes the window's default (every piece the file has). The answer is the window's applied report. The refusals pass through with their texts: "The profile is running." (08 S118) is `not_ready` and writes nothing (no autosave), a file that cannot be read or a pack for a missing mode is `refused`; an odd `selection` is `bad_args`, not the rules' internal text. It is recorded in History as "by API" and is **undoable with `undo {scope: "pack"}`** (a new Undo scope beside S70's: the window's Undo Import, one record, a second import replaces it, said in the answer; a device changed since the import answers `refused` with `force: true` to override); `undo.list` shows it. After an import the API's own binding Undo journal is cleared, as when another profile is opened (S70). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: `rs:app::shell::pack_calls::tests::import_without_confirm_is_a_preview_and_changes_nothing`, `rs:app::shell::pack_calls::tests::import_with_confirm_imports_and_says_how_to_undo`, `rs:app::shell::pack_calls::tests::import_is_not_ready_while_a_profile_runs_and_writes_nothing`, `rs:app::shell::pack_calls::tests::import_checks_the_selection_and_maps_a_missing_file_to_not_found`, `rs:app::shell::pack_calls::tests::undo_scope_pack_takes_the_import_back_or_asks_for_force`]

### devices

Devices, plugged in or not.

- MCP tool: `gremlin_devices`
- Example: `gremlin-ctl call devices`

No arguments.

**Answer (MCP description):** The input devices the program knows (real devices only, each once), with whether each is plugged in now. Use it to find a device's name or to check a device was seen.

**Spec:**

- **S3** **What can be read.** The running profile, devices and whether each is plugged in, Screen Saver Mode's state and wake counts, the Health count, tracing on or off, and the last N log lines (system or trace). [decided 2026-11-23, user: 1c] [built 2026-11-23: `devices` lists the plugged-in devices, then the other devices the program knows (`store.known_devices()`), each with `plugged_in`] [test: rs:app::shell::ctl_calls::tests::the_devices_call_lists_devices_as_python_does, rs:app::shell::ctl_calls::tests::the_log_call_gives_the_last_lines_and_checks_its_arguments, rs:app::shell::info_calls::tests::health_list_has_findings_and_plugin_notices_as_their_own_part, rs:app::shell::profile_calls::tests::the_profile_fields_of_state_come_from_the_window]
- **S21** `devices` lists real devices only: the plugged-in devices (name, label, id, virtual, vJoy id, axes, buttons, hats), then each known hardware device that isn't plugged in (the open profile's devices and saved module files, `store.known_devices()`), once each by its device id, with `plugged_in` false and its counts empty (S3). Device ids are always lower case with dashes and no braces (the form the Library and profiles use), plugged in or not. The `help` summary and `gremlin-ctl devices` help say "devices, plugged in or not". Not listed: known entries without a device id, the program's own inputs (Keyboard, OSC, Logical Device) and the output modules (vJoy N, the Xbox pad), as `device_class` classes them. [user 2026-11-23, 2a; id case and help wording: user 2026-11-23, 3a, D-13-SWEEP] [test: rs:app::shell::ctl_calls::tests::the_devices_call_lists_devices_as_python_does, rs:app::shell::ctl_calls::tests::the_devices_call_names_each_device_by_the_one_naming_rule]
- **S51** **`test.set_windows {...}`, `test.set_scans {...}` and `test.plug_keyboard {name, kinds}`** (W7, test mode only; Rust program only, Python's test mode has neither): `test.set_windows` sets what Windows reports to Screen Saver Mode: any of `screen_saver_path`, `screen_saver_wait_s`, `display_off_wait_s`, `windows_idle_s`, `display_required`, `screen_saver_running`, `fullscreen_busy`, `locked`, `foreground_program` (the others keep their value; defaults: no screen saver, waits 0, nothing in front); answers all nine readings; an unknown name is `bad_args`. `test.set_scans` sets what the window's Refresh buttons find: `devices` [{name, rate, virtual?, id?}], `requests` [{name, kind, display?, system?, detail?, ignored?, path?}] (Windows' power requests; `display`/`system` give the kinds that decide Programs or System), `set_ignored` `accepted` or `refused` (default refused, with Windows' "Windows didn't get administrator permission. Try again and choose Yes when Windows asks."), `helper` (`refused` only: test mode never starts the Device Helper, so the window shows its refusal), `remembered` [{id, mode `automatic` or `manual`, name?}] (the Devices tab's saved list, written to the window's own setting); answers the counts. `test.plug_keyboard` adds a keyboard, a mouse or both (`kinds` "keyboard", "mouse" or "keyboard, mouse") to the Wake PC list (no Python test tool; Rust-only, SSM-LIST). The mode names no program for a display request (Python's `hold_program` is the full-screen program only), so `test.set_windows` has no `display_request_program`; Python's mode also holds "no wake device" until one device is selected on the Wake PC tab, which the window tests do first. Test mode never reads real HID devices, never runs `powercfg` and never starts an elevated process: the window's scans are these fakes. [user approved 2026-12-12 as a test-only statement (lead question 1, 21:2x); shapes follow `test/parity_ui/ssm_helpers.py`; built 2026-12-12, SSM-FIX] [test: `rs:app::ssm::tests::the_refresh_buttons_in_test_mode_reach_only_the_fake_scans`, `rs:app::test_mode::tests::runtime_and_pump::set_windows_and_set_scans_through_the_test_calls`]
- **S87** **`trace.set {devices?, controls?, oos?, rows?, axis_rate?, keep_on?}`** (W) changes the Trace tab's saved checkboxes and numbers through the Tracer's own setters: `devices` {device id: on} selects every control of a device, `controls` [{device, kind: axis|button|hat, id, on}] selects single controls, `oos` {device id: on} is the Out-of-step check, `rows` {row name: on} the rows `trace.on` already names (S10: `hidhide`, `screen-saver-mode`, `window`, `timing`, `osc`, `osc/<area>`, `response-times`, `response-times/<part>`), `axis_rate` (0.1 to 50) and `keep_on` (the trace file's size is the option `logs/trace-max-mb`, S87's changed line below). The request is checked whole before anything is applied (an unknown device is `not_found`, an unknown row `bad_args` naming the rows, a number out of range `bad_args` carrying the program's own range text), then applied in the order devices, controls, oos, rows, numbers, keep_on; the answer is the read-back of S88 for what changed. It runs on the main thread (the Tracer's change hooks reach Qt). It never switches tracing on or off (`trace.on` and `trace.off` own that, so the red debug mode stays the user's); `keep_on` changes whether tracing starts with the program, which the call's sentence says. **No History entry is written** (answer 13a: the Trace tab's checkboxes are not History entries, and History is configuration only); the call is in the system log by S8 like every call. In test mode it writes the test home's settings only. [user 2026-12-19, answer 13a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_set_ticks_and_reads_back_all_or_nothing`, test_control_api_2.py::test_trace_set_refuses_a_number_out_of_range] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `rows` names the new Trace rows and checkboxes (01 S225). [changed 2026-12-23, user: "approved" (a for all five: `trace.set` loses `max_mb`, the trace size an ordinary option), a (T23: "the screen must be live: any change shows at once"), D-TOUR-2026-12-23 (T23, T28)] `max_mb` is gone: the trace size is the ordinary option `logs/trace-max-mb` (01 S248), changed with `option.set` like any other option. Every Tracer setter (device and control selections, Out-of-step, every row, the numbers) fires the change hook, so an open Trace tab shows the change at once (01 S146; gap TRACE-HOOK-SILENT). (not built yet: tour build wave 1) (was: `max_mb?` (1 to 1000) among the arguments; the hook fired only for tracing on or off and some rows)
- **S102** **`devices.info {device?}` and `devices.rescan {settle?}`.** `devices.info` (R, main thread) answers what Device Information shows, one row per device: {name, shown_name, guid, vid, pid, axes, axis_ids, buttons, hats, joystick_id, virtual, vjoy_id, twin_name, note, left_out (true when the note is the left-out note), own_pad, plugged}, with the unplugged known devices as in `devices` (S21). **`joystick_id` is `null`**: the Rust device list does not keep the driver's index and nothing is invented (CTL-B2-JOYSTICK-ID). `devices.rescan` (W, no PC change) re-reads the device list through the same update the hot-plug timer runs after its 0.2 s wait, run now with the pending timer cancelled, and answers {before, after, plugged, unplugged, layout_changed}; with `settle: true` it also waits for the device step of `wait.idle`. It runs off the main thread (the update hops to it for settings work), reads the driver's list only and **never resets or restarts a device** (no `pnputil`; a device restart can reboot the PC), and in test mode reads the fake driver so `test.plug` followed by `devices.rescan` is a deterministic hot-plug test. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::devices_info_lists_and_devices_rescan_reads_the_list_again_at_once`, test_control_api_2.py::test_devices_info_and_rescan_read_the_device_list] `twin_name` and the true/false `left_out` are the code's names (the spec had `twin_of` and `left_out_reason`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### devices.history

The device history {since?, device?, limit?}: when devices arrived, were removed or were there at start, oldest first. since is a UTC time, device a part of the name or the id, limit 1-2000 (default 200). Read only.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call devices.history`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | no | Only this device: a part of its name, or its id. |
| `limit` | int, 1..2000 | no | The most lines (the newest ones; default 200). |
| `since` | str | no | Only lines at or after this UTC time (YYYY-MM-DDTHH:MM:SSZ). |

**Spec:**

- **S141** **`devices.history {since?, device?, limit?}`** (R) answers the device history (02 S154). **`env.changes {a?, b?}`** (R) compares two kept start environments (01 S238), by default the last two, field by field, with the facts owner's compare rule (S132). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::devhist_calls::tests::*, rs:app::shell::env_calls::tests::*, test_future_calls.py]

### devices.info

The devices the program lists, as Device Information shows them {device?}: shown name, ids, axes, buttons, hats, vJoy number, twin name and notes.

- MCP tool: `gremlin_devices_info`
- Example: `gremlin-ctl call devices.info`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | no | Only this device (name, shown name or id). |

**Answer (MCP description):** Device details: ids, axis, button and hat counts, vJoy number, twins and why a device is left out.

**Spec:**

- **S102** **`devices.info {device?}` and `devices.rescan {settle?}`.** `devices.info` (R, main thread) answers what Device Information shows, one row per device: {name, shown_name, guid, vid, pid, axes, axis_ids, buttons, hats, joystick_id, virtual, vjoy_id, twin_name, note, left_out (true when the note is the left-out note), own_pad, plugged}, with the unplugged known devices as in `devices` (S21). **`joystick_id` is `null`**: the Rust device list does not keep the driver's index and nothing is invented (CTL-B2-JOYSTICK-ID). `devices.rescan` (W, no PC change) re-reads the device list through the same update the hot-plug timer runs after its 0.2 s wait, run now with the pending timer cancelled, and answers {before, after, plugged, unplugged, layout_changed}; with `settle: true` it also waits for the device step of `wait.idle`. It runs off the main thread (the update hops to it for settings work), reads the driver's list only and **never resets or restarts a device** (no `pnputil`; a device restart can reboot the PC), and in test mode reads the fake driver so `test.plug` followed by `devices.rescan` is a deterministic hot-plug test. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::devices_info_lists_and_devices_rescan_reads_the_list_again_at_once`, test_control_api_2.py::test_devices_info_and_rescan_read_the_device_list] `twin_name` and the true/false `left_out` are the code's names (the spec had `twin_of` and `left_out_reason`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### devices.rescan

Reads the device list again at once, as the hot-plug update does after a device is plugged or unplugged {settle?}. Changes nothing on the PC.

- MCP tool: `gremlin_devices_rescan`
- Example: `gremlin-ctl call devices.rescan`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `settle` | bool | no | true: also wait until the input thread has handled it. |

**Answer (MCP description):** Re-read the device list now, as the hot-plug timer does. Answers what was plugged and unplugged. It resets no device.

**Spec:**

- **S102** **`devices.info {device?}` and `devices.rescan {settle?}`.** `devices.info` (R, main thread) answers what Device Information shows, one row per device: {name, shown_name, guid, vid, pid, axes, axis_ids, buttons, hats, joystick_id, virtual, vjoy_id, twin_name, note, left_out (true when the note is the left-out note), own_pad, plugged}, with the unplugged known devices as in `devices` (S21). **`joystick_id` is `null`**: the Rust device list does not keep the driver's index and nothing is invented (CTL-B2-JOYSTICK-ID). `devices.rescan` (W, no PC change) re-reads the device list through the same update the hot-plug timer runs after its 0.2 s wait, run now with the pending timer cancelled, and answers {before, after, plugged, unplugged, layout_changed}; with `settle: true` it also waits for the device step of `wait.idle`. It runs off the main thread (the update hops to it for settings work), reads the driver's list only and **never resets or restarts a device** (no `pnputil`; a device restart can reboot the PC), and in test mode reads the fake driver so `test.plug` followed by `devices.rescan` is a deterministic hot-plug test. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::devices_info_lists_and_devices_rescan_reads_the_list_again_at_once`, test_control_api_2.py::test_devices_info_and_rescan_read_the_device_list] `twin_name` and the true/false `left_out` are the code's names (the spec had `twin_of` and `left_out_reason`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### doctor.run

The doctor's list (01 S236) {area?}: each registered read-only check with its result (ok, warning or problem), detail, fix and where it was read, and the counts of each result.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call doctor.run`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `area` | str | no | Only this area's checks (folders, logs, ...); unknown: not_found. |

**Spec:**

- **S139** **`doctor.run {area?}`** (R) answers the doctor's list (01 S236): {checks: [{area, check, result: ok|warning|problem, detail, fix, source}], counts}. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:core::doctor::tests::*, rs:app::shell::doctor_calls::tests::*, test_future_calls.py] [changed 2026-12-23, user: 'all 50 questions approved as recommended' (after-checkpoint question 45 a)] `check` is the name the user reads; `area` is the stable id a script should filter on. (the guard `test_naming_rule.py::test_the_call_spec_says_which_name_a_script_filters_on` is written on another branch and goes green with this sentence)

### drivers.status

vJoy, ViGEmBus and HidHide: installed, version, state {devices?}; read only.

- MCP tool: `gremlin_drivers_status`
- Example: `gremlin-ctl call drivers.status`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `devices` | bool | no | List vJoy's devices (true if not given). |

**Answer (MCP description):** vJoy, ViGEmBus and HidHide: installed and bundled versions and state. It never installs anything.

**Spec:**

- **S76** **Settings, modules, drivers** (R unless said). `settings.get {key?, prefix?}` answers a setting, a group or the list of sections with each value's type, whether Options shows it and its description (it reads settings `option.get` cannot, S19; the switch is readable but never writable, S2). `settings.flush {}` (W, harmless) saves any setting the program has not written to its file yet and answers {flushed, dirty_before}, so a script can read the file. `modules.get {device?}` answers each module (device, name, folder, kind, damaged, its claimed axes, buttons, hats and keys, names, plugged in). `drivers.status {}` answers vJoy, ViGEmBus and HidHide: {key, name, installed, bundled, state: installed, missing or old}; it never installs or changes a driver (there is no `drivers.install`). [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::settings_get_reads_exposed_and_hidden_settings_and_flush_answers`, `rs:app::shell::info_calls::tests::modules_get_reads_the_module_files`, `rs:app::shell::info_calls::tests::drivers_status_lists_the_three_drivers_read_only`]
- **S109** **`xbox.pads {}` and `xbox.read {pad}`** (R) read the Xbox output **without ever probing or plugging**: `xbox.pads` answers {driver (installed, missing, old), version, pads: [{pad, label, plugged, slot}], count, output (true / false, 03 S161)} from the output module's pad list (06 D-XBOX-PADS; pad 1 is always on) and the driver state `drivers.status` reads (S76); `xbox.read {pad}` answers the last report the program sent to that pad {plugged, buttons, dpad, left_stick, right_stick, left_trigger, right_trigger, raw}, decoded as `test.read_outputs` decodes it; an unplugged pad answers `plugged: false` and no values, a pad number over the maximum is `bad_args`. It never asks the bus whether it is available and never adds or updates a pad. A real bus keeps only what this program sent (not what a game read), like `vjoy.read`. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::xbox_calls_read_the_pads_and_never_plug_one`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]

### env.changes

What changed between two start environments {a?, b?}: Windows version and update, administrator, session, graphics cards and driver versions, screens, power plan, Efficiency mode, Qt's drawing method. Starts count back from the newest (0); default a=1 (the one before) and b=0 (the newest). The last 20 starts are kept. Answers each difference (path, a, b) and how many fields are the same.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call env.changes`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `a` | int, 0.. | no | The start to compare from, counted back from the newest (0). Default 1. |
| `b` | int, 0.. | no | The start to compare to, counted back from the newest (0). Default 0. |

**Spec:**

- **S141** **`devices.history {since?, device?, limit?}`** (R) answers the device history (02 S154). **`env.changes {a?, b?}`** (R) compares two kept start environments (01 S238), by default the last two, field by field, with the facts owner's compare rule (S132). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::devhist_calls::tests::*, rs:app::shell::env_calls::tests::*, test_future_calls.py]

### env.events

The Windows error extract {since?, limit?}: a short fixed list of Windows Event Log entries since `since` (an ISO UTC time; default 7 days back, at most 30): this program's crashes, display driver resets, HID and game devices and the vJoy, HidHide and ViGEmBus services, Windows Update installs, blue screens, and the names and dates of crash dump files. Each is cut to time, source, number, level and a short text, with the user name, computer name, paths and device serials replaced. Read when asked; nothing is kept.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call env.events`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `limit` | int, 1..200 | no | The most entries (default 200). |
| `since` | str | no | Start time, UTC: YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ (default 7 days back). |

**Spec:**

- **S158** **`env.events {since?, limit?}`** (R) answers the Windows error extract (01 S239). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::env_events_calls::tests::*, rs:os_win::event_extract::tests::*, test_future_calls.py]

### events.tail

What happened in the program (notices such as profileChanged, modesChanged, log marks) since a marker {after?, kinds?, limit?}: events, next, first.

- MCP tool: `gremlin_events_tail`
- Example: `gremlin-ctl call events.tail`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | A marker: the next an earlier answer gave (0 or none: from the oldest kept). |
| `kinds` | list | no | Only these kinds (e.g. ["profileChanged"]). |
| `limit` | int, 1..5000 | no | The most events in the answer (500 if not given). |

**Answer (MCP description):** Events the program noted (profile, modes, bindings, devices, start and stop changes), newest after the marker. Answers events, next (the marker to pass as after) and first (the oldest marker still kept).

**Spec:**

- **S62** **`events.tail {after?, kinds?, limit?}`** (R) reads the program's event feed so a script need not poll: a bounded ring (5,000 entries) of {n, t_ms, kind, data} (`n` the entry's number, `t_ms` its time in milliseconds on the program's clock) filled by the program's own notices (profile changed, modes changed, bindings changed, device names changed, module files changed, config changed), the plugin events (S80), the Run's starts and stops, device plugged and unplugged, and window opened and closed. The answer is {events, next, first} with the same marker meaning as `qt.log` (S54): `after` is a `next` an earlier answer gave (0 for all), `first` is the marker of the oldest event still kept, an older `after` gives the oldest ones kept; `kinds` filters. The ring's owner is in `shell/ctl_calls.rs` (C1's files); the subscribers never hold a lock while they push. [user 2026-12-19, "add all of them, next batch", D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::events::tests::the_ring_keeps_numbers_drops_the_oldest_and_filters_by_kind`, `rs:app::shell::ctl_calls::tests::events_tail_follows_the_notices_and_the_log_marks`] The ring keeps what the program's notice hub publishes, so the missing kinds are added to the code as notice topics the ring keeps: `runStarted`, `runStopped`, `devicePlugged`, `deviceUnplugged`, `windowOpened`, `windowClosed`, and the plugin events `pluginEnabled`, `pluginDisabled`, `pluginNotAnswering`, `pluginNotice` (data {id, name}, and `text` for a notice). The keys are `n` and `t_ms` (the code's), not `seq` and `t`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Kinds and their data: `runStarted` {profile}, `runStopped`, `devicePlugged` / `deviceUnplugged` {guid, name}, `windowOpened` / `windowClosed` {title} (windows are checked every 500 ms), `pluginEnabled` / `pluginDisabled` / `pluginNotAnswering` {id, name}, `pluginNotice` {id, name, text}. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S63** **`wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?, interval_ms?}`** (R) waits (S59) until a small declarative condition holds on a read call: `what` is the name of a call that only reads (`state`, `window.list`, `events.tail`, `outputs.recent`, ...; a call that isn't one is `refused`, an unknown name `unknown_call`), polled with `args` every `interval_ms` (default 50) without its log line; `field` is a dotted path into the result (numbers index lists; none: the whole result). The condition is `equals` (the value is that), `not_equals`, or `exists` (true: the path is present; false: absent); none given: the value is truthy, e.g. `{what: "state", field: "run", equals: "running"}`. No expressions. The answer is {met: true, waited_ms, value}; the limit passing (`timeout_s`, default 10, at most 30) is the `timeout` error whose text says what was last read. gremlin-ctl: `wait until state FIELD VALUE [SECONDS]` makes the `state` form; the other conditions are made with `call wait.until '{...}'`. [decision 2026-12-19: the code's design stands over the first draft's state/event/window/setting/output kinds] **`wait.idle {timeout_s?}`** (R) waits until the program has nothing pending on any path a test cares about, in this order, each bounded: the main-thread job queue empty, the input thread's queue empty, the pump caught up, macros settled (S35), keys sent, no window still opening or animating; it answers {idle: true, waited_ms}. In normal mode only the parts that exist are checked. Neither takes an action. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_idle_the_wait_flag_and_the_batch`]
- **S86** **`trace.read {after?, points?, find?, warnings?, limit?}`** (R) answers the Trace tab's ring (the last 5,000 lines) as data: {tracing, lines: [{n, time, control, point, detail, warning}], next, first, cleared?}. `n` is a running line number the Tracer keeps (a count of every line ever added; Clear View does not reset it), so `after: <next>` follows the trace without re-reading, as `events.tail` does (S62); `first` is the oldest line still in the ring and `cleared` says the view was cleared since `after`. Filters are the Trace tab's: `points` (a list of the point names Raw, Wiring, Output, Blocked, Event, HidHide, Screen Saver, OSC, Window, Timing, Response, Out of step), `find` (text), `warnings: true` (only warnings), `limit` (default 500, at most 5,000). It works with tracing off (the ring may hold old lines) and says `tracing`. It reads the Tracer's own lock on the API's thread; it writes nothing and does not switch tracing on. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_read_follows_the_ring_by_number`, test_control_api_2.py::test_trace_set_then_read_follows_a_running_line_number]

### facts.compare

The differences between two fact sets {a, b}, field by field: each with its path (e.g. memory.private_bytes), both values and, for numbers, the change b - a; and how many fields are the same. 'now' reads the facts now.

- MCP tool: `gremlin_facts_compare`
- Example: `gremlin-ctl call facts.compare '{"a": "...", "b": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `a` | str | yes | A kept set's name, or 'now'. |
| `b` | str | yes | A kept set's name, or 'now'. |

**Answer (MCP description):** The differences between two fact sets field by field (path, both values and, for numbers, the change b - a) and how many fields are the same. 'now' reads the facts now.

**Spec:**

- **S132** **Facts and compare.** `facts.read {section?}` answers named fact sections (memory first; others add their own); `facts.keep {name}` keeps the current sections under a name; `facts.compare {a, b}` answers the differences field by field. Kept sets live in memory only, a few at most. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### facts.keep

Keeps every fact section read now under a name {name}, in memory only (never saved). At most 4 sets: a further one drops the oldest, and the answer names it (dropped). A name kept again is replaced.

- MCP tool: `gremlin_facts_keep`
- Example: `gremlin-ctl call facts.keep '{"name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `name` | str | yes | 1 to 40 letters, digits, spaces, _, . or -; not 'now'. |

**Answer (MCP description):** Keep every fact section read now under a name, in the program's memory only (never saved), to compare later with gremlin_facts_compare. At most 4 sets: a fifth drops the oldest and the answer names it (dropped).

**Spec:**

- **S132** **Facts and compare.** `facts.read {section?}` answers named fact sections (memory first; others add their own); `facts.keep {name}` keeps the current sections under a name; `facts.compare {a, b}` answers the differences field by field. Kept sets live in memory only, a few at most. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### facts.read

Named fact sections read now {section?} (memory first); also the section names and the kept sets' names.

- MCP tool: `gremlin_facts_read`
- Example: `gremlin-ctl call facts.read`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `section` | str | no | Only this section, e.g. memory. |

**Answer (MCP description):** Named fact sections read now (memory first), the section names and the names of the kept sets (gremlin_facts_keep).

**Spec:**

- **S132** **Facts and compare.** `facts.read {section?}` answers named fact sections (memory first; others add their own); `facts.keep {name}` keeps the current sections under a name; `facts.compare {a, b}` answers the differences field by field. Kept sets live in memory only, a few at most. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### health.list

The open profile's Health findings {check?, limit?}, with the plugins' notices as their own part.

- MCP tool: `gremlin_health_list`
- Example: `gremlin-ctl call health.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `check` | str, one of `notFound`, `usedTwice`, `noBindings`, `notPlugged`, `notLinked`, `loop`, `unreadableBox`, `noModeChosen`, `modeNotInProfile` | no | Only this check. |
| `limit` | int, 1..1000 | no | How many rows (200 if not given). |

**Answer (MCP description):** The bindings Health marks, with each check, its detail and the fix.

**Spec:**

- **S74** **Health, History, Search** (R unless said). `health.list {check?, limit?}` answers the Health findings of the open profile, each with its binding, check, label, detail and fix (`check` also takes `loop`: **Loop without a Wait box**, whose `fix` is "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."); while Search is still reading the answer is `not_ready`, never an empty list. `history.list {area?, limit?, offset?, since?}` answers the entries newest first {id, at, area, title, by, can_restore_before, can_restore_after, danger}. `history.restore {id, which, outside_ok?, discard?}` (W, C) restores through History's own path (it writes its own entry and is its own Undo); it asks as the window does: a question answer comes back as `refused` carrying the sentence, and the client calls again with `outside_ok: true`; a restore that would replace unsaved work needs `discard: true`; and an entry that touches the switch **Allow control from other programs** (or any other setting `option.set` refuses, S19) is refused `refused` (answer 9a), so the API can never turn control on or off. `search.query {query, case?, word?, regex?, source?, limit?}` answers the rows Search's own query gives, with its status {ready or reading, done, total}; a bad pattern is `bad_args` with the parser's text. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: planned, `rs:app::shell::info_calls::tests::*`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 39)] (not built yet: BINDING-FLOW stage 1) (was: no `loop` check) [changed 2026-12-24, user: "approved as recommended" (loop fix text a)] (was: the loop's `fix` was "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.")
- **S182** **The hints are declared.** `flowEditor.hints.next` and `flowEditor.hints.previous` (a click on "Hints: n" in the status bar goes through them), `flowEditor.hints.ignore {hint}` (a hint's menu, **Ignore This Hint**), `flowEditor.hints.showIgnored {on}` (View › Show Ignored Hints) and `flowEditor.hints.list`, which answers the hints as data, like `health.list` (S74). None changes the profile's boxes; **Ignore This Hint** is kept on the box (16 S269). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; P42, P48)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

### hello

The API and program versions.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call hello`

No arguments.

**Spec:**

- **S8** **Every API action is written to the system log** as coming from the API: one line per call, "API: <call> <short args> -> ok" or "-> error: <text>"; a window press or type says "by API". The version handshake (`hello`, which the client sends before every call) is not logged, so one command writes one line. The line is "API: <call> -> ..." for a call with no arguments (no double space) or "API: <call> <args JSON> -> ...". An expected failure answers one plain sentence with its code (S25), window calls too (e.g. "No window called 'No Such Window'.", "No button 'Nope' in '<title>'."), and the log gets only its "-> error: ..." line, no traceback; an unexpected fault still answers "<ExceptionName>: <text>" and logs a traceback. [decided 2026-11-23, user: 3a; hello not logged: user 2026-11-23, 2a; one-line errors and spacing: user 2026-11-23, 2a, 3a, D-13-SWEEP] [test: rs:core::control::tests::the_log_line_has_the_python_form] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] argument values in the API line are written only for calls on the declared safe list, as for the API row (S138; setting 32 a).
- **S9** **Messages.** A JSON request {"call", "args"} and answer {"ok": true, "result"} or {"ok": false, "error", "code"} (S25). Every request gets an answer, a request over 1 MB too (`too_large`). Each message is one frame: a 4-byte length (big-endian) and UTF-8 JSON. An API version the clients check (`hello`, version 2 from 2026-12-11, D-PIPE-PROTOCOL; the handshake has its own wire version 1). One call at a time, except while a wait waits (S59; changed 2026-12-19, D-CONTROL-API-1, answer 1a); a 10 s limit (30 s for screenshots and profile loads), one limit covering the wait for a busy API and the call together, so the program always answers before the client gives up (S28); the program never waits on the API: a call that runs on the main thread and goes over its limit answers with an error and the program carries on. [decided 2026-11-23, user: 1a, 2a, 3a, 4a]

### help

Every call with its arguments.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call help`

No arguments.

**Spec:**

- **S11** **The command line** prints readable text, and raw JSON with `--json` for scripts. Exit codes: 0 done, 1 the call failed (also when the program stopped answering or closed during the call: "The program stopped answering, and the call may have run."), 2 the command was typed wrong (an unknown command or option, a missing or bad argument; the usage text and "gremlin-ctl: error: <text>" go to the error stream), 3 version mismatch, 4 the program isn't running or control from other programs is off (it couldn't be reached at the start). No other code is used. With `--json`, an error also goes to the output stream as {"ok": false, "code", "error", "exit"}, the code being the program's (S25) or one of the client's own for errors that never got an answer: `not_running`, `control_off`, `version_mismatch`, `stopped_answering`, and `bad_args` for a mistyped command [client codes: user 2026-11-23, "keep them"]; the readable line still goes to the error stream. `help` and `--help` work while the program isn't running, with or without `--json`. Every error message says what to do next where there is a next step. [decided 2026-11-23, user: 2a; exit codes from the approved contract; usage code: user 2026-11-23, 1a, D-13-USAGE-EXIT, renumbered user 2026-11-23, 3a, 4a, 5a, D-13-RESEARCH] [test: rs:ctl::e2e::an_error_answer_exits_1_with_the_call_named, rs:ctl::e2e::no_endpoint_file_exits_4_control_off, rs:ctl::help_vs_python::usage_errors_match_python, rs:ctl::format_vs_python::text_and_json_match_python]
- **S21** `devices` lists real devices only: the plugged-in devices (name, label, id, virtual, vJoy id, axes, buttons, hats), then each known hardware device that isn't plugged in (the open profile's devices and saved module files, `store.known_devices()`), once each by its device id, with `plugged_in` false and its counts empty (S3). Device ids are always lower case with dashes and no braces (the form the Library and profiles use), plugged in or not. The `help` summary and `gremlin-ctl devices` help say "devices, plugged in or not". Not listed: known entries without a device id, the program's own inputs (Keyboard, OSC, Logical Device) and the output modules (vJoy N, the Xbox pad), as `device_class` classes them. [user 2026-11-23, 2a; id case and help wording: user 2026-11-23, 3a, D-13-SWEEP] [test: rs:app::shell::ctl_calls::tests::the_devices_call_lists_devices_as_python_does, rs:app::shell::ctl_calls::tests::the_devices_call_names_each_device_by_the_one_naming_rule]
- **S26** **Arguments are declared.** Each call lists its argument names, types and limits once, when it registers; `help` and the MCP tool schemas come from that list. An unknown or missing argument, a wrong type or a value out of range is refused (`bad_args`) with a message naming the arguments the call takes. [user 2026-11-23, 2a, D-13-RESEARCH]
- **S32** **Test mode.** The commands `test.send_input`, `test.read_outputs`, `test.step_clock` and `test.reset` exist only when the program is started in test mode: with `--test-api` on the command line, or with the environment variable `GREMLIN_TEST_API=1`. In test mode the joystick driver (dill), vJoy, ViGEm and key and mouse output are fakes and the real libraries never load; the PC's keyboard and mouse are not hooked; the program's clock is a fake that only `test.step_clock` moves; one fake stick "Test Stick" (6 axes, 64 buttons, 2 hats) and vJoy 1 (more with S114) exist, and the Test Stick has a module in the program's temporary user folder (written at test-mode start, claiming the fake stick's own axes, buttons and hats, so the program lists it as a configured device) [changed 2026-12-13 to follow D-CTL-API-ADDITIONS item 5]; the system log gets a "Test mode: ..." warning. Sound, speech, OSC sends and Run Command launches are recorded by fakes, not performed: nothing plays, speaks, goes on the network or starts on the PC [changed 2026-12-11 to follow D-13-TEST-MODE-RECORDS], except while a test has loopback OSC on (S55): then OSC sends (Send OSC, Feedback, sync reply) are recorded and also go where OSC's file says, to this PC only (S56) [changed 2026-12-13, user: D-OSC-TESTMODE-SENDS]. In normal mode the commands are never registered: a call is answered `unknown_call` and `help` does not list them. In test mode "Allow control from other programs" counts as on for that session only: the saved setting is not changed and a normal start is never affected (user, 2026-12-11). In test mode the second-copy check is skipped, so a test-mode program starts while the user's own copy is open (it uses fake drivers and its own user folder), and OSC (Open Sound Control) is off: nothing listens on the network unless a test turns on loopback OSC with `test.osc_loopback` (S55; user, 2026-12-11, D-13-TEST-MODE-GAPS; loopback: 2026-12-13, D-OSC-TEST-LOOPBACK). They use the same pipe, key and error codes as every other call (S9, S12, S25). [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable, rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode]
- **S113** **Clients and the guard for batch 2.** Every call above is reachable as `gremlin-ctl call <name> [json]` (S23) and has an MCP tool unless it is a `test.*` call or test mode only (`ssm.test` is exempt in the guard's list, S83); first-class `gremlin-ctl` words are added only for what people type (`trace read`, `support bundle`, `ping`, `help get|search`), following S11. The MCP tools carry the hints of S31 (read only on R calls, destructive on W, W-U and C), a description naming what, when, each argument and each refusal. `control_api_guard.rs` gains the batch 2 call list and keeps failing on a registered call that is missing from this page or has no MCP tool. The batch 1 MCP tools' argument names are checked against the real declared arguments and corrected. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::control_api_guard::the_batch_2_calls_are_registered_documented_and_in_the_mcp_server`, `rs:app::control_api_guard::every_mcp_tool_calls_a_registered_call`, `rs:app::control_api_guard::every_registered_call_has_an_mcp_tool_except_test_calls`] `trace read`, `support bundle`, `ping` and `help get|search` are added to `gremlin-ctl` now (named here but not built), and the MCP server's tools take the new arguments (`wait`, `treat_as`, the renamed ones). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### help.get

One Help topic {topic, html?}: its text, or its HTML with html: true.

- MCP tool: `gremlin_help_get`
- Example: `gremlin-ctl call help.get '{"topic": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `html` | bool | no | Answer the HTML body, not the plain text. |
| `topic` | str | yes | A topic id (help.search lists them) or its exact title. |

**Answer (MCP description):** One Help topic: title, chapter, body and related topics.

**Spec:**

- **S95** **`help.get {topic, html?}` and `help.search {text, chapter?, limit?}`** (R) read the Help book as data (answer 12a: the book is copied out of the program's QML once and cached). `help.get` answers {id, title, chapter, section, text, related: [{id, title}]} for one topic, the body as plain text, or as the book's HTML with `html: true`; an unknown topic is `not_found`. `help.search` answers {hits: [{id, title, chapter, snippet}], total} using the Help window's own matching rules (`qml/help_search.js`, one place for them, 01 S137), not a second copy of the rules in Rust. The book is dumped on the main thread through the program's own QML engine by a small function in the Qt shim, once; later calls read the cache. The answers hold no profile content and one topic at a time (the whole book is hundreds of kilobytes). [user 2026-12-19, answer 12a, D-CONTROL-API-2] [test: `rs:app::shell::options_calls::tests::help_get_answers_one_topic_as_text_or_html`, `rs:app::shell::options_calls::tests::help_get_refuses_a_missing_topic_and_a_blank_one`, `rs:app::shell::options_calls::tests::help_search_finds_topics_holding_every_word_in_reading_order`, `rs:app::shell::options_calls::tests::help_search_can_be_narrowed_and_limited_and_shows_a_snippet`, `rs:app::shell::options_calls::tests::a_book_that_did_not_load_is_an_error_and_tried_again`, `rs:app::shell::options_calls::tests::the_search_rules_match_the_help_window`, test_control_api_2.py::test_help_search_finds_a_topic_and_help_get_reads_it] The answers are the code's: `help.get` answers {id, title, chapter, chapter_id, section, format (text or html), body, related} (`body` is the text, or the HTML with `html: true`); `help.search` answers {topics: [{id, title, chapter, section, count, snippet}], count, total} (`topics` for `hits`, `count` for the matches in the topic). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### help.search

Searches the Help book {text, chapter?, limit?}: topics holding every typed word.

- MCP tool: `gremlin_help_search`
- Example: `gremlin-ctl call help.search '{"text": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `chapter` | str | no | Only this chapter (its id or title). |
| `limit` | int, 1..200 | no | How many topics (20 if not given). |
| `text` | str | yes | The words to find, as typed in the Help window's search. |

**Answer (MCP description):** Search the Help book as the Help window does: each hit has the topic id, title, chapter and a short snippet.

**Spec:**

- **S95** **`help.get {topic, html?}` and `help.search {text, chapter?, limit?}`** (R) read the Help book as data (answer 12a: the book is copied out of the program's QML once and cached). `help.get` answers {id, title, chapter, section, text, related: [{id, title}]} for one topic, the body as plain text, or as the book's HTML with `html: true`; an unknown topic is `not_found`. `help.search` answers {hits: [{id, title, chapter, snippet}], total} using the Help window's own matching rules (`qml/help_search.js`, one place for them, 01 S137), not a second copy of the rules in Rust. The book is dumped on the main thread through the program's own QML engine by a small function in the Qt shim, once; later calls read the cache. The answers hold no profile content and one topic at a time (the whole book is hundreds of kilobytes). [user 2026-12-19, answer 12a, D-CONTROL-API-2] [test: `rs:app::shell::options_calls::tests::help_get_answers_one_topic_as_text_or_html`, `rs:app::shell::options_calls::tests::help_get_refuses_a_missing_topic_and_a_blank_one`, `rs:app::shell::options_calls::tests::help_search_finds_topics_holding_every_word_in_reading_order`, `rs:app::shell::options_calls::tests::help_search_can_be_narrowed_and_limited_and_shows_a_snippet`, `rs:app::shell::options_calls::tests::a_book_that_did_not_load_is_an_error_and_tried_again`, `rs:app::shell::options_calls::tests::the_search_rules_match_the_help_window`, test_control_api_2.py::test_help_search_finds_a_topic_and_help_get_reads_it] The answers are the code's: `help.get` answers {id, title, chapter, chapter_id, section, format (text or html), body, related} (`body` is the text, or the HTML with `html: true`); `help.search` answers {topics: [{id, title, chapter, section, count, snippet}], count, total} (`topics` for `hits`, `count` for the matches in the topic). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### hidhide.state

What HidHide holds now and what the program saved {devices?}: the cloak, the list mode, the programs, the hidden devices; in_use when another program holds the driver. Read only.

- MCP tool: `gremlin_hidhide_state`
- Example: `gremlin-ctl call hidhide.state`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `devices` | bool | no | true: also list the HID devices and whether each is hidden. |

**Answer (MCP description):** HidHide as the driver and the saved setup hold it (cloak, mode, programs, hidden devices). Read only; no call changes HidHide.

**Spec:**

- **S101** **`hidhide.state {devices?}`** (R) answers HidHide's state **read only** (answer 5a): {installed, in_use, version, cloak: {driver, saved}, mode: {driver, saved}, controls_hidhide, start_automatically, programs: {driver, saved}, hidden: {driver, saved}, hid_devices?: [{name, instance_id, hidden}], last_error, settings_error (added to the code), test_mode_fake}; a value the driver could not give is `null`, never "off". It reads the driver once in one open (HidHide allows one opener at a time) and reports `in_use` instead of failing when HidHide's own window or the 5-second trace watch holds it; it reads the saved setup through getters that write nothing; `devices: true` adds `hid_devices`, the per-device "hidden" check (one heavier HID walk). **There is no call that changes HidHide** (answer 5a): not the cloak, the mode, the program list or the hidden devices; a wrong change hides the user's sticks from the game or from Gremlin and the driver is outside History. In test mode the driver is the in-memory fake, so the answer follows `test.set_driver`. [user 2026-12-19, answer 5a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::hidhide_state_reads_the_driver_and_the_saved_setup_only`, test_control_api_2.py::test_hidhide_state_reads_and_changes_nothing] `hid_devices` is the code's name for the per-device list (the spec had `sticks`); `settings_error` (why the saved setup could not be read, `null` when it could) is added to the code. A hidhide read now holds the program's own HidHide lock while it reads. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### history.diff

What differs between the profile as two History entries {a, b} left it, in the same shape as profile.diff. Only reads.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call history.diff '{"a": 1, "b": 1}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `a` | int, 1.. | yes | A History entry's number: its place in history.list, 1 for the newest. |
| `b` | int, 1.. | yes | A History entry's number: its place in history.list, 1 for the newest. |

**Spec:**

- **S150** **`profile.diff {a, b}`** (R) answers what differs between two profile files (or the open profile and a file): bindings, boxes, connections, modes and settings, field by field; a box's place and every id are never a difference, and a file in the old layout is converted in memory first (08 S146). **`history.diff {a, b}`** (R) does the same for two points in History, read through History's owner (08). Both only read. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:core::profile_diff::tests::*, rs:app::shell::diff_calls::tests::*, test_future_calls.py] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E, L; question 77)] (not built yet: BINDING-FLOW stage 1) (was: it answered what differs in bindings, actions, modes and settings, field by field)

### history.list

History's entries, newest first {area?, limit?, offset?, since?}.

- MCP tool: `gremlin_history_list`
- Example: `gremlin-ctl call history.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `area` | str, one of `profile`, `modules`, `device-mapping-editor`, `settings`, `history` | no | Only this area. |
| `limit` | int, 1..500 | no | How many entries (50 if not given). |
| `offset` | int, 0.. | no | Entries to skip. |
| `since` | float | no | Only entries at or after this Unix time. |

**Answer (MCP description):** Tools > History entries: id, time, area, title, who made it and whether each can be restored.

**Spec:**

- **S74** **Health, History, Search** (R unless said). `health.list {check?, limit?}` answers the Health findings of the open profile, each with its binding, check, label, detail and fix (`check` also takes `loop`: **Loop without a Wait box**, whose `fix` is "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."); while Search is still reading the answer is `not_ready`, never an empty list. `history.list {area?, limit?, offset?, since?}` answers the entries newest first {id, at, area, title, by, can_restore_before, can_restore_after, danger}. `history.restore {id, which, outside_ok?, discard?}` (W, C) restores through History's own path (it writes its own entry and is its own Undo); it asks as the window does: a question answer comes back as `refused` carrying the sentence, and the client calls again with `outside_ok: true`; a restore that would replace unsaved work needs `discard: true`; and an entry that touches the switch **Allow control from other programs** (or any other setting `option.set` refuses, S19) is refused `refused` (answer 9a), so the API can never turn control on or off. `search.query {query, case?, word?, regex?, source?, limit?}` answers the rows Search's own query gives, with its status {ready or reading, done, total}; a bad pattern is `bad_args` with the parser's text. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: planned, `rs:app::shell::info_calls::tests::*`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 39)] (not built yet: BINDING-FLOW stage 1) (was: no `loop` check) [changed 2026-12-24, user: "approved as recommended" (loop fix text a)] (was: the loop's `fix` was "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.")

### history.restore

Puts back one History entry's version {id, which?, outside_ok?, discard?}; settings entries that include the control switch are refused.

- MCP tool: `gremlin_history_restore`
- Example: `gremlin-ctl call history.restore '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `discard` | bool | no | Allow replacing an input of the open profile that has unsaved changes. |
| `id` | str | yes | The entry's id, from history.list. |
| `outside_ok` | bool | no | Allow writing a profile copy outside the profile folders. |
| `which` | str, one of `before`, `after` | no | before (default) or after. |

**Answer (MCP description):** Restore a History entry. Refused for entries that touch the control switch, and when it would write outside your profiles folder unless outside_ok is true.

**Spec:**

- **S74** **Health, History, Search** (R unless said). `health.list {check?, limit?}` answers the Health findings of the open profile, each with its binding, check, label, detail and fix (`check` also takes `loop`: **Loop without a Wait box**, whose `fix` is "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."); while Search is still reading the answer is `not_ready`, never an empty list. `history.list {area?, limit?, offset?, since?}` answers the entries newest first {id, at, area, title, by, can_restore_before, can_restore_after, danger}. `history.restore {id, which, outside_ok?, discard?}` (W, C) restores through History's own path (it writes its own entry and is its own Undo); it asks as the window does: a question answer comes back as `refused` carrying the sentence, and the client calls again with `outside_ok: true`; a restore that would replace unsaved work needs `discard: true`; and an entry that touches the switch **Allow control from other programs** (or any other setting `option.set` refuses, S19) is refused `refused` (answer 9a), so the API can never turn control on or off. `search.query {query, case?, word?, regex?, source?, limit?}` answers the rows Search's own query gives, with its status {ready or reading, done, total}; a bad pattern is `bad_args` with the parser's text. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: planned, `rs:app::shell::info_calls::tests::*`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 39)] (not built yet: BINDING-FLOW stage 1) (was: no `loop` check) [changed 2026-12-24, user: "approved as recommended" (loop fix text a)] (was: the loop's `fix` was "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.")

### input.simulate

Only while the profile is running: a made-up input from a plugged-in device, run through the bindings as if the device sent it (never reaches the device). A press stays until its release is simulated.

- MCP tool: `gremlin_input_simulate`
- Example: `gremlin-ctl call input.simulate '{"device": "...", "id": 1, "kind": "axis", "value": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | yes | The device's id or shown name. |
| `id` | int, 1..255 | yes | The input's number. |
| `kind` | str, one of `axis`, `button`, `hat` | yes | axis, button or hat. |
| `value` | any | yes | axis: -1 to 1; button: true or false; hat: [x, y] (-1, 0, 1). |

**Answer (MCP description):** Feed one input value into the bindings while a profile runs, as if the device sent it (never touches the real device). Refused when the profile isn't running. The bindings' outputs are real.

**Spec:**

- **S78** **`input.simulate {device, kind, id, value}`** (W) gives the bindings one fake input as the program's input layer would hear it, above the driver and with no hardware touched (answer 3a): allowed in normal mode while a Run is going (without a Run it is `not_ready`), so an agent can try a profile with no stick; it may name any input the profile can bind (a stick, the keyboard, a Logical Device or an OSC input), uses `test.send_input`'s value forms (S33), and the profile's actions run as for real, so the outputs it causes are real outputs of the profile (the user decides what profile runs). It logs a Warning line "... by API" and never reaches the PC's keyboard, mouse or a physical device by itself. [user 2026-12-19, answer 3a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::a_simulated_input_runs_the_bindings_without_the_driver`, `rs:app::shell::live_calls::tests::the_live_calls_answer_through_the_api`]
- **S90** **`perf.latency {device, id, count?, confirm?}`** (W, C) measures the press-to-output delay of the layer above the driver (answer 9a, second meaning, a new name so nobody reads it as Response Times): for `count` rounds (default 5, at most 20) it takes the real clock (never the API's test clock, which would read 0), presses and releases the button `id` of `device` through the `input.simulate` path (S78; a button only, so `kind` and `value` are not arguments), waits up to 0.5 s per round until the outputs ring (S77) holds a new entry and answers {rounds, answered, missed, min_ms, median_ms, max_ms, samples_ms, enabled_now, method, note}; a round with no output counts in `missed`. The call stops at its time limit and always releases what it pressed. It needs the profile to be running (`not_ready` when it is not), turns the outputs ring on and says so, and measures the program only (no hardware and no Windows driver time; the answer says so). Because the profile's real outputs happen, outside test mode it needs `confirm: true` and the answer says how many events it sent. [user 2026-12-19, answer 9a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::perf_latency_needs_a_run`] The names and limits are the code's (default 5 rounds, at most 20; `answered`, `missed`, `samples_ms`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### inputs.read

A device's current input values as the program reads them (axes, buttons down, hats off centre, switched buttons); an input its module does not claim reads neutral.

- MCP tool: `gremlin_inputs_read`
- Example: `gremlin-ctl call inputs.read '{"device": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | yes | The device's id or shown name. |

**Answer (MCP description):** A device's input values now: axes, pressed buttons, hats.

**Spec:**

- **S77** **Live values.** `vjoy.read {vjoy?}` (R) answers what the output layer holds for each vJoy device this program owns (axes, buttons, hats; a device it does not own says `owned: false` and no values: the driver is never asked about another program's device). `inputs.read {device}` (R) answers a device's current axes, buttons and hats as the input layer holds them (the values the Input Viewer shows; a control nobody moved reads its rest value and `seen: false`). `outputs.recent {after?, limit?, kinds?, clear?}` (R) answers the last outputs sent (vJoy changes, keys, mouse, Xbox) from a short ring (500 entries) that is **off until first asked** (answer 4a): the first call turns it on and answers {enabled_now: true, entries: []} so empty is never mistaken for nothing sent; it answers {entries: [{seq, t_ms, kind, id, value, source}], next, dropped}; typed keys appear, so it is local only. `outputs.held {}` (R) answers the keys, mouse buttons and vJoy buttons the Run holds down. `outputs.release_all {}` (W, C) lets all of them go through the Run's own release path on the input thread: it needs `confirm: true` outside test mode (answer 9a) because it can drop a key the user relies on, never forces, and answers {released: {keys, mouse}}; with no Run it answers zero. [user 2026-12-19, answers 4a, 9a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::vjoy_read_shows_what_the_run_holds_and_nothing_after_stop`, `rs:app::test_mode::live::tests::inputs_read_gives_the_devices_current_values`, `rs:app::test_mode::live::tests::recent_outputs_are_off_until_asked_then_kept_in_order`, `rs:app::outputs::tests::the_recent_outputs_ring_is_off_until_asked_and_bounded`, `rs:app::test_mode::live::tests::held_lists_the_vjoy_buttons_the_run_holds_down`]
- **S108** **`logical.read {control?, kind?}`** (R) answers the Logical Device's controls and their values: {running, controls: [{uid, kind, id, label, name, group, value}]}, a value in the forms `inputs.read` uses (S77: an axis from -1 to 1, a button true or false, a hat [x, y]); an unknown control is `not_found`. With no Run the values are the rest values (a Run's stop resets them) and `running: false` says so. It reads the Logical Device rows under their own lock on the API's thread and writes nothing (no `logical.set`). [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::logical_read_shows_the_controls_and_their_values`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]

### library.apply

Makes a Library configuration active {key, confirm, edits?, choices?}; needs confirm: true. Library Undo puts it back.

- MCP tool: `gremlin_library_apply`
- Example: `gremlin-ctl call library.apply '{"confirm": true, "key": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `choices` | object | no | The window's choices. |
| `confirm` | bool | yes | Must be true. |
| `edits` | str, one of `new`, `replace`, `drop` | no | What to do with the stick's edits: new, replace or drop. |
| `key` | str | yes | The configuration's key. |

**Answer (MCP description):** Make a Library configuration active. Refused unless confirm is true; when the stick has edits, edits must say what to do with them.

**Spec:**

- **S75** **Device Library.** `library.list {search?}` (R) answers the devices with their configurations (key, name, state, setups, the active one), the folder and its size. `library.get {key, part?, choices?}` (R) answers `contents` (what a configuration holds), `edited` (the stick's edits since the active configuration) or `plan` (what Make Active would do). `library.apply {key, choices?, edits?}` (W, C) makes a configuration active through the Library's own Make Active (10): it needs `confirm: true` (answer 9a) because it rewrites profile files, needs `edits` (`new`, `replace` or `drop`) when `library.get part: "edited"` says there are edits, is refused while a Run is going, and is undone by `undo {scope: "library"}` (S70). [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::library_apply_needs_confirm_and_a_choice_about_edits`]
- **S107** **`library.save`, `library.copy`, `library.swap`** (W; copy and swap C) go through the Device Library's own owners (10 S1-S56, S71) next to `library.apply` (S75). `library.save {device, name?, description?, profile?, keep?}` adds a configuration for a device (`profile`: the open profile by default, `none` for no bindings, or a path that exists) and answers {key, device, title, active, warnings, name_cut} (a name over 40 characters is cut and says so; the new configuration becomes the active one as the window's Save does); with `key` and `keep` it keeps an autosaved configuration. It adds data and removes nothing, and the Library has no Undo for it (a configuration is deleted in the window; **no `library.delete`** in this batch). `library.copy {source, target, parts?, profiles?, modes?, choices?, confirm?}` and `library.swap {first, second, parts?, profiles?, confirm?}` **answer the plan without `confirm: true`** (answer 1a: {applied: false, plan}) and run only with it; both are **refused while the profile is running** (10 S71, "The profile is running.", `not_ready`, nothing written or autosaved), and an applied copy or swap says it is undone with the Library's own Undo (`undo {scope: "library"}`). They run on the main thread with the long limit; a `timeout` on them means the work may have run (`undo.list` shows it). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: test_control_api_2.py::test_library_copy_without_confirm_is_a_preview_or_a_refusal]

### library.copy

Copies parts of one configuration onto a device {source, target, parts?, profiles?, modes?, choices?, confirm?}. A preview unless confirm: true; refused while a profile runs; the Library's Undo (scope library) puts it back.

- MCP tool: `gremlin_library_copy`
- Example: `gremlin-ctl call library.copy '{"source": "...", "target": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `choices` | object | no | The window's choices. |
| `confirm` | bool | no | true: do it. Without it only the plan is answered. |
| `modes` | list | no | Modes to copy bindings of. |
| `parts` | list | no | setup, device_map, appearance, calibration, bindings (all if not given). |
| `preview` | bool | no | true: only the plan, even with confirm. |
| `profiles` | list | no | Saved profiles whose bindings change too (paths). |
| `source` | str | yes | The source configuration's key. |
| `target` | str | yes | The target device's key. |

**Answer (MCP description):** Copy a configuration onto another device. Without confirm it only answers the plan. With confirm it overwrites the target's parts; Library Undo (gremlin_undo scope library) puts it back. Refused while running.

**Spec:**

- **S107** **`library.save`, `library.copy`, `library.swap`** (W; copy and swap C) go through the Device Library's own owners (10 S1-S56, S71) next to `library.apply` (S75). `library.save {device, name?, description?, profile?, keep?}` adds a configuration for a device (`profile`: the open profile by default, `none` for no bindings, or a path that exists) and answers {key, device, title, active, warnings, name_cut} (a name over 40 characters is cut and says so; the new configuration becomes the active one as the window's Save does); with `key` and `keep` it keeps an autosaved configuration. It adds data and removes nothing, and the Library has no Undo for it (a configuration is deleted in the window; **no `library.delete`** in this batch). `library.copy {source, target, parts?, profiles?, modes?, choices?, confirm?}` and `library.swap {first, second, parts?, profiles?, confirm?}` **answer the plan without `confirm: true`** (answer 1a: {applied: false, plan}) and run only with it; both are **refused while the profile is running** (10 S71, "The profile is running.", `not_ready`, nothing written or autosaved), and an applied copy or swap says it is undone with the Library's own Undo (`undo {scope: "library"}`). They run on the main thread with the long limit; a `timeout` on them means the work may have run (`undo.list` shows it). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: test_control_api_2.py::test_library_copy_without_confirm_is_a_preview_or_a_refusal]

### library.get

One Library configuration or device {key, part?, choices?}: contents, edited, inputs or the plan of Make Active.

- MCP tool: `gremlin_library_get`
- Example: `gremlin-ctl call library.get '{"key": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `choices` | object | no | For plan: the window's choices. |
| `key` | str | yes | A configuration or device key, from library.list. |
| `part` | str, one of `contents`, `edited`, `inputs`, `plan` | no | contents (default), edited, inputs or plan. |

**Answer (MCP description):** What a configuration holds, the edits since it was saved, or what Make Active would do.

**Spec:**

- **S75** **Device Library.** `library.list {search?}` (R) answers the devices with their configurations (key, name, state, setups, the active one), the folder and its size. `library.get {key, part?, choices?}` (R) answers `contents` (what a configuration holds), `edited` (the stick's edits since the active configuration) or `plan` (what Make Active would do). `library.apply {key, choices?, edits?}` (W, C) makes a configuration active through the Library's own Make Active (10): it needs `confirm: true` (answer 9a) because it rewrites profile files, needs `edits` (`new`, `replace` or `drop`) when `library.get part: "edited"` says there are edits, is refused while a Run is going, and is undone by `undo {scope: "library"}` (S70). [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::library_apply_needs_confirm_and_a_choice_about_edits`]

### library.list

The Device Library's devices and configurations {search?}.

- MCP tool: `gremlin_library_list`
- Example: `gremlin-ctl call library.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `search` | str | no | Only devices that match this text. |

**Answer (MCP description):** The Library: devices and their saved configurations.

**Spec:**

- **S75** **Device Library.** `library.list {search?}` (R) answers the devices with their configurations (key, name, state, setups, the active one), the folder and its size. `library.get {key, part?, choices?}` (R) answers `contents` (what a configuration holds), `edited` (the stick's edits since the active configuration) or `plan` (what Make Active would do). `library.apply {key, choices?, edits?}` (W, C) makes a configuration active through the Library's own Make Active (10): it needs `confirm: true` (answer 9a) because it rewrites profile files, needs `edits` (`new`, `replace` or `drop`) when `library.get part: "edited"` says there are edits, is refused while a Run is going, and is undone by `undo {scope: "library"}` (S70). [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::library_apply_needs_confirm_and_a_choice_about_edits`]

### library.save

Saves a stick's configuration to the Library {device, name?, description?, profile?} or keeps an autosaved one {keep: true, key, name?, description?}. Adds data only; it has no Undo (delete it in the Library window).

- MCP tool: `gremlin_library_save`
- Example: `gremlin-ctl call library.save`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `description` | str | no | A note. |
| `device` | str | no | The device's key, from library.list. |
| `keep` | bool | no | Keep the autosaved configuration `key` as your own. |
| `key` | str | no | With keep: the autosaved configuration's key. |
| `name` | str | no | The configuration's name (cut at 40 characters). |
| `profile` | str | no | open (default): keep the open profile's bindings; none: no bindings; or a saved profile's path. |

**Answer (MCP description):** Save a device's configuration into the Library (adds data, removes nothing; Library Undo does not cover it). Answers the new key.

**Spec:**

- **S107** **`library.save`, `library.copy`, `library.swap`** (W; copy and swap C) go through the Device Library's own owners (10 S1-S56, S71) next to `library.apply` (S75). `library.save {device, name?, description?, profile?, keep?}` adds a configuration for a device (`profile`: the open profile by default, `none` for no bindings, or a path that exists) and answers {key, device, title, active, warnings, name_cut} (a name over 40 characters is cut and says so; the new configuration becomes the active one as the window's Save does); with `key` and `keep` it keeps an autosaved configuration. It adds data and removes nothing, and the Library has no Undo for it (a configuration is deleted in the window; **no `library.delete`** in this batch). `library.copy {source, target, parts?, profiles?, modes?, choices?, confirm?}` and `library.swap {first, second, parts?, profiles?, confirm?}` **answer the plan without `confirm: true`** (answer 1a: {applied: false, plan}) and run only with it; both are **refused while the profile is running** (10 S71, "The profile is running.", `not_ready`, nothing written or autosaved), and an applied copy or swap says it is undone with the Library's own Undo (`undo {scope: "library"}`). They run on the main thread with the long limit; a `timeout` on them means the work may have run (`undo.list` shows it). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: test_control_api_2.py::test_library_copy_without_confirm_is_a_preview_or_a_refusal]

### library.swap

Swaps parts between two devices {first, second, parts?, profiles?, confirm?}. A preview unless confirm: true; refused while a profile runs; the Library's Undo (scope library) puts it back.

- MCP tool: `gremlin_library_swap`
- Example: `gremlin-ctl call library.swap '{"first": "...", "second": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: do it. Without it only the plan is answered. |
| `first` | str | yes | A device's key. |
| `parts` | list | no | setup, device_map, appearance, calibration, bindings (all if not given). |
| `preview` | bool | no | true: only the plan, even with confirm. |
| `profiles` | list | no | Saved profiles whose bindings change too (paths). |
| `second` | str | yes | The other device's key. |

**Answer (MCP description):** Swap two devices' configurations. Without confirm it only answers the plan. With confirm it swaps; Library Undo puts it back. Refused while running.

**Spec:**

- **S107** **`library.save`, `library.copy`, `library.swap`** (W; copy and swap C) go through the Device Library's own owners (10 S1-S56, S71) next to `library.apply` (S75). `library.save {device, name?, description?, profile?, keep?}` adds a configuration for a device (`profile`: the open profile by default, `none` for no bindings, or a path that exists) and answers {key, device, title, active, warnings, name_cut} (a name over 40 characters is cut and says so; the new configuration becomes the active one as the window's Save does); with `key` and `keep` it keeps an autosaved configuration. It adds data and removes nothing, and the Library has no Undo for it (a configuration is deleted in the window; **no `library.delete`** in this batch). `library.copy {source, target, parts?, profiles?, modes?, choices?, confirm?}` and `library.swap {first, second, parts?, profiles?, confirm?}` **answer the plan without `confirm: true`** (answer 1a: {applied: false, plan}) and run only with it; both are **refused while the profile is running** (10 S71, "The profile is running.", `not_ready`, nothing written or autosaved), and an applied copy or swap says it is undone with the Library's own Undo (`undo {scope: "library"}`). They run on the main thread with the long limit; a `timeout` on them means the work may have run (`undo.list` shows it). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: test_control_api_2.py::test_library_copy_without_confirm_is_a_preview_or_a_refusal]

### log

The last lines of a log {which, lines}; which: "errors" gives the system log's error lines, Qt's last messages (QML warnings and errors) with the qt.log marker after them (next), and the Health count (health).

- MCP tool: `gremlin_log`
- Example: `gremlin-ctl call log`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `lines` | int, 1..2000 | no | How many lines (50 if not given). |
| `which` | str, one of `system`, `trace`, `errors` | no | The system or trace log, or errors. |

**Answer (MCP description):** The last lines of the system log or the trace log, with the log file's full path. Every API call writes one "API: ..." line to the system log. At most 500 lines per call, to keep the answer small.

**Spec:**

- **S59** **Waits never block other calls** (answer 1a; changes S9's "one call at a time"). `wait.until`, `wait.idle`, `window.wait` and a call's `wait: true` flag (S64) wait on the API's own thread in real time, never the program's fake clock, in short steps (about 50 ms): each step is one short read (on the main thread where the answer lives in a Qt window or the profile) or one read of an event ring; between steps the call lets go of the API, so another caller's `state`, `log`, `program.exit` and the rest run at once, from the same client or another. A wait is bounded: its `timeout_s` (default 10, at most 30) is also its call limit, one limit covering everything (S9, S28); when it runs out the answer is the `timeout` error naming what it last saw, never a hang and never a late action. A wait takes no action: it only reads. Everything else stays one at a time. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:core::control::tests::a_waiting_call_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`] `window.wait` is declared a waiting call like the others (it lets other calls run), its limit is 30 s at most, and each look is clipped to the time that is left, so the call never runs past its limit. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S65** **`log.mark {text?}`** (W, harmless) writes one marker line to the system log ("API: mark <n> <text>") and answers {mark, n, file}: `mark` is the system log's size in bytes just before the line (give it to `log.since` as `after`), `n` the marker's count and `file` the log file's path. **`log.since {after, which?}`** (R) answers the lines of the system or trace log after a marker {lines, next, rotated}; `rotated: true` says the file was replaced and the answer starts from its beginning. Errors are not a separate call (answer 5a, one owner): the existing `log` call gains `which: "errors"`, which answers the Qt log's warning and error lines (`qt.log`'s ring, S54), the system log's Error lines and the Health count (S3) as `health` (null before Health is up), with `next`, the `qt.log` marker (S54), so the Qt part can be followed on. `window.errors` (S81) is the Qt part of the same ring, filtered to QML. [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::log_marks_since_and_the_errors_view`, `rs:app::shell::ctl_calls::log_calls::tests::the_errors_view_keeps_error_lines_and_qt_messages`] `log.since` notices a rotation by the log file itself (its identity), not by its size, and then answers the tail of the rotated file before the new one; `log.mark`'s answer takes the code's shape and the errors view gets the Health count and the marker. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Rotation is noticed by the Windows file id (`gremlin_os_win::file_identity`), kept by `Markers` in `log_calls.rs`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `log.since` gains the search mode (S155).
- **S92** **`program.ping {timeout_s?}`** (R, waits) tells a busy program from a dead API: {ok, api_ms, main: {answered, ms | waited_ms}, input: {running, answered, ms, silent_ms} | {running: false, answered: false}, window_silent_ms, watchdog: {running}, recent_stalls}. It posts one empty job to the main thread and one to the input thread and times each in real time; when the main thread does not answer within the limit (default 2 s, at most 10) the call does **not** fail: it answers `main.answered: false` and how long it waited, which is the useful answer when the window thread is frozen. `recent_stalls` is the text of the last up to 20 "Main window" and "Input thread" lines of the Window events (written only when the Log When Not Responding option is on); the full stacks stay in the system log, under its "Not responding for N s. Where every thread is:" line (`log {which: "system", lines: 2000}` reads the latest; changed 2026-12-20, user: "change S92's example": the old example `log.since {contains: "Not responding"}` is refused without `after` and finds only the heading line), and are not promised; `stacks` in the answer says this. It is declared a waiting call (S59) so it never blocks other callers, and it is read only, so `wait.until` can poll it. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::program_ping_answers_for_a_frozen_main_thread`] The call keeps to its own `timeout_s` limit (default 2 s, at most 10), and answers while the window thread is frozen because the API no longer holds its lock while it waits for that thread. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### log.mark

Writes a marker line in the system log {text?}; mark is the marker log.since takes.

- MCP tool: `gremlin_log_mark`
- Example: `gremlin-ctl call log.mark`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `text` | str | no | Words for the marker line. |

**Answer (MCP description):** Write a marker line into the system log and answer its marker, so gremlin_log_since can read what came after it.

**Spec:**

- **S65** **`log.mark {text?}`** (W, harmless) writes one marker line to the system log ("API: mark <n> <text>") and answers {mark, n, file}: `mark` is the system log's size in bytes just before the line (give it to `log.since` as `after`), `n` the marker's count and `file` the log file's path. **`log.since {after, which?}`** (R) answers the lines of the system or trace log after a marker {lines, next, rotated}; `rotated: true` says the file was replaced and the answer starts from its beginning. Errors are not a separate call (answer 5a, one owner): the existing `log` call gains `which: "errors"`, which answers the Qt log's warning and error lines (`qt.log`'s ring, S54), the system log's Error lines and the Health count (S3) as `health` (null before Health is up), with `next`, the `qt.log` marker (S54), so the Qt part can be followed on. `window.errors` (S81) is the Qt part of the same ring, filtered to QML. [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::log_marks_since_and_the_errors_view`, `rs:app::shell::ctl_calls::log_calls::tests::the_errors_view_keeps_error_lines_and_qt_messages`] `log.since` notices a rotation by the log file itself (its identity), not by its size, and then answers the tail of the rotated file before the new one; `log.mark`'s answer takes the code's shape and the errors view gets the Health count and the marker. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Rotation is noticed by the Windows file id (`gremlin_os_win::file_identity`), kept by `Markers` in `log_calls.rs`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `log.since` gains the search mode (S155).

### log.since

The log lines after a marker {after, which?, contains?, lines?}: lines, next, rotated, more; or, without after, a search {which?, pattern?, contains?, since?, context?, lines?} newest first: lines (file, line, text, before?, after?), capped, searched; line is null when the file's start was not read.

- MCP tool: `gremlin_log_since`
- Example: `gremlin-ctl call log.since`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | A marker: log.mark's mark or an earlier answer's next. Not given: search. |
| `contains` | str | no | Only the lines holding this text. |
| `context` | int, 0..10 | no | Search: the lines kept before and after each find. |
| `lines` | int, 1..2000 | no | The most lines (2000 if not given; a search gives at most 500). |
| `pattern` | str | no | Search: only the lines this regular expression finds. |
| `since` | str | no | Search: only lines from this time on, like 2026-12-22 09:30 (local time). |
| `which` | str, one of `all`, `system`, `trace` | no | The system or trace log; all (search only: every log and its older copies). |

**Answer (MCP description):** The whole log lines written after a marker (from gremlin_log_mark or an earlier gremlin_log_since). Answers lines, next, rotated and more. Without after, pattern, since and context search the logs: newest first, at most 500 lines; a bad pattern is bad_args.

**Spec:**

- **S65** **`log.mark {text?}`** (W, harmless) writes one marker line to the system log ("API: mark <n> <text>") and answers {mark, n, file}: `mark` is the system log's size in bytes just before the line (give it to `log.since` as `after`), `n` the marker's count and `file` the log file's path. **`log.since {after, which?}`** (R) answers the lines of the system or trace log after a marker {lines, next, rotated}; `rotated: true` says the file was replaced and the answer starts from its beginning. Errors are not a separate call (answer 5a, one owner): the existing `log` call gains `which: "errors"`, which answers the Qt log's warning and error lines (`qt.log`'s ring, S54), the system log's Error lines and the Health count (S3) as `health` (null before Health is up), with `next`, the `qt.log` marker (S54), so the Qt part can be followed on. `window.errors` (S81) is the Qt part of the same ring, filtered to QML. [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::log_marks_since_and_the_errors_view`, `rs:app::shell::ctl_calls::log_calls::tests::the_errors_view_keeps_error_lines_and_qt_messages`] `log.since` notices a rotation by the log file itself (its identity), not by its size, and then answers the tail of the rotated file before the new one; `log.mark`'s answer takes the code's shape and the errors view gets the Health count and the marker. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Rotation is noticed by the Windows file id (`gremlin_os_win::file_identity`), kept by `Markers` in `log_calls.rs`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `log.since` gains the search mode (S155).
- **S92** **`program.ping {timeout_s?}`** (R, waits) tells a busy program from a dead API: {ok, api_ms, main: {answered, ms | waited_ms}, input: {running, answered, ms, silent_ms} | {running: false, answered: false}, window_silent_ms, watchdog: {running}, recent_stalls}. It posts one empty job to the main thread and one to the input thread and times each in real time; when the main thread does not answer within the limit (default 2 s, at most 10) the call does **not** fail: it answers `main.answered: false` and how long it waited, which is the useful answer when the window thread is frozen. `recent_stalls` is the text of the last up to 20 "Main window" and "Input thread" lines of the Window events (written only when the Log When Not Responding option is on); the full stacks stay in the system log, under its "Not responding for N s. Where every thread is:" line (`log {which: "system", lines: 2000}` reads the latest; changed 2026-12-20, user: "change S92's example": the old example `log.since {contains: "Not responding"}` is refused without `after` and finds only the heading line), and are not promised; `stacks` in the answer says this. It is declared a waiting call (S59) so it never blocks other callers, and it is read only, so `wait.until` can poll it. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::program_ping_answers_for_a_frozen_main_thread`] The call keeps to its own `timeout_s` limit (default 2 s, at most 10), and answers while the window thread is frozen because the API no longer holds its lock while it waits for that thread. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S155** **Log search.** `log.since` (S10, S65) becomes the one log search; there is no new call. With `after` (today's marker mode) nothing changes: lines oldest first from the marker, with `next`, today's caps (2,000 lines, 4 MB read). Without `after`, it searches: `which: "all"` (the system, user, event, Live Log, trace and crash logs and their older copies) [changed 2026-12-23, D-TOUR-2026-12-23 (T28)], `pattern` (a regular expression; `contains` stays plain text), `since` (a time) and `context` (lines around each find); answers come newest first, with no `next`, capped at [500] lines and [4 MB] read per file (setting 29). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::ctl_calls::log_calls::search::tests::*, test_future_calls.py]

### logical.read

The Logical Device's controls with their values now (axis a number, button true or false, hat [x, y]); read only.

- MCP tool: `gremlin_logical_read`
- Example: `gremlin-ctl call logical.read`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `control` | str | no | One control's uid or label; none: every control. |

**Answer (MCP description):** The Logical Device's control values now (axis -1 to 1, button true or false, hat [x, y]); with the profile not running the rest values, and running says so.

**Spec:**

- **S108** **`logical.read {control?, kind?}`** (R) answers the Logical Device's controls and their values: {running, controls: [{uid, kind, id, label, name, group, value}]}, a value in the forms `inputs.read` uses (S77: an axis from -1 to 1, a button true or false, a hat [x, y]); an unknown control is `not_found`. With no Run the values are the rest values (a Run's stop resets them) and `running: false` says so. It reads the Logical Device rows under their own lock on the API's thread and writes nothing (no `logical.set`). [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::logical_read_shows_the_controls_and_their_values`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]

### menu.read

The open menus and their entries, or one QML Menu by its objectName {window?, menu?}.

- MCP tool: `gremlin_menu_read`
- Example: `gremlin-ctl call menu.read`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `menu` | str | no | a Menu's objectName: read it even when it is closed |
| `window` | str | no | only this window (its shown title) |

**Answer (MCP description):** The open menus and their entries, or one QML Menu by its objectName.

### modes.add

Adds a mode {name, parent?}; Undo with scope modes takes it back (two steps with a parent).

- MCP tool: `gremlin_modes_add`
- Example: `gremlin-ctl call modes.add '{"name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `name` | str | yes | The new mode's name. |
| `parent` | str | no | The mode it goes under (default: the top). |

**Answer (MCP description):** Add a mode (Manage Modes' Undo: gremlin_undo scope modes). A taken name is bad_args.

**Spec:**

- **S112** **`modes.add {name, parent?}`, `modes.rename {mode, name}` and `modes.remove {mode, confirm?}`** (W-U; remove C) edit the mode tree through Manage Modes' own owner, one Manage Modes Undo step each (`undo {scope: "modes"}` and `undo.list` already cover it, S70). The calls check what the page does silently: a blank or taken name is `bad_args` ("A mode named X is there already"), a missing mode `not_found`, the last mode `refused` ("A profile needs at least one mode"). **`modes.remove` needs `confirm: true` when the mode has bindings or is the Startup Mode** (answer 4a; the window asks with the count), even though its Undo restores them; the answer gives `bindings_lost`, `children_moved` and the way to undo. A rename moves every Change Mode action, script, the Startup Mode and the running mode with it; a removal closes panes that showed the mode. Refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)). The API's Undo journal follows a rename (its steps name modes) and drops the steps that touched a removed mode, so a later `undo` does not fail on a mode that is gone. [user 2026-12-19, answer 4a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::modes_add_rename_remove_and_their_undo`, `rs:app::shell::data_calls::parts_tests::modes_pre_checks`, `rs:app::shell::data_calls::parts_tests::modes_remove_with_bindings_needs_confirm`, `rs:app::shell::data_calls::parts_tests::the_journal_follows_a_renamed_or_deleted_mode`, test_control_api_2.py::test_modes_add_rename_remove_and_undo, test_modes_remove_with_bindings_needs_confirm]

### modes.list

The open profile's modes, the one shown, the running profile's and the Startup Mode.

- MCP tool: `gremlin_modes_list`
- Example: `gremlin-ctl call modes.list`

No arguments.

**Answer (MCP description):** The profile's modes with their parents and binding counts, the current mode, the startup mode (startup) and the next undo and redo.

**Spec:**

- **S73** **Modes.** `modes.list {}` (R) answers {modes: [{name, parent, bindings}], current, run_mode, startup, undo, redo}. `modes.switch {mode}` (W, no Undo) does what the toolbar's mode picker does, also while a Run is going (04 S49); it answers {mode, run} after the program reads the new mode back, never the old one; an unknown mode is `not_found`. [user 2026-12-19, "add all of them, next batch", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::modes_list_and_switch`] `modes.list` gains `startup` (the profile's startup mode) in the code, as this line says. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### modes.remove

Removes a mode {mode}; its bindings go with it (Undo with scope modes brings them back); needs confirm: true when it has bindings or is the Startup Mode.

- MCP tool: `gremlin_modes_remove`
- Example: `gremlin-ctl call modes.remove '{"mode": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true to remove a mode that has bindings. |
| `mode` | str | yes | The mode's name. |

**Answer (MCP description):** Remove a mode. A mode with bindings, or the Startup Mode, needs confirm true; the last mode is refused. Undo: gremlin_undo scope modes.

**Spec:**

- **S112** **`modes.add {name, parent?}`, `modes.rename {mode, name}` and `modes.remove {mode, confirm?}`** (W-U; remove C) edit the mode tree through Manage Modes' own owner, one Manage Modes Undo step each (`undo {scope: "modes"}` and `undo.list` already cover it, S70). The calls check what the page does silently: a blank or taken name is `bad_args` ("A mode named X is there already"), a missing mode `not_found`, the last mode `refused` ("A profile needs at least one mode"). **`modes.remove` needs `confirm: true` when the mode has bindings or is the Startup Mode** (answer 4a; the window asks with the count), even though its Undo restores them; the answer gives `bindings_lost`, `children_moved` and the way to undo. A rename moves every Change Mode action, script, the Startup Mode and the running mode with it; a removal closes panes that showed the mode. Refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)). The API's Undo journal follows a rename (its steps name modes) and drops the steps that touched a removed mode, so a later `undo` does not fail on a mode that is gone. [user 2026-12-19, answer 4a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::modes_add_rename_remove_and_their_undo`, `rs:app::shell::data_calls::parts_tests::modes_pre_checks`, `rs:app::shell::data_calls::parts_tests::modes_remove_with_bindings_needs_confirm`, `rs:app::shell::data_calls::parts_tests::the_journal_follows_a_renamed_or_deleted_mode`, test_control_api_2.py::test_modes_add_rename_remove_and_undo, test_modes_remove_with_bindings_needs_confirm]

### modes.rename

Renames a mode {mode, name}; Change Mode actions, scripts, the Startup Mode and the running profile's mode follow.

- MCP tool: `gremlin_modes_rename`
- Example: `gremlin-ctl call modes.rename '{"mode": "...", "name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `mode` | str | yes | The mode's name now. |
| `name` | str | yes | Its new name. |

**Answer (MCP description):** Rename a mode; Change Mode actions, the Startup Mode and the running mode follow. Undo: gremlin_undo scope modes.

**Spec:**

- **S112** **`modes.add {name, parent?}`, `modes.rename {mode, name}` and `modes.remove {mode, confirm?}`** (W-U; remove C) edit the mode tree through Manage Modes' own owner, one Manage Modes Undo step each (`undo {scope: "modes"}` and `undo.list` already cover it, S70). The calls check what the page does silently: a blank or taken name is `bad_args` ("A mode named X is there already"), a missing mode `not_found`, the last mode `refused` ("A profile needs at least one mode"). **`modes.remove` needs `confirm: true` when the mode has bindings or is the Startup Mode** (answer 4a; the window asks with the count), even though its Undo restores them; the answer gives `bindings_lost`, `children_moved` and the way to undo. A rename moves every Change Mode action, script, the Startup Mode and the running mode with it; a removal closes panes that showed the mode. Refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)). The API's Undo journal follows a rename (its steps name modes) and drops the steps that touched a removed mode, so a later `undo` does not fail on a mode that is gone. [user 2026-12-19, answer 4a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::modes_add_rename_remove_and_their_undo`, `rs:app::shell::data_calls::parts_tests::modes_pre_checks`, `rs:app::shell::data_calls::parts_tests::modes_remove_with_bindings_needs_confirm`, `rs:app::shell::data_calls::parts_tests::the_journal_follows_a_renamed_or_deleted_mode`, test_control_api_2.py::test_modes_add_rename_remove_and_undo, test_modes_remove_with_bindings_needs_confirm]

### modes.switch

Shows (and while running, switches the running profile to) a mode {mode}.

- MCP tool: `gremlin_modes_switch`
- Example: `gremlin-ctl call modes.switch '{"mode": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `mode` | str | yes | The mode's name. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Switch the mode, as the toolbar does. Answers once the program reads the new mode back. With wait true the answer also has settled.

**Spec:**

- **S73** **Modes.** `modes.list {}` (R) answers {modes: [{name, parent, bindings}], current, run_mode, startup, undo, redo}. `modes.switch {mode}` (W, no Undo) does what the toolbar's mode picker does, also while a Run is going (04 S49); it answers {mode, run} after the program reads the new mode back, never the old one; an unknown mode is `not_found`. [user 2026-12-19, "add all of them, next batch", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::modes_list_and_switch`] `modes.list` gains `startup` (the profile's startup mode) in the code, as this line says. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S175** **What is greyed while the profile is running.** While the profile is running only the actions that change the profile are `enabled: false`: those of S172, S174 (except `flowEditor.box.edit`), S190's `flowEditor.box.value.edit` and `flowEditor.box.value.set` (in-place edits, 16 S92), `flowEditor.flow.insert` (S177), `<page>.row.insertItem` (S164) and the insert drags of S180 with the reason "The profile is running." (04 S49), and `action.run` of one answers `{ran: false, reason}` and changes nothing; browsing and looking in the panel (S176), `flowEditor.flow.save`, `flowEditor.flow.import` and `flowEditor.flow.export` (S178; Save as Flow, Import and Export work while the profile is running, 16 S175, S177, S185), the drops onto Mine and the Library (S180), the actions of S169 to S171, `flowEditor.undo` of a move (S168), `flowEditor.box.edit`, `flowEditor.box.value.choices`, `.check` and `.cancel` (S190), `convert.*` and the Library window's own files (S179, except an insert into the profile) stay available. Switching modes through `modes.switch` stays allowed (S73). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3; question 19)] (not built yet: BINDING-FLOW stage 1) [test: to be written] [changed 2026-12-24, lead's call (16 S92's in-place editing is greyed while the profile runs, the user's 08:55 answers gave in-place editing and 16 S92 follows from it; this sentence lists the two calls that edit, S190)] (was: the list had no in-place edit)

### module.set

Changes a device's claim and names in its module file, as Module Setup's Save does (one History entry) {device, claims?, mode?, names?}.

- MCP tool: `gremlin_module_set`
- Example: `gremlin-ctl call module.set '{"device": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `claims` | object | no | {axes?, buttons?, hats?, keys?}: lists of numbers; a kind left out stays as it is. |
| `device` | str | yes | The device's name, folder or id (modules.get lists them). |
| `mode` | str, one of `replace`, `add`, `remove` | no | replace (default): these lists are the claim; add; remove. |
| `names` | object | no | {"axis:1": "Roll"}: a name for a claimed input; "" clears it. |

**Answer (MCP description):** Write a device's module file claims and names as Module Setup's Save does (one History entry; takes effect at once, also while running). Refused for a damaged file, the Xbox pad, or while Module Setup has an edit open.

**Spec:**

- **S99** **`modules.get` extended and `module.set {device, claims?, mode?, names?}`.** The batch 1 `modules.get` (S76) stays the one read of module files (no second name `module.get`) and gains `path`, `damaged` with its reason, `plugged`, `has_image`, `offline` and the file's last write time. `module.set` (W) is **one Module Setup Save**: it builds the same save the window builds and writes it through the module store's own update path ("Configure Module"), so there is **one History entry** (Restore reads it), the read-back mismatch check of 03 S48 runs and a mismatch answers `failed` naming the field; `claims` {axes, buttons, hats, keys} are replaced by default (`mode: add` or `remove` changes only the listed ones) and `names` {control: text|""} sets or clears friendly names; there is no separate `module.save` (the write is the save). Refusals with the owners' texts: a damaged file (`refused`), an Xbox pad (pass-through, no claims), a Module Setup window open with an edit in progress (`busy`: the window's draft is not overwritten), a control the device does not have (`bad_args`), an unplugged device only when its folder is known (offline editing, 03 S46). It is allowed while a Run is going (claims take effect at once, 03 S36, S108), runs on the main thread and answers the file path it wrote. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::module_set_changes_a_claim_through_the_store_and_refuses_what_it_must`]

### modules.get

The module files {device?}: claims, names, the file path and last write, calibrated axes; damaged files are listed apart.

- MCP tool: `gremlin_modules_get`
- Example: `gremlin-ctl call modules.get`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | no | A device's name, folder or id. |

**Answer (MCP description):** The input and output modules: what each claims, its names and whether its file is damaged.

**Spec:**

- **S76** **Settings, modules, drivers** (R unless said). `settings.get {key?, prefix?}` answers a setting, a group or the list of sections with each value's type, whether Options shows it and its description (it reads settings `option.get` cannot, S19; the switch is readable but never writable, S2). `settings.flush {}` (W, harmless) saves any setting the program has not written to its file yet and answers {flushed, dirty_before}, so a script can read the file. `modules.get {device?}` answers each module (device, name, folder, kind, damaged, its claimed axes, buttons, hats and keys, names, plugged in). `drivers.status {}` answers vJoy, ViGEmBus and HidHide: {key, name, installed, bundled, state: installed, missing or old}; it never installs or changes a driver (there is no `drivers.install`). [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::settings_get_reads_exposed_and_hidden_settings_and_flush_answers`, `rs:app::shell::info_calls::tests::modules_get_reads_the_module_files`, `rs:app::shell::info_calls::tests::drivers_status_lists_the_three_drivers_read_only`]
- **S99** **`modules.get` extended and `module.set {device, claims?, mode?, names?}`.** The batch 1 `modules.get` (S76) stays the one read of module files (no second name `module.get`) and gains `path`, `damaged` with its reason, `plugged`, `has_image`, `offline` and the file's last write time. `module.set` (W) is **one Module Setup Save**: it builds the same save the window builds and writes it through the module store's own update path ("Configure Module"), so there is **one History entry** (Restore reads it), the read-back mismatch check of 03 S48 runs and a mismatch answers `failed` naming the field; `claims` {axes, buttons, hats, keys} are replaced by default (`mode: add` or `remove` changes only the listed ones) and `names` {control: text|""} sets or clears friendly names; there is no separate `module.save` (the write is the save). Refusals with the owners' texts: a damaged file (`refused`), an Xbox pad (pass-through, no claims), a Module Setup window open with an edit in progress (`busy`: the window's draft is not overwritten), a control the device does not have (`bad_args`), an unplugged device only when its folder is known (offline editing, 03 S46). It is allowed while a Run is going (claims take effect at once, 03 S36, S108), runs on the main thread and answers the file path it wrote. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::module_set_changes_a_claim_through_the_store_and_refuses_what_it_must`]

### option.get

Reads one Options setting {key}.

- MCP tool: `gremlin_option_get`
- Example: `gremlin-ctl call option.get '{"key": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `key` | str | yes | The setting's key "section/group/name" (options.list lists them). |

**Answer (MCP description):** Read one Options setting's current value. An unknown key is an error (not_found).

**Spec:**

- **S19** `option get` / `option set` work only on settings Options shows; settings with their own custom rows, and the switch (S2), are refused. [user confirmed 2026-11-23: 3a]
- **S76** **Settings, modules, drivers** (R unless said). `settings.get {key?, prefix?}` answers a setting, a group or the list of sections with each value's type, whether Options shows it and its description (it reads settings `option.get` cannot, S19; the switch is readable but never writable, S2). `settings.flush {}` (W, harmless) saves any setting the program has not written to its file yet and answers {flushed, dirty_before}, so a script can read the file. `modules.get {device?}` answers each module (device, name, folder, kind, damaged, its claimed axes, buttons, hats and keys, names, plugged in). `drivers.status {}` answers vJoy, ViGEmBus and HidHide: {key, name, installed, bundled, state: installed, missing or old}; it never installs or changes a driver (there is no `drivers.install`). [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::settings_get_reads_exposed_and_hidden_settings_and_flush_answers`, `rs:app::shell::info_calls::tests::modules_get_reads_the_module_files`, `rs:app::shell::info_calls::tests::drivers_status_lists_the_three_drivers_read_only`]
- **S104** **Two back doors closed** (answer 6a; changes S4's "Options read and change" and S17's "any menu command by id"). (1) **`option.set` on HidHide's saved setup** (the cloak, the mode, the program list, the hidden devices and "controls HidHide": the settings the program applies at its start or when it controls HidHide) is refused through the API outside test mode (`refused`: "HidHide's setup is changed in the HidHide window."), because S101 refuses to give the same effect directly; `option.get` and `options.list` still read them. (2) **`command.run` of "Turn displays off now"** (the tray and menu command that powers the real displays off, 12 S40) is refused through the API outside test mode (`refused`), every other menu command unchanged; the check is on the command's declared id in the one place `command.run` looks commands up, so another menu command that turns displays off must declare itself and be added to the same refusal list (design for change: a guard test fails for a displays-off command that is not on the list). In test mode both go to the fakes as before. [user 2026-12-19, answer 6a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_hidhide_saved_setup_and_displays_off_are_refused_outside_test_mode]

### option.set

Changes an Options setting {key, value}.

- MCP tool: `gremlin_option_set`
- Example: `gremlin-ctl call option.set '{"key": "...", "value": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `key` | str | yes | The setting's key "section/group/name" (options.list lists them). |
| `value` | any | yes | The new value. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Change one Options setting. Recorded in Tools > History as made by the API. Refused for the "Allow control from other programs" switch (only the user changes it), for an unknown key (not_found) and for a value of the wrong type or out of range (bad_args). With wait true the answer also has settled.

**Spec:**

- **S2** **The switch.** Options › General, group **Control** (after vJoy), **Allow control from other programs**, off by default; its description: "Lets the gremlin-ctl command line and other programs on this PC read and control Gremlin-Platforms." Only the user changes it: the API cannot turn itself on or off (`option.set` on this key is refused). Local PC only. With the switch off, a client's answer says control from other programs is off, and nothing happens. [decided 2026-11-23, user: 1a, 5a]
- **S19** `option get` / `option set` work only on settings Options shows; settings with their own custom rows, and the switch (S2), are refused. [user confirmed 2026-11-23: 3a]
- **S22** An `option set` change goes into History as "Changed <setting> (by API)" (S7). [user confirmed 2026-11-23: 3a]
- **S74** **Health, History, Search** (R unless said). `health.list {check?, limit?}` answers the Health findings of the open profile, each with its binding, check, label, detail and fix (`check` also takes `loop`: **Loop without a Wait box**, whose `fix` is "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."); while Search is still reading the answer is `not_ready`, never an empty list. `history.list {area?, limit?, offset?, since?}` answers the entries newest first {id, at, area, title, by, can_restore_before, can_restore_after, danger}. `history.restore {id, which, outside_ok?, discard?}` (W, C) restores through History's own path (it writes its own entry and is its own Undo); it asks as the window does: a question answer comes back as `refused` carrying the sentence, and the client calls again with `outside_ok: true`; a restore that would replace unsaved work needs `discard: true`; and an entry that touches the switch **Allow control from other programs** (or any other setting `option.set` refuses, S19) is refused `refused` (answer 9a), so the API can never turn control on or off. `search.query {query, case?, word?, regex?, source?, limit?}` answers the rows Search's own query gives, with its status {ready or reading, done, total}; a bad pattern is `bad_args` with the parser's text. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: planned, `rs:app::shell::info_calls::tests::*`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 39)] (not built yet: BINDING-FLOW stage 1) (was: no `loop` check) [changed 2026-12-24, user: "approved as recommended" (loop fix text a)] (was: the loop's `fix` was "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.")
- **S87** **`trace.set {devices?, controls?, oos?, rows?, axis_rate?, keep_on?}`** (W) changes the Trace tab's saved checkboxes and numbers through the Tracer's own setters: `devices` {device id: on} selects every control of a device, `controls` [{device, kind: axis|button|hat, id, on}] selects single controls, `oos` {device id: on} is the Out-of-step check, `rows` {row name: on} the rows `trace.on` already names (S10: `hidhide`, `screen-saver-mode`, `window`, `timing`, `osc`, `osc/<area>`, `response-times`, `response-times/<part>`), `axis_rate` (0.1 to 50) and `keep_on` (the trace file's size is the option `logs/trace-max-mb`, S87's changed line below). The request is checked whole before anything is applied (an unknown device is `not_found`, an unknown row `bad_args` naming the rows, a number out of range `bad_args` carrying the program's own range text), then applied in the order devices, controls, oos, rows, numbers, keep_on; the answer is the read-back of S88 for what changed. It runs on the main thread (the Tracer's change hooks reach Qt). It never switches tracing on or off (`trace.on` and `trace.off` own that, so the red debug mode stays the user's); `keep_on` changes whether tracing starts with the program, which the call's sentence says. **No History entry is written** (answer 13a: the Trace tab's checkboxes are not History entries, and History is configuration only); the call is in the system log by S8 like every call. In test mode it writes the test home's settings only. [user 2026-12-19, answer 13a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_set_ticks_and_reads_back_all_or_nothing`, test_control_api_2.py::test_trace_set_refuses_a_number_out_of_range] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `rows` names the new Trace rows and checkboxes (01 S225). [changed 2026-12-23, user: "approved" (a for all five: `trace.set` loses `max_mb`, the trace size an ordinary option), a (T23: "the screen must be live: any change shows at once"), D-TOUR-2026-12-23 (T23, T28)] `max_mb` is gone: the trace size is the ordinary option `logs/trace-max-mb` (01 S248), changed with `option.set` like any other option. Every Tracer setter (device and control selections, Out-of-step, every row, the numbers) fires the change hook, so an open Trace tab shows the change at once (01 S146; gap TRACE-HOOK-SILENT). (not built yet: tour build wave 1) (was: `max_mb?` (1 to 1000) among the arguments; the hook fired only for tracing on or off and some rows)
- **S103** **`ssm.status {}` and `ssm.test {action, seconds?}`.** `ssm.status` (R) answers Screen Saver Mode's data (12 S9) in one object: {status (the same object as `state.screen_saver_mode`), settings, running, test_remaining_s, hold, helper, devices: {pending_off}, layer: real|fake}; it returns data, not the window's formatted rows, and reads Windows' idle time and power-plan waits only. `ssm.test {action: start|cancel|now, seconds?}` runs the Test Screen Saver Mode sequence and is **registered in test mode only** (answer 7a, like `osc.send`, S79): the sequence in a normal-mode program switches the real devices off through the elevated Device Helper and powers the real displays off, so outside test mode it is `unknown_call` (S82's rule), and in test mode it ends in the fake Windows layer's recorded actions (`test.set_windows`). A test needs Screen Saver Mode switched on first: Screen Saver Mode is switched on in its own window (Tools, Screen Saver Mode), not by an Options setting, so `option.set` cannot do it; the refusal names that window route (answer Q18). [user 2026-12-19, answer 7a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::ssm_status_reads_and_ssm_test_runs_the_fake_sequence`, `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_ssm_status_reads_and_ssm_test_runs_in_test_mode] `helper` and `devices.pending_off` are added to the code, and `running` is added to this line (the code has it). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S104** **Two back doors closed** (answer 6a; changes S4's "Options read and change" and S17's "any menu command by id"). (1) **`option.set` on HidHide's saved setup** (the cloak, the mode, the program list, the hidden devices and "controls HidHide": the settings the program applies at its start or when it controls HidHide) is refused through the API outside test mode (`refused`: "HidHide's setup is changed in the HidHide window."), because S101 refuses to give the same effect directly; `option.get` and `options.list` still read them. (2) **`command.run` of "Turn displays off now"** (the tray and menu command that powers the real displays off, 12 S40) is refused through the API outside test mode (`refused`), every other menu command unchanged; the check is on the command's declared id in the one place `command.run` looks commands up, so another menu command that turns displays off must declare itself and be added to the same refusal list (design for change: a guard test fails for a displays-off command that is not on the list). In test mode both go to the fakes as before. [user 2026-12-19, answer 6a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_hidhide_saved_setup_and_displays_off_are_refused_outside_test_mode]

### options.changed

The settings whose value differs from the default {section?, include_hidden?}: key, value, default, exposed.

- MCP tool: `gremlin_options_changed`
- Example: `gremlin-ctl call options.changed`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `include_hidden` | bool | no | Also the settings Options does not show. |
| `section` | str | no | Only this Options section (its title) or settings section. |

**Answer (MCP description):** The settings that differ from their default, with each default. Excludes the control switch (gremlin_settings_get shows it).

**Spec:**

- **S94** **`options.changed {section?, include_hidden?}`** (R) lists the options whose stored value differs from their default: {changed: [{key, title, section, group, value, default, type}], count, total}, comparing the values as `options.list` shows them (a selection in its words, a path as text, the live values such as Start with Windows through the Options backend). The settings owner (`core/src/config.rs`) now **keeps each option's default** on its `Entry` (answer 11a), set by every `register` call (a new entry and an entry loaded from the file) and not saved to the file, so no per-option list exists in the API and a guard test fails for a registered option with no default of its own type; the same piece later allows a reset. The control switch is left out of `changed` (it is readable in `settings.get` and never writable here, S2) and the keys that are not shown in Options (`global/internal/*`, which can hold a feed address) are listed only with `include_hidden: true`. It runs on the main thread like `options.list`. [user 2026-12-19, answer 11a, D-CONTROL-API-2] [test: `rs:app::shell::options_calls::tests::options_changed_lists_only_what_differs_from_the_default`, `rs:app::shell::options_calls::tests::options_changed_hides_the_hidden_and_never_shows_the_control_switch`, `rs:app::shell::options_calls::tests::options_changed_can_be_narrowed_to_a_section`, `rs:app::shell::options_calls::tests::options_changed_waits_for_the_options_window`, test_control_api_2.py::test_options_changed_lists_an_option_with_its_default]

### options.list

Lists every Options setting.

- MCP tool: `gremlin_options_list`
- Example: `gremlin-ctl call options.list`

No arguments.

**Answer (MCP description):** Every Options setting with its key and current value. Use it to find a key for gremlin_option_get or gremlin_option_set.

**Spec:**

- **S94** **`options.changed {section?, include_hidden?}`** (R) lists the options whose stored value differs from their default: {changed: [{key, title, section, group, value, default, type}], count, total}, comparing the values as `options.list` shows them (a selection in its words, a path as text, the live values such as Start with Windows through the Options backend). The settings owner (`core/src/config.rs`) now **keeps each option's default** on its `Entry` (answer 11a), set by every `register` call (a new entry and an entry loaded from the file) and not saved to the file, so no per-option list exists in the API and a guard test fails for a registered option with no default of its own type; the same piece later allows a reset. The control switch is left out of `changed` (it is readable in `settings.get` and never writable here, S2) and the keys that are not shown in Options (`global/internal/*`, which can hold a feed address) are listed only with `include_hidden: true`. It runs on the main thread like `options.list`. [user 2026-12-19, answer 11a, D-CONTROL-API-2] [test: `rs:app::shell::options_calls::tests::options_changed_lists_only_what_differs_from_the_default`, `rs:app::shell::options_calls::tests::options_changed_hides_the_hidden_and_never_shows_the_control_switch`, `rs:app::shell::options_calls::tests::options_changed_can_be_narrowed_to_a_section`, `rs:app::shell::options_calls::tests::options_changed_waits_for_the_options_window`, test_control_api_2.py::test_options_changed_lists_an_option_with_its_default]
- **S104** **Two back doors closed** (answer 6a; changes S4's "Options read and change" and S17's "any menu command by id"). (1) **`option.set` on HidHide's saved setup** (the cloak, the mode, the program list, the hidden devices and "controls HidHide": the settings the program applies at its start or when it controls HidHide) is refused through the API outside test mode (`refused`: "HidHide's setup is changed in the HidHide window."), because S101 refuses to give the same effect directly; `option.get` and `options.list` still read them. (2) **`command.run` of "Turn displays off now"** (the tray and menu command that powers the real displays off, 12 S40) is refused through the API outside test mode (`refused`), every other menu command unchanged; the check is on the command's declared id in the one place `command.run` looks commands up, so another menu command that turns displays off must declare itself and be added to the same refusal list (design for change: a guard test fails for a displays-off command that is not on the list). In test mode both go to the fakes as before. [user 2026-12-19, answer 6a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_hidhide_saved_setup_and_displays_off_are_refused_outside_test_mode]

### osc.diagnose

Why a game may not hear OSC {send_test?, target?}: on, port, listening, held_by, addresses, listener_address, firewall_rule, allowed_senders, senders_seen, send_targets; changes nothing. send_test (test mode only) sends one message to a target on this PC and says whether a reply came within 2 s.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call osc.diagnose`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `send_test` | bool | no | true: send one test message and wait up to 2 s for a reply (test mode only). |
| `target` | str | no | With send_test: a send target's name or id, or host:port on this PC (the first send target on this PC if not given). |

**Spec:**

- **S151** **`osc.diagnose {send_test?, target?}`** (R; W and T with `send_test`) answers the OSC checks (09 S194). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::osc_diag_calls::tests::*, rs:app::osc_diagnose::tests::*, test_future_calls.py]

### osc.recent

OSC messages the Monitor kept {after?, limit?, direction?}: entries, next, first, listening.

- MCP tool: `gremlin_osc_recent`
- Example: `gremlin-ctl call osc.recent`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | A marker: the next an earlier answer gave. |
| `direction` | str, one of `in`, `out` | no | in or out. |
| `limit` | int, 1..200 | no | How many (200 if not given). |

**Answer (MCP description):** Recent OSC messages in and out; says whether the port is open, so an empty list is not mistaken for silence.

**Spec:**

- **S79** **OSC.** `osc.send {target, address, args}` (W, T) sends one OSC message through the Send OSC action's own sender, to a target OSC's file lists, with the same refusals as the action (output off, no Run, no such target); in batch 1 it exists in test mode only (answer 9a; S56 still limits test mode to this PC) and `unknown_call` in normal mode. `osc.recent {after?, limit?, direction?}` (R) answers the OSC Monitor's ring {entries: [{seq, time, direction, address, args, peer, matched}], next, listening}; traffic is noted only while the port is open, and `listening: false` says so. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::osc_recent_has_markers_and_osc_send_exists_in_test_mode_only`]

### osc.send

Test mode: sends an OSC message the Send OSC action's way {target, address, args?}.

- MCP tool: `gremlin_osc_send`
- Example: `gremlin-ctl call osc.send '{"address": "...", "target": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `address` | str | yes | The address, starting with /. |
| `args` | list | no | Each {value, type?}; type auto, int, float, bool or text. |
| `target` | str | yes | A target id, or reply. |

**Answer (MCP description):** Send one OSC message to a target the OSC settings list (in test mode only to 127.0.0.1). Refused while the profile isn't running.

**Spec:**

- **S79** **OSC.** `osc.send {target, address, args}` (W, T) sends one OSC message through the Send OSC action's own sender, to a target OSC's file lists, with the same refusals as the action (output off, no Run, no such target); in batch 1 it exists in test mode only (answer 9a; S56 still limits test mode to this PC) and `unknown_call` in normal mode. `osc.recent {after?, limit?, direction?}` (R) answers the OSC Monitor's ring {entries: [{seq, time, direction, address, args, peer, matched}], next, listening}; traffic is noted only while the port is open, and `listening: false` says so. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::osc_recent_has_markers_and_osc_send_exists_in_test_mode_only`]
- **S103** **`ssm.status {}` and `ssm.test {action, seconds?}`.** `ssm.status` (R) answers Screen Saver Mode's data (12 S9) in one object: {status (the same object as `state.screen_saver_mode`), settings, running, test_remaining_s, hold, helper, devices: {pending_off}, layer: real|fake}; it returns data, not the window's formatted rows, and reads Windows' idle time and power-plan waits only. `ssm.test {action: start|cancel|now, seconds?}` runs the Test Screen Saver Mode sequence and is **registered in test mode only** (answer 7a, like `osc.send`, S79): the sequence in a normal-mode program switches the real devices off through the elevated Device Helper and powers the real displays off, so outside test mode it is `unknown_call` (S82's rule), and in test mode it ends in the fake Windows layer's recorded actions (`test.set_windows`). A test needs Screen Saver Mode switched on first: Screen Saver Mode is switched on in its own window (Tools, Screen Saver Mode), not by an Options setting, so `option.set` cannot do it; the refusal names that window route (answer Q18). [user 2026-12-19, answer 7a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::ssm_status_reads_and_ssm_test_runs_the_fake_sequence`, `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_ssm_status_reads_and_ssm_test_runs_in_test_mode] `helper` and `devices.pending_off` are added to the code, and `running` is added to this line (the code has it). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### outputs.held

The keys, mouse buttons and vJoy buttons the running profile holds down now.

- MCP tool: `gremlin_outputs_held`
- Example: `gremlin-ctl call outputs.held`

No arguments.

**Answer (MCP description):** The keys, mouse buttons and vJoy buttons the program holds down now.

**Spec:**

- **S77** **Live values.** `vjoy.read {vjoy?}` (R) answers what the output layer holds for each vJoy device this program owns (axes, buttons, hats; a device it does not own says `owned: false` and no values: the driver is never asked about another program's device). `inputs.read {device}` (R) answers a device's current axes, buttons and hats as the input layer holds them (the values the Input Viewer shows; a control nobody moved reads its rest value and `seen: false`). `outputs.recent {after?, limit?, kinds?, clear?}` (R) answers the last outputs sent (vJoy changes, keys, mouse, Xbox) from a short ring (500 entries) that is **off until first asked** (answer 4a): the first call turns it on and answers {enabled_now: true, entries: []} so empty is never mistaken for nothing sent; it answers {entries: [{seq, t_ms, kind, id, value, source}], next, dropped}; typed keys appear, so it is local only. `outputs.held {}` (R) answers the keys, mouse buttons and vJoy buttons the Run holds down. `outputs.release_all {}` (W, C) lets all of them go through the Run's own release path on the input thread: it needs `confirm: true` outside test mode (answer 9a) because it can drop a key the user relies on, never forces, and answers {released: {keys, mouse}}; with no Run it answers zero. [user 2026-12-19, answers 4a, 9a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::vjoy_read_shows_what_the_run_holds_and_nothing_after_stop`, `rs:app::test_mode::live::tests::inputs_read_gives_the_devices_current_values`, `rs:app::test_mode::live::tests::recent_outputs_are_off_until_asked_then_kept_in_order`, `rs:app::outputs::tests::the_recent_outputs_ring_is_off_until_asked_and_bounded`, `rs:app::test_mode::live::tests::held_lists_the_vjoy_buttons_the_run_holds_down`]

### outputs.recent

The program's recent outputs (vJoy, Xbox, keys, mouse), oldest first; keys by scan code only. The first call switches the ring on (enabled_now); read on with after.

- MCP tool: `gremlin_outputs_recent`
- Example: `gremlin-ctl call outputs.recent`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | Only entries numbered after this (the last answer's next). |
| `clear` | bool | no | Forget what is kept first. |
| `kinds` | list | no | Only these kinds: vjoy, xbox, keyboard, mouse. |
| `limit` | int, 1..500 | no | At most this many entries (default 200). |

**Answer (MCP description):** What the program sent out recently. It is off until first asked: the first call turns it on and answers enabled_now.

**Spec:**

- **S63** **`wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?, interval_ms?}`** (R) waits (S59) until a small declarative condition holds on a read call: `what` is the name of a call that only reads (`state`, `window.list`, `events.tail`, `outputs.recent`, ...; a call that isn't one is `refused`, an unknown name `unknown_call`), polled with `args` every `interval_ms` (default 50) without its log line; `field` is a dotted path into the result (numbers index lists; none: the whole result). The condition is `equals` (the value is that), `not_equals`, or `exists` (true: the path is present; false: absent); none given: the value is truthy, e.g. `{what: "state", field: "run", equals: "running"}`. No expressions. The answer is {met: true, waited_ms, value}; the limit passing (`timeout_s`, default 10, at most 30) is the `timeout` error whose text says what was last read. gremlin-ctl: `wait until state FIELD VALUE [SECONDS]` makes the `state` form; the other conditions are made with `call wait.until '{...}'`. [decision 2026-12-19: the code's design stands over the first draft's state/event/window/setting/output kinds] **`wait.idle {timeout_s?}`** (R) waits until the program has nothing pending on any path a test cares about, in this order, each bounded: the main-thread job queue empty, the input thread's queue empty, the pump caught up, macros settled (S35), keys sent, no window still opening or animating; it answers {idle: true, waited_ms}. In normal mode only the parts that exist are checked. Neither takes an action. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_idle_the_wait_flag_and_the_batch`]
- **S77** **Live values.** `vjoy.read {vjoy?}` (R) answers what the output layer holds for each vJoy device this program owns (axes, buttons, hats; a device it does not own says `owned: false` and no values: the driver is never asked about another program's device). `inputs.read {device}` (R) answers a device's current axes, buttons and hats as the input layer holds them (the values the Input Viewer shows; a control nobody moved reads its rest value and `seen: false`). `outputs.recent {after?, limit?, kinds?, clear?}` (R) answers the last outputs sent (vJoy changes, keys, mouse, Xbox) from a short ring (500 entries) that is **off until first asked** (answer 4a): the first call turns it on and answers {enabled_now: true, entries: []} so empty is never mistaken for nothing sent; it answers {entries: [{seq, t_ms, kind, id, value, source}], next, dropped}; typed keys appear, so it is local only. `outputs.held {}` (R) answers the keys, mouse buttons and vJoy buttons the Run holds down. `outputs.release_all {}` (W, C) lets all of them go through the Run's own release path on the input thread: it needs `confirm: true` outside test mode (answer 9a) because it can drop a key the user relies on, never forces, and answers {released: {keys, mouse}}; with no Run it answers zero. [user 2026-12-19, answers 4a, 9a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::vjoy_read_shows_what_the_run_holds_and_nothing_after_stop`, `rs:app::test_mode::live::tests::inputs_read_gives_the_devices_current_values`, `rs:app::test_mode::live::tests::recent_outputs_are_off_until_asked_then_kept_in_order`, `rs:app::outputs::tests::the_recent_outputs_ring_is_off_until_asked_and_bounded`, `rs:app::test_mode::live::tests::held_lists_the_vjoy_buttons_the_run_holds_down`]

### outputs.release_all

Lets go of every key and mouse button the running profile holds down (what Stop does for them; vJoy is not held state). Needs confirm: true.

- MCP tool: `gremlin_outputs_release_all`
- Example: `gremlin-ctl call outputs.release_all`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true to go ahead. |

**Answer (MCP description):** Release every key and mouse button the program holds down. Refused unless confirm is true.

**Spec:**

- **S77** **Live values.** `vjoy.read {vjoy?}` (R) answers what the output layer holds for each vJoy device this program owns (axes, buttons, hats; a device it does not own says `owned: false` and no values: the driver is never asked about another program's device). `inputs.read {device}` (R) answers a device's current axes, buttons and hats as the input layer holds them (the values the Input Viewer shows; a control nobody moved reads its rest value and `seen: false`). `outputs.recent {after?, limit?, kinds?, clear?}` (R) answers the last outputs sent (vJoy changes, keys, mouse, Xbox) from a short ring (500 entries) that is **off until first asked** (answer 4a): the first call turns it on and answers {enabled_now: true, entries: []} so empty is never mistaken for nothing sent; it answers {entries: [{seq, t_ms, kind, id, value, source}], next, dropped}; typed keys appear, so it is local only. `outputs.held {}` (R) answers the keys, mouse buttons and vJoy buttons the Run holds down. `outputs.release_all {}` (W, C) lets all of them go through the Run's own release path on the input thread: it needs `confirm: true` outside test mode (answer 9a) because it can drop a key the user relies on, never forces, and answers {released: {keys, mouse}}; with no Run it answers zero. [user 2026-12-19, answers 4a, 9a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::vjoy_read_shows_what_the_run_holds_and_nothing_after_stop`, `rs:app::test_mode::live::tests::inputs_read_gives_the_devices_current_values`, `rs:app::test_mode::live::tests::recent_outputs_are_off_until_asked_then_kept_in_order`, `rs:app::outputs::tests::the_recent_outputs_ring_is_off_until_asked_and_bounded`, `rs:app::test_mode::live::tests::held_lists_the_vjoy_buttons_the_run_holds_down`]

### perf.cpu

Which threads of the program use the processor over {seconds} (0.1 to 60), busiest first: name, Windows id, share_percent (of one processor core over those seconds) and cpu_s (processor seconds used in them). Every thread of the process counts, the program's, Qt's and the drivers'. Other calls are answered while it measures; a second perf.cpu while one runs is refused (busy).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call perf.cpu '{"seconds": 0.1}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `seconds` | float, 0.1..60 | yes | How long to measure. |

**Spec:**

- **S145** **`threads.list` version 2 and `perf.cpu`.** `threads.list` (S91) adds each thread's processor time, each timer's runs and overruns, the input queue's depth and highest depth, and the threads that ended, with reason and time (01 S235). Two S91 sentences change: "a thread that ended is not listed" goes, and the "not in the first version" sentence keeps only "a beat for any other thread" as a stated limit (the queue depth is now given, and thread stacks are `program.stacks`, S154). **`perf.cpu {seconds}`** (R, at most [60] s) answers the busiest threads over that time by processor share, including the program's, Qt's and the drivers' threads. It is a waiting call (S59), so other calls are answered while it measures (setting 39). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:core::threads::counters_tests::*, rs:core::input_thread::queue_tests::*, rs:os_win::thread_times::tests::*, rs:app::shell::diag_calls::threads::tests::*, rs:app::shell::cpu_calls::tests::*, test_future_calls.py]

### perf.frames

The Trace tab's Redraws counts {window?, after?}: per window, the frames drawn, the longest frame and the pages built and torn down since the row went on, and each finished second it drew in (numbered; next is the newest number). measuring is false, with no windows, while the Redraws row is off (Tracing off or the row cleared).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call perf.frames`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | Only the seconds numbered after this (the last answer's next). |
| `window` | str | no | Only this window, by its name (any case), e.g. Main window. |

**Spec:**

- **S146** **`perf.frames {window?, after?}`** (R) answers the Redraws counts (01 S226) and `measuring: true|false`. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::frames_calls::tests::*, rs:core::trace_frames::tests::counts_answer_the_totals_and_the_seconds_after_a_number, test_future_calls.py]

### perf.latency

Only while a profile runs: the delay from a made-up button press (the input.simulate path) to the first new entry in the outputs ring {device, id, count?, confirm?}: min, median, max in ms. It presses and releases the button count times, so the bindings' real outputs happen: outside test mode it needs confirm: true. Measures this program only (no device, no Windows driver time).

- MCP tool: `gremlin_perf_latency`
- Example: `gremlin-ctl call perf.latency '{"device": "...", "id": 1}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true to go ahead. |
| `count` | int, 1..20 | no | Rounds (default 5). |
| `device` | str | yes | The device's id or shown name. |
| `id` | int, 1..255 | yes | The button's number. |

**Answer (MCP description):** Measure the delay from a simulated input to the binding's output (min, median, max in ms, above the driver only). Needs the profile to be running; the bindings' outputs really happen, so outside test mode it needs confirm true.

**Spec:**

- **S89** **`perf.response {after?, limit?}`** (R) answers the program's **Response Times** as data (answer 9a, first meaning): {measuring, parts: [the selected Response parts], steps: [{n, time, text, warning}], freezes: [...], thresholds: {slow_ms: 100, freeze_ms: 500}}, built from the trace ring's Response lines (S86's cursor and `n`) and the Response rows of `trace.controls`. Response Times (01 S205) measures how long windows, device maps, profile loads and saves, Run start and device steps take (a step of 100 ms or more writes one line) and freezes of the main thread (a gap of 500 ms or more between 250 ms beats); it measures **only while Tracing is on and a Response part is selected** ("off means off"), so the call says `measuring: false` instead of answering an empty list that looks like "fast", and it never selects anything itself (`trace.set` does). It is not an input-to-output delay (that is `perf.latency`, S90). [user 2026-12-19, answer 9a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::perf_response_says_whether_it_measures`, test_control_api_2.py::test_perf_response_says_whether_anything_is_measured] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] the parts list gains the **Calls per window open** and **Startup** parts (01 S229, S230).
- **S90** **`perf.latency {device, id, count?, confirm?}`** (W, C) measures the press-to-output delay of the layer above the driver (answer 9a, second meaning, a new name so nobody reads it as Response Times): for `count` rounds (default 5, at most 20) it takes the real clock (never the API's test clock, which would read 0), presses and releases the button `id` of `device` through the `input.simulate` path (S78; a button only, so `kind` and `value` are not arguments), waits up to 0.5 s per round until the outputs ring (S77) holds a new entry and answers {rounds, answered, missed, min_ms, median_ms, max_ms, samples_ms, enabled_now, method, note}; a round with no output counts in `missed`. The call stops at its time limit and always releases what it pressed. It needs the profile to be running (`not_ready` when it is not), turns the outputs ring on and says so, and measures the program only (no hardware and no Windows driver time; the answer says so). Because the profile's real outputs happen, outside test mode it needs `confirm: true` and the answer says how many events it sent. [user 2026-12-19, answer 9a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::perf_latency_needs_a_run`] The names and limits are the code's (default 5 rounds, at most 20; `answered`, `missed`, `samples_ms`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### perf.memory

The program's memory read now {windows?, breakdown?, release?}: private memory, memory in RAM, graphics memory per card, threads, handles, the graphics drivers loaded and processor use since start; the newest MEMORY lines; whether the Memory › Process sampler runs (sampling). Works with every Memory part cleared and tracing off.

- MCP tool: `gremlin_perf_memory`
- Example: `gremlin-ctl call perf.memory`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `breakdown` | bool | no | true: also memory by kind, the largest loaded files and the heaps (tens of ms). |
| `release` | bool | no | true: first run the memory release, then answer the numbers before and after. |
| `windows` | bool | no | true: also each open window's lines (graphics device, screen, size, items, types, pictures, Qt graphics figures). |

**Answer (MCP description):** The program's memory read now: private memory, memory in RAM, graphics memory per card, threads, handles, the graphics drivers loaded and processor use, plus the newest MEMORY trace lines and sampling (whether the Memory > Process trace row is sampling). Works with the Memory row cleared and tracing off.

**Spec:**

- **S131** **`perf.memory {windows?, breakdown?, release?}`** (R) answers a memory read made now (the Process numbers of 01 S215; the window lines of S216 with `windows`; the breakdown of S217 with `breakdown`), the recent MEMORY lines, and `sampling: true|false`. With `release: true` it first runs the memory release (01 S199) and answers before and after. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### perf.response

The Response Times lines as data {after?, limit?}: how long windows, device maps, profile loads and saves, profile start and device steps took (a step of slow_ms or more is a line), and freezes of the window. Measured only while tracing is on and a response-times part is selected (trace.set rows); the answer says measuring. The parts: device-maps, windows-pages, profiles-files, devices, device-answers, lists-cards, live-log, calls-per-window-open, startup; calls-per-window-open is each window open's steps, startup the program's start (every step, and the time from the process start to the logs opening), and these two start no freeze detection. For press-to-output delay see perf.latency.

- MCP tool: `gremlin_perf_response`
- Example: `gremlin-ctl call perf.response`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | Only lines numbered after this. |
| `limit` | int, 1..5000 | no | At most this many lines (default 500). |

**Answer (MCP description):** The Response Times steps (windows, device maps, profile loads, profile start, freezes of the main thread) as data. Nothing is measured unless the response-times part is selected (gremlin_trace_set); the answer says so.

**Spec:**

- **S89** **`perf.response {after?, limit?}`** (R) answers the program's **Response Times** as data (answer 9a, first meaning): {measuring, parts: [the selected Response parts], steps: [{n, time, text, warning}], freezes: [...], thresholds: {slow_ms: 100, freeze_ms: 500}}, built from the trace ring's Response lines (S86's cursor and `n`) and the Response rows of `trace.controls`. Response Times (01 S205) measures how long windows, device maps, profile loads and saves, Run start and device steps take (a step of 100 ms or more writes one line) and freezes of the main thread (a gap of 500 ms or more between 250 ms beats); it measures **only while Tracing is on and a Response part is selected** ("off means off"), so the call says `measuring: false` instead of answering an empty list that looks like "fast", and it never selects anything itself (`trace.set` does). It is not an input-to-output delay (that is `perf.latency`, S90). [user 2026-12-19, answer 9a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::perf_response_says_whether_it_measures`, test_control_api_2.py::test_perf_response_says_whether_anything_is_measured] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] the parts list gains the **Calls per window open** and **Startup** parts (01 S229, S230).

### plugins.call

Calls a method of an enabled plugin {plugin, method, args}, on its own thread under its time limit. A reply that is a file plan is returned, never applied.

- MCP tool: `gremlin_plugins_call`
- Example: `gremlin-ctl call plugins.call '{"method": "...", "plugin": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `args` | object | no | The method's arguments (none: {}). |
| `method` | str | yes | The method name (lowercase, digits, _). |
| `plugin` | str | yes | The plugin's id (plugins.list). |

**Answer (MCP description):** Call a method of a plugin that is on, with the same worker and time limit as its window. A plan that writes files is returned, not applied: applying it needs the Plugins window's own confirmation. A plugin that is off is not_ready.

### plugins.disable

Turns a plugin off {plugin}.

- MCP tool: `gremlin_plugins_disable`
- Example: `gremlin-ctl call plugins.disable '{"plugin": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `plugin` | str | yes | The plugin's id (plugins.list). |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Turn a plugin off: its worker stops and its calls are refused until it is turned on again. With wait true the answer also has settled.

### plugins.dismiss

Dismisses one plugin notice {id}.

- MCP tool: `gremlin_plugins_dismiss`
- Example: `gremlin-ctl call plugins.dismiss '{"id": 0}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `id` | int, 0.. | yes | The notice's id (plugins.notices). |

**Answer (MCP description):** Dismiss one plugin notice.

### plugins.enable

Turns a plugin on {plugin, confirm}: loads its program file (native code), so it needs confirm: true; a changed file asks again.

- MCP tool: `gremlin_plugins_enable`
- Example: `gremlin-ctl call plugins.enable '{"plugin": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: yes, load this plugin's program file. |
| `plugin` | str | yes | The plugin's id (plugins.list). |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Turn a plugin on. This loads the plugin's program file and runs its code, so it is refused unless confirm is true. With wait true the answer also has settled.

### plugins.events

The last steps plugins ran with their times: window and API calls, the program's pushed calls (event, files_changed, tick) {plugin?, limit?}.

- MCP tool: `gremlin_plugins_events`
- Example: `gremlin-ctl call plugins.events`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `limit` | int, 1..100 | no | How many (20 if not given). |
| `plugin` | str | no | Only this plugin's. |

**Answer (MCP description):** The last steps plugins ran with their times: window and API calls and the program's pushed calls (event, files_changed, tick).

### plugins.list

Every plugin found: id, name, version, state and what it can do, reads and writes.

- MCP tool: `gremlin_plugins_list`
- Example: `gremlin-ctl call plugins.list`

No arguments.

**Answer (MCP description):** The plugins: id, name, maker, whether each is on and why not.

### plugins.notices

The plugin notices not yet dismissed {plugin?}.

- MCP tool: `gremlin_plugins_notices`
- Example: `gremlin-ctl call plugins.notices`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `plugin` | str | no | Only this plugin's. |

**Answer (MCP description):** The notices plugins have raised and not been dismissed.

### plugins.snapshots

The plugin's keybind snapshots (its snapshots method) {plugin?}; the Elite Dangerous plugin when none is named.

- MCP tool: `gremlin_plugins_snapshots`
- Example: `gremlin-ctl call plugins.snapshots`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `plugin` | str | no | The plugin's id. |

**Answer (MCP description):** The plugin's keybind snapshots (its snapshots method); the Elite Dangerous plugin when none is named.

### profile.diff

What differs between two profile files {a, b}, field by field: each difference has its path (e.g. modes.Default.bindings[<device>/button/20].configs[0].boxes[1].property) and both values (null where a field is missing on that side), and how many fields are the same. Bindings, boxes (in the order a press reaches them), connections (from where to where, with their order numbers), modes, devices and settings are compared; a box's place and every id are never a difference, and a file in the old layout is converted in memory first. A box no start reaches is named by its place among such boxes, so one more of them renumbers the later ones. Only reads.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call profile.diff '{"a": "...", "b": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `a` | str | yes | A profile file's path, or 'open' for the open profile. |
| `b` | str | yes | A profile file's path, or 'open' for the open profile. |

**Spec:**

- **S150** **`profile.diff {a, b}`** (R) answers what differs between two profile files (or the open profile and a file): bindings, boxes, connections, modes and settings, field by field; a box's place and every id are never a difference, and a file in the old layout is converted in memory first (08 S146). **`history.diff {a, b}`** (R) does the same for two points in History, read through History's owner (08). Both only read. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:core::profile_diff::tests::*, rs:app::shell::diff_calls::tests::*, test_future_calls.py] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E, L; question 77)] (not built yet: BINDING-FLOW stage 1) (was: it answered what differs in bindings, actions, modes and settings, field by field)

### profile.export

Writes a copy of the open profile to a file {path, overwrite?, without_unfinished?}; busy, naming them, while the profile has unfinished boxes the copy would leave out, unless without_unfinished; refused with the replaced-characters question unless confirm: true when the open profile was read from a file with replaced characters (04 S110); the open profile, its unsaved state and History stay as they are. Never into the program's own folder, the Gremlin Platforms folder or onto the open profile's own file.

- MCP tool: `gremlin_profile_export`
- Example: `gremlin-ctl call profile.export '{"path": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: write it although the file this profile was read from had characters that couldn't be read and were replaced, so the written file holds a placeholder there (04 S110); without it the call is refused with that question. One confirmed save clears it. program.exit/restart and qml.debug.start with save: true are refused the same way; run profile.save {confirm: true} first. |
| `overwrite` | bool | no | Replace a file that is there. |
| `path` | str | yes | The copy's full path. |
| `without_unfinished` | bool | no | true: write the copy without the unfinished boxes, as a Save does (the answer's left_out names them); otherwise unfinished boxes make the call busy and nothing is written. |

**Answer (MCP description):** Write a copy of the open profile to a file. An existing file is refused unless overwrite is true. A profile with unfinished boxes is busy, naming them, and nothing is written, unless without_unfinished is true: then the copy leaves them out and the answer's left_out names them. A profile opened from a file with replaced characters is refused with the question unless confirm is true.

**Spec:**

- **S68** **Profile reads.** `profile.state {}` (R, main thread) answers {path, name, saved_on_disk, unsaved, run, paused, mode, modes, edit_locked, settings_open, load_problem, last_save_problem, recovery_offer}; `settings_open` is true while a box's settings dialog has edits not applied (it was `pane_open`; renamed 2026-12-23 with the pane, BINDING-FLOW stage 1); `unsaved` is the exact comparison, not the title's star. `profile.get {part?, keep_unfinished?}` (R) answers one part of the open profile: `summary` (default: devices with their input and binding counts, modes, action count, unfinished actions, scripts, settings), `xml` (the text a Save would write; over about 700 KB it is `too_large` and says to use `profile.export`), `settings` or `scripts`. Neither changes anything. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::profile_get_and_state`] `profile.get` gains the `settings` part (the profile's own settings, as `profile.settings` S110 reads them) and the `scripts` part (the scripts as `scripts.list` S111 reads them), as this line says; the code had only `summary` and `xml`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S69** **`profile.export {path, overwrite?, without_unfinished?}`** (W) writes a copy of the open profile to a full path (S30) and changes nothing else: the open profile keeps its path, its unsaved state and its History (no "saved as"), unlike `profile.save`; an existing file without `overwrite: true` is `refused`; a path inside the program's own folder or the Gremlin Platforms user folder, or the open profile's own file (that would be a Save without History), is `refused`; the answer is {path, bytes, devices, left_out}. **`profile.import {path, mode?, discard?}`** (W-U) merges another profile's bindings into the open one with Undo: `mode: "merge"` (default) adds the inputs from the file that have no bindings in the open profile and lists each clash as left out; `mode: "replace_inputs"` also replaces the clashing inputs; a mode or device the open profile lacks is left out with its reason; the answer is {added, replaced, left_out: [{input, why}], undo: true}. It never replaces the whole profile (that is `profile.load`, S20). Same refusals as S58 (4). `profile.export` asks first about unfinished boxes, as the Save and Exit questions of the window do (04 S11) and as `profile.save` and `program.exit` do (S20, S61): while the copy would leave unfinished boxes out the call is `busy` ("The copy wasn't written: ...", the lead's call; words approved 2026-12-24 ~11:10, the user's "approved" to question 2 a of the 11:05 list), naming each unfinished box with its first error, and nothing is written, unless the call has `without_unfinished: true`; with it, the copy is written without them and the answer lists them in `left_out` (empty when nothing was left out), while the open profile keeps them, since export changes nothing else. [changed 2026-12-24, user: 'all approved as recommended' (question 2 a of the 07:45 list: the same rule as save, busy unless `without_unfinished`, with `left_out`; the words of the busy answer are not in that question)] [new 2026-12-24, lead's call (the busy answer's words "The copy wasn't written: ...", copied from the fragment); words approved 2026-12-24 ~11:10 (the user: "approved", question 2 a of the 11:05 list)] [changed 2026-12-24, user: answer 2 a of the 07:45 list ("export follows save's rule")] [test: `rs:app::shell::data_calls::tests::export_with_unfinished_boxes_is_busy_unless_told`] (was: `profile.export` wrote the copy whatever boxes were unfinished, and its answer had no `left_out`) [user 2026-12-19, answer 8a, D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::export_and_import`, `rs:app::shell::data_calls::tests::import_leaves_out_a_missing_mode`] Export targets: the program's folder, the user folder and the open profile's own file are refused (answer Q5). Import: each clash and each device the open profile lacks is listed in `left_out` with its reason and the rest is still added (a clash never refuses the whole import); when an import fails part-way, the library actions it added are removed again, so a failed import leaves nothing behind. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] A device the open profile "lacks" means the profile has no inputs for it and does not list it, so importing into a brand-new empty profile leaves every imported input out, each with its reason. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### profile.get

The open profile as the pages see it: a summary, its text {part: xml}, its settings or its scripts.

- MCP tool: `gremlin_profile_get`
- Example: `gremlin-ctl call profile.get`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `keep_unfinished` | bool | no | xml: keep unfinished actions (default false). |
| `part` | str, one of `summary`, `xml`, `settings`, `scripts` | no | What to give: summary (default), xml, settings or scripts. |

**Answer (MCP description):** The open profile as the program holds it (not the file on disk); part settings and scripts answer those parts. A profile too large for one answer is too_large: use gremlin_profile_export.

**Spec:**

- **S68** **Profile reads.** `profile.state {}` (R, main thread) answers {path, name, saved_on_disk, unsaved, run, paused, mode, modes, edit_locked, settings_open, load_problem, last_save_problem, recovery_offer}; `settings_open` is true while a box's settings dialog has edits not applied (it was `pane_open`; renamed 2026-12-23 with the pane, BINDING-FLOW stage 1); `unsaved` is the exact comparison, not the title's star. `profile.get {part?, keep_unfinished?}` (R) answers one part of the open profile: `summary` (default: devices with their input and binding counts, modes, action count, unfinished actions, scripts, settings), `xml` (the text a Save would write; over about 700 KB it is `too_large` and says to use `profile.export`), `settings` or `scripts`. Neither changes anything. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::profile_get_and_state`] `profile.get` gains the `settings` part (the profile's own settings, as `profile.settings` S110 reads them) and the `scripts` part (the scripts as `scripts.list` S111 reads them), as this line says; the code had only `summary` and `xml`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### profile.import

Adds another profile file's bindings {path} to the open profile, as one API Undo step.

- MCP tool: `gremlin_profile_import`
- Example: `gremlin-ctl call profile.import '{"path": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `mode` | str, one of `merge`, `replace_inputs` | no | merge (default: an input with bindings in both is left out) or replace_inputs. |
| `path` | str | yes | The other profile's full path. |

**Answer (MCP description):** Bring inputs from another profile file into the open one, as one API Undo step (gremlin_undo). merge is refused when an input has bindings in both profiles.

**Spec:**

- **S69** **`profile.export {path, overwrite?, without_unfinished?}`** (W) writes a copy of the open profile to a full path (S30) and changes nothing else: the open profile keeps its path, its unsaved state and its History (no "saved as"), unlike `profile.save`; an existing file without `overwrite: true` is `refused`; a path inside the program's own folder or the Gremlin Platforms user folder, or the open profile's own file (that would be a Save without History), is `refused`; the answer is {path, bytes, devices, left_out}. **`profile.import {path, mode?, discard?}`** (W-U) merges another profile's bindings into the open one with Undo: `mode: "merge"` (default) adds the inputs from the file that have no bindings in the open profile and lists each clash as left out; `mode: "replace_inputs"` also replaces the clashing inputs; a mode or device the open profile lacks is left out with its reason; the answer is {added, replaced, left_out: [{input, why}], undo: true}. It never replaces the whole profile (that is `profile.load`, S20). Same refusals as S58 (4). `profile.export` asks first about unfinished boxes, as the Save and Exit questions of the window do (04 S11) and as `profile.save` and `program.exit` do (S20, S61): while the copy would leave unfinished boxes out the call is `busy` ("The copy wasn't written: ...", the lead's call; words approved 2026-12-24 ~11:10, the user's "approved" to question 2 a of the 11:05 list), naming each unfinished box with its first error, and nothing is written, unless the call has `without_unfinished: true`; with it, the copy is written without them and the answer lists them in `left_out` (empty when nothing was left out), while the open profile keeps them, since export changes nothing else. [changed 2026-12-24, user: 'all approved as recommended' (question 2 a of the 07:45 list: the same rule as save, busy unless `without_unfinished`, with `left_out`; the words of the busy answer are not in that question)] [new 2026-12-24, lead's call (the busy answer's words "The copy wasn't written: ...", copied from the fragment); words approved 2026-12-24 ~11:10 (the user: "approved", question 2 a of the 11:05 list)] [changed 2026-12-24, user: answer 2 a of the 07:45 list ("export follows save's rule")] [test: `rs:app::shell::data_calls::tests::export_with_unfinished_boxes_is_busy_unless_told`] (was: `profile.export` wrote the copy whatever boxes were unfinished, and its answer had no `left_out`) [user 2026-12-19, answer 8a, D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::export_and_import`, `rs:app::shell::data_calls::tests::import_leaves_out_a_missing_mode`] Export targets: the program's folder, the user folder and the open profile's own file are refused (answer Q5). Import: each clash and each device the open profile lacks is listed in `left_out` with its reason and the rest is still added (a clash never refuses the whole import); when an import fails part-way, the library actions it added are removed again, so a failed import leaves nothing behind. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] A device the open profile "lacks" means the profile has no inputs for it and does not list it, so importing into a brand-new empty profile leaves every imported input out, each with its reason. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S185** **A file in the old layout is never opened through the control API.** `profile.load`, `profile.import` and the other calls that read a profile or configuration file answer `failed` with "This file uses the old layout. Update it to open it." and do not open the update window (16 S305). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 74)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### profile.load

Opens a profile file {path}.

- MCP tool: `gremlin_profile_load`
- Example: `gremlin-ctl call profile.load '{"path": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `path` | str | yes | The profile file's full path. |

**Answer (MCP description):** Load a profile file (.xml) into the program, replacing the open profile. Refused while the open profile has unsaved changes (save it with gremlin_profile_save, or discard the changes in the program first), for a short (relative) path ("Give the full path."), and for a file that is missing or can't be read (the error gives the reason).

**Spec:**

- **S20** `profile load` refuses while the open profile has unsaved changes; `profile save` refuses an Untitled profile. `profile.save {without_unfinished?}` asks the window's save question first (04 S11): while the open profile has unfinished boxes the call is `busy`, naming each as "<box name> in <control> (<mode>): <first error>" (the box name is its own label, else its kind's shown name, the one name the window's list uses too; a box only its lane holds is named by the binding it came from, else "<box name> (<mode>): <first error>"), and nothing is saved or changed; with `without_unfinished: true` it saves as the window's "Save without them" does (the boxes leave the file and the open profile, with their connections, 04 S11) and the answer {profile, saved, left_out} lists what was left out (`left_out` is empty when nothing was). A save that fails, or writes the profile but not another file its Save writes, is an error that still carries `left_out` (the boxes the save already took out of the open profile and, for a partial save, the boxes the file leaves out) and says which of the two happened ("The profile was saved to <file>, but another file wasn't: ..." or "The profile wasn't saved: ..."). [user confirmed 2026-11-23: 3a] [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::profile_save_names_the_unfinished_boxes_and_saves_without_them_only_when_told`, `rs:app::shell::ctl_calls::tests::save_tests::a_failed_save_says_which_boxes_it_took_out_of_the_open_profile`, `rs:ui::main_window::backend::api_save_tests::a_partial_save_says_the_profile_was_saved_and_another_file_was_not`] (was: `profile.save` saved with no unfinished check and said nothing about boxes it dropped)
- **S30** **File paths are full paths.** `profile.load` and `window.screenshot` refuse a short (relative) path with "Give the full path." (`bad_args`); gremlin-ctl turns a typed short path into a full one before sending. [user 2026-11-23, 7a, D-13-RESEARCH]
- **S69** **`profile.export {path, overwrite?, without_unfinished?}`** (W) writes a copy of the open profile to a full path (S30) and changes nothing else: the open profile keeps its path, its unsaved state and its History (no "saved as"), unlike `profile.save`; an existing file without `overwrite: true` is `refused`; a path inside the program's own folder or the Gremlin Platforms user folder, or the open profile's own file (that would be a Save without History), is `refused`; the answer is {path, bytes, devices, left_out}. **`profile.import {path, mode?, discard?}`** (W-U) merges another profile's bindings into the open one with Undo: `mode: "merge"` (default) adds the inputs from the file that have no bindings in the open profile and lists each clash as left out; `mode: "replace_inputs"` also replaces the clashing inputs; a mode or device the open profile lacks is left out with its reason; the answer is {added, replaced, left_out: [{input, why}], undo: true}. It never replaces the whole profile (that is `profile.load`, S20). Same refusals as S58 (4). `profile.export` asks first about unfinished boxes, as the Save and Exit questions of the window do (04 S11) and as `profile.save` and `program.exit` do (S20, S61): while the copy would leave unfinished boxes out the call is `busy` ("The copy wasn't written: ...", the lead's call; words approved 2026-12-24 ~11:10, the user's "approved" to question 2 a of the 11:05 list), naming each unfinished box with its first error, and nothing is written, unless the call has `without_unfinished: true`; with it, the copy is written without them and the answer lists them in `left_out` (empty when nothing was left out), while the open profile keeps them, since export changes nothing else. [changed 2026-12-24, user: 'all approved as recommended' (question 2 a of the 07:45 list: the same rule as save, busy unless `without_unfinished`, with `left_out`; the words of the busy answer are not in that question)] [new 2026-12-24, lead's call (the busy answer's words "The copy wasn't written: ...", copied from the fragment); words approved 2026-12-24 ~11:10 (the user: "approved", question 2 a of the 11:05 list)] [changed 2026-12-24, user: answer 2 a of the 07:45 list ("export follows save's rule")] [test: `rs:app::shell::data_calls::tests::export_with_unfinished_boxes_is_busy_unless_told`] (was: `profile.export` wrote the copy whatever boxes were unfinished, and its answer had no `left_out`) [user 2026-12-19, answer 8a, D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::export_and_import`, `rs:app::shell::data_calls::tests::import_leaves_out_a_missing_mode`] Export targets: the program's folder, the user folder and the open profile's own file are refused (answer Q5). Import: each clash and each device the open profile lacks is listed in `left_out` with its reason and the rest is still added (a clash never refuses the whole import); when an import fails part-way, the library actions it added are removed again, so a failed import leaves nothing behind. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] A device the open profile "lacks" means the profile has no inputs for it and does not list it, so importing into a brand-new empty profile leaves every imported input out, each with its reason. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S185** **A file in the old layout is never opened through the control API.** `profile.load`, `profile.import` and the other calls that read a profile or configuration file answer `failed` with "This file uses the old layout. Update it to open it." and do not open the update window (16 S305). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 74)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### profile.save

Saves the open profile to its file {without_unfinished?, confirm?}; busy, naming them, while the profile has unfinished boxes (the save would leave them out), unless without_unfinished. The answer lists what was left out (left_out). A profile read from a file with replaced characters is refused with the question until confirm: true (04 S110).

- MCP tool: `gremlin_profile_save`
- Example: `gremlin-ctl call profile.save`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: write it although the file this profile was read from had characters that couldn't be read and were replaced, so the written file holds a placeholder there (04 S110); without it the call is refused with that question. One confirmed save clears it. program.exit/restart and qml.debug.start with save: true are refused the same way; run profile.save {confirm: true} first. |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |
| `without_unfinished` | bool | no | true: save without the unfinished boxes, as the window's "Save without them" does (the answer's left_out names them). On program.exit, and on program.restart and qml.debug.start without now, only with save: true (not with discard), else bad_args; qml.debug.start with now: true takes none of save, discard, without_unfinished. |

**Answer (MCP description):** Save the open profile to its file, overwriting it. Its History entries are marked as made by the API. Refused for an Untitled profile (one that has never been saved to a file: save it once in the program). While the profile has unfinished boxes (the save would leave them out) it answers busy, naming each with its control, mode and first error, and saves nothing, unless without_unfinished is true; the answer's left_out lists what was left out. A profile opened from a file with characters that couldn't be read (replaced by a placeholder) is refused with that question unless confirm is true; one confirmed save clears it.

**Spec:**

- **S20** `profile load` refuses while the open profile has unsaved changes; `profile save` refuses an Untitled profile. `profile.save {without_unfinished?}` asks the window's save question first (04 S11): while the open profile has unfinished boxes the call is `busy`, naming each as "<box name> in <control> (<mode>): <first error>" (the box name is its own label, else its kind's shown name, the one name the window's list uses too; a box only its lane holds is named by the binding it came from, else "<box name> (<mode>): <first error>"), and nothing is saved or changed; with `without_unfinished: true` it saves as the window's "Save without them" does (the boxes leave the file and the open profile, with their connections, 04 S11) and the answer {profile, saved, left_out} lists what was left out (`left_out` is empty when nothing was). A save that fails, or writes the profile but not another file its Save writes, is an error that still carries `left_out` (the boxes the save already took out of the open profile and, for a partial save, the boxes the file leaves out) and says which of the two happened ("The profile was saved to <file>, but another file wasn't: ..." or "The profile wasn't saved: ..."). [user confirmed 2026-11-23: 3a] [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::profile_save_names_the_unfinished_boxes_and_saves_without_them_only_when_told`, `rs:app::shell::ctl_calls::tests::save_tests::a_failed_save_says_which_boxes_it_took_out_of_the_open_profile`, `rs:ui::main_window::backend::api_save_tests::a_partial_save_says_the_profile_was_saved_and_another_file_was_not`] (was: `profile.save` saved with no unfinished check and said nothing about boxes it dropped)
- **S58** **Rules for every batch 1 call.** (1) Every call is behind the switch (S2), uses the same pipe, key, JSON messages, nine error codes (S25), declared arguments (S26), one-sentence wording (S27) and one "API: ..." log line (S8) as the calls before it; the answer is always an object, never a bare list. (2) No call touches vJoy, ViGEm, hardware or the OS directly: each goes through the owner the program's own windows use (the open profile, History, Search, the Device Library, the input and output layers, the plugin host, the Qt windows). (3) A call that reads or changes the open profile runs on the main thread (bounded, S9, S28); a call that reads an internally locked owner (History, Search, settings, the input table, OSC traffic) runs on the API's own thread so a busy window never delays it; a call that waits runs on the API thread (S59). (4) Write calls keep the program's own safety: none loads, saves, discards or replaces the open profile on its own (S20 pattern: refused as `not_ready` naming what to do, unless the call's `discard` or `confirm` flag is given); none changes a profile while a Run is going or a box's settings dialog in the Binding Flow Editor has edits not applied (04 S49, 05 S21, S33; the control box's dialog included, 16 S85 [changed 2026-12-24, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; C cleanup F4); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT]), the same refusals and sentences as the plugin Applier (15 S9); every write call that edits the profile marks it unsaved and tells the pages to follow, as the plugin Applier does. (5) "By API" in History is only partly possible: an edit changes the open profile in memory and History records it at the next Save; the entry is marked "(by API)" only when the Save is the API's own `profile.save` (S7); a Save by the user is not marked. The API does not promise more. (6) The calls grouped by their owner: `shell/ctl_calls.rs` (S60-S66, program, events, waits, batch, log), `shell/profile_calls.rs` (S67, run), `shell/data_calls.rs` and `app/src/api_journal.rs` (S68-S74, profile and bindings), `shell/info_calls.rs` (S74-S76, S79), `shell/live_calls.rs` (S77-S78), `shell/plugin_calls.rs` (S80), `shell/window_calls.rs` with `ui/src/window_plumbing/tools.rs` (S81), `test_mode.rs` with `core/src/clock.rs` (S82). Every call is also reachable as `gremlin-ctl call <name> [json]` (S23) and has an MCP tool unless it is a `test.*` call (S83). [user 2026-12-19, D-CONTROL-API-1] [test: `rs:app::control_api_guard::every_registered_call_is_on_the_spec_page`, `rs:app::control_api_guard::every_registered_call_has_an_mcp_tool_except_test_calls`, `rs:app::control_api_guard::the_batch_1_calls_are_registered_documented_and_in_the_mcp_server`]
- **S61** **`program.exit {save?, discard?, without_unfinished?}`** (W, C) closes the program as Quit does (the profile stops, the Device Helper closes, the pipe closes). The answer {exiting: true} is sent first and the program quits after it, so the reply is never lost (the quit is a main-thread job that runs after the connection has answered). Unsaved edits are never lost silently: when the open profile or any shown window (a tool window such as Calibration or Configure module, or the main window's open page or Device mapping editor) has unsaved edits and the call has no `discard: true`, it is `busy` with the text "Unsaved changes in the open profile, "<window title>"; the program is not ended. Save or close them first, or give discard: true to end without saving." naming each, and nothing is saved or closed. `save: true` first saves the open profile as `profile.save` does (History "(by API)", S7; an Untitled profile is `not_ready`, as S20) but never another window's edits, so those still make the call `busy`; `discard: true` quits without saving or asking; both flags together are `bad_args`. The main window's position and size are saved the way every quit saves them (its `aboutToQuit` handler in `Main.qml`, 01 S79), because the quit is the ordinary one. A Run going is stopped first, as Quit does. **`program.restart {save?, discard?, without_unfinished?}`** (W, C) is the same with a restart after the quit (the program starts itself again, from the program, not from a client's shell); it is refused `refused` in test mode ("Test mode doesn't restart: the test starts the program itself.", S50, answer 6a). `save: true` also asks the save's question before it ends (04 S11): while the save would leave unfinished boxes out the call is `busy` with "The program is not ended and the profile wasn't saved: ..." naming each box as `profile.save` does (S20), and nothing is saved, nothing is pruned from the open profile and the program is not ended, unless the call has `without_unfinished: true` (it saves without them, its answer's `left_out` lists them, and it ends) or `discard: true` (it ends without saving). `program.restart` and `qml.debug.start` take the same flag, through the same exit. `without_unfinished` without `save: true`, or together with `discard: true`, is `bad_args` and nothing happens. Every exit answer has `left_out` (empty unless the save left boxes out). [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] (was: `program.exit {save: true}` saved with no unfinished check) [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::program_exit_with_save_names_the_unfinished_boxes_first`, `rs:app::shell::ctl_calls::tests::save_tests::program_exit_busy_on_unfinished_boxes_keeps_all_four_in_the_open_profile`, `rs:app::shell::ctl_calls::tests::save_tests::without_unfinished_without_save_or_with_discard_is_bad_args`] Both log a Warning line "... by API". [user 2026-12-19, "what about program exit? we have been needing that one", answer 6a; answer 2a 2026-12-19: busy naming the windows, discard to override, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`, `rs:ui_shim::window_tools_ffi::tests::a_window_with_unsaved_work_is_named`; live check after the batch build with gremlin-ctl on the test copy] Inside `api.batch` (S66) `program.exit` and `program.restart` are allowed only as the batch's last call, anywhere earlier is `bad_args`; the quit starts after the batch's answer has been written, as for a single call (answer Q6), with no timer: the quit is a job that runs after the answer (`CallSpec::ends_program`, `after_answer`/`answered` in `core/src/control.rs`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] While the update window is converting files (16 S294), `program.exit` is `busy` even with `discard: true`, with the text "The files are being converted.", and the program is not ended. [changed 2026-12-24, user: "approved as recommended" (05:47)]
- **S69** **`profile.export {path, overwrite?, without_unfinished?}`** (W) writes a copy of the open profile to a full path (S30) and changes nothing else: the open profile keeps its path, its unsaved state and its History (no "saved as"), unlike `profile.save`; an existing file without `overwrite: true` is `refused`; a path inside the program's own folder or the Gremlin Platforms user folder, or the open profile's own file (that would be a Save without History), is `refused`; the answer is {path, bytes, devices, left_out}. **`profile.import {path, mode?, discard?}`** (W-U) merges another profile's bindings into the open one with Undo: `mode: "merge"` (default) adds the inputs from the file that have no bindings in the open profile and lists each clash as left out; `mode: "replace_inputs"` also replaces the clashing inputs; a mode or device the open profile lacks is left out with its reason; the answer is {added, replaced, left_out: [{input, why}], undo: true}. It never replaces the whole profile (that is `profile.load`, S20). Same refusals as S58 (4). `profile.export` asks first about unfinished boxes, as the Save and Exit questions of the window do (04 S11) and as `profile.save` and `program.exit` do (S20, S61): while the copy would leave unfinished boxes out the call is `busy` ("The copy wasn't written: ...", the lead's call; words approved 2026-12-24 ~11:10, the user's "approved" to question 2 a of the 11:05 list), naming each unfinished box with its first error, and nothing is written, unless the call has `without_unfinished: true`; with it, the copy is written without them and the answer lists them in `left_out` (empty when nothing was left out), while the open profile keeps them, since export changes nothing else. [changed 2026-12-24, user: 'all approved as recommended' (question 2 a of the 07:45 list: the same rule as save, busy unless `without_unfinished`, with `left_out`; the words of the busy answer are not in that question)] [new 2026-12-24, lead's call (the busy answer's words "The copy wasn't written: ...", copied from the fragment); words approved 2026-12-24 ~11:10 (the user: "approved", question 2 a of the 11:05 list)] [changed 2026-12-24, user: answer 2 a of the 07:45 list ("export follows save's rule")] [test: `rs:app::shell::data_calls::tests::export_with_unfinished_boxes_is_busy_unless_told`] (was: `profile.export` wrote the copy whatever boxes were unfinished, and its answer had no `left_out`) [user 2026-12-19, answer 8a, D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::export_and_import`, `rs:app::shell::data_calls::tests::import_leaves_out_a_missing_mode`] Export targets: the program's folder, the user folder and the open profile's own file are refused (answer Q5). Import: each clash and each device the open profile lacks is listed in `left_out` with its reason and the rest is still added (a clash never refuses the whole import); when an import fails part-way, the library actions it added are removed again, so a failed import leaves nothing behind. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] A device the open profile "lacks" means the profile has no inputs for it and does not list it, so importing into a brand-new empty profile leaves every imported input out, each with its reason. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### profile.settings

The open profile's settings (Startup Mode, macro delay, vJoy as input, vJoy initial values); {set: {...}} changes them as one API Undo step.

- MCP tool: `gremlin_profile_settings`
- Example: `gremlin-ctl call profile.settings`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `set` | object | no | Any of startup_mode (a mode or Last Active), macro_delay (seconds, or null to follow Options), vjoy_as_input {"1": true}, vjoy_initial_values {"1": {"1": 0.5}} (-1..1). |

**Answer (MCP description):** Read the open profile's settings (Startup Mode, macro delay, vJoy as input, vJoy initial values) or, with set, change them as one API Undo step (gremlin_undo). Refused while the profile runs.

**Spec:**

- **S68** **Profile reads.** `profile.state {}` (R, main thread) answers {path, name, saved_on_disk, unsaved, run, paused, mode, modes, edit_locked, settings_open, load_problem, last_save_problem, recovery_offer}; `settings_open` is true while a box's settings dialog has edits not applied (it was `pane_open`; renamed 2026-12-23 with the pane, BINDING-FLOW stage 1); `unsaved` is the exact comparison, not the title's star. `profile.get {part?, keep_unfinished?}` (R) answers one part of the open profile: `summary` (default: devices with their input and binding counts, modes, action count, unfinished actions, scripts, settings), `xml` (the text a Save would write; over about 700 KB it is `too_large` and says to use `profile.export`), `settings` or `scripts`. Neither changes anything. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::profile_get_and_state`] `profile.get` gains the `settings` part (the profile's own settings, as `profile.settings` S110 reads them) and the `scripts` part (the scripts as `scripts.list` S111 reads them), as this line says; the code had only `summary` and `xml`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S110** **`profile.settings {set?}`** (R; W-U with `set`) reads and changes the open profile's own settings (04): {startup_mode, startup_modes, macro_delay, macro_delay_from_options, options_macro_delay, vjoy_as_input, vjoy_initial_values, vjoy_devices}. `set` takes {startup_mode (a mode or "Last Active"), macro_delay (a number, or null to follow Options), vjoy_as_input {vjoy: bool}, vjoy_initial_values {vjoy: {axis: value}}} in **one Undo step**; the call checks first what the pages silently do (an unknown startup mode would become Last Active and a negative delay is ignored: both `bad_args`; a vJoy device or axis the PC does not have is `bad_args`, 04 S66, S67; an initial value outside -1 to 1 is clamped and the answer says `clamped`). It is refused as the binding writes are (no profile, a Run going, a box's settings dialog with edits not applied: S58 (4)), marks the profile unsaved and never saves. The API's Undo journal (S70) gains a settings step (before and after), so `undo` and `redo` reverse it; a startup mode renamed or removed since falls back as the page falls back. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::settings_round_trip_and_undo`, `rs:app::shell::data_calls::parts_tests::settings_checks_clamp_and_no_change`, `rs:app::shell::data_calls::parts_tests::settings_refused_while_running_or_a_settings_dialog_has_edits`, `rs:app::shell::data_calls::parts_tests::settings_undo_is_refused_while_running_and_kept`, test_control_api_2.py::test_profile_settings_set_then_undo, test_profile_settings_refuses_an_unknown_startup_mode]

### profile.state

The open profile: file, unsaved changes (exact and the title's *), modes, whether it is running, edit lock.

- MCP tool: `gremlin_profile_state`
- Example: `gremlin-ctl call profile.state`

No arguments.

**Answer (MCP description):** The open profile: path, name, saved or unsaved, whether it is running, mode, modes and whether editing is locked. Smaller than gremlin_state.

**Spec:**

- **S68** **Profile reads.** `profile.state {}` (R, main thread) answers {path, name, saved_on_disk, unsaved, run, paused, mode, modes, edit_locked, settings_open, load_problem, last_save_problem, recovery_offer}; `settings_open` is true while a box's settings dialog has edits not applied (it was `pane_open`; renamed 2026-12-23 with the pane, BINDING-FLOW stage 1); `unsaved` is the exact comparison, not the title's star. `profile.get {part?, keep_unfinished?}` (R) answers one part of the open profile: `summary` (default: devices with their input and binding counts, modes, action count, unfinished actions, scripts, settings), `xml` (the text a Save would write; over about 700 KB it is `too_large` and says to use `profile.export`), `settings` or `scripts`. Neither changes anything. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::profile_get_and_state`] `profile.get` gains the `settings` part (the profile's own settings, as `profile.settings` S110 reads them) and the `scripts` part (the scripts as `scripts.list` S111 reads them), as this line says; the code had only `summary` and `xml`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### program.dump

Writes a memory dump of the running program into the diagnostics folder and answers its path and size {confirm}. A dump can hold file names and profile data; it is never added to Save Diagnostics (13 S156).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call program.dump`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: write the dump (it can hold profile data). |

**Spec:**

- **S156** **`program.dump {confirm}`** (W, C) writes a memory dump of the running program into the diagnostics folder and answers its path and size. The answer says that a dump can hold file names and profile data. The dump is never added to Save Diagnostics; the person sends it only by choice (setting 8). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::dump_calls::tests::the_dump*, rs:app::shell::dump_calls::tests::a_dump_that*, rs:os_win::crash_dump::stream_tests::*, test_future_calls.py]

### program.exit

Ends the program the ordinary way (the profile stops running, the Device Helper closes, the window's place is saved) after answering; busy, naming them, while the profile or a window has unsaved changes, unless discard {save?, discard?, without_unfinished?}; save is busy, naming them, while the profile has unfinished boxes, unless without_unfinished. In api.batch only as the last call.

- MCP tool: `gremlin_program_exit`
- Example: `gremlin-ctl call program.exit`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `discard` | bool | no | true: end without saving any unsaved changes. |
| `save` | bool | no | true: save the open profile's changes first. |
| `without_unfinished` | bool | no | true: save without the unfinished boxes, as the window's "Save without them" does (the answer's left_out names them). On program.exit, and on program.restart and qml.debug.start without now, only with save: true (not with discard), else bad_args; qml.debug.start with now: true takes none of save, discard, without_unfinished. |

**Answer (MCP description):** Quit the program (the ordinary quit: the profile stops running, the Device Helper closes). It answers first and quits a moment later, so the answer is the last one this program gives. While the profile or a window has unsaved edits it answers busy, naming them, unless discard is true; save saves the profile only (not a window's edits, so those still make it busy); save on an Untitled profile is not_ready; save on a profile with unfinished boxes is busy, naming them, unless without_unfinished.

**Spec:**

- **S59** **Waits never block other calls** (answer 1a; changes S9's "one call at a time"). `wait.until`, `wait.idle`, `window.wait` and a call's `wait: true` flag (S64) wait on the API's own thread in real time, never the program's fake clock, in short steps (about 50 ms): each step is one short read (on the main thread where the answer lives in a Qt window or the profile) or one read of an event ring; between steps the call lets go of the API, so another caller's `state`, `log`, `program.exit` and the rest run at once, from the same client or another. A wait is bounded: its `timeout_s` (default 10, at most 30) is also its call limit, one limit covering everything (S9, S28); when it runs out the answer is the `timeout` error naming what it last saw, never a hang and never a late action. A wait takes no action: it only reads. Everything else stays one at a time. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:core::control::tests::a_waiting_call_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`] `window.wait` is declared a waiting call like the others (it lets other calls run), its limit is 30 s at most, and each look is clipped to the time that is left, so the call never runs past its limit. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S61** **`program.exit {save?, discard?, without_unfinished?}`** (W, C) closes the program as Quit does (the profile stops, the Device Helper closes, the pipe closes). The answer {exiting: true} is sent first and the program quits after it, so the reply is never lost (the quit is a main-thread job that runs after the connection has answered). Unsaved edits are never lost silently: when the open profile or any shown window (a tool window such as Calibration or Configure module, or the main window's open page or Device mapping editor) has unsaved edits and the call has no `discard: true`, it is `busy` with the text "Unsaved changes in the open profile, "<window title>"; the program is not ended. Save or close them first, or give discard: true to end without saving." naming each, and nothing is saved or closed. `save: true` first saves the open profile as `profile.save` does (History "(by API)", S7; an Untitled profile is `not_ready`, as S20) but never another window's edits, so those still make the call `busy`; `discard: true` quits without saving or asking; both flags together are `bad_args`. The main window's position and size are saved the way every quit saves them (its `aboutToQuit` handler in `Main.qml`, 01 S79), because the quit is the ordinary one. A Run going is stopped first, as Quit does. **`program.restart {save?, discard?, without_unfinished?}`** (W, C) is the same with a restart after the quit (the program starts itself again, from the program, not from a client's shell); it is refused `refused` in test mode ("Test mode doesn't restart: the test starts the program itself.", S50, answer 6a). `save: true` also asks the save's question before it ends (04 S11): while the save would leave unfinished boxes out the call is `busy` with "The program is not ended and the profile wasn't saved: ..." naming each box as `profile.save` does (S20), and nothing is saved, nothing is pruned from the open profile and the program is not ended, unless the call has `without_unfinished: true` (it saves without them, its answer's `left_out` lists them, and it ends) or `discard: true` (it ends without saving). `program.restart` and `qml.debug.start` take the same flag, through the same exit. `without_unfinished` without `save: true`, or together with `discard: true`, is `bad_args` and nothing happens. Every exit answer has `left_out` (empty unless the save left boxes out). [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] (was: `program.exit {save: true}` saved with no unfinished check) [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::program_exit_with_save_names_the_unfinished_boxes_first`, `rs:app::shell::ctl_calls::tests::save_tests::program_exit_busy_on_unfinished_boxes_keeps_all_four_in_the_open_profile`, `rs:app::shell::ctl_calls::tests::save_tests::without_unfinished_without_save_or_with_discard_is_bad_args`] Both log a Warning line "... by API". [user 2026-12-19, "what about program exit? we have been needing that one", answer 6a; answer 2a 2026-12-19: busy naming the windows, discard to override, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`, `rs:ui_shim::window_tools_ffi::tests::a_window_with_unsaved_work_is_named`; live check after the batch build with gremlin-ctl on the test copy] Inside `api.batch` (S66) `program.exit` and `program.restart` are allowed only as the batch's last call, anywhere earlier is `bad_args`; the quit starts after the batch's answer has been written, as for a single call (answer Q6), with no timer: the quit is a job that runs after the answer (`CallSpec::ends_program`, `after_answer`/`answered` in `core/src/control.rs`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] While the update window is converting files (16 S294), `program.exit` is `busy` even with `discard: true`, with the text "The files are being converted.", and the program is not ended. [changed 2026-12-24, user: "approved as recommended" (05:47)]
- **S69** **`profile.export {path, overwrite?, without_unfinished?}`** (W) writes a copy of the open profile to a full path (S30) and changes nothing else: the open profile keeps its path, its unsaved state and its History (no "saved as"), unlike `profile.save`; an existing file without `overwrite: true` is `refused`; a path inside the program's own folder or the Gremlin Platforms user folder, or the open profile's own file (that would be a Save without History), is `refused`; the answer is {path, bytes, devices, left_out}. **`profile.import {path, mode?, discard?}`** (W-U) merges another profile's bindings into the open one with Undo: `mode: "merge"` (default) adds the inputs from the file that have no bindings in the open profile and lists each clash as left out; `mode: "replace_inputs"` also replaces the clashing inputs; a mode or device the open profile lacks is left out with its reason; the answer is {added, replaced, left_out: [{input, why}], undo: true}. It never replaces the whole profile (that is `profile.load`, S20). Same refusals as S58 (4). `profile.export` asks first about unfinished boxes, as the Save and Exit questions of the window do (04 S11) and as `profile.save` and `program.exit` do (S20, S61): while the copy would leave unfinished boxes out the call is `busy` ("The copy wasn't written: ...", the lead's call; words approved 2026-12-24 ~11:10, the user's "approved" to question 2 a of the 11:05 list), naming each unfinished box with its first error, and nothing is written, unless the call has `without_unfinished: true`; with it, the copy is written without them and the answer lists them in `left_out` (empty when nothing was left out), while the open profile keeps them, since export changes nothing else. [changed 2026-12-24, user: 'all approved as recommended' (question 2 a of the 07:45 list: the same rule as save, busy unless `without_unfinished`, with `left_out`; the words of the busy answer are not in that question)] [new 2026-12-24, lead's call (the busy answer's words "The copy wasn't written: ...", copied from the fragment); words approved 2026-12-24 ~11:10 (the user: "approved", question 2 a of the 11:05 list)] [changed 2026-12-24, user: answer 2 a of the 07:45 list ("export follows save's rule")] [test: `rs:app::shell::data_calls::tests::export_with_unfinished_boxes_is_busy_unless_told`] (was: `profile.export` wrote the copy whatever boxes were unfinished, and its answer had no `left_out`) [user 2026-12-19, answer 8a, D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::export_and_import`, `rs:app::shell::data_calls::tests::import_leaves_out_a_missing_mode`] Export targets: the program's folder, the user folder and the open profile's own file are refused (answer Q5). Import: each clash and each device the open profile lacks is listed in `left_out` with its reason and the rest is still added (a clash never refuses the whole import); when an import fails part-way, the library actions it added are removed again, so a failed import leaves nothing behind. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] A device the open profile "lacks" means the profile has no inputs for it and does not list it, so importing into a brand-new empty profile leaves every imported input out, each with its reason. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### program.paths

The program's folders and files: program file, user folder, logs, profiles, ...

- MCP tool: `gremlin_program_paths`
- Example: `gremlin-ctl call program.paths`

No arguments.

**Answer (MCP description):** Where the program keeps things: the user folder, logs, modules, plugins, the control endpoint file and the program file.

**Spec:**

- **S60** **`program.version {}`** (R) answers {version, api_version, commit, built, test_mode}: what the About window shows (`version.json`), the API version (2), the commit the program was built from (`null` when the build has none) and the build time. **`program.paths {}`** (R) answers the full paths the program uses: {exe, program_folder, user_folder (the Gremlin Platforms folder), endpoint (the pipe's endpoint file), data_folder, logs, profiles, modules, library, plugins, history, scripts, export, updates} (the folder keys after `endpoint` are given once the program's folders are known). Both only read. [user 2026-12-19, "what about program exit? we have been needing that one", D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`] The key is `endpoint` (not `endpoint_file`) and `commit` is `null`, not empty: the spec takes the code's names (the MCP server, the tests and the reference already use them). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### program.ping

Tells a busy program from a dead API {timeout_s?}: the main thread and the input thread each answer a no-op (ms) or are reported not answered after the limit; the window thread's beat; recent stall lines. Never fails for a frozen program.

- MCP tool: `gremlin_program_ping`
- Example: `gremlin-ctl call program.ping`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `timeout_s` | float, 0.1..10 | no | How long to wait for both threads together (default 2). |

**Answer (MCP description):** Tell a busy program from a dead API: times a round trip to the main thread and the input thread. A frozen main thread answers main.answered false, not an error.

**Spec:**

- **S92** **`program.ping {timeout_s?}`** (R, waits) tells a busy program from a dead API: {ok, api_ms, main: {answered, ms | waited_ms}, input: {running, answered, ms, silent_ms} | {running: false, answered: false}, window_silent_ms, watchdog: {running}, recent_stalls}. It posts one empty job to the main thread and one to the input thread and times each in real time; when the main thread does not answer within the limit (default 2 s, at most 10) the call does **not** fail: it answers `main.answered: false` and how long it waited, which is the useful answer when the window thread is frozen. `recent_stalls` is the text of the last up to 20 "Main window" and "Input thread" lines of the Window events (written only when the Log When Not Responding option is on); the full stacks stay in the system log, under its "Not responding for N s. Where every thread is:" line (`log {which: "system", lines: 2000}` reads the latest; changed 2026-12-20, user: "change S92's example": the old example `log.since {contains: "Not responding"}` is refused without `after` and finds only the heading line), and are not promised; `stacks` in the answer says this. It is declared a waiting call (S59) so it never blocks other callers, and it is read only, so `wait.until` can poll it. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::program_ping_answers_for_a_frozen_main_thread`] The call keeps to its own `timeout_s` limit (default 2 s, at most 10), and answers while the window thread is frozen because the API no longer holds its lock while it waits for that thread. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### program.restart

Ends the program and starts it again, as program.exit {save?, discard?, without_unfinished?, qt_env?}; refused in test mode.

- MCP tool: `gremlin_program_restart`
- Example: `gremlin-ctl call program.restart`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `discard` | bool | no | true: end without saving any unsaved changes. |
| `qt_env` | object | no | Qt switches for the next start only {NAME: VALUE} (13 S135), never saved: QSG_RENDER_LOOP, QSG_NO_DEPTH_BUFFER, QSG_NO_STENCIL_BUFFER, QSG_SAMPLES, QSG_ATLAS_WIDTH, QSG_ATLAS_HEIGHT, QSG_ATLAS_OVERLAY, QT_D3D_NO_SUBALLOC, QT_D3D_MAX_FRAME_LATENCY, QT_RHI_LEAK_CHECK, QML_DISABLE_DISK_CACHE, QV4_MM_AGGRESSIVE_GC, QML_IMPORT_TRACE, GREMLIN_QT_GLYPH_CACHE_LOG. Slow ones are only for test copies. |
| `save` | bool | no | true: save the open profile's changes first. |
| `without_unfinished` | bool | no | true: save without the unfinished boxes, as the window's "Save without them" does (the answer's left_out names them). On program.exit, and on program.restart and qml.debug.start without now, only with save: true (not with discard), else bad_args; qml.debug.start with now: true takes none of save, discard, without_unfinished. |

**Answer (MCP description):** Quit the program and start it again. The same unsaved-changes rules as gremlin_program_exit. Refused in test mode (the test harness restarts its own program). qt_env starts the new copy with those Qt settings, logged with who asked; a plain restart starts without them.

**Spec:**

- **S61** **`program.exit {save?, discard?, without_unfinished?}`** (W, C) closes the program as Quit does (the profile stops, the Device Helper closes, the pipe closes). The answer {exiting: true} is sent first and the program quits after it, so the reply is never lost (the quit is a main-thread job that runs after the connection has answered). Unsaved edits are never lost silently: when the open profile or any shown window (a tool window such as Calibration or Configure module, or the main window's open page or Device mapping editor) has unsaved edits and the call has no `discard: true`, it is `busy` with the text "Unsaved changes in the open profile, "<window title>"; the program is not ended. Save or close them first, or give discard: true to end without saving." naming each, and nothing is saved or closed. `save: true` first saves the open profile as `profile.save` does (History "(by API)", S7; an Untitled profile is `not_ready`, as S20) but never another window's edits, so those still make the call `busy`; `discard: true` quits without saving or asking; both flags together are `bad_args`. The main window's position and size are saved the way every quit saves them (its `aboutToQuit` handler in `Main.qml`, 01 S79), because the quit is the ordinary one. A Run going is stopped first, as Quit does. **`program.restart {save?, discard?, without_unfinished?}`** (W, C) is the same with a restart after the quit (the program starts itself again, from the program, not from a client's shell); it is refused `refused` in test mode ("Test mode doesn't restart: the test starts the program itself.", S50, answer 6a). `save: true` also asks the save's question before it ends (04 S11): while the save would leave unfinished boxes out the call is `busy` with "The program is not ended and the profile wasn't saved: ..." naming each box as `profile.save` does (S20), and nothing is saved, nothing is pruned from the open profile and the program is not ended, unless the call has `without_unfinished: true` (it saves without them, its answer's `left_out` lists them, and it ends) or `discard: true` (it ends without saving). `program.restart` and `qml.debug.start` take the same flag, through the same exit. `without_unfinished` without `save: true`, or together with `discard: true`, is `bad_args` and nothing happens. Every exit answer has `left_out` (empty unless the save left boxes out). [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] (was: `program.exit {save: true}` saved with no unfinished check) [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::program_exit_with_save_names_the_unfinished_boxes_first`, `rs:app::shell::ctl_calls::tests::save_tests::program_exit_busy_on_unfinished_boxes_keeps_all_four_in_the_open_profile`, `rs:app::shell::ctl_calls::tests::save_tests::without_unfinished_without_save_or_with_discard_is_bad_args`] Both log a Warning line "... by API". [user 2026-12-19, "what about program exit? we have been needing that one", answer 6a; answer 2a 2026-12-19: busy naming the windows, discard to override, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`, `rs:ui_shim::window_tools_ffi::tests::a_window_with_unsaved_work_is_named`; live check after the batch build with gremlin-ctl on the test copy] Inside `api.batch` (S66) `program.exit` and `program.restart` are allowed only as the batch's last call, anywhere earlier is `bad_args`; the quit starts after the batch's answer has been written, as for a single call (answer Q6), with no timer: the quit is a job that runs after the answer (`CallSpec::ends_program`, `after_answer`/`answered` in `core/src/control.rs`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] While the update window is converting files (16 S294), `program.exit` is `busy` even with `discard: true`, with the text "The files are being converted.", and the program is not ended. [changed 2026-12-24, user: "approved as recommended" (05:47)]
- **S134** **`qml.debug.status`** (R) answers whether the QML debug server is on, its services, its connection and who asked. **`qml.debug.start {services?, transport?, save?, discard?, without_unfinished?}`** (W, C) restarts the program with the server on (the same checks for unsaved work as `program.restart`); refused in test mode. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `qml.debug.start` gains `now` (S157), allowed in a test copy (setting 35); the restart form stays refused in test mode.
- **S135** **`program.restart {qt_env?}`** takes Qt settings for the next start only, from a checked list (render loop, depth and stencil buffers, sampling, texture atlas and its overlay, sub-allocation, frame latency, graphics leak check, disk cache off, aggressive script clean-up, import tracing, glyph-cache logging); slow ones are refused outside test mode. Each is logged with who asked and never saved. Any other name is refused. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### program.stacks

A stack sample of every thread of the program now: each thread's name, its frames (named from the program's .pdb files when they are beside the exe, otherwise how_to_name says how to name them), the wait chain of the threads that wait, and the exe's build id. Works while the window thread is frozen; a second call while one runs is busy (13 S154). A test build also names each thread that waits for the program's own lock, the lock and the thread holding it (lock_waits, 01 S243).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call program.stacks`

No arguments.

**Spec:**

- **S91** **`threads.list {}`** (R) answers the program's threads and the two beats that exist: {threads: [{name, kind: thread|timer, alive}], count, started_total, input: {running, silent_ms, dropped_events (added to the code)}, window: {silent_ms}, watchdog: {running}} (answer 14a: the input thread's and the window thread's beats now). The names come from the one thread registry the program starts every thread through (`core/src/threads.rs`, a new `Registry::list`); the threads that ended are listed with reason and time (S145). **Not given, and said so in the answer rather than invented:** a beat for any other thread (the queue depth is now given, and thread stacks are `program.stacks`, S154). It reads atomics and short locks on the API's thread. [user 2026-12-19, answer 14a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::threads_list_shows_threads_and_beats`, test_control_api_2.py::test_threads_list_and_ping_tell_busy_from_dead] `dropped_events` is added to the code. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] (was: "a thread that ended is not listed"; "Not in the first version ...: the input thread's queue depth, a beat for any other thread, and thread stacks")
- **S145** **`threads.list` version 2 and `perf.cpu`.** `threads.list` (S91) adds each thread's processor time, each timer's runs and overruns, the input queue's depth and highest depth, and the threads that ended, with reason and time (01 S235). Two S91 sentences change: "a thread that ended is not listed" goes, and the "not in the first version" sentence keeps only "a beat for any other thread" as a stated limit (the queue depth is now given, and thread stacks are `program.stacks`, S154). **`perf.cpu {seconds}`** (R, at most [60] s) answers the busiest threads over that time by processor share, including the program's, Qt's and the drivers' threads. It is a waiting call (S59), so other calls are answered while it measures (setting 39). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:core::threads::counters_tests::*, rs:core::input_thread::queue_tests::*, rs:os_win::thread_times::tests::*, rs:app::shell::diag_calls::threads::tests::*, rs:app::shell::cpu_calls::tests::*, test_future_calls.py]
- **S154** **`program.stacks`** (R) answers a stack sample of every thread now, with thread names, the wait chain and the exe's build id. It works while the window thread is frozen and with **Log When Not Responding** off. Frames are named from the program's symbol files when they are beside the exe; otherwise the answer says how to name them (`tools/resolve_freeze.py`). A second call while one is running is refused at once. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::dump_calls::tests::the_stacks*, rs:app::shell::dump_calls::tests::a_second_stacks_call*, rs:app::shell::dump_calls::tests::a_wait_chain_entry*, rs:app::shell::dump_calls::tests::the_how_to_name*, rs:app::shell::dump_calls::tests::frames_the_symbol_files_name*, rs:app::shell::dump_calls::tests::an_offset_no_symbol_file_names*, rs:app::shell::dump_calls::tests::a_thread_without_frames_or_with_a_bare_address*, rs:os_win::symbol_names::tests::*, test_future_calls.py]

### program.version

The program's version, release, commit, build time and API version.

- MCP tool: `gremlin_program_version`
- Example: `gremlin-ctl call program.version`

No arguments.

**Answer (MCP description):** The program's version, commit and build time.

**Spec:**

- **S60** **`program.version {}`** (R) answers {version, api_version, commit, built, test_mode}: what the About window shows (`version.json`), the API version (2), the commit the program was built from (`null` when the build has none) and the build time. **`program.paths {}`** (R) answers the full paths the program uses: {exe, program_folder, user_folder (the Gremlin Platforms folder), endpoint (the pipe's endpoint file), data_folder, logs, profiles, modules, library, plugins, history, scripts, export, updates} (the folder keys after `endpoint` are given once the program's folders are known). Both only read. [user 2026-12-19, "what about program exit? we have been needing that one", D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`] The key is `endpoint` (not `endpoint_file`) and `commit` is `null`, not empty: the spec takes the code's names (the MCP server, the tests and the reference already use them). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### qml.debug.start

Restarts the program with the QML debug server on {services?, transport?, save?, discard?, without_unfinished?, confirm}: services all (the default) or a comma list of debugger, inspector, profiler, native, preview, messages, eventreplay; transport tcp (the default: 127.0.0.1 at a port picked at start), local:<name> or native. The same checks for unsaved work as program.restart; refused in test mode and without confirm: true. With now: true it starts the server in this running copy instead (13 S157): only in a copy started with --qml-debug-ready, still with confirm: true, allowed in a test copy, tcp on 127.0.0.1 only, and it takes none of save, discard or without_unfinished (bad_args); it answers as qml.debug.status, plus cannot_see_earlier: the started sets that cannot see what was made before the start.

- MCP tool: `gremlin_qml_debug_start`
- Example: `gremlin-ctl call qml.debug.start`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: start it (a connected tool can run code in the program). |
| `discard` | bool | no | true: end without saving any unsaved changes. |
| `now` | bool | no | true: start the server in this running copy, without a restart (a copy started with --qml-debug-ready). |
| `save` | bool | no | true: save the open profile's changes first. |
| `services` | str | no | all (the default) or a comma list of service sets. |
| `transport` | str | no | tcp (the default), local:<name> or native. |
| `without_unfinished` | bool | no | true: save without the unfinished boxes, as the window's "Save without them" does (the answer's left_out names them). On program.exit, and on program.restart and qml.debug.start without now, only with save: true (not with discard), else bad_args; qml.debug.start with now: true takes none of save, discard, without_unfinished. |

**Answer (MCP description):** Restart the program with Qt's QML debug server on (only for that run; never remembered), or with now true start it without a restart. The same unsaved-changes rules as gremlin_program_restart (save true with unfinished boxes is busy, naming them, unless without_unfinished); the restart form is refused in test mode and without confirm true.

**Spec:**

- **S20** `profile load` refuses while the open profile has unsaved changes; `profile save` refuses an Untitled profile. `profile.save {without_unfinished?}` asks the window's save question first (04 S11): while the open profile has unfinished boxes the call is `busy`, naming each as "<box name> in <control> (<mode>): <first error>" (the box name is its own label, else its kind's shown name, the one name the window's list uses too; a box only its lane holds is named by the binding it came from, else "<box name> (<mode>): <first error>"), and nothing is saved or changed; with `without_unfinished: true` it saves as the window's "Save without them" does (the boxes leave the file and the open profile, with their connections, 04 S11) and the answer {profile, saved, left_out} lists what was left out (`left_out` is empty when nothing was). A save that fails, or writes the profile but not another file its Save writes, is an error that still carries `left_out` (the boxes the save already took out of the open profile and, for a partial save, the boxes the file leaves out) and says which of the two happened ("The profile was saved to <file>, but another file wasn't: ..." or "The profile wasn't saved: ..."). [user confirmed 2026-11-23: 3a] [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::profile_save_names_the_unfinished_boxes_and_saves_without_them_only_when_told`, `rs:app::shell::ctl_calls::tests::save_tests::a_failed_save_says_which_boxes_it_took_out_of_the_open_profile`, `rs:ui::main_window::backend::api_save_tests::a_partial_save_says_the_profile_was_saved_and_another_file_was_not`] (was: `profile.save` saved with no unfinished check and said nothing about boxes it dropped)
- **S61** **`program.exit {save?, discard?, without_unfinished?}`** (W, C) closes the program as Quit does (the profile stops, the Device Helper closes, the pipe closes). The answer {exiting: true} is sent first and the program quits after it, so the reply is never lost (the quit is a main-thread job that runs after the connection has answered). Unsaved edits are never lost silently: when the open profile or any shown window (a tool window such as Calibration or Configure module, or the main window's open page or Device mapping editor) has unsaved edits and the call has no `discard: true`, it is `busy` with the text "Unsaved changes in the open profile, "<window title>"; the program is not ended. Save or close them first, or give discard: true to end without saving." naming each, and nothing is saved or closed. `save: true` first saves the open profile as `profile.save` does (History "(by API)", S7; an Untitled profile is `not_ready`, as S20) but never another window's edits, so those still make the call `busy`; `discard: true` quits without saving or asking; both flags together are `bad_args`. The main window's position and size are saved the way every quit saves them (its `aboutToQuit` handler in `Main.qml`, 01 S79), because the quit is the ordinary one. A Run going is stopped first, as Quit does. **`program.restart {save?, discard?, without_unfinished?}`** (W, C) is the same with a restart after the quit (the program starts itself again, from the program, not from a client's shell); it is refused `refused` in test mode ("Test mode doesn't restart: the test starts the program itself.", S50, answer 6a). `save: true` also asks the save's question before it ends (04 S11): while the save would leave unfinished boxes out the call is `busy` with "The program is not ended and the profile wasn't saved: ..." naming each box as `profile.save` does (S20), and nothing is saved, nothing is pruned from the open profile and the program is not ended, unless the call has `without_unfinished: true` (it saves without them, its answer's `left_out` lists them, and it ends) or `discard: true` (it ends without saving). `program.restart` and `qml.debug.start` take the same flag, through the same exit. `without_unfinished` without `save: true`, or together with `discard: true`, is `bad_args` and nothing happens. Every exit answer has `left_out` (empty unless the save left boxes out). [changed 2026-12-24, user: 'approved as recommded' (item 11 of the 07:05 batch list, 07:12: the save and exit rule, aligned with 04 S11); the details beyond it are the lead's call (the `bad_args` combinations, `left_out` in error answers, the partial-save texts and `qml.debug.start`)] (was: `program.exit {save: true}` saved with no unfinished check) [changed 2026-12-24, user: "approved as recommended" (question 33 a), aligns the API with the user's 04 S11] [test: `rs:app::shell::ctl_calls::tests::save_tests::program_exit_with_save_names_the_unfinished_boxes_first`, `rs:app::shell::ctl_calls::tests::save_tests::program_exit_busy_on_unfinished_boxes_keeps_all_four_in_the_open_profile`, `rs:app::shell::ctl_calls::tests::save_tests::without_unfinished_without_save_or_with_discard_is_bad_args`] Both log a Warning line "... by API". [user 2026-12-19, "what about program exit? we have been needing that one", answer 6a; answer 2a 2026-12-19: busy naming the windows, discard to override, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::the_program_calls_answer_and_check_before_quitting`, `rs:ui_shim::window_tools_ffi::tests::a_window_with_unsaved_work_is_named`; live check after the batch build with gremlin-ctl on the test copy] Inside `api.batch` (S66) `program.exit` and `program.restart` are allowed only as the batch's last call, anywhere earlier is `bad_args`; the quit starts after the batch's answer has been written, as for a single call (answer Q6), with no timer: the quit is a job that runs after the answer (`CallSpec::ends_program`, `after_answer`/`answered` in `core/src/control.rs`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] While the update window is converting files (16 S294), `program.exit` is `busy` even with `discard: true`, with the text "The files are being converted.", and the program is not ended. [changed 2026-12-24, user: "approved as recommended" (05:47)]
- **S134** **`qml.debug.status`** (R) answers whether the QML debug server is on, its services, its connection and who asked. **`qml.debug.start {services?, transport?, save?, discard?, without_unfinished?}`** (W, C) restarts the program with the server on (the same checks for unsaved work as `program.restart`); refused in test mode. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `qml.debug.start` gains `now` (S157), allowed in a test copy (setting 35); the restart form stays refused in test mode.
- **S157** **QML debug server in a running copy.** If the copy was started with `--qml-debug-ready` (off by default; setting 14), `qml.debug.start {now: true, services?}` (still W, C: it needs `confirm: true`) starts the QML debug server in that running copy without a restart. It listens on 127.0.0.1 only and is shown as in 01 S220. Without the flag, `now` is refused. In a test copy, `now` is allowed; the restart form stays refused in test mode (setting 35). Unverified, checked first on a test copy: whether the start needs a Qt internal header (today's restart start uses only Qt's public `QQmlDebuggingEnabler`; the list's note says an internal header), and which services cannot see objects made before the start. The answer names those services from that check, and if an internal header is needed, a guard test names it for Qt upgrades. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::qml_debug_calls::tests::*, rs:app::qml_debug::tests::*, test_future_calls.py]

### qml.debug.status

Whether the QML debug server is on, its services, its connection and who asked (13 S134).

- MCP tool: `gremlin_qml_debug_status`
- Example: `gremlin-ctl call qml.debug.status`

No arguments.

**Answer (MCP description):** Whether the QML debug server is on, its services, its connection (address), who asked and since when.

**Spec:**

- **S134** **`qml.debug.status`** (R) answers whether the QML debug server is on, its services, its connection and who asked. **`qml.debug.start {services?, transport?, save?, discard?, without_unfinished?}`** (W, C) restarts the program with the server on (the same checks for unsaved work as `program.restart`); refused in test mode. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `qml.debug.start` gains `now` (S157), allowed in a test copy (setting 35); the restart form stays refused in test mode.

### qml.objects

QML objects made, ended and alive by type and file since the mark {mark?, since?, top?}; mark: true sets the mark. Needs the census on (Memory › QML objects selected with Tracing on, or --qml-census).

- MCP tool: `gremlin_qml_objects`
- Example: `gremlin-ctl call qml.objects`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `mark` | bool | no | true: set the mark (every count starts again). |
| `since` | bool | no | true: the counts since the mark (also the default). |
| `top` | int, 1..200 | no | How many types, most first (20 if not given). |

**Answer (MCP description):** QML objects made, ended and alive by type and by the QML file that made them, since the mark. Needs the census: select Memory > QML objects with tracing on, or start the program with --qml-census; otherwise not_ready.

**Spec:**

- **S133** **`qml.objects {mark?, since?, top?}`** (R) sets a mark or answers QML objects made, ended and alive by type and file since the mark (01 S218). **`qml.objects.now {top?}`** (R) counts every QML object that exists now, with no mark and no restart. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### qml.objects.now

Every QML object that exists now, counted by type and file in all windows and the engines' root objects {top?}; no mark, no restart, works with the census off.

- MCP tool: `gremlin_qml_objects_now`
- Example: `gremlin-ctl call qml.objects.now`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `top` | int, 1..200 | no | How many types, most first (20 if not given). |

**Answer (MCP description):** Every QML object that exists now, counted by type and file, in every window; no mark, no census and no restart needed.

**Spec:**

- **S133** **`qml.objects {mark?, since?, top?}`** (R) sets a mark or answers QML objects made, ended and alive by type and file since the mark (01 S218). **`qml.objects.now {top?}`** (R) counts every QML object that exists now, with no mark and no restart. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written]

### qt.log

Qt's own messages (QML warnings, binding loops) since the program started or since a marker {after?}: lines, next, first (13 S54).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call qt.log`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | A marker: the next an earlier answer gave (0 or none: from the start). |

**Spec:**

- **S54** **`qt.log {after?}`** (D-CTL-API-ADDITIONS, Rust program; not main-thread, not test-mode-only): answers {lines, next, first}: the lines Qt wrote (QML warnings, binding loops, plugin errors; the lines `logs/qt.log` gets, each with its time stamp, including the capture marker line) since the program started, or since the marker `after` (a `next` an earlier answer gave, 0 for all), so a test need not read the file. `next` is the marker for the next call; `first` is the marker of the oldest line still kept (the program keeps the last 20,000 lines in memory; an `after` older than that gives the oldest ones kept). A call before the capture is installed answers no lines. Also reachable as `gremlin-ctl call qt.log`; `gremlin-ctl`'s fixed command list is the Python parser's and is not extended. [user 2026-12-13, D-CTL-API-ADDITIONS]
- **S62** **`events.tail {after?, kinds?, limit?}`** (R) reads the program's event feed so a script need not poll: a bounded ring (5,000 entries) of {n, t_ms, kind, data} (`n` the entry's number, `t_ms` its time in milliseconds on the program's clock) filled by the program's own notices (profile changed, modes changed, bindings changed, device names changed, module files changed, config changed), the plugin events (S80), the Run's starts and stops, device plugged and unplugged, and window opened and closed. The answer is {events, next, first} with the same marker meaning as `qt.log` (S54): `after` is a `next` an earlier answer gave (0 for all), `first` is the marker of the oldest event still kept, an older `after` gives the oldest ones kept; `kinds` filters. The ring's owner is in `shell/ctl_calls.rs` (C1's files); the subscribers never hold a lock while they push. [user 2026-12-19, "add all of them, next batch", D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::events::tests::the_ring_keeps_numbers_drops_the_oldest_and_filters_by_kind`, `rs:app::shell::ctl_calls::tests::events_tail_follows_the_notices_and_the_log_marks`] The ring keeps what the program's notice hub publishes, so the missing kinds are added to the code as notice topics the ring keeps: `runStarted`, `runStopped`, `devicePlugged`, `deviceUnplugged`, `windowOpened`, `windowClosed`, and the plugin events `pluginEnabled`, `pluginDisabled`, `pluginNotAnswering`, `pluginNotice` (data {id, name}, and `text` for a notice). The keys are `n` and `t_ms` (the code's), not `seq` and `t`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Kinds and their data: `runStarted` {profile}, `runStopped`, `devicePlugged` / `deviceUnplugged` {guid, name}, `windowOpened` / `windowClosed` {title} (windows are checked every 500 ms), `pluginEnabled` / `pluginDisabled` / `pluginNotAnswering` {id, name}, `pluginNotice` {id, name, text}. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S65** **`log.mark {text?}`** (W, harmless) writes one marker line to the system log ("API: mark <n> <text>") and answers {mark, n, file}: `mark` is the system log's size in bytes just before the line (give it to `log.since` as `after`), `n` the marker's count and `file` the log file's path. **`log.since {after, which?}`** (R) answers the lines of the system or trace log after a marker {lines, next, rotated}; `rotated: true` says the file was replaced and the answer starts from its beginning. Errors are not a separate call (answer 5a, one owner): the existing `log` call gains `which: "errors"`, which answers the Qt log's warning and error lines (`qt.log`'s ring, S54), the system log's Error lines and the Health count (S3) as `health` (null before Health is up), with `next`, the `qt.log` marker (S54), so the Qt part can be followed on. `window.errors` (S81) is the Qt part of the same ring, filtered to QML. [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::log_marks_since_and_the_errors_view`, `rs:app::shell::ctl_calls::log_calls::tests::the_errors_view_keeps_error_lines_and_qt_messages`] `log.since` notices a rotation by the log file itself (its identity), not by its size, and then answers the tail of the rotated file before the new one; `log.mark`'s answer takes the code's shape and the errors view gets the Health count and the marker. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Rotation is noticed by the Windows file id (`gremlin_os_win::file_identity`), kept by `Markers` in `log_calls.rs`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `log.since` gains the search mode (S155).

### redo

Puts back the change undone last {scope}.

- MCP tool: `gremlin_redo`
- Example: `gremlin-ctl call redo`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `scope` | str, one of `api`, `modes`, `library`, `plugin`, `pack`, `search` | no | Whose Undo: api (default, the API's own changes), modes, library, plugin, pack (the last Device Pack import), search. |

**Answer (MCP description):** Redo what gremlin_undo undid in a scope (the API history by default). The answer says cleared or selected when the step changed a vJoy claim.

**Spec:**

- **S70** **Undo.** There is no program-wide Undo stack, so the Undo calls name a scope (answer 7a): **`undo {scope?}`** and **`redo {scope?}`** (W-U), scope `api` (default: the journal of the API's own binding changes, S72, 50 steps, cleared when another profile opens, a new edit clears Redo; built like the plugin Applier's, 15 S9, with Redo), `modes` (Manage Modes' Undo, as its window does), `library` (the Device Library's last change, 10) or `search` (Search's binding fix); each answers {text, remaining_undo, remaining_redo}. A bare `undo` never reaches into a window's own Undo the user is looking at; a page's Undo is not reachable. A step made for another profile, or any step while the profile is running, is refused `not_ready` and kept. **`undo.list {}`** (R) answers each scope's step names. [user 2026-12-19, answer 7a, D-CONTROL-API-1] [test: `rs:app::api_journal::tests::*`, `rs:app::shell::data_calls::tests::undo_scopes`] [kept 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; correction 9), unchanged: the four scopes stay as they are, and the person's own binding edits in the Binding Flow Editor and on the binding pages are not a fifth scope; they are reached only through their window's own actions, S168] The `api` scope's Undo and Redo play a step with the rule of the shared list (16 S91): after a play, a box that nothing in the profile holds goes, so no step leaves a loose box (one owner of the rule, `let_go_of_unheld`) (not built yet: in the box's C chain) [test: to be written]. [changed 2026-12-24, lead's call (same rule, one owner), to be shown to the user] (was: the journal's steps named no rule for a box left loose)
- **S110** **`profile.settings {set?}`** (R; W-U with `set`) reads and changes the open profile's own settings (04): {startup_mode, startup_modes, macro_delay, macro_delay_from_options, options_macro_delay, vjoy_as_input, vjoy_initial_values, vjoy_devices}. `set` takes {startup_mode (a mode or "Last Active"), macro_delay (a number, or null to follow Options), vjoy_as_input {vjoy: bool}, vjoy_initial_values {vjoy: {axis: value}}} in **one Undo step**; the call checks first what the pages silently do (an unknown startup mode would become Last Active and a negative delay is ignored: both `bad_args`; a vJoy device or axis the PC does not have is `bad_args`, 04 S66, S67; an initial value outside -1 to 1 is clamped and the answer says `clamped`). It is refused as the binding writes are (no profile, a Run going, a box's settings dialog with edits not applied: S58 (4)), marks the profile unsaved and never saves. The API's Undo journal (S70) gains a settings step (before and after), so `undo` and `redo` reverse it; a startup mode renamed or removed since falls back as the page falls back. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::settings_round_trip_and_undo`, `rs:app::shell::data_calls::parts_tests::settings_checks_clamp_and_no_change`, `rs:app::shell::data_calls::parts_tests::settings_refused_while_running_or_a_settings_dialog_has_edits`, `rs:app::shell::data_calls::parts_tests::settings_undo_is_refused_while_running_and_kept`, test_control_api_2.py::test_profile_settings_set_then_undo, test_profile_settings_refuses_an_unknown_startup_mode]
- **S168** **The person's own Undo and the API's Undo stay apart.** The person's own binding edits in the Binding Flow Editor and on the four binding pages (one list kept by the profile model, 16 S88) are undone only through their window's own actions: `flowEditor.undo` and `flowEditor.redo` (Edit › Undo and Redo, Ctrl+Z, Ctrl+Y) and the pages' Undo bar's actions as today. The control API's `undo` and `redo` never reach that list (S70); every `bindings.*` write is one step of the API's journal (scope `api`), and undoing a step of one list does not undo a step of the other. While the profile is running `flowEditor.undo` is enabled only when the newest step is a move of boxes (16 S93); otherwise it is `enabled: false` with "The profile is running." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F, correction 9; questions 19, 20)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### run.pause

Pauses the running profile: only always-execute bindings run until run.resume.

- MCP tool: `gremlin_run_pause`
- Example: `gremlin-ctl call run.pause`

No arguments.

**Answer (MCP description):** Pause the actions of the running profile, as the Pause button does. Refused (not_ready) when the profile isn't running.

**Spec:**

- **S67** **Run.** `run.pause {}` and `run.resume {}` (W) pause and resume the actions of the running profile as the toolbar's Pause does; each answers {paused} after the state has changed (the S24 style, bounded); with no Run it is `not_ready`. There is no `run.status`: `state` already carries `run` and `paused` (answer 5a). [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::live_calls::tests::*`, `rs:app::test_mode::live::tests::pause_stops_the_bindings_and_resume_brings_them_back`]

### run.resume

Resumes a paused profile.

- MCP tool: `gremlin_run_resume`
- Example: `gremlin-ctl call run.resume`

No arguments.

**Answer (MCP description):** Resume the actions of a paused profile, as the Pause button does. Refused (not_ready) when the profile isn't running.

**Spec:**

- **S67** **Run.** `run.pause {}` and `run.resume {}` (W) pause and resume the actions of the running profile as the toolbar's Pause does; each answers {paused} after the state has changed (the S24 style, bounded); with no Run it is `not_ready`. There is no `run.status`: `state` already carries `run` and `paused` (answer 5a). [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::live_calls::tests::*`, `rs:app::test_mode::live::tests::pause_stops_the_bindings_and_resume_brings_them_back`]

### run.start

Starts the open profile.

- MCP tool: `gremlin_run_start`
- Example: `gremlin-ctl call run.start`

No arguments.

**Answer (MCP description):** Start running the loaded profile, the same as the Run button. Answers {"run": "running"} only once the profile has started; already running, it answers at once. A profile that fails to start is an error with the program's own reason; no start within 10 s is the error "The profile didn't start within 10 s."

**Spec:**

- **S24** `run start` and `run stop` answer after the Run has started or stopped, never with the state of the moment: run.start answers {"run": "running"} once the Run has started; a Run that fails to start is an error with the program's own message (gremlin-ctl exit 1); run.stop answers {"run": "stopped"} once the Run has stopped. Already in the wanted state, the answer comes at once. The call's limit (10 s, S9) is a safety net: past it the answer is the error "The Run didn't start (stop) within 10 s.", never a state. The wait is on the API's own thread; the program's main thread only receives the request. [user 2026-11-23: yes, D-13-RUN-WAIT] [test: rs:app::shell::profile_calls::tests::run_start_and_stop_go_through_the_windows_activate_gremlin_and_wait_for_its_answer, rs:app::shell::profile_calls::tests::a_run_that_does_not_start_is_the_calls_failure_with_the_programs_heading]
- **S183** **Starting the profile while Preview is on stops Preview first.** `run start` (S24) and every other way of starting the profile, while the Binding Flow Editor's Preview is on, let go of the held controls, end the loops and stop Preview, then start the profile (16 S216). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 57)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

### run.stop

Stops the profile.

- MCP tool: `gremlin_run_stop`
- Example: `gremlin-ctl call run.stop`

No arguments.

**Answer (MCP description):** Stop running the profile. Answers {"run": "stopped"} only once the profile has stopped; already stopped, it answers at once. No stop within 10 s is the error "The profile didn't stop within 10 s."

**Spec:**

- **S24** `run start` and `run stop` answer after the Run has started or stopped, never with the state of the moment: run.start answers {"run": "running"} once the Run has started; a Run that fails to start is an error with the program's own message (gremlin-ctl exit 1); run.stop answers {"run": "stopped"} once the Run has stopped. Already in the wanted state, the answer comes at once. The call's limit (10 s, S9) is a safety net: past it the answer is the error "The Run didn't start (stop) within 10 s.", never a state. The wait is on the API's own thread; the program's main thread only receives the request. [user 2026-11-23: yes, D-13-RUN-WAIT] [test: rs:app::shell::profile_calls::tests::run_start_and_stop_go_through_the_windows_activate_gremlin_and_wait_for_its_answer, rs:app::shell::profile_calls::tests::a_run_that_does_not_start_is_the_calls_failure_with_the_programs_heading]

### screens.list

Every screen {name, x, y, width, height, scale, refresh, primary, windows} with the titles of the program's shown windows on it (13 S142).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call screens.list`

No arguments.

**Spec:**

- **S142** **`window.move {window, x, y | screen}`** and **`window.state {window, state: normal|minimized|maximized|hidden}`** (W; C outside test mode, setting 12) place only the program's own windows. `window.move` keeps the window inside a screen's area, and `hidden` is refused for the main window, with a sentence that says why (setting 40). **`screens.list`** (R) answers each screen as {name, x, y, width, height, scale, refresh, primary, windows}; it is also the facts owner's `screens` section. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:ui::window_plumbing::tools::place::tests::*, rs:app::shell::window_place_calls::tests::*, test_future_calls.py]

### scripts.list

The open profile's scripts and their variables.

- MCP tool: `gremlin_scripts_list`
- Example: `gremlin-ctl call scripts.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `wait_started` | bool | no | Wait (up to 5 s) for scripts that are still starting. |

**Answer (MCP description):** The open profile's scripts with each one's variables, types and values.

**Spec:**

- **S68** **Profile reads.** `profile.state {}` (R, main thread) answers {path, name, saved_on_disk, unsaved, run, paused, mode, modes, edit_locked, settings_open, load_problem, last_save_problem, recovery_offer}; `settings_open` is true while a box's settings dialog has edits not applied (it was `pane_open`; renamed 2026-12-23 with the pane, BINDING-FLOW stage 1); `unsaved` is the exact comparison, not the title's star. `profile.get {part?, keep_unfinished?}` (R) answers one part of the open profile: `summary` (default: devices with their input and binding counts, modes, action count, unfinished actions, scripts, settings), `xml` (the text a Save would write; over about 700 KB it is `too_large` and says to use `profile.export`), `settings` or `scripts`. Neither changes anything. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::data_calls::tests::profile_get_and_state`] `profile.get` gains the `settings` part (the profile's own settings, as `profile.settings` S110 reads them) and the `scripts` part (the scripts as `scripts.list` S111 reads them), as this line says; the code had only `summary` and `xml`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S111** **`scripts.list {}` and `scripts.set {script, set?, add?, remove?, rename?, confirm?}`.** `scripts.list` (R) answers each script {index, name, path, starting, load_error, ok, variables: [{name, description, type, value, valid, optional, range?, options?}]}; a script still starting answers `starting: true` and no variables (`wait: true`, S64, waits for it). Variables are named by script and variable name, never by the session-local handle. `scripts.set` (W; C for add and remove) edits through the Scripts page's own list owner: `set` {variable: value} for the kinds of value a call can carry (bool, int, float, text, a selection's option, a mode); a kind that needs a picker (a physical input, a key, a Logical control, an OSC input) is `bad_args` with a clear text, for now; **`add` {path} and `remove` {path, name} each need `confirm: true`** (answer 2a): adding makes the program load and start the file, which **runs the script's own code** outside a Run, and a removal drops the script's saved variable values and has no Undo; a taken name for `rename` is `refused`. They are refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)), mark the profile unsaved and never save; `set` and `add` are journalled in the API's Undo (S70), `remove` is not, and the answer says which. [user 2026-12-19, answer 2a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::scripts_add_list_remove_with_confirm`, `rs:app::shell::data_calls::parts_tests::scripts_refused_while_running`, `rs:app::shell::data_calls::parts_tests::scripts_set_variables`, test_control_api_2.py::test_scripts_list_reads_and_add_needs_confirm] `scripts.set` gains `rename` in the code (named here but missing), `set`, `add` and `rename` are journalled in the API's Undo (`remove` is not; the lead confirmed rename is journalled too), and it refuses while a box's settings dialog has edits not applied, as this line says. `scripts.list {wait_started}` waits on the API's own thread in short steps, never on the window thread. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### scripts.set

Sets script variables {script, set: {name: value}}, renames a script {script, rename}, or one of add {path} (runs the file's top-level code), remove {path, name}; add and remove need confirm: true. set, rename and add are API Undo steps; remove is not.

- MCP tool: `gremlin_scripts_set`
- Example: `gremlin-ctl call scripts.set`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `add` | str | no | A script file's full path. |
| `confirm` | bool | no | Needed by add and remove. |
| `remove` | object | no | {path, name} of the script to remove. |
| `rename` | str | no | The script's new name (script names it). |
| `script` | any | no | For set: the script's index, or {path, name}. |
| `set` | object | no | {variable name: value}: bool, int, float, string, mode or selection variables. |

**Answer (MCP description):** Change script variables, or add, rename or remove a script. add and remove need confirm true (add runs the file's code; remove drops its saved values and has no Undo). rename gives the script chosen by script a new name. Refused while the profile runs.

**Spec:**

- **S111** **`scripts.list {}` and `scripts.set {script, set?, add?, remove?, rename?, confirm?}`.** `scripts.list` (R) answers each script {index, name, path, starting, load_error, ok, variables: [{name, description, type, value, valid, optional, range?, options?}]}; a script still starting answers `starting: true` and no variables (`wait: true`, S64, waits for it). Variables are named by script and variable name, never by the session-local handle. `scripts.set` (W; C for add and remove) edits through the Scripts page's own list owner: `set` {variable: value} for the kinds of value a call can carry (bool, int, float, text, a selection's option, a mode); a kind that needs a picker (a physical input, a key, a Logical control, an OSC input) is `bad_args` with a clear text, for now; **`add` {path} and `remove` {path, name} each need `confirm: true`** (answer 2a): adding makes the program load and start the file, which **runs the script's own code** outside a Run, and a removal drops the script's saved variable values and has no Undo; a taken name for `rename` is `refused`. They are refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)), mark the profile unsaved and never save; `set` and `add` are journalled in the API's Undo (S70), `remove` is not, and the answer says which. [user 2026-12-19, answer 2a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::scripts_add_list_remove_with_confirm`, `rs:app::shell::data_calls::parts_tests::scripts_refused_while_running`, `rs:app::shell::data_calls::parts_tests::scripts_set_variables`, test_control_api_2.py::test_scripts_list_reads_and_add_needs_confirm] `scripts.set` gains `rename` in the code (named here but missing), `set`, `add` and `rename` are journalled in the API's Undo (`remove` is not; the lead confirmed rename is journalled too), and it refuses while a box's settings dialog has edits not applied, as this line says. `scripts.list {wait_started}` waits on the API's own thread in short steps, never on the window thread. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### search.query

Searches the Search index {query, case?, word?, regex?, source?, limit?}.

- MCP tool: `gremlin_search_query`
- Example: `gremlin-ctl call search.query '{"query": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `case` | bool | no | Match case. |
| `limit` | int, 1..500 | no | How many rows (100 if not given). |
| `query` | str | yes | The text, as typed in Search. |
| `regex` | bool | no | A regular expression. |
| `source` | str, one of `all`, `open`, `profile`, `library` | no | all (default), open, profile or library. |
| `word` | bool | no | Whole words. |

**Answer (MCP description):** Search the open profile, profiles or Library as the Search window does.

**Spec:**

- **S74** **Health, History, Search** (R unless said). `health.list {check?, limit?}` answers the Health findings of the open profile, each with its binding, check, label, detail and fix (`check` also takes `loop`: **Loop without a Wait box**, whose `fix` is "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."); while Search is still reading the answer is `not_ready`, never an empty list. `history.list {area?, limit?, offset?, since?}` answers the entries newest first {id, at, area, title, by, can_restore_before, can_restore_after, danger}. `history.restore {id, which, outside_ok?, discard?}` (W, C) restores through History's own path (it writes its own entry and is its own Undo); it asks as the window does: a question answer comes back as `refused` carrying the sentence, and the client calls again with `outside_ok: true`; a restore that would replace unsaved work needs `discard: true`; and an entry that touches the switch **Allow control from other programs** (or any other setting `option.set` refuses, S19) is refused `refused` (answer 9a), so the API can never turn control on or off. `search.query {query, case?, word?, regex?, source?, limit?}` answers the rows Search's own query gives, with its status {ready or reading, done, total}; a bad pattern is `bad_args` with the parser's text. [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: planned, `rs:app::shell::info_calls::tests::*`] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 39)] (not built yet: BINDING-FLOW stage 1) (was: no `loop` check) [changed 2026-12-24, user: "approved as recommended" (loop fix text a)] (was: the loop's `fix` was "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.")

### session.record

Records the input events, control calls and window actions, with their times, into one JSON-lines file in the data folder's diagnostics folder {start: true | stop: true}: from start to stop or for at most 30 minutes. Outside test mode Keyboard events are not recorded. The file's first line says that it holds what was pressed; it is never added to Save Diagnostics, and the newest 5 recordings are kept.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call session.record`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `start` | bool | no | true: start a recording. |
| `stop` | bool | no | true: stop the running recording. |

### session.replay

Replays a recording {path, expect?, tolerance_ms?, confirm?}, or reads the background replay {status: true}. In test mode exactly (inputs through test.send_input, with the recorded control calls and window actions), answering when done; with expect (JSON lines of {t_ms, output, value}, t_ms counted from the first replayed input) it compares the outputs from the first replayed input on, value changes only (a write of the value an output already has is left out), in order and value, each time within tolerance_ms (default 10; 0 is exact), and answers the first difference and the tolerance used, or writes that file from this replay's outputs when it does not exist yet. Outside test mode it needs confirm: true and the profile running, replays the input events only, through input.simulate, in the background: it answers at once, and status: true (wait.until may poll it) follows it to the end. Every button, hat and key it left pressed is let go at the end, at a stop and on any error.

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call session.replay`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true to go ahead (outside test mode). |
| `expect` | str | no | Test mode: an expectation file's full path; written from this replay's outputs (from the first replayed input on, value changes only) when it does not exist yet. |
| `path` | str | no | The recording's full path (needed unless status). |
| `status` | bool | no | true: only read the background replay (running now, or the last one); no other argument. |
| `tolerance_ms` | int, 0.. | no | Test mode, with expect: how many ms an output's time may differ from the expected time [10]; 0 is exact. |

### settings.flush

Writes the settings file now.

- MCP tool: `gremlin_settings_flush`
- Example: `gremlin-ctl call settings.flush`

No arguments.

**Answer (MCP description):** Write pending setting changes to settings.json now, so a script can read the file.

**Spec:**

- **S76** **Settings, modules, drivers** (R unless said). `settings.get {key?, prefix?}` answers a setting, a group or the list of sections with each value's type, whether Options shows it and its description (it reads settings `option.get` cannot, S19; the switch is readable but never writable, S2). `settings.flush {}` (W, harmless) saves any setting the program has not written to its file yet and answers {flushed, dirty_before}, so a script can read the file. `modules.get {device?}` answers each module (device, name, folder, kind, damaged, its claimed axes, buttons, hats and keys, names, plugged in). `drivers.status {}` answers vJoy, ViGEmBus and HidHide: {key, name, installed, bundled, state: installed, missing or old}; it never installs or changes a driver (there is no `drivers.install`). [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::settings_get_reads_exposed_and_hidden_settings_and_flush_answers`, `rs:app::shell::info_calls::tests::modules_get_reads_the_module_files`, `rs:app::shell::info_calls::tests::drivers_status_lists_the_three_drivers_read_only`]

### settings.get

Reads stored settings {key? | prefix?}, exposed in Options or not.

- MCP tool: `gremlin_settings_get`
- Example: `gremlin-ctl call settings.get`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `key` | str | no | "section/group/name". |
| `prefix` | str | no | List the settings whose key starts with this. |

**Answer (MCP description):** Settings as stored, with type and description. Changing one stays gremlin_option_set.

**Spec:**

- **S76** **Settings, modules, drivers** (R unless said). `settings.get {key?, prefix?}` answers a setting, a group or the list of sections with each value's type, whether Options shows it and its description (it reads settings `option.get` cannot, S19; the switch is readable but never writable, S2). `settings.flush {}` (W, harmless) saves any setting the program has not written to its file yet and answers {flushed, dirty_before}, so a script can read the file. `modules.get {device?}` answers each module (device, name, folder, kind, damaged, its claimed axes, buttons, hats and keys, names, plugged in). `drivers.status {}` answers vJoy, ViGEmBus and HidHide: {key, name, installed, bundled, state: installed, missing or old}; it never installs or changes a driver (there is no `drivers.install`). [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::settings_get_reads_exposed_and_hidden_settings_and_flush_answers`, `rs:app::shell::info_calls::tests::modules_get_reads_the_module_files`, `rs:app::shell::info_calls::tests::drivers_status_lists_the_three_drivers_read_only`]
- **S94** **`options.changed {section?, include_hidden?}`** (R) lists the options whose stored value differs from their default: {changed: [{key, title, section, group, value, default, type}], count, total}, comparing the values as `options.list` shows them (a selection in its words, a path as text, the live values such as Start with Windows through the Options backend). The settings owner (`core/src/config.rs`) now **keeps each option's default** on its `Entry` (answer 11a), set by every `register` call (a new entry and an entry loaded from the file) and not saved to the file, so no per-option list exists in the API and a guard test fails for a registered option with no default of its own type; the same piece later allows a reset. The control switch is left out of `changed` (it is readable in `settings.get` and never writable here, S2) and the keys that are not shown in Options (`global/internal/*`, which can hold a feed address) are listed only with `include_hidden: true`. It runs on the main thread like `options.list`. [user 2026-12-19, answer 11a, D-CONTROL-API-2] [test: `rs:app::shell::options_calls::tests::options_changed_lists_only_what_differs_from_the_default`, `rs:app::shell::options_calls::tests::options_changed_hides_the_hidden_and_never_shows_the_control_switch`, `rs:app::shell::options_calls::tests::options_changed_can_be_narrowed_to_a_section`, `rs:app::shell::options_calls::tests::options_changed_waits_for_the_options_window`, test_control_api_2.py::test_options_changed_lists_an_option_with_its_default]

### ssm.status

Screen Saver Mode's status: the state, its settings, the test countdown, the hold, the Device Helper and how many devices are still switched off.

- MCP tool: `gremlin_ssm_status`
- Example: `gremlin-ctl call ssm.status`

No arguments.

**Answer (MCP description):** Screen Saver Mode's state, settings, countdown and hold, as its window shows them.

**Spec:**

- **S103** **`ssm.status {}` and `ssm.test {action, seconds?}`.** `ssm.status` (R) answers Screen Saver Mode's data (12 S9) in one object: {status (the same object as `state.screen_saver_mode`), settings, running, test_remaining_s, hold, helper, devices: {pending_off}, layer: real|fake}; it returns data, not the window's formatted rows, and reads Windows' idle time and power-plan waits only. `ssm.test {action: start|cancel|now, seconds?}` runs the Test Screen Saver Mode sequence and is **registered in test mode only** (answer 7a, like `osc.send`, S79): the sequence in a normal-mode program switches the real devices off through the elevated Device Helper and powers the real displays off, so outside test mode it is `unknown_call` (S82's rule), and in test mode it ends in the fake Windows layer's recorded actions (`test.set_windows`). A test needs Screen Saver Mode switched on first: Screen Saver Mode is switched on in its own window (Tools, Screen Saver Mode), not by an Options setting, so `option.set` cannot do it; the refusal names that window route (answer Q18). [user 2026-12-19, answer 7a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::ssm_status_reads_and_ssm_test_runs_the_fake_sequence`, `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_ssm_status_reads_and_ssm_test_runs_in_test_mode] `helper` and `devices.pending_off` are added to the code, and `running` is added to this line (the code has it). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### ssm.test

Test mode: Screen Saver Mode's test {action, seconds?, tick?}: start (a countdown), cancel, or now (turn displays off now).

- MCP tool: `gremlin_ssm_test`
- Example: `gremlin-ctl call ssm.test '{"action": "start"}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `action` | str, one of `start`, `cancel`, `now` | yes | start, cancel or now. |
| `seconds` | float, 0..3600 | no | The countdown for start (5 if not given). |
| `tick` | bool | no | true: run one tick of the mode's timer afterwards. |

**Answer (MCP description):** Run Screen Saver Mode's test. Test mode only: refused otherwise, because the real sequence turns the displays off.

**Spec:**

- **S103** **`ssm.status {}` and `ssm.test {action, seconds?}`.** `ssm.status` (R) answers Screen Saver Mode's data (12 S9) in one object: {status (the same object as `state.screen_saver_mode`), settings, running, test_remaining_s, hold, helper, devices: {pending_off}, layer: real|fake}; it returns data, not the window's formatted rows, and reads Windows' idle time and power-plan waits only. `ssm.test {action: start|cancel|now, seconds?}` runs the Test Screen Saver Mode sequence and is **registered in test mode only** (answer 7a, like `osc.send`, S79): the sequence in a normal-mode program switches the real devices off through the elevated Device Helper and powers the real displays off, so outside test mode it is `unknown_call` (S82's rule), and in test mode it ends in the fake Windows layer's recorded actions (`test.set_windows`). A test needs Screen Saver Mode switched on first: Screen Saver Mode is switched on in its own window (Tools, Screen Saver Mode), not by an Options setting, so `option.set` cannot do it; the refusal names that window route (answer Q18). [user 2026-12-19, answer 7a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::ssm_status_reads_and_ssm_test_runs_the_fake_sequence`, `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_ssm_status_reads_and_ssm_test_runs_in_test_mode] `helper` and `devices.pending_off` are added to the code, and `running` is added to this line (the code has it). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S113** **Clients and the guard for batch 2.** Every call above is reachable as `gremlin-ctl call <name> [json]` (S23) and has an MCP tool unless it is a `test.*` call or test mode only (`ssm.test` is exempt in the guard's list, S83); first-class `gremlin-ctl` words are added only for what people type (`trace read`, `support bundle`, `ping`, `help get|search`), following S11. The MCP tools carry the hints of S31 (read only on R calls, destructive on W, W-U and C), a description naming what, when, each argument and each refusal. `control_api_guard.rs` gains the batch 2 call list and keeps failing on a registered call that is missing from this page or has no MCP tool. The batch 1 MCP tools' argument names are checked against the real declared arguments and corrected. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::control_api_guard::the_batch_2_calls_are_registered_documented_and_in_the_mcp_server`, `rs:app::control_api_guard::every_mcp_tool_calls_a_registered_call`, `rs:app::control_api_guard::every_registered_call_has_an_mcp_tool_except_test_calls`] `trace read`, `support bundle`, `ping` and `help get|search` are added to `gremlin-ctl` now (named here but not built), and the MCP server's tools take the new arguments (`wait`, `treat_as`, the renamed ones). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S160** **Select and clear in the names people type.** Action ids, call names, arguments and answer fields that people read or type say **select** / **selected** and **clear** / **cleared** for choosing something with a checkbox, never tick / ticked / untick / tick box (for example the Trace tab's `liveLog.trace.select` and `trace.controls`' `selected`, renamed by the same rule). The names: `copyTo.tick`, `drivers.tick`, `liveLog.trace.tick`, `osc.import.tick`, `resetDevices.tick`, `screenSaver.wake.tick` and `sensitivity.copyTo.tick` become `copyTo.select`, `drivers.select`, `liveLog.trace.select`, `osc.import.select`, `resetDevices.select`, `screenSaver.wake.select` and `sensitivity.copyTo.select`; `library.profiles.tickAll`, `moduleSetup.tickAll` and `osc.import.tickAll` become `library.profiles.selectAll`, `moduleSetup.selectAll` and `osc.import.selectAll`; `osc.import.tickNone` becomes `osc.import.clearAll`; any other answer field or argument named tick or ticked becomes `selected`. The old names go with no aliases (the program is unreleased). Unchanged, being timer ticks: the `tick` argument of `ssm.test` and the plugins' pushed call `tick`. Timer ticks and internal code names keep their words. The call help and the reference change with them. [new 2026-12-23, user: question 3 a ("timer ticks stay"), "the rest are approved" (select / clear; everything people read or type, including the API names, but not internal code names), D-TOUR-2026-12-23 (T21)] (not built yet: tour build wave 2, after wave 1 is merged) [test: py:test/unit/test_checkbox_words.py::test_matcher_flags_tick_words_for_checkboxes, py:test/unit/test_checkbox_words.py::test_no_tick_or_profile_running_words_in_reader_text, test_checkbox_words.py::test_the_old_tick_action_ids_are_gone, test_checkbox_words.py::test_the_rust_strings_have_no_tick_words, test_checkbox_words.py::test_matcher_reads_rust_and_mcp_strings]

### state

Version, profile, whether the profile is running, mode, tracing, Health count.

- MCP tool: `gremlin_state`
- Example: `gremlin-ctl call state`

No arguments.

**Answer (MCP description):** Overall state of the running program: version, running profile, mode, tracing on or off, Health count (bindings with a problem), Screen Saver Mode state and wake counts. Use it first to check the program is reachable and what it is doing.

**Spec:**

- **S59** **Waits never block other calls** (answer 1a; changes S9's "one call at a time"). `wait.until`, `wait.idle`, `window.wait` and a call's `wait: true` flag (S64) wait on the API's own thread in real time, never the program's fake clock, in short steps (about 50 ms): each step is one short read (on the main thread where the answer lives in a Qt window or the profile) or one read of an event ring; between steps the call lets go of the API, so another caller's `state`, `log`, `program.exit` and the rest run at once, from the same client or another. A wait is bounded: its `timeout_s` (default 10, at most 30) is also its call limit, one limit covering everything (S9, S28); when it runs out the answer is the `timeout` error naming what it last saw, never a hang and never a late action. A wait takes no action: it only reads. Everything else stays one at a time. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:core::control::tests::a_waiting_call_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`] `window.wait` is declared a waiting call like the others (it lets other calls run), its limit is 30 s at most, and each look is clipped to the time that is left, so the call never runs past its limit. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S63** **`wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?, interval_ms?}`** (R) waits (S59) until a small declarative condition holds on a read call: `what` is the name of a call that only reads (`state`, `window.list`, `events.tail`, `outputs.recent`, ...; a call that isn't one is `refused`, an unknown name `unknown_call`), polled with `args` every `interval_ms` (default 50) without its log line; `field` is a dotted path into the result (numbers index lists; none: the whole result). The condition is `equals` (the value is that), `not_equals`, or `exists` (true: the path is present; false: absent); none given: the value is truthy, e.g. `{what: "state", field: "run", equals: "running"}`. No expressions. The answer is {met: true, waited_ms, value}; the limit passing (`timeout_s`, default 10, at most 30) is the `timeout` error whose text says what was last read. gremlin-ctl: `wait until state FIELD VALUE [SECONDS]` makes the `state` form; the other conditions are made with `call wait.until '{...}'`. [decision 2026-12-19: the code's design stands over the first draft's state/event/window/setting/output kinds] **`wait.idle {timeout_s?}`** (R) waits until the program has nothing pending on any path a test cares about, in this order, each bounded: the main-thread job queue empty, the input thread's queue empty, the pump caught up, macros settled (S35), keys sent, no window still opening or animating; it answers {idle: true, waited_ms}. In normal mode only the parts that exist are checked. Neither takes an action. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_idle_the_wait_flag_and_the_batch`]
- **S67** **Run.** `run.pause {}` and `run.resume {}` (W) pause and resume the actions of the running profile as the toolbar's Pause does; each answers {paused} after the state has changed (the S24 style, bounded); with no Run it is `not_ready`. There is no `run.status`: `state` already carries `run` and `paused` (answer 5a). [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::live_calls::tests::*`, `rs:app::test_mode::live::tests::pause_stops_the_bindings_and_resume_brings_them_back`]
- **S140** **`crash.list {limit?}`** (R) answers, newest first, the crash dumps (`crash-*.dmp` in the logs folder, name, time, size), the lines of `crash.log`, the panic lines in system.log, and the on-request dumps in the diagnostics folder (S156). `state` gains `previous_exit` {clean, last_start, dump?, crash_line?} (01 S233), read from the same places. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::crash_calls::tests::*, test_future_calls.py] [changed 2026-12-23, D-TOUR-2026-12-23 (T28)] It also reads crash.log's older copies (01 S249), and lists only the crash dumps still kept (the newest N, 01 S248). (written 2026-12-23: tour build wave 1, LOGS-CORE, branch tour/logs-core; built at the batch build) [test: rs:app::previous_run::tests::the_lists_take_the_older_copies_too]
- **S190** **Editing a value in place is declared** (16 S324, S329-S334; the calls and answers are the Stage 2 contract's section 4, `E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-binding-flow-edit-on-chart-contract.md`). Each id is a window action declared in QML (S119); a click, a key and `action.run` run one function. A box is named as S170 says (its id, or a label one box has); a value by its declared `key` (the box's own list of values; a key the box lacks is `bad_args` listing its keys). `flowEditor.box.value.edit {box, value?}` (a click on a value, F2; with `value` left out the box's first) opens the editor on screen and answers `{ran: true, result: {value, editor: "list"/"number"/"text"/"card", text, shared?: {item, name, usedBy}}}`; a value that is only a summary (a card) opens the box settings window as `flowEditor.box.edit` does; it is `enabled: false` with "The profile is running." while the profile runs. `flowEditor.box.value.choices {box, value}` answers `{ran: true, result: {choices: [{value, text, note, state, tip, selected}]}}` for a list value (`state` is normal, used, notClaimed or new; `bad_args` for a value that is not a list) and changes nothing. `flowEditor.box.value.check {box, value, text}` answers `{ran: true, result: {ok: true}}` or `{ok: false, reason}` and changes nothing. `flowEditor.box.value.set {box, value, to, confirm?}` (`to` the typed text, a number or a choice's `value`; `box` may be a control box, named by its start's id; `confirm: true` is a yes to the 05 S46 question of a control box's Treat as that removes connections) keeps the value as one Undo step named "Edit <box>: <label>" (a shared item "Edit <item>: <label>", a control box "Edit <control>: <label>"); a value that is as it was answers `{ran: true}` and makes no step (05 S24); a refusal answers `{ran: false, reason}` with the owner's own sentence (a vJoy button the output module doesn't claim: its tooltip, 16 S328; a bad port: the port's sentence; a Treat as without `confirm`: the 05 S46 question's text; a control box whose own window is open: "The control's settings are open."); it is `enabled: false` with "The profile is running." while the profile runs. `flowEditor.box.value.cancel` closes the open editor and changes nothing; with none open it answers `{ran: false, reason: "No box's value is open."}`. `flowEditor.box.ok` and `flowEditor.box.cancel` stay the box settings window's own (S174). [new 2026-12-24, lead's call (the ids, arguments and answers are the contract's, built on the user's 08:55 answers that every box is edited in place, 16 S324; the user was not asked the ids; the words "No box's value is open." [words approved 2026-12-24 ~11:00, words round W63] and "The control's settings are open." [words approved 2026-12-24 ~11:00, words round W61] are new)] (not built yet: BINDING-FLOW stage 2, edit on the chart) [test: to be written] Not written yet, waiting for the user's answers to questions 3 and 4 of the contract: the calls for the several-box window (`flowEditor.boxes.edit`, `flowEditor.boxes.set`, 16 S83) and a `to` for New Mode… (16 S331). Touches: S119, S170, S174, S175, 16 S324.

### support.bundle

Saves the Save Diagnostics zip {name?, include_profile?, confirm?} into the program's data folder, diagnostics subfolder, never over an existing file. No profile unless include_profile with confirm: true (it is the open profile as it is now, unsaved changes included). The Windows user name and the computer name are replaced by <user name> and <computer name>, and the user's folder, the data folder and the Device Library folder by <user folder>, <data folder> and <Device Library folder>; nothing else is removed (settings and logs may hold file names). The answer gives the privacy check's counts per kind, with file and line, never the matched text. privacy is null when the check could not run.

- MCP tool: `gremlin_support_bundle`
- Example: `gremlin-ctl call support.bundle`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true to put the profile in. |
| `include_profile` | bool | no | true: the open profile goes in the zip. |
| `name` | str | no | The file name, ending .zip (default: the Save Diagnostics name). |

**Answer (MCP description):** Write the diagnostics zip (logs, settings, versions; your user name replaced by <user name>, and your user, data and Device Library folders by <user folder>, <data folder> and <Device Library folder>), as Help > Save Diagnostics does. The profile goes in only with include_profile and confirm true. An existing file is refused unless overwrite is true.

**Spec:**

- **S93** **`support.bundle {name?, include_profile?, confirm?}`** (W; C for the profile) writes the **Save Diagnostics** zip (01 S132) through the one owner the Help menu uses (`os_win/src/diagnostics.rs` over the diagnostics backend; no second copy of its rules) and answers {path, bytes, files, profile_included, profile, scrubbed, text}; `privacy` is null when the check could not run [changed 2026-12-23, FX-API-DOCS, CA-5 (b); rule 2 answered 2026-12-23, question 44 a, below]. Rules (answer 10a): (1) the zip is exactly what the menu writes, the same files and the same scrub of the Windows user name to `<user name>` and, from 2026-12-21 (user, question 33 j), of the user's folder, the data folder and the Library folder to `<user folder>`, `<data folder>` and `<Device Library folder>` in every text file (01 S132); nothing else is removed, and the call's sentence says so (the settings file with its paths and the logs are in it). The Save Diagnostics dialog and the call's description say it in one sentence: "This saves one zip to send with a problem report. Select what goes in it. Your user name is replaced by <user name>, and your user, data and Device Library folders by <user folder>, <data folder> and <Device Library folder>." [changed 2026-12-21, user, 20 a #6; the zip's own tokens are unchanged] [user 2026-12-21, questions 44, 45 a] (2) **No profile** unless `include_profile: true`, which also needs `confirm: true` (a profile is the user's work); the profile is always the open profile as it is now, unsaved changes included [changed 2026-12-23, user: 'all 50 questions approved as recommended' (after-checkpoint question 44 a)] (was: the answer says whether the profile is the open one with its unsaved changes or the saved file). (3) It is always written to the `diagnostics` folder inside the program's data folder (not the Desktop, which the menu uses for a person), under `name` (a file name ending in `.zip`, default the menu's own file name; a name Windows forbids, such as CON or NUL, is `refused`); **never over an existing file** (`refused`, give another name; there is no `overwrite`); in test mode the folder must lie inside the test home. (4) The collection runs on the main thread in one hop and the zip is written on the API's thread (a waiting call, S59); a failure answers `failed` with the program's own "Diagnostics not saved." text. It sends nothing anywhere. [user 2026-12-19, answer 10a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::support_bundle_writes_one_zip_safely`, `rs:app::shell::diag_calls::tests::support_bundle_stays_inside_the_test_home`, test_control_api_2.py::test_support_bundle_writes_a_zip_and_never_over_a_file, test_support_bundle_with_the_profile_needs_confirm] The arguments are the code's: `name` only, no `path` or `overwrite`, and `scrubbed` is a sentence saying what was replaced. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] rule (1)'s "nothing else is removed" gains the computer name (01 S238), and the answer gains the privacy check's counts per kind, with file and line number, never the matched text (01 S240). [changed 2026-12-23, SAVE-FIX, Spec: 13 S93; 01 S240] The call reads each text once and writes what it checked (`DiagnosticsBackend::save_bundle`): its `files` and privacy counts describe the zip it wrote, so lines a log gains meanwhile are in its counts; the separate file list and privacy check are gone. [test: `rs:app::shell::diag_calls::bundle::tests::bundle_counts_describe_the_zip_it_wrote`]
- **S113** **Clients and the guard for batch 2.** Every call above is reachable as `gremlin-ctl call <name> [json]` (S23) and has an MCP tool unless it is a `test.*` call or test mode only (`ssm.test` is exempt in the guard's list, S83); first-class `gremlin-ctl` words are added only for what people type (`trace read`, `support bundle`, `ping`, `help get|search`), following S11. The MCP tools carry the hints of S31 (read only on R calls, destructive on W, W-U and C), a description naming what, when, each argument and each refusal. `control_api_guard.rs` gains the batch 2 call list and keeps failing on a registered call that is missing from this page or has no MCP tool. The batch 1 MCP tools' argument names are checked against the real declared arguments and corrected. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::control_api_guard::the_batch_2_calls_are_registered_documented_and_in_the_mcp_server`, `rs:app::control_api_guard::every_mcp_tool_calls_a_registered_call`, `rs:app::control_api_guard::every_registered_call_has_an_mcp_tool_except_test_calls`] `trace read`, `support bundle`, `ping` and `help get|search` are added to `gremlin-ctl` now (named here but not built), and the MCP server's tools take the new arguments (`wait`, `treat_as`, the renamed ones). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### test.animations

Test mode: QML animations finish at once (default) or run again {off?}; set when the program starts.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.animations`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `off` | bool | no | true (default): finish them; false: run them |

**Spec:**

- **S45** **`test.clipboard {text?}`** (W11, test mode only, S32): the program's clipboard in test mode is the off-screen window system's own, kept inside the program; the call reads its text, or sets it when `text` is given, and answers {text}. Before anything it checks that the window system is the off-screen one; on any other the call is `refused` ("The clipboard tool works only on the off-screen window system.") and the PC's clipboard is never read, cleared or written (QT TEST PLATFORM rule, incident 2026-12-12). Its test-mode sibling `test.animations {off?}` makes QML animations finish at once (default) or run again; it is test-mode only and has no MCP tool. [user 2026-12-12, D-RUST-J-WINDOW-TOOLS] Qt's own animations (menu, combo and tooltip fades; user 3a, 2026-12-19) are switched off from the start in test mode with `test.animations`' switch, next to the QML ones; normal use is unchanged. `QApplication::setEffectEnabled` in `animations_set`; test `rs:ui_shim::window_tools_ffi::tests::the_animation_switch_turns_qt_effects_off_and_back_on`. The same switch takes off the Qt Quick Controls popup enter/exit transitions (Popup, Menu, Dialog, ComboBox and ToolTip popups) and the ScrollBar / ScrollIndicator fades (user 3a, 2026-12-19): on each window walk `fades_off` in `window_tools.cpp` sets each popup's `enter` and `exit` to null and empties each scroll bar's `transitions` (once per control, 190 QML sites so no per-file edit); turning animations on again (`animations_set(false)`, `fades_restore`) puts them back; normal use is unchanged. Tests `rs:ui_shim::window_tools_ffi::tests::test_mode_takes_popup_and_scroll_bar_fades_off`, `animations_on_again_puts_the_fades_back`.

### test.answer_dialog

Test mode: the answer for the next file, folder or print dialog {path | cancel}.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.answer_dialog`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `cancel` | bool | no | true: the dialog is cancelled. |
| `path` | str | no | The full path the dialog answers. |

**Spec:**

- **S48** **`test.answer_dialog {path | cancel}`** (W8, test mode only): queues the answer for the next file, folder or print dialog the program opens: `path` (a full path, S30: a short one is "Give the full path.") or `cancel: true`; exactly one of them (else `bad_args`); answers {answer: the path or "cancel"}. A QML file or folder dialog is answered within 0.1 s of opening (test mode looks for open dialogs every 100 ms; on the off-screen window system nothing reaches the screen): the path becomes its selected file or folder and it is accepted, or it is rejected. The print dialog never opens in test mode: a path prints to that PDF file, a cancel or no answer cancels the print. A dialog with no answer waiting is cancelled and logged ("Test mode: a <kind> dialog was cancelled; no answer was waiting."). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; fields approved by the lead 2026-12-12; built 2026-12-12, CTL-TOOLS] [test: `test/parity_ui/test_test_tools.py::test_a_file_dialog_takes_the_queued_answer_or_is_cancelled`, `::test_answer_dialog_refuses_a_short_path_or_both`, `rs:ui_shim::window_tools_ffi::tests::a_shown_qml_file_dialog_popup_takes_the_queued_answer`]

### test.clipboard

Test mode: reads the program's clipboard, or sets it {text?}; off-screen window system only.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.clipboard`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `text` | str | no | The text to put on it. |

**Spec:**

- **S45** **`test.clipboard {text?}`** (W11, test mode only, S32): the program's clipboard in test mode is the off-screen window system's own, kept inside the program; the call reads its text, or sets it when `text` is given, and answers {text}. Before anything it checks that the window system is the off-screen one; on any other the call is `refused` ("The clipboard tool works only on the off-screen window system.") and the PC's clipboard is never read, cleared or written (QT TEST PLATFORM rule, incident 2026-12-12). Its test-mode sibling `test.animations {off?}` makes QML animations finish at once (default) or run again; it is test-mode only and has no MCP tool. [user 2026-12-12, D-RUST-J-WINDOW-TOOLS] Qt's own animations (menu, combo and tooltip fades; user 3a, 2026-12-19) are switched off from the start in test mode with `test.animations`' switch, next to the QML ones; normal use is unchanged. `QApplication::setEffectEnabled` in `animations_set`; test `rs:ui_shim::window_tools_ffi::tests::the_animation_switch_turns_qt_effects_off_and_back_on`. The same switch takes off the Qt Quick Controls popup enter/exit transitions (Popup, Menu, Dialog, ComboBox and ToolTip popups) and the ScrollBar / ScrollIndicator fades (user 3a, 2026-12-19): on each window walk `fades_off` in `window_tools.cpp` sets each popup's `enter` and `exit` to null and empties each scroll bar's `transitions` (once per control, 190 QML sites so no per-file edit); turning animations on again (`animations_set(false)`, `fades_restore`) puts them back; normal use is unchanged. Tests `rs:ui_shim::window_tools_ffi::tests::test_mode_takes_popup_and_scroll_bar_fades_off`, `animations_on_again_puts_the_fades_back`.

### test.clock.set

Test mode: the wall clock (saved dates, History) reads this time from now on {iso | epoch_ms | real}; timers don't move (test.step_clock moves them).

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.clock.set`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `epoch_ms` | int | no | Milliseconds since 1970-01-01 UTC. |
| `iso` | str | no | A time with its zone, e.g. 2026-03-07T04:05:59Z. |
| `real` | bool | no | true: back to the real time. |

### test.display

Test mode: the System row's handler hears a screen added, removed or changed.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.display '{"change": "added", "screen": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `change` | str, one of `added`, `removed`, `changed` | yes | added, removed or changed. |
| `height` | int, 1..100000 | no | The screen's height in pixels (after the change). |
| `scale` | int, 1..1000 | no | The screen's scale in percent (after the change). |
| `screen` | str | yes | The screen's name, e.g. \\.\DISPLAY2. |
| `width` | int, 1..100000 | no | The screen's width in pixels (after the change). |

### test.fire_timers

Test mode: the window's running QML Timers fire now {window, timer?}.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.fire_timers '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `timer` | str | no | Only the Timer with this objectName. |
| `window` | str | yes | The window's shown title. |

**Spec:**

- **S49** **`test.fire_timers {window, timer?}`** (W12, test mode only): every running QML Timer in the window (or only the one whose objectName is `timer`) fires once now, as if its interval had passed: a one-shot Timer stops, a repeating one starts its interval again. It answers {fired: the number fired}; a named timer that isn't running there is `not_found`. `test.step_clock` (S35) still moves only the program's clock. [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; fields approved by the lead 2026-12-12; built 2026-12-12, CTL-TOOLS] [test: `test/parity_ui/test_test_tools.py::test_timers_fire_on_request`]

### test.log_flood

Test mode: writes lines log lines, spread over seconds when given.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.log_flood '{"lines": 1}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `lines` | int, 1..100000 | yes | How many lines, 1 to 100000. |
| `seconds` | float, 0..60 | no | Spread them over this many seconds (0 to 60); none: at once. |

### test.osc_loopback

Test mode: OSC's listener on 127.0.0.1 with an OS-picked port {on}; the answer is {port} when on, {} when off.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.osc_loopback '{"on": true}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `on` | bool | yes | true: open the port; false: close it. |

**Spec:**

- **S32** **Test mode.** The commands `test.send_input`, `test.read_outputs`, `test.step_clock` and `test.reset` exist only when the program is started in test mode: with `--test-api` on the command line, or with the environment variable `GREMLIN_TEST_API=1`. In test mode the joystick driver (dill), vJoy, ViGEm and key and mouse output are fakes and the real libraries never load; the PC's keyboard and mouse are not hooked; the program's clock is a fake that only `test.step_clock` moves; one fake stick "Test Stick" (6 axes, 64 buttons, 2 hats) and vJoy 1 (more with S114) exist, and the Test Stick has a module in the program's temporary user folder (written at test-mode start, claiming the fake stick's own axes, buttons and hats, so the program lists it as a configured device) [changed 2026-12-13 to follow D-CTL-API-ADDITIONS item 5]; the system log gets a "Test mode: ..." warning. Sound, speech, OSC sends and Run Command launches are recorded by fakes, not performed: nothing plays, speaks, goes on the network or starts on the PC [changed 2026-12-11 to follow D-13-TEST-MODE-RECORDS], except while a test has loopback OSC on (S55): then OSC sends (Send OSC, Feedback, sync reply) are recorded and also go where OSC's file says, to this PC only (S56) [changed 2026-12-13, user: D-OSC-TESTMODE-SENDS]. In normal mode the commands are never registered: a call is answered `unknown_call` and `help` does not list them. In test mode "Allow control from other programs" counts as on for that session only: the saved setting is not changed and a normal start is never affected (user, 2026-12-11). In test mode the second-copy check is skipped, so a test-mode program starts while the user's own copy is open (it uses fake drivers and its own user folder), and OSC (Open Sound Control) is off: nothing listens on the network unless a test turns on loopback OSC with `test.osc_loopback` (S55; user, 2026-12-11, D-13-TEST-MODE-GAPS; loopback: 2026-12-13, D-OSC-TEST-LOOPBACK). They use the same pipe, key and error codes as every other call (S9, S12, S25). [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable, rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode]
- **S55** **`test.osc_loopback {on}`** (test mode only, S32; Rust program only; D-OSC-TEST-LOOPBACK): turns on loopback OSC. `on: true` opens the program's real OSC listener (the one the Monitor, the trace's OSC lines, bound OSC inputs and Feedback use) on 127.0.0.1 with an OS-picked port, whatever the saved OSC settings say (Off, host, port, allowed senders), and answers {port}: the bound port. `on: false` closes the port and answers {}. It is off by default and never opens without the call. Outgoing Send OSC and Feedback go where the profile or OSC's file says (a test points them at its own 127.0.0.1 socket by writing OSC's module file before the start). Outside test mode the call is not registered (`unknown_call`, S32); tests send to 127.0.0.1 only. The listener's owner (`OscManager::open_loopback` / `close_loopback`) also serves OSC test mode, a switch the user turns on in the normal program (09 S178); this call stays test-mode only. [changed 2026-12-13, user: D-AUDIT-Q6-13 item 6, D-OSC-TEST-MODE-WORDING] [user 2026-12-13, D-OSC-TEST-LOOPBACK, approved as recommended, question 5 a] [test: `rs:app::test_mode::tests::runtime_and_pump::osc_loopback_call_opens_and_closes_the_real_port`, `rs:os_win::osc_manager::tests::loopback_opens_a_real_port_in_test_mode_and_closes_it`, `rs:os_win::osc_manager::tests::osc_test_mode_switches_on_and_off_in_the_normal_program`, `rs:app::runtime::tests::normal_modes_path_over_the_fakes_has_no_test_calls_and_control_follows_options`]

### test.panic

Test mode: a panic in a short-lived test thread.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.panic`

No arguments.

### test.paths

Test mode: the folders in use, all inside the test home, and the chosen folders outside it that were not used.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.paths`

No arguments.

**Spec:**

- **S137** **Test-home fence.** In test mode the program refuses a home without the test-home marker, and every data folder is inside the test home: a folder setting outside it falls back to the home and is said once in system.log; a last or recent profile outside it is not opened. `test.paths` answers the folders in use. [new 2026-12-22, user: "approve as recommended" (the 15 settings and this text, 05:52-06:00), D-MEM-TOOLS] [test: to be written] In test mode the Update your files window's suggested zip lies inside the test home, and a zip typed or chosen outside it is refused: **Save Zip and Convert** is greyed with the line "In a test copy the zip must be inside the test home." (16 S283, S284). [changed 2026-12-24, user: "then approved as recommended" (the test-copy zip question, 04:14)] [test: `rs:core::converter::tests::files::a_test_copy_refuses_a_zip_outside_its_home`, `rs:app::converter_host::tests::a_test_copy_never_suggests_a_zip_outside_its_home`, `rs:app::converter_host::tests::a_test_copy_refuses_to_convert_into_a_zip_outside_its_home`]
- **S189** **Test mode: a fake Recycle Bin** (extends S82). In test mode every Recycle Bin move (Delete Old Files, Log Files Clear, a plugin's Remove) goes to a fake bin inside the marked test home (`<test home>\Recycle Bin\<n> <name>`); a path outside the test home is refused, and nothing reaches the real Recycle Bin. The test-mode-only call `test.recycle_bin` lists the paths given, in order; it is not registered outside test mode (`unknown_call`, as `test.paths`). Each move writes one log line "Test mode: to the fake Recycle Bin: <path>". [new 2026-12-24, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; C cleanup F3); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### test.plug

Test mode: plugs in a fake stick {name, axes, buttons, hats, device, settle?}.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.plug '{"axes": 0, "buttons": 0, "hats": 0, "name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `axes` | int, 0..8 | yes | Axes, 0-8. |
| `buttons` | int, 0..128 | yes | Buttons, 0-128. |
| `device` | str | no | The id of a fake stick unplugged before: it comes back. |
| `hats` | int, 0..4 | yes | Hats, 0-4. |
| `name` | str | yes | Its shown name. |
| `settle` | bool | no | true: answer once the program's main thread has followed the change. |

**Spec:**

- **S47** **The test rig** (W7, test mode only): `test.plug {name, axes, buttons, hats}` (axes 0-8, buttons 0-128, hats 0-4) adds a fake stick (DirectInput axes 1 up to `axes`) through the joystick driver's own device-change callback, as a hot plug does, and answers {device: its id, listed} once the program's device list has it (`listed` false if that wait of 5 s ran out); `test.unplug {device}` (id or shown name) removes one the same way (the Test Stick too) and answers {device, listed: false} once it is gone; an unknown device is `not_found`. `test.set_driver {driver, state}` (`hidhide`, `vjoy` or `vigem`; `installed`, `missing` or `old`) makes the driver checks read that state instead of the PC's registry (installed: the bundled version; old: version 0.1; missing: none), in both the Python checks (`gremlin/drivers.py`) and the Rust ones (`gremlin_helper::drivers`, through `gremlin_core::test_drivers`); answers {driver, state}. A test-mode program with no plug call has exactly the S32 rig, and from the start the three fake drivers (vJoy, ViGEmBus, HidHide) are installed, so Tools > Drivers agrees with Xbox Setup, HidHide and Device Information; `test.set_driver` changes one (D-AUDIT-Q6-13). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; fields approved by the lead 2026-12-12; built 2026-12-12, CTL-TOOLS, in both programs' test modes] [test: `test/behaviour/test_test_rig.py`, `rs:app::test_mode::tests::runtime_and_pump::plug_unplug_and_driver_states_through_the_test_calls`, `rs:app::test_mode::tests::runtime_and_pump::the_device_list_has_a_stick_as_soon_as_test_plug_answers`, `rs:app::runtime::tests::a_list_wait_holds_while_an_update_is_half_done_and_ends_at_terminate`, `rs:core::test_drivers::tests::names_states_and_versions`, `rs:app::tool_hosts::tests::test_mode_drivers_have_nothing_and_change_nothing`]
- **S102** **`devices.info {device?}` and `devices.rescan {settle?}`.** `devices.info` (R, main thread) answers what Device Information shows, one row per device: {name, shown_name, guid, vid, pid, axes, axis_ids, buttons, hats, joystick_id, virtual, vjoy_id, twin_name, note, left_out (true when the note is the left-out note), own_pad, plugged}, with the unplugged known devices as in `devices` (S21). **`joystick_id` is `null`**: the Rust device list does not keep the driver's index and nothing is invented (CTL-B2-JOYSTICK-ID). `devices.rescan` (W, no PC change) re-reads the device list through the same update the hot-plug timer runs after its 0.2 s wait, run now with the pending timer cancelled, and answers {before, after, plugged, unplugged, layout_changed}; with `settle: true` it also waits for the device step of `wait.idle`. It runs off the main thread (the update hops to it for settings work), reads the driver's list only and **never resets or restarts a device** (no `pnputil`; a device restart can reboot the PC), and in test mode reads the fake driver so `test.plug` followed by `devices.rescan` is a deterministic hot-plug test. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::devices_info_lists_and_devices_rescan_reads_the_list_again_at_once`, test_control_api_2.py::test_devices_info_and_rescan_read_the_device_list] `twin_name` and the true/false `left_out` are the code's names (the spec had `twin_of` and `left_out_reason`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### test.plug_keyboard

Test mode: plugs in a fake keyboard or mouse {name, kinds} on Screen Saver Mode's Wake PC list.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.plug_keyboard '{"name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `kinds` | str | no | keyboard, mouse or "keyboard, mouse" (default keyboard). |
| `name` | str | yes | The device's name. |

**Spec:**

- **S51** **`test.set_windows {...}`, `test.set_scans {...}` and `test.plug_keyboard {name, kinds}`** (W7, test mode only; Rust program only, Python's test mode has neither): `test.set_windows` sets what Windows reports to Screen Saver Mode: any of `screen_saver_path`, `screen_saver_wait_s`, `display_off_wait_s`, `windows_idle_s`, `display_required`, `screen_saver_running`, `fullscreen_busy`, `locked`, `foreground_program` (the others keep their value; defaults: no screen saver, waits 0, nothing in front); answers all nine readings; an unknown name is `bad_args`. `test.set_scans` sets what the window's Refresh buttons find: `devices` [{name, rate, virtual?, id?}], `requests` [{name, kind, display?, system?, detail?, ignored?, path?}] (Windows' power requests; `display`/`system` give the kinds that decide Programs or System), `set_ignored` `accepted` or `refused` (default refused, with Windows' "Windows didn't get administrator permission. Try again and choose Yes when Windows asks."), `helper` (`refused` only: test mode never starts the Device Helper, so the window shows its refusal), `remembered` [{id, mode `automatic` or `manual`, name?}] (the Devices tab's saved list, written to the window's own setting); answers the counts. `test.plug_keyboard` adds a keyboard, a mouse or both (`kinds` "keyboard", "mouse" or "keyboard, mouse") to the Wake PC list (no Python test tool; Rust-only, SSM-LIST). The mode names no program for a display request (Python's `hold_program` is the full-screen program only), so `test.set_windows` has no `display_request_program`; Python's mode also holds "no wake device" until one device is selected on the Wake PC tab, which the window tests do first. Test mode never reads real HID devices, never runs `powercfg` and never starts an elevated process: the window's scans are these fakes. [user approved 2026-12-12 as a test-only statement (lead question 1, 21:2x); shapes follow `test/parity_ui/ssm_helpers.py`; built 2026-12-12, SSM-FIX] [test: `rs:app::ssm::tests::the_refresh_buttons_in_test_mode_reach_only_the_fake_scans`, `rs:app::test_mode::tests::runtime_and_pump::set_windows_and_set_scans_through_the_test_calls`]

### test.power_event

Test mode: the System row's handler hears the PC sleep or wake.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.power_event '{"event": "sleep"}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `event` | str, one of `sleep`, `wake` | yes | sleep or wake. |

### test.read_outputs

Test mode: vJoy, Xbox pads, keys and mouse input sent {since?}; next is the marker for since.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.read_outputs`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `since` | object | no | An earlier answer's next: only what was sent after it. |

**Spec:**

- **S32** **Test mode.** The commands `test.send_input`, `test.read_outputs`, `test.step_clock` and `test.reset` exist only when the program is started in test mode: with `--test-api` on the command line, or with the environment variable `GREMLIN_TEST_API=1`. In test mode the joystick driver (dill), vJoy, ViGEm and key and mouse output are fakes and the real libraries never load; the PC's keyboard and mouse are not hooked; the program's clock is a fake that only `test.step_clock` moves; one fake stick "Test Stick" (6 axes, 64 buttons, 2 hats) and vJoy 1 (more with S114) exist, and the Test Stick has a module in the program's temporary user folder (written at test-mode start, claiming the fake stick's own axes, buttons and hats, so the program lists it as a configured device) [changed 2026-12-13 to follow D-CTL-API-ADDITIONS item 5]; the system log gets a "Test mode: ..." warning. Sound, speech, OSC sends and Run Command launches are recorded by fakes, not performed: nothing plays, speaks, goes on the network or starts on the PC [changed 2026-12-11 to follow D-13-TEST-MODE-RECORDS], except while a test has loopback OSC on (S55): then OSC sends (Send OSC, Feedback, sync reply) are recorded and also go where OSC's file says, to this PC only (S56) [changed 2026-12-13, user: D-OSC-TESTMODE-SENDS]. In normal mode the commands are never registered: a call is answered `unknown_call` and `help` does not list them. In test mode "Allow control from other programs" counts as on for that session only: the saved setting is not changed and a normal start is never affected (user, 2026-12-11). In test mode the second-copy check is skipped, so a test-mode program starts while the user's own copy is open (it uses fake drivers and its own user folder), and OSC (Open Sound Control) is off: nothing listens on the network unless a test turns on loopback OSC with `test.osc_loopback` (S55; user, 2026-12-11, D-13-TEST-MODE-GAPS; loopback: 2026-12-13, D-OSC-TEST-LOOPBACK). They use the same pipe, key and error codes as every other call (S9, S12, S25). [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable, rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode]
- **S34** **`test.read_outputs`** {} answers the state the fake drivers hold: vJoy per device (owned, axes 1 = X to 8 = SL1 as -1..1, pressed buttons, hats as [x, y]), Xbox pads as their raw report fields, and the keyboard and mouse events sent since the last `test.reset`. From 2026-12-11 (user: "approved" (3a), D-13-VJOY-HISTORY) it also answers each vJoy device's changes since the last `test.reset` in order (axis, button or hat, the new value), so a test can check the exact order of outputs and a repeat press of a button already down. Built 2026-12-11 (Q-VJHIST): field `changes`, a list of {kind, id, value}; `test.reset` puts the sticks at rest before clearing, so the history starts empty. [test: `test/behaviour/test_macro_scheduling.py::test_count_macro_restarts_after_finishing`] Nothing reaches a real vJoy device, Xbox pad, keyboard or mouse. [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::outputs::tests::vjoy_writes_go_through_the_output_module_and_are_kept_in_order, rs:app::outputs::tests::xbox_targets_reach_the_pad_through_the_output_module, rs:app::test_mode::tests::osc_and_options::read_outputs_answers_only_what_came_after_the_marker]
- **S109** **`xbox.pads {}` and `xbox.read {pad}`** (R) read the Xbox output **without ever probing or plugging**: `xbox.pads` answers {driver (installed, missing, old), version, pads: [{pad, label, plugged, slot}], count, output (true / false, 03 S161)} from the output module's pad list (06 D-XBOX-PADS; pad 1 is always on) and the driver state `drivers.status` reads (S76); `xbox.read {pad}` answers the last report the program sent to that pad {plugged, buttons, dpad, left_stick, right_stick, left_trigger, right_trigger, raw}, decoded as `test.read_outputs` decodes it; an unplugged pad answers `plugged: false` and no values, a pad number over the maximum is `bad_args`. It never asks the bus whether it is available and never adds or updates a pad. A real bus keeps only what this program sent (not what a game read), like `vjoy.read`. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::xbox_calls_read_the_pads_and_never_plug_one`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]

### test.read_tray

Test mode: the tray icon's state: shown, tool tip, menu.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.read_tray`

No arguments.

**Spec:**

- **S46** **`test.read_tray {}`** (W13, test mode only): the tray icon's state as the program holds it: {shown, trayed, tooltip, menu: [{text, enabled, checked}]} (the tool tip last set, the menu last shown, separators left out). In test mode on the off-screen window system the tray is made without its Windows icon, its calls recorded (before this an off-screen run had no tray at all), so it adds nothing to the PC's notification area; with no tray the answer is {shown: false, trayed: false, tooltip: "", menu: []}. [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; built 2026-12-12, CTL-TOOLS] [test: `test/parity_ui/test_test_tools.py::test_the_tray_reads_as_shown_with_its_tool_tip`, `rs:ui::window_plumbing::tests::the_tray_reads_its_tool_tip_and_last_menu`]
- **S153** **`tray.set {state: in|out}`** (W; C outside test mode, setting 12) hides the main window to the tray or shows it again, the same way the tray icon's menu does; `in` is refused when no tray icon is shown, with a sentence that says why (setting 40). **`tray.state`** (R) answers {shown, trayed, tooltip} outside test mode too; test mode keeps `test.read_tray` (S46). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::tray_calls::tests::*, test_future_calls.py] When the tray is busy, `tray.set` answers `busy` with "The tray is busy; try again." after a bounded wait. [changed 2026-12-24, user: '2a' (08:22; question 2 of the 08:25 list, recorded in E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-questions-0825.md)] (not built yet: the busy answer) (was: S153 said nothing of a busy tray) [test: to be written]

### test.recycle_bin

Test mode: what the test's Recycle Bin was given, in order, and where each is now (in the test home's Recycle Bin folder); the real Recycle Bin is never used.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.recycle_bin`

No arguments.

**Spec:**

- **S189** **Test mode: a fake Recycle Bin** (extends S82). In test mode every Recycle Bin move (Delete Old Files, Log Files Clear, a plugin's Remove) goes to a fake bin inside the marked test home (`<test home>\Recycle Bin\<n> <name>`); a path outside the test home is refused, and nothing reaches the real Recycle Bin. The test-mode-only call `test.recycle_bin` lists the paths given, in order; it is not registered outside test mode (`unknown_call`, as `test.paths`). Each move writes one log line "Test mode: to the fake Recycle Bin: <path>". [new 2026-12-24, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; C cleanup F3); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### test.reset

Test mode: forgets sent keys and mouse input; fake devices at rest.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.reset`

No arguments.

**Spec:**

- **S32** **Test mode.** The commands `test.send_input`, `test.read_outputs`, `test.step_clock` and `test.reset` exist only when the program is started in test mode: with `--test-api` on the command line, or with the environment variable `GREMLIN_TEST_API=1`. In test mode the joystick driver (dill), vJoy, ViGEm and key and mouse output are fakes and the real libraries never load; the PC's keyboard and mouse are not hooked; the program's clock is a fake that only `test.step_clock` moves; one fake stick "Test Stick" (6 axes, 64 buttons, 2 hats) and vJoy 1 (more with S114) exist, and the Test Stick has a module in the program's temporary user folder (written at test-mode start, claiming the fake stick's own axes, buttons and hats, so the program lists it as a configured device) [changed 2026-12-13 to follow D-CTL-API-ADDITIONS item 5]; the system log gets a "Test mode: ..." warning. Sound, speech, OSC sends and Run Command launches are recorded by fakes, not performed: nothing plays, speaks, goes on the network or starts on the PC [changed 2026-12-11 to follow D-13-TEST-MODE-RECORDS], except while a test has loopback OSC on (S55): then OSC sends (Send OSC, Feedback, sync reply) are recorded and also go where OSC's file says, to this PC only (S56) [changed 2026-12-13, user: D-OSC-TESTMODE-SENDS]. In normal mode the commands are never registered: a call is answered `unknown_call` and `help` does not list them. In test mode "Allow control from other programs" counts as on for that session only: the saved setting is not changed and a normal start is never affected (user, 2026-12-11). In test mode the second-copy check is skipped, so a test-mode program starts while the user's own copy is open (it uses fake drivers and its own user folder), and OSC (Open Sound Control) is off: nothing listens on the network unless a test turns on loopback OSC with `test.osc_loopback` (S55; user, 2026-12-11, D-13-TEST-MODE-GAPS; loopback: 2026-12-13, D-OSC-TEST-LOOPBACK). They use the same pipe, key and error codes as every other call (S9, S12, S25). [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable, rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode]
- **S34** **`test.read_outputs`** {} answers the state the fake drivers hold: vJoy per device (owned, axes 1 = X to 8 = SL1 as -1..1, pressed buttons, hats as [x, y]), Xbox pads as their raw report fields, and the keyboard and mouse events sent since the last `test.reset`. From 2026-12-11 (user: "approved" (3a), D-13-VJOY-HISTORY) it also answers each vJoy device's changes since the last `test.reset` in order (axis, button or hat, the new value), so a test can check the exact order of outputs and a repeat press of a button already down. Built 2026-12-11 (Q-VJHIST): field `changes`, a list of {kind, id, value}; `test.reset` puts the sticks at rest before clearing, so the history starts empty. [test: `test/behaviour/test_macro_scheduling.py::test_count_macro_restarts_after_finishing`] Nothing reaches a real vJoy device, Xbox pad, keyboard or mouse. [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::outputs::tests::vjoy_writes_go_through_the_output_module_and_are_kept_in_order, rs:app::outputs::tests::xbox_targets_reach_the_pad_through_the_output_module, rs:app::test_mode::tests::osc_and_options::read_outputs_answers_only_what_came_after_the_marker]
- **S36** **`test.reset`** {} forgets the keys and mouse input sent and puts the fake vJoy devices, Xbox pads and the Test Stick's inputs (axes 0, buttons up, hats centred) at rest (stick: user, 2026-12-11, D-13-TEST-MODE-GAPS), so the next test starts from a known state. It does not move the clock. [decided 2026-12-11, user approved, D-13-TEST-API] [test: none (partly covered by Rust tests, not yet named; gap: test.reset forgets keys/mouse)]

### test.restore

Test mode: puts a snapshot back {name}: windows closed and the profile stopped first.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.restore '{"name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `name` | str | yes | 1-40 of a-z, 0-9, _ and -. |

### test.send_input

Test mode: a stick input {device, kind, id, value}, as the joystick driver reports it, or a key or mouse button {kind, id, value, extended?}, as the program's hooks hear it.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.send_input '{"id": 1, "kind": "axis", "value": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | no | The device's id or shown name (axis, button, hat). |
| `extended` | bool | no | key: an extended key (right Ctrl, arrows). |
| `id` | int, 1..255 | yes | The input's number; a key's scan code; a mouse button 1-5. |
| `kind` | str, one of `axis`, `button`, `hat`, `key`, `mouse` | yes | axis, button, hat, key or mouse. |
| `value` | any | yes | axis: -1 to 1; button, key, mouse: true or false; hat: [x, y] (-1, 0, 1). |

**Spec:**

- **S32** **Test mode.** The commands `test.send_input`, `test.read_outputs`, `test.step_clock` and `test.reset` exist only when the program is started in test mode: with `--test-api` on the command line, or with the environment variable `GREMLIN_TEST_API=1`. In test mode the joystick driver (dill), vJoy, ViGEm and key and mouse output are fakes and the real libraries never load; the PC's keyboard and mouse are not hooked; the program's clock is a fake that only `test.step_clock` moves; one fake stick "Test Stick" (6 axes, 64 buttons, 2 hats) and vJoy 1 (more with S114) exist, and the Test Stick has a module in the program's temporary user folder (written at test-mode start, claiming the fake stick's own axes, buttons and hats, so the program lists it as a configured device) [changed 2026-12-13 to follow D-CTL-API-ADDITIONS item 5]; the system log gets a "Test mode: ..." warning. Sound, speech, OSC sends and Run Command launches are recorded by fakes, not performed: nothing plays, speaks, goes on the network or starts on the PC [changed 2026-12-11 to follow D-13-TEST-MODE-RECORDS], except while a test has loopback OSC on (S55): then OSC sends (Send OSC, Feedback, sync reply) are recorded and also go where OSC's file says, to this PC only (S56) [changed 2026-12-13, user: D-OSC-TESTMODE-SENDS]. In normal mode the commands are never registered: a call is answered `unknown_call` and `help` does not list them. In test mode "Allow control from other programs" counts as on for that session only: the saved setting is not changed and a normal start is never affected (user, 2026-12-11). In test mode the second-copy check is skipped, so a test-mode program starts while the user's own copy is open (it uses fake drivers and its own user folder), and OSC (Open Sound Control) is off: nothing listens on the network unless a test turns on loopback OSC with `test.osc_loopback` (S55; user, 2026-12-11, D-13-TEST-MODE-GAPS; loopback: 2026-12-13, D-OSC-TEST-LOOPBACK). They use the same pipe, key and error codes as every other call (S9, S12, S25). [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable, rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode]
- **S33** **`test.send_input`** {device, kind, id, value} gives the program one input event through the joystick driver's own callback, the path real hardware takes (06 S100-S105). `device` is the device id or shown name; `kind` is `axis`, `button` or `hat`; `id` is 1-255; an axis id is the device's DirectInput axis number (the Test Stick's axes are 1, 2, 3, 6, 7 and 8; the fake vJoy 1 has all 8 axes, 1-8, from 2026-12-11, a lead decision so macro tests can use axes 4 and 5), and an id the device lacks is `bad_args` (user, 2026-12-11, D-13-TEST-MODE-GAPS); `value` is -1..1 for an axis, true or false for a button, or [x, y] with each -1, 0 or 1 for a hat. The answer {device, raw, handled} comes after the input thread has handled the event (`handled` false if that wait ran out). An unknown device is `not_found`, a bad kind or value is `bad_args`, and nothing listening to the driver yet is `not_ready`. [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::send_input_values_are_checked, rs:app::test_mode::tests::input_thread::input_simulate_goes_through_the_driver_queue_in_arrival_order, rs:app::test_mode::tests::seed_and_hooks::the_pump_thread_hands_each_input_on_before_the_call_answers]
- **S35** **`test.step_clock`** {ms} (0 to 3,600,000) moves the fake clock forward. Threads waiting in the clock's sleep wake, and the program's timers (`threads.thread_timer` / `main_timer`, so every Run timer: Tempo, Double Tap, Smart Toggle, pulse release, vJoy keep-alive) fire when their time comes: in time order (ties: the order they were made), each on the thread that would have run it, and a timer made during the step that comes due within it fires in the same step. The call waits until each woken thread has slept again or ended and each fired timer's function has finished (bounded). A timer of 0 s is not a wait and runs at once as in normal mode (the Load Profile hand-off). Macro Pauses, default delays and repeat delays wait in `clock.wait`, so they follow the fake clock too, and a stop or Stop still ends them at once; a step answers once each woken thread, and each playing macro, waits again or has ended, and `test.send_input` answers once any macro it started has played up to its first wait or ended (`settled` in its answer) (2026-12-11, M-CLOCK). `cancel()` still stops a waiting timer. It answers {elapsed_ms, woken, sleeping, fired, timers, real_time_timers, real_time_kinds}; the last two are empty lists, as no Run timer waits on real time. [decided 2026-12-11, user approved, D-13-TEST-API; gap closed 2026-12-11 (user: "continue with the phases")] [test: rs:app::test_mode::tests::osc_and_options::the_test_runtime_hands_the_program_clock_to_the_fakes, rs:app::test_mode::tests::input_thread::run_timers_fire_on_the_input_thread_and_wait_for_it]
- **S78** **`input.simulate {device, kind, id, value}`** (W) gives the bindings one fake input as the program's input layer would hear it, above the driver and with no hardware touched (answer 3a): allowed in normal mode while a Run is going (without a Run it is `not_ready`), so an agent can try a profile with no stick; it may name any input the profile can bind (a stick, the keyboard, a Logical Device or an OSC input), uses `test.send_input`'s value forms (S33), and the profile's actions run as for real, so the outputs it causes are real outputs of the profile (the user decides what profile runs). It logs a Warning line "... by API" and never reaches the PC's keyboard, mouse or a physical device by itself. [user 2026-12-19, answer 3a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::a_simulated_input_runs_the_bindings_without_the_driver`, `rs:app::shell::live_calls::tests::the_live_calls_answer_through_the_api`]

### test.set_driver

Test mode: a driver's state as the driver checks read it {driver, state}.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.set_driver '{"driver": "hidhide", "state": "installed"}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `driver` | str, one of `hidhide`, `vjoy`, `vigem` | yes | hidhide, vjoy or vigem. |
| `state` | str, one of `installed`, `missing`, `old` | yes | installed, missing or old. |

**Spec:**

- **S47** **The test rig** (W7, test mode only): `test.plug {name, axes, buttons, hats}` (axes 0-8, buttons 0-128, hats 0-4) adds a fake stick (DirectInput axes 1 up to `axes`) through the joystick driver's own device-change callback, as a hot plug does, and answers {device: its id, listed} once the program's device list has it (`listed` false if that wait of 5 s ran out); `test.unplug {device}` (id or shown name) removes one the same way (the Test Stick too) and answers {device, listed: false} once it is gone; an unknown device is `not_found`. `test.set_driver {driver, state}` (`hidhide`, `vjoy` or `vigem`; `installed`, `missing` or `old`) makes the driver checks read that state instead of the PC's registry (installed: the bundled version; old: version 0.1; missing: none), in both the Python checks (`gremlin/drivers.py`) and the Rust ones (`gremlin_helper::drivers`, through `gremlin_core::test_drivers`); answers {driver, state}. A test-mode program with no plug call has exactly the S32 rig, and from the start the three fake drivers (vJoy, ViGEmBus, HidHide) are installed, so Tools > Drivers agrees with Xbox Setup, HidHide and Device Information; `test.set_driver` changes one (D-AUDIT-Q6-13). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; fields approved by the lead 2026-12-12; built 2026-12-12, CTL-TOOLS, in both programs' test modes] [test: `test/behaviour/test_test_rig.py`, `rs:app::test_mode::tests::runtime_and_pump::plug_unplug_and_driver_states_through_the_test_calls`, `rs:app::test_mode::tests::runtime_and_pump::the_device_list_has_a_stick_as_soon_as_test_plug_answers`, `rs:app::runtime::tests::a_list_wait_holds_while_an_update_is_half_done_and_ends_at_terminate`, `rs:core::test_drivers::tests::names_states_and_versions`, `rs:app::tool_hosts::tests::test_mode_drivers_have_nothing_and_change_nothing`]
- **S101** **`hidhide.state {devices?}`** (R) answers HidHide's state **read only** (answer 5a): {installed, in_use, version, cloak: {driver, saved}, mode: {driver, saved}, controls_hidhide, start_automatically, programs: {driver, saved}, hidden: {driver, saved}, hid_devices?: [{name, instance_id, hidden}], last_error, settings_error (added to the code), test_mode_fake}; a value the driver could not give is `null`, never "off". It reads the driver once in one open (HidHide allows one opener at a time) and reports `in_use` instead of failing when HidHide's own window or the 5-second trace watch holds it; it reads the saved setup through getters that write nothing; `devices: true` adds `hid_devices`, the per-device "hidden" check (one heavier HID walk). **There is no call that changes HidHide** (answer 5a): not the cloak, the mode, the program list or the hidden devices; a wrong change hides the user's sticks from the game or from Gremlin and the driver is outside History. In test mode the driver is the in-memory fake, so the answer follows `test.set_driver`. [user 2026-12-19, answer 5a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::hidhide_state_reads_the_driver_and_the_saved_setup_only`, test_control_api_2.py::test_hidhide_state_reads_and_changes_nothing] `hid_devices` is the code's name for the per-device list (the spec had `sticks`); `settings_error` (why the saved setup could not be read, `null` when it could) is added to the code. A hidhide read now holds the program's own HidHide lock while it reads. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### test.set_scans

Test mode: what the Screen Saver Mode window's Refresh buttons find {devices, requests, set_ignored, helper, remembered}.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.set_scans`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `devices` | list | no | [{name, rate, virtual?, id?}]: Refresh Devices' rows. |
| `helper` | str, one of `refused` | no | The Device Helper: refused (test mode never starts it). |
| `remembered` | list | no | [{id, mode, name?}]: the Devices tab's saved rows, mode automatic or manual. |
| `requests` | list | no | [{name, kind, display?, system?, detail?, ignored?, path?}]: Windows' power requests. |
| `set_ignored` | str, one of `accepted`, `refused` | no | Whether Windows lets a program be ignored. |

**Spec:**

- **S51** **`test.set_windows {...}`, `test.set_scans {...}` and `test.plug_keyboard {name, kinds}`** (W7, test mode only; Rust program only, Python's test mode has neither): `test.set_windows` sets what Windows reports to Screen Saver Mode: any of `screen_saver_path`, `screen_saver_wait_s`, `display_off_wait_s`, `windows_idle_s`, `display_required`, `screen_saver_running`, `fullscreen_busy`, `locked`, `foreground_program` (the others keep their value; defaults: no screen saver, waits 0, nothing in front); answers all nine readings; an unknown name is `bad_args`. `test.set_scans` sets what the window's Refresh buttons find: `devices` [{name, rate, virtual?, id?}], `requests` [{name, kind, display?, system?, detail?, ignored?, path?}] (Windows' power requests; `display`/`system` give the kinds that decide Programs or System), `set_ignored` `accepted` or `refused` (default refused, with Windows' "Windows didn't get administrator permission. Try again and choose Yes when Windows asks."), `helper` (`refused` only: test mode never starts the Device Helper, so the window shows its refusal), `remembered` [{id, mode `automatic` or `manual`, name?}] (the Devices tab's saved list, written to the window's own setting); answers the counts. `test.plug_keyboard` adds a keyboard, a mouse or both (`kinds` "keyboard", "mouse" or "keyboard, mouse") to the Wake PC list (no Python test tool; Rust-only, SSM-LIST). The mode names no program for a display request (Python's `hold_program` is the full-screen program only), so `test.set_windows` has no `display_request_program`; Python's mode also holds "no wake device" until one device is selected on the Wake PC tab, which the window tests do first. Test mode never reads real HID devices, never runs `powercfg` and never starts an elevated process: the window's scans are these fakes. [user approved 2026-12-12 as a test-only statement (lead question 1, 21:2x); shapes follow `test/parity_ui/ssm_helpers.py`; built 2026-12-12, SSM-FIX] [test: `rs:app::ssm::tests::the_refresh_buttons_in_test_mode_reach_only_the_fake_scans`, `rs:app::test_mode::tests::runtime_and_pump::set_windows_and_set_scans_through_the_test_calls`]

### test.set_windows

Test mode: what Windows reports to Screen Saver Mode.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.set_windows`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `display_off_wait_s` | int | no | The power plan's display-off time, 0 = never. |
| `display_required` | bool | no | A program keeps the display on. |
| `foreground_program` | str | no | The program in front, a file name. |
| `fullscreen_busy` | bool | no | A full-screen program is in front. |
| `locked` | bool | no | The PC is locked. |
| `screen_saver_path` | str | no | The chosen screen saver file, "" for none. |
| `screen_saver_running` | bool | no | The screen saver is showing. |
| `screen_saver_wait_s` | int | no | Windows' screen saver wait, 0 = none. |
| `windows_idle_s` | float | no | Windows' idle time in seconds. |

**Spec:**

- **S51** **`test.set_windows {...}`, `test.set_scans {...}` and `test.plug_keyboard {name, kinds}`** (W7, test mode only; Rust program only, Python's test mode has neither): `test.set_windows` sets what Windows reports to Screen Saver Mode: any of `screen_saver_path`, `screen_saver_wait_s`, `display_off_wait_s`, `windows_idle_s`, `display_required`, `screen_saver_running`, `fullscreen_busy`, `locked`, `foreground_program` (the others keep their value; defaults: no screen saver, waits 0, nothing in front); answers all nine readings; an unknown name is `bad_args`. `test.set_scans` sets what the window's Refresh buttons find: `devices` [{name, rate, virtual?, id?}], `requests` [{name, kind, display?, system?, detail?, ignored?, path?}] (Windows' power requests; `display`/`system` give the kinds that decide Programs or System), `set_ignored` `accepted` or `refused` (default refused, with Windows' "Windows didn't get administrator permission. Try again and choose Yes when Windows asks."), `helper` (`refused` only: test mode never starts the Device Helper, so the window shows its refusal), `remembered` [{id, mode `automatic` or `manual`, name?}] (the Devices tab's saved list, written to the window's own setting); answers the counts. `test.plug_keyboard` adds a keyboard, a mouse or both (`kinds` "keyboard", "mouse" or "keyboard, mouse") to the Wake PC list (no Python test tool; Rust-only, SSM-LIST). The mode names no program for a display request (Python's `hold_program` is the full-screen program only), so `test.set_windows` has no `display_request_program`; Python's mode also holds "no wake device" until one device is selected on the Wake PC tab, which the window tests do first. Test mode never reads real HID devices, never runs `powercfg` and never starts an elevated process: the window's scans are these fakes. [user approved 2026-12-12 as a test-only statement (lead question 1, 21:2x); shapes follow `test/parity_ui/ssm_helpers.py`; built 2026-12-12, SSM-FIX] [test: `rs:app::ssm::tests::the_refresh_buttons_in_test_mode_reach_only_the_fake_scans`, `rs:app::test_mode::tests::runtime_and_pump::set_windows_and_set_scans_through_the_test_calls`]
- **S103** **`ssm.status {}` and `ssm.test {action, seconds?}`.** `ssm.status` (R) answers Screen Saver Mode's data (12 S9) in one object: {status (the same object as `state.screen_saver_mode`), settings, running, test_remaining_s, hold, helper, devices: {pending_off}, layer: real|fake}; it returns data, not the window's formatted rows, and reads Windows' idle time and power-plan waits only. `ssm.test {action: start|cancel|now, seconds?}` runs the Test Screen Saver Mode sequence and is **registered in test mode only** (answer 7a, like `osc.send`, S79): the sequence in a normal-mode program switches the real devices off through the elevated Device Helper and powers the real displays off, so outside test mode it is `unknown_call` (S82's rule), and in test mode it ends in the fake Windows layer's recorded actions (`test.set_windows`). A test needs Screen Saver Mode switched on first: Screen Saver Mode is switched on in its own window (Tools, Screen Saver Mode), not by an Options setting, so `option.set` cannot do it; the refusal names that window route (answer Q18). [user 2026-12-19, answer 7a, D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::ssm_status_reads_and_ssm_test_runs_the_fake_sequence`, `rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode`, test_control_api_2.py::test_ssm_status_reads_and_ssm_test_runs_in_test_mode] `helper` and `devices.pending_off` are added to the code, and `running` is added to this line (the code has it). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### test.snapshot

Test mode: keeps the test home's program state {name} (settings flushed first).

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.snapshot '{"name": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `name` | str | yes | 1-40 of a-z, 0-9, _ and -. |

### test.stall

Test mode: stalls the window, input or api thread for ms and answers when it is over (the other calls are answered meanwhile).

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.stall '{"ms": 1, "thread": "window"}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `ms` | int, 1..30000 | yes | How long, in milliseconds. |
| `thread` | str, one of `window`, `input`, `api` | yes | window, input or api. |

### test.step_clock

Test mode: moves the program's clock on {ms}.

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.step_clock '{"ms": 0}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `ms` | int, 0..3600000 | yes | Milliseconds. |

**Spec:**

- **S32** **Test mode.** The commands `test.send_input`, `test.read_outputs`, `test.step_clock` and `test.reset` exist only when the program is started in test mode: with `--test-api` on the command line, or with the environment variable `GREMLIN_TEST_API=1`. In test mode the joystick driver (dill), vJoy, ViGEm and key and mouse output are fakes and the real libraries never load; the PC's keyboard and mouse are not hooked; the program's clock is a fake that only `test.step_clock` moves; one fake stick "Test Stick" (6 axes, 64 buttons, 2 hats) and vJoy 1 (more with S114) exist, and the Test Stick has a module in the program's temporary user folder (written at test-mode start, claiming the fake stick's own axes, buttons and hats, so the program lists it as a configured device) [changed 2026-12-13 to follow D-CTL-API-ADDITIONS item 5]; the system log gets a "Test mode: ..." warning. Sound, speech, OSC sends and Run Command launches are recorded by fakes, not performed: nothing plays, speaks, goes on the network or starts on the PC [changed 2026-12-11 to follow D-13-TEST-MODE-RECORDS], except while a test has loopback OSC on (S55): then OSC sends (Send OSC, Feedback, sync reply) are recorded and also go where OSC's file says, to this PC only (S56) [changed 2026-12-13, user: D-OSC-TESTMODE-SENDS]. In normal mode the commands are never registered: a call is answered `unknown_call` and `help` does not list them. In test mode "Allow control from other programs" counts as on for that session only: the saved setting is not changed and a normal start is never affected (user, 2026-12-11). In test mode the second-copy check is skipped, so a test-mode program starts while the user's own copy is open (it uses fake drivers and its own user folder), and OSC (Open Sound Control) is off: nothing listens on the network unless a test turns on loopback OSC with `test.osc_loopback` (S55; user, 2026-12-11, D-13-TEST-MODE-GAPS; loopback: 2026-12-13, D-OSC-TEST-LOOPBACK). They use the same pipe, key and error codes as every other call (S9, S12, S25). [decided 2026-12-11, user approved, D-13-TEST-API] [test: rs:app::test_mode::tests::seed_and_hooks::the_switch_is_the_flag_or_the_variable, rs:app::shell::device_calls::tests::the_device_calls_exist_and_ssm_test_only_in_test_mode]
- **S35** **`test.step_clock`** {ms} (0 to 3,600,000) moves the fake clock forward. Threads waiting in the clock's sleep wake, and the program's timers (`threads.thread_timer` / `main_timer`, so every Run timer: Tempo, Double Tap, Smart Toggle, pulse release, vJoy keep-alive) fire when their time comes: in time order (ties: the order they were made), each on the thread that would have run it, and a timer made during the step that comes due within it fires in the same step. The call waits until each woken thread has slept again or ended and each fired timer's function has finished (bounded). A timer of 0 s is not a wait and runs at once as in normal mode (the Load Profile hand-off). Macro Pauses, default delays and repeat delays wait in `clock.wait`, so they follow the fake clock too, and a stop or Stop still ends them at once; a step answers once each woken thread, and each playing macro, waits again or has ended, and `test.send_input` answers once any macro it started has played up to its first wait or ended (`settled` in its answer) (2026-12-11, M-CLOCK). `cancel()` still stops a waiting timer. It answers {elapsed_ms, woken, sleeping, fired, timers, real_time_timers, real_time_kinds}; the last two are empty lists, as no Run timer waits on real time. [decided 2026-12-11, user approved, D-13-TEST-API; gap closed 2026-12-11 (user: "continue with the phases")] [test: rs:app::test_mode::tests::osc_and_options::the_test_runtime_hands_the_program_clock_to_the_fakes, rs:app::test_mode::tests::input_thread::run_timers_fire_on_the_input_thread_and_wait_for_it]
- **S49** **`test.fire_timers {window, timer?}`** (W12, test mode only): every running QML Timer in the window (or only the one whose objectName is `timer`) fires once now, as if its interval had passed: a one-shot Timer stops, a repeating one starts its interval again. It answers {fired: the number fired}; a named timer that isn't running there is `not_found`. `test.step_clock` (S35) still moves only the program's clock. [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; fields approved by the lead 2026-12-12; built 2026-12-12, CTL-TOOLS] [test: `test/parity_ui/test_test_tools.py::test_timers_fire_on_request`]

### test.unplug

Test mode: unplugs a device {device, settle?} (the Test Stick too).

- MCP tool: none (test mode only)
- Example: `gremlin-ctl call test.unplug '{"device": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | yes | The device's id or shown name. |
| `settle` | bool | no | true: answer once the program's main thread has followed the change. |

**Spec:**

- **S47** **The test rig** (W7, test mode only): `test.plug {name, axes, buttons, hats}` (axes 0-8, buttons 0-128, hats 0-4) adds a fake stick (DirectInput axes 1 up to `axes`) through the joystick driver's own device-change callback, as a hot plug does, and answers {device: its id, listed} once the program's device list has it (`listed` false if that wait of 5 s ran out); `test.unplug {device}` (id or shown name) removes one the same way (the Test Stick too) and answers {device, listed: false} once it is gone; an unknown device is `not_found`. `test.set_driver {driver, state}` (`hidhide`, `vjoy` or `vigem`; `installed`, `missing` or `old`) makes the driver checks read that state instead of the PC's registry (installed: the bundled version; old: version 0.1; missing: none), in both the Python checks (`gremlin/drivers.py`) and the Rust ones (`gremlin_helper::drivers`, through `gremlin_core::test_drivers`); answers {driver, state}. A test-mode program with no plug call has exactly the S32 rig, and from the start the three fake drivers (vJoy, ViGEmBus, HidHide) are installed, so Tools > Drivers agrees with Xbox Setup, HidHide and Device Information; `test.set_driver` changes one (D-AUDIT-Q6-13). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS; fields approved by the lead 2026-12-12; built 2026-12-12, CTL-TOOLS, in both programs' test modes] [test: `test/behaviour/test_test_rig.py`, `rs:app::test_mode::tests::runtime_and_pump::plug_unplug_and_driver_states_through_the_test_calls`, `rs:app::test_mode::tests::runtime_and_pump::the_device_list_has_a_stick_as_soon_as_test_plug_answers`, `rs:app::runtime::tests::a_list_wait_holds_while_an_update_is_half_done_and_ends_at_terminate`, `rs:core::test_drivers::tests::names_states_and_versions`, `rs:app::tool_hosts::tests::test_mode_drivers_have_nothing_and_change_nothing`]

### threads.list

The program's threads and timers now: each thread's processor time, each timer's runs and overruns, the input queue's depth and highest depth, the last 20 threads that ended (with reason and time), the input thread's and the window thread's heartbeats (silent_ms) and how many driver events the input queue dropped (dropped_events). Other threads' beats are not kept; thread stacks are program.stacks.

- MCP tool: `gremlin_threads_list`
- Example: `gremlin-ctl call threads.list`

No arguments.

**Answer (MCP description):** The program's threads (name, thread or timer, alive) and the beats of the input thread and the window thread.

**Spec:**

- **S91** **`threads.list {}`** (R) answers the program's threads and the two beats that exist: {threads: [{name, kind: thread|timer, alive}], count, started_total, input: {running, silent_ms, dropped_events (added to the code)}, window: {silent_ms}, watchdog: {running}} (answer 14a: the input thread's and the window thread's beats now). The names come from the one thread registry the program starts every thread through (`core/src/threads.rs`, a new `Registry::list`); the threads that ended are listed with reason and time (S145). **Not given, and said so in the answer rather than invented:** a beat for any other thread (the queue depth is now given, and thread stacks are `program.stacks`, S154). It reads atomics and short locks on the API's thread. [user 2026-12-19, answer 14a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::threads_list_shows_threads_and_beats`, test_control_api_2.py::test_threads_list_and_ping_tell_busy_from_dead] `dropped_events` is added to the code. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] (was: "a thread that ended is not listed"; "Not in the first version ...: the input thread's queue depth, a beat for any other thread, and thread stacks")
- **S145** **`threads.list` version 2 and `perf.cpu`.** `threads.list` (S91) adds each thread's processor time, each timer's runs and overruns, the input queue's depth and highest depth, and the threads that ended, with reason and time (01 S235). Two S91 sentences change: "a thread that ended is not listed" goes, and the "not in the first version" sentence keeps only "a beat for any other thread" as a stated limit (the queue depth is now given, and thread stacks are `program.stacks`, S154). **`perf.cpu {seconds}`** (R, at most [60] s) answers the busiest threads over that time by processor share, including the program's, Qt's and the drivers' threads. It is a waiting call (S59), so other calls are answered while it measures (setting 39). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:core::threads::counters_tests::*, rs:core::input_thread::queue_tests::*, rs:os_win::thread_times::tests::*, rs:app::shell::diag_calls::threads::tests::*, rs:app::shell::cpu_calls::tests::*, test_future_calls.py]

### trace.controls

What the Trace tab shows {device?}: each connected device with its controls, where each goes, and what is selected; the rows (the Memory and Qt categories rows and their parts, and the API, Redraws, Path, User actions, System, Plugin activity and Files rows among them); the axis rate and keep_on; and the trace file's name and size. Each unplugged device that still has selected controls is listed too (connected false, with last_seen). The size limit is the option logs/trace-max-mb.

- MCP tool: `gremlin_trace_controls`
- Example: `gremlin-ctl call trace.controls`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `device` | str | no | One device's id (guid); none: every device. |

**Answer (MCP description):** The Trace tab's controls: each connected device's axes, buttons and hats with what is selected and where each goes, the Trace rows and the axis rate (the trace file's size is the option logs/trace-max-mb). Each unplugged device that still has selected controls is listed too (connected false, last_seen).

**Spec:**

- **S88** **`trace.controls {device?}`** (R) answers what the Trace tab shows: {devices: [{device, name, connected, all, oos, axes, buttons, hats: [{id, label, selected, goes_to}]}], rows: {each switchable row and whether it is on}, axis_rate, keep_on, file, file_size}; without `device`, every connected device and every unplugged device that still has selected controls (`connected: false`). An unplugged device's entry is {device, name, connected: false, last_seen, all, oos, selected: {axis: [ids], button: [ids], hat: [ids]}} (`last_seen` is when the history last saw it, or null; `selected` is an object of id lists, not a flag per control as for a plugged-in device; T24, the unplugged list rule; `app/src/shell/diag_calls/trace_controls.rs` `absent_json`). `goes_to` is where the control is sent ("vJoy 3 X"), the same text the tab shows. It runs on the main thread (the destinations come from the open profile). Whether a control's `id` is 0 or 1 based is the Trace tab's own selection index, which the call mirrors; the build confirms it before this line is called built (CTL-B2-TRACE-IDS). [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::the_diagnostics_calls_are_registered`] [changed 2026-12-23, D-TOUR-2026-12-23 (T24, T28)] The answer has no `max_mb` (the size is the option `logs/trace-max-mb`, 01 S248). Every device's `name` comes from the one naming rule (02 S151) and is never empty, an unplugged device's included (gap TRACE-CONTROLS-NULL-NAME). (not built yet: tour build wave 1) (was: `max_mb` in the answer; `name: null` for an unplugged device nothing names)
- **S89** **`perf.response {after?, limit?}`** (R) answers the program's **Response Times** as data (answer 9a, first meaning): {measuring, parts: [the selected Response parts], steps: [{n, time, text, warning}], freezes: [...], thresholds: {slow_ms: 100, freeze_ms: 500}}, built from the trace ring's Response lines (S86's cursor and `n`) and the Response rows of `trace.controls`. Response Times (01 S205) measures how long windows, device maps, profile loads and saves, Run start and device steps take (a step of 100 ms or more writes one line) and freezes of the main thread (a gap of 500 ms or more between 250 ms beats); it measures **only while Tracing is on and a Response part is selected** ("off means off"), so the call says `measuring: false` instead of answering an empty list that looks like "fast", and it never selects anything itself (`trace.set` does). It is not an input-to-output delay (that is `perf.latency`, S90). [user 2026-12-19, answer 9a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::perf_response_says_whether_it_measures`, test_control_api_2.py::test_perf_response_says_whether_anything_is_measured] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] the parts list gains the **Calls per window open** and **Startup** parts (01 S229, S230).
- **S160** **Select and clear in the names people type.** Action ids, call names, arguments and answer fields that people read or type say **select** / **selected** and **clear** / **cleared** for choosing something with a checkbox, never tick / ticked / untick / tick box (for example the Trace tab's `liveLog.trace.select` and `trace.controls`' `selected`, renamed by the same rule). The names: `copyTo.tick`, `drivers.tick`, `liveLog.trace.tick`, `osc.import.tick`, `resetDevices.tick`, `screenSaver.wake.tick` and `sensitivity.copyTo.tick` become `copyTo.select`, `drivers.select`, `liveLog.trace.select`, `osc.import.select`, `resetDevices.select`, `screenSaver.wake.select` and `sensitivity.copyTo.select`; `library.profiles.tickAll`, `moduleSetup.tickAll` and `osc.import.tickAll` become `library.profiles.selectAll`, `moduleSetup.selectAll` and `osc.import.selectAll`; `osc.import.tickNone` becomes `osc.import.clearAll`; any other answer field or argument named tick or ticked becomes `selected`. The old names go with no aliases (the program is unreleased). Unchanged, being timer ticks: the `tick` argument of `ssm.test` and the plugins' pushed call `tick`. Timer ticks and internal code names keep their words. The call help and the reference change with them. [new 2026-12-23, user: question 3 a ("timer ticks stay"), "the rest are approved" (select / clear; everything people read or type, including the API names, but not internal code names), D-TOUR-2026-12-23 (T21)] (not built yet: tour build wave 2, after wave 1 is merged) [test: py:test/unit/test_checkbox_words.py::test_matcher_flags_tick_words_for_checkboxes, py:test/unit/test_checkbox_words.py::test_no_tick_or_profile_running_words_in_reader_text, test_checkbox_words.py::test_the_old_tick_action_ids_are_gone, test_checkbox_words.py::test_the_rust_strings_have_no_tick_words, test_checkbox_words.py::test_matcher_reads_rust_and_mcp_strings]

### trace.off

Turns tracing off, or one category {category}.

- MCP tool: `gremlin_trace_off`
- Example: `gremlin-ctl call trace.off`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `category` | str | no | One category (trace.status lists them); none: all of tracing. |

**Answer (MCP description):** Turn tracing off, for one category or (without one) all of them. An unknown category is an error.

**Spec:**

- **S87** **`trace.set {devices?, controls?, oos?, rows?, axis_rate?, keep_on?}`** (W) changes the Trace tab's saved checkboxes and numbers through the Tracer's own setters: `devices` {device id: on} selects every control of a device, `controls` [{device, kind: axis|button|hat, id, on}] selects single controls, `oos` {device id: on} is the Out-of-step check, `rows` {row name: on} the rows `trace.on` already names (S10: `hidhide`, `screen-saver-mode`, `window`, `timing`, `osc`, `osc/<area>`, `response-times`, `response-times/<part>`), `axis_rate` (0.1 to 50) and `keep_on` (the trace file's size is the option `logs/trace-max-mb`, S87's changed line below). The request is checked whole before anything is applied (an unknown device is `not_found`, an unknown row `bad_args` naming the rows, a number out of range `bad_args` carrying the program's own range text), then applied in the order devices, controls, oos, rows, numbers, keep_on; the answer is the read-back of S88 for what changed. It runs on the main thread (the Tracer's change hooks reach Qt). It never switches tracing on or off (`trace.on` and `trace.off` own that, so the red debug mode stays the user's); `keep_on` changes whether tracing starts with the program, which the call's sentence says. **No History entry is written** (answer 13a: the Trace tab's checkboxes are not History entries, and History is configuration only); the call is in the system log by S8 like every call. In test mode it writes the test home's settings only. [user 2026-12-19, answer 13a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_set_ticks_and_reads_back_all_or_nothing`, test_control_api_2.py::test_trace_set_refuses_a_number_out_of_range] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `rows` names the new Trace rows and checkboxes (01 S225). [changed 2026-12-23, user: "approved" (a for all five: `trace.set` loses `max_mb`, the trace size an ordinary option), a (T23: "the screen must be live: any change shows at once"), D-TOUR-2026-12-23 (T23, T28)] `max_mb` is gone: the trace size is the ordinary option `logs/trace-max-mb` (01 S248), changed with `option.set` like any other option. Every Tracer setter (device and control selections, Out-of-step, every row, the numbers) fires the change hook, so an open Trace tab shows the change at once (01 S146; gap TRACE-HOOK-SILENT). (not built yet: tour build wave 1) (was: `max_mb?` (1 to 1000) among the arguments; the hook fired only for tracing on or off and some rows)

### trace.on

Turns tracing on, or one category {category}.

- MCP tool: `gremlin_trace_on`
- Example: `gremlin-ctl call trace.on`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `category` | str | no | One category (trace.status lists them); none: all of tracing. |

**Answer (MCP description):** Turn tracing on, for one category or (without one) all of them. Read the result with gremlin_log(which="trace"). An unknown category is an error.

**Spec:**

- **S87** **`trace.set {devices?, controls?, oos?, rows?, axis_rate?, keep_on?}`** (W) changes the Trace tab's saved checkboxes and numbers through the Tracer's own setters: `devices` {device id: on} selects every control of a device, `controls` [{device, kind: axis|button|hat, id, on}] selects single controls, `oos` {device id: on} is the Out-of-step check, `rows` {row name: on} the rows `trace.on` already names (S10: `hidhide`, `screen-saver-mode`, `window`, `timing`, `osc`, `osc/<area>`, `response-times`, `response-times/<part>`), `axis_rate` (0.1 to 50) and `keep_on` (the trace file's size is the option `logs/trace-max-mb`, S87's changed line below). The request is checked whole before anything is applied (an unknown device is `not_found`, an unknown row `bad_args` naming the rows, a number out of range `bad_args` carrying the program's own range text), then applied in the order devices, controls, oos, rows, numbers, keep_on; the answer is the read-back of S88 for what changed. It runs on the main thread (the Tracer's change hooks reach Qt). It never switches tracing on or off (`trace.on` and `trace.off` own that, so the red debug mode stays the user's); `keep_on` changes whether tracing starts with the program, which the call's sentence says. **No History entry is written** (answer 13a: the Trace tab's checkboxes are not History entries, and History is configuration only); the call is in the system log by S8 like every call. In test mode it writes the test home's settings only. [user 2026-12-19, answer 13a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_set_ticks_and_reads_back_all_or_nothing`, test_control_api_2.py::test_trace_set_refuses_a_number_out_of_range] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `rows` names the new Trace rows and checkboxes (01 S225). [changed 2026-12-23, user: "approved" (a for all five: `trace.set` loses `max_mb`, the trace size an ordinary option), a (T23: "the screen must be live: any change shows at once"), D-TOUR-2026-12-23 (T23, T28)] `max_mb` is gone: the trace size is the ordinary option `logs/trace-max-mb` (01 S248), changed with `option.set` like any other option. Every Tracer setter (device and control selections, Out-of-step, every row, the numbers) fires the change hook, so an open Trace tab shows the change at once (01 S146; gap TRACE-HOOK-SILENT). (not built yet: tour build wave 1) (was: `max_mb?` (1 to 1000) among the arguments; the hook fired only for tracing on or off and some rows)

### trace.read

The Trace tab's lines {after?, points?, find?, warnings?, limit?}: each has a running number n; read on with after = the answer's next. Works with tracing off (the ring may still hold lines); the answer says tracing.

- MCP tool: `gremlin_trace_read`
- Example: `gremlin-ctl call trace.read`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `after` | int, 0.. | no | Only lines numbered after this (the last answer's next). |
| `find` | str | no | Only lines holding this text (any case). |
| `limit` | int, 1..5000 | no | At most this many lines (default 500). |
| `points` | list | no | Only these points: RAW, WIRING, OUTPUT, BLOCKED, EVENT, HIDHIDE, SCREEN SAVER, OSC, WINDOW, TIMING, RESPONSE, OUT OF STEP, MEMORY, API, FRAMES, PATH, USER, SYSTEM, PLUGIN, FILE. |
| `warnings` | bool | no | true: only warning lines. |

**Answer (MCP description):** The trace lines the Trace tab shows, with a running line number. Answers tracing, lines, next (pass it as after to follow) and first. Works with tracing off (old lines may remain).

**Spec:**

- **S86** **`trace.read {after?, points?, find?, warnings?, limit?}`** (R) answers the Trace tab's ring (the last 5,000 lines) as data: {tracing, lines: [{n, time, control, point, detail, warning}], next, first, cleared?}. `n` is a running line number the Tracer keeps (a count of every line ever added; Clear View does not reset it), so `after: <next>` follows the trace without re-reading, as `events.tail` does (S62); `first` is the oldest line still in the ring and `cleared` says the view was cleared since `after`. Filters are the Trace tab's: `points` (a list of the point names Raw, Wiring, Output, Blocked, Event, HidHide, Screen Saver, OSC, Window, Timing, Response, Out of step), `find` (text), `warnings: true` (only warnings), `limit` (default 500, at most 5,000). It works with tracing off (the ring may hold old lines) and says `tracing`. It reads the Tracer's own lock on the API's thread; it writes nothing and does not switch tracing on. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_read_follows_the_ring_by_number`, test_control_api_2.py::test_trace_set_then_read_follows_a_running_line_number]
- **S113** **Clients and the guard for batch 2.** Every call above is reachable as `gremlin-ctl call <name> [json]` (S23) and has an MCP tool unless it is a `test.*` call or test mode only (`ssm.test` is exempt in the guard's list, S83); first-class `gremlin-ctl` words are added only for what people type (`trace read`, `support bundle`, `ping`, `help get|search`), following S11. The MCP tools carry the hints of S31 (read only on R calls, destructive on W, W-U and C), a description naming what, when, each argument and each refusal. `control_api_guard.rs` gains the batch 2 call list and keeps failing on a registered call that is missing from this page or has no MCP tool. The batch 1 MCP tools' argument names are checked against the real declared arguments and corrected. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::control_api_guard::the_batch_2_calls_are_registered_documented_and_in_the_mcp_server`, `rs:app::control_api_guard::every_mcp_tool_calls_a_registered_call`, `rs:app::control_api_guard::every_registered_call_has_an_mcp_tool_except_test_calls`] `trace read`, `support bundle`, `ping` and `help get|search` are added to `gremlin-ctl` now (named here but not built), and the MCP server's tools take the new arguments (`wait`, `treat_as`, the renamed ones). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### trace.set

Changes what is selected on the Trace tab, and its numbers {devices?, controls?, oos?, rows?, axis_rate?, keep_on?}; checked first, then applied; answers like trace.controls. Saved with the settings; no History entry; tracing itself stays with trace.on / trace.off. keep_on changes whether tracing starts with the program. The trace file's size is the option logs/trace-max-mb (option.set).

- MCP tool: `gremlin_trace_set`
- Example: `gremlin-ctl call trace.set`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `axis_rate` | float | no | Axis lines per second per axis, 0.1 to 50. |
| `controls` | list | no | [{device, kind: axis\|button\|hat, id, on}], ids as the Trace tab lists them. |
| `devices` | object | no | {"<guid>": true\|false}: every control of a device. |
| `keep_on` | bool | no | Keep tracing on across starts. |
| `oos` | object | no | {"<guid>": true\|false}: the Out of step check. |
| `rows` | object | no | {"window": true, "response-times/devices": false, ...} (trace.status lists the names; the cleared-by-default response-times/device-answers, response-times/lists-cards and response-times/live-log time the window-speed steps, response-times/calls-per-window-open each window open's steps and response-times/startup the program's start (with keep_on), and these two start no freeze detection; memory, memory/process, memory/windows, memory/breakdown and memory/qml-objects are the Memory row, qt-categories, qt-categories/memory and qt-categories/speed the Qt categories row; api, redraws, path, user-actions, system, plugin-activity and files are one row each; all cleared by default). |

**Answer (MCP description):** Change what the Trace tab traces (the saved Trace settings). Writes no History entry, only the log. Answers the read-back like gremlin_trace_controls. An out-of-range number is bad_args with the program's own text. The trace file's size is not set here: it is the option logs/trace-max-mb (gremlin_option_set).

**Spec:**

- **S87** **`trace.set {devices?, controls?, oos?, rows?, axis_rate?, keep_on?}`** (W) changes the Trace tab's saved checkboxes and numbers through the Tracer's own setters: `devices` {device id: on} selects every control of a device, `controls` [{device, kind: axis|button|hat, id, on}] selects single controls, `oos` {device id: on} is the Out-of-step check, `rows` {row name: on} the rows `trace.on` already names (S10: `hidhide`, `screen-saver-mode`, `window`, `timing`, `osc`, `osc/<area>`, `response-times`, `response-times/<part>`), `axis_rate` (0.1 to 50) and `keep_on` (the trace file's size is the option `logs/trace-max-mb`, S87's changed line below). The request is checked whole before anything is applied (an unknown device is `not_found`, an unknown row `bad_args` naming the rows, a number out of range `bad_args` carrying the program's own range text), then applied in the order devices, controls, oos, rows, numbers, keep_on; the answer is the read-back of S88 for what changed. It runs on the main thread (the Tracer's change hooks reach Qt). It never switches tracing on or off (`trace.on` and `trace.off` own that, so the red debug mode stays the user's); `keep_on` changes whether tracing starts with the program, which the call's sentence says. **No History entry is written** (answer 13a: the Trace tab's checkboxes are not History entries, and History is configuration only); the call is in the system log by S8 like every call. In test mode it writes the test home's settings only. [user 2026-12-19, answer 13a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::trace_set_ticks_and_reads_back_all_or_nothing`, test_control_api_2.py::test_trace_set_refuses_a_number_out_of_range] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `rows` names the new Trace rows and checkboxes (01 S225). [changed 2026-12-23, user: "approved" (a for all five: `trace.set` loses `max_mb`, the trace size an ordinary option), a (T23: "the screen must be live: any change shows at once"), D-TOUR-2026-12-23 (T23, T28)] `max_mb` is gone: the trace size is the ordinary option `logs/trace-max-mb` (01 S248), changed with `option.set` like any other option. Every Tracer setter (device and control selections, Out-of-step, every row, the numbers) fires the change hook, so an open Trace tab shows the change at once (01 S146; gap TRACE-HOOK-SILENT). (not built yet: tour build wave 1) (was: `max_mb?` (1 to 1000) among the arguments; the hook fired only for tracing on or off and some rows)
- **S89** **`perf.response {after?, limit?}`** (R) answers the program's **Response Times** as data (answer 9a, first meaning): {measuring, parts: [the selected Response parts], steps: [{n, time, text, warning}], freezes: [...], thresholds: {slow_ms: 100, freeze_ms: 500}}, built from the trace ring's Response lines (S86's cursor and `n`) and the Response rows of `trace.controls`. Response Times (01 S205) measures how long windows, device maps, profile loads and saves, Run start and device steps take (a step of 100 ms or more writes one line) and freezes of the main thread (a gap of 500 ms or more between 250 ms beats); it measures **only while Tracing is on and a Response part is selected** ("off means off"), so the call says `measuring: false` instead of answering an empty list that looks like "fast", and it never selects anything itself (`trace.set` does). It is not an input-to-output delay (that is `perf.latency`, S90). [user 2026-12-19, answer 9a, D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::perf_response_says_whether_it_measures`, test_control_api_2.py::test_perf_response_says_whether_anything_is_measured] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] the parts list gains the **Calls per window open** and **Startup** parts (01 S229, S230).

### trace.status

Tracing and its categories.

- MCP tool: `gremlin_trace_status`
- Example: `gremlin-ctl call trace.status`

No arguments.

**Answer (MCP description):** Whether tracing is on and which trace categories are on (their names are the ones gremlin_trace_on and gremlin_trace_off take).

### tray.set

Hides the main window to the tray, or shows it again, as the tray menu's Show/Hide entry does {state: in|out}; in is refused when no tray icon is shown. Outside test mode it needs confirm: true (13 S153).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call tray.set '{"state": "in"}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: needed outside test mode, because the call changes what is on the screen |
| `state` | str, one of `in`, `out` | yes | in: hide the main window to the tray; out: show it again |

**Spec:**

- **S153** **`tray.set {state: in|out}`** (W; C outside test mode, setting 12) hides the main window to the tray or shows it again, the same way the tray icon's menu does; `in` is refused when no tray icon is shown, with a sentence that says why (setting 40). **`tray.state`** (R) answers {shown, trayed, tooltip} outside test mode too; test mode keeps `test.read_tray` (S46). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::tray_calls::tests::*, test_future_calls.py] When the tray is busy, `tray.set` answers `busy` with "The tray is busy; try again." after a bounded wait. [changed 2026-12-24, user: '2a' (08:22; question 2 of the 08:25 list, recorded in E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-questions-0825.md)] (not built yet: the busy answer) (was: S153 said nothing of a busy tray) [test: to be written]

### tray.state

The tray: {shown, trayed, tooltip} (13 S153).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call tray.state`

No arguments.

**Spec:**

- **S153** **`tray.set {state: in|out}`** (W; C outside test mode, setting 12) hides the main window to the tray or shows it again, the same way the tray icon's menu does; `in` is refused when no tray icon is shown, with a sentence that says why (setting 40). **`tray.state`** (R) answers {shown, trayed, tooltip} outside test mode too; test mode keeps `test.read_tray` (S46). [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:app::shell::tray_calls::tests::*, test_future_calls.py] When the tray is busy, `tray.set` answers `busy` with "The tray is busy; try again." after a bounded wait. [changed 2026-12-24, user: '2a' (08:22; question 2 of the 08:25 list, recorded in E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-questions-0825.md)] (not built yet: the busy answer) (was: S153 said nothing of a busy tray) [test: to be written]

### undo

Takes back the newest change of a scope {scope}.

- MCP tool: `gremlin_undo`
- Example: `gremlin-ctl call undo`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `force` | bool | no | scope pack: undo even if the device changed after the import. |
| `plugin` | str | no | scope plugin: the plugin's id. |
| `scope` | str, one of `api`, `modes`, `library`, `plugin`, `pack`, `search` | no | Whose Undo: api (default, the API's own changes), modes, library, plugin, pack (the last Device Pack import), search. |

**Answer (MCP description):** Undo the last change in a scope. A bare call undoes only what the API itself changed, never the user's work.

**Spec:**

- **S70** **Undo.** There is no program-wide Undo stack, so the Undo calls name a scope (answer 7a): **`undo {scope?}`** and **`redo {scope?}`** (W-U), scope `api` (default: the journal of the API's own binding changes, S72, 50 steps, cleared when another profile opens, a new edit clears Redo; built like the plugin Applier's, 15 S9, with Redo), `modes` (Manage Modes' Undo, as its window does), `library` (the Device Library's last change, 10) or `search` (Search's binding fix); each answers {text, remaining_undo, remaining_redo}. A bare `undo` never reaches into a window's own Undo the user is looking at; a page's Undo is not reachable. A step made for another profile, or any step while the profile is running, is refused `not_ready` and kept. **`undo.list {}`** (R) answers each scope's step names. [user 2026-12-19, answer 7a, D-CONTROL-API-1] [test: `rs:app::api_journal::tests::*`, `rs:app::shell::data_calls::tests::undo_scopes`] [kept 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; correction 9), unchanged: the four scopes stay as they are, and the person's own binding edits in the Binding Flow Editor and on the binding pages are not a fifth scope; they are reached only through their window's own actions, S168] The `api` scope's Undo and Redo play a step with the rule of the shared list (16 S91): after a play, a box that nothing in the profile holds goes, so no step leaves a loose box (one owner of the rule, `let_go_of_unheld`) (not built yet: in the box's C chain) [test: to be written]. [changed 2026-12-24, lead's call (same rule, one owner), to be shown to the user] (was: the journal's steps named no rule for a box left loose)
- **S75** **Device Library.** `library.list {search?}` (R) answers the devices with their configurations (key, name, state, setups, the active one), the folder and its size. `library.get {key, part?, choices?}` (R) answers `contents` (what a configuration holds), `edited` (the stick's edits since the active configuration) or `plan` (what Make Active would do). `library.apply {key, choices?, edits?}` (W, C) makes a configuration active through the Library's own Make Active (10): it needs `confirm: true` (answer 9a) because it rewrites profile files, needs `edits` (`new`, `replace` or `drop`) when `library.get part: "edited"` says there are edits, is refused while a Run is going, and is undone by `undo {scope: "library"}` (S70). [user 2026-12-19, answer 9a, D-CONTROL-API-1] [test: `rs:app::shell::info_calls::tests::library_apply_needs_confirm_and_a_choice_about_edits`]
- **S106** **`device.import {path, target?, device?, selection?, confirm?}`** (W, C, U) is the Import Device window's two steps. **Without `confirm: true` it is the preview only** (answer 1a): the window's plan as data (counts, what is left out, moves, drivers, what Replace would overwrite, warnings; 08 S64, S137, S139) and `applied: false`, and nothing is written. With `confirm: true` it runs the window's import: the refusal check, the autosave of a source device, then the new device or Replace onto `target`; a missing `selection` takes the window's default (every piece the file has). The answer is the window's applied report. The refusals pass through with their texts: "The profile is running." (08 S118) is `not_ready` and writes nothing (no autosave), a file that cannot be read or a pack for a missing mode is `refused`; an odd `selection` is `bad_args`, not the rules' internal text. It is recorded in History as "by API" and is **undoable with `undo {scope: "pack"}`** (a new Undo scope beside S70's: the window's Undo Import, one record, a second import replaces it, said in the answer; a device changed since the import answers `refused` with `force: true` to override); `undo.list` shows it. After an import the API's own binding Undo journal is cleared, as when another profile is opened (S70). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: `rs:app::shell::pack_calls::tests::import_without_confirm_is_a_preview_and_changes_nothing`, `rs:app::shell::pack_calls::tests::import_with_confirm_imports_and_says_how_to_undo`, `rs:app::shell::pack_calls::tests::import_is_not_ready_while_a_profile_runs_and_writes_nothing`, `rs:app::shell::pack_calls::tests::import_checks_the_selection_and_maps_a_missing_file_to_not_found`, `rs:app::shell::pack_calls::tests::undo_scope_pack_takes_the_import_back_or_asks_for_force`]
- **S107** **`library.save`, `library.copy`, `library.swap`** (W; copy and swap C) go through the Device Library's own owners (10 S1-S56, S71) next to `library.apply` (S75). `library.save {device, name?, description?, profile?, keep?}` adds a configuration for a device (`profile`: the open profile by default, `none` for no bindings, or a path that exists) and answers {key, device, title, active, warnings, name_cut} (a name over 40 characters is cut and says so; the new configuration becomes the active one as the window's Save does); with `key` and `keep` it keeps an autosaved configuration. It adds data and removes nothing, and the Library has no Undo for it (a configuration is deleted in the window; **no `library.delete`** in this batch). `library.copy {source, target, parts?, profiles?, modes?, choices?, confirm?}` and `library.swap {first, second, parts?, profiles?, confirm?}` **answer the plan without `confirm: true`** (answer 1a: {applied: false, plan}) and run only with it; both are **refused while the profile is running** (10 S71, "The profile is running.", `not_ready`, nothing written or autosaved), and an applied copy or swap says it is undone with the Library's own Undo (`undo {scope: "library"}`). They run on the main thread with the long limit; a `timeout` on them means the work may have run (`undo.list` shows it). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: test_control_api_2.py::test_library_copy_without_confirm_is_a_preview_or_a_refusal]
- **S110** **`profile.settings {set?}`** (R; W-U with `set`) reads and changes the open profile's own settings (04): {startup_mode, startup_modes, macro_delay, macro_delay_from_options, options_macro_delay, vjoy_as_input, vjoy_initial_values, vjoy_devices}. `set` takes {startup_mode (a mode or "Last Active"), macro_delay (a number, or null to follow Options), vjoy_as_input {vjoy: bool}, vjoy_initial_values {vjoy: {axis: value}}} in **one Undo step**; the call checks first what the pages silently do (an unknown startup mode would become Last Active and a negative delay is ignored: both `bad_args`; a vJoy device or axis the PC does not have is `bad_args`, 04 S66, S67; an initial value outside -1 to 1 is clamped and the answer says `clamped`). It is refused as the binding writes are (no profile, a Run going, a box's settings dialog with edits not applied: S58 (4)), marks the profile unsaved and never saves. The API's Undo journal (S70) gains a settings step (before and after), so `undo` and `redo` reverse it; a startup mode renamed or removed since falls back as the page falls back. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::settings_round_trip_and_undo`, `rs:app::shell::data_calls::parts_tests::settings_checks_clamp_and_no_change`, `rs:app::shell::data_calls::parts_tests::settings_refused_while_running_or_a_settings_dialog_has_edits`, `rs:app::shell::data_calls::parts_tests::settings_undo_is_refused_while_running_and_kept`, test_control_api_2.py::test_profile_settings_set_then_undo, test_profile_settings_refuses_an_unknown_startup_mode]
- **S112** **`modes.add {name, parent?}`, `modes.rename {mode, name}` and `modes.remove {mode, confirm?}`** (W-U; remove C) edit the mode tree through Manage Modes' own owner, one Manage Modes Undo step each (`undo {scope: "modes"}` and `undo.list` already cover it, S70). The calls check what the page does silently: a blank or taken name is `bad_args` ("A mode named X is there already"), a missing mode `not_found`, the last mode `refused` ("A profile needs at least one mode"). **`modes.remove` needs `confirm: true` when the mode has bindings or is the Startup Mode** (answer 4a; the window asks with the count), even though its Undo restores them; the answer gives `bindings_lost`, `children_moved` and the way to undo. A rename moves every Change Mode action, script, the Startup Mode and the running mode with it; a removal closes panes that showed the mode. Refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)). The API's Undo journal follows a rename (its steps name modes) and drops the steps that touched a removed mode, so a later `undo` does not fail on a mode that is gone. [user 2026-12-19, answer 4a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::modes_add_rename_remove_and_their_undo`, `rs:app::shell::data_calls::parts_tests::modes_pre_checks`, `rs:app::shell::data_calls::parts_tests::modes_remove_with_bindings_needs_confirm`, `rs:app::shell::data_calls::parts_tests::the_journal_follows_a_renamed_or_deleted_mode`, test_control_api_2.py::test_modes_add_rename_remove_and_undo, test_modes_remove_with_bindings_needs_confirm]
- **S168** **The person's own Undo and the API's Undo stay apart.** The person's own binding edits in the Binding Flow Editor and on the four binding pages (one list kept by the profile model, 16 S88) are undone only through their window's own actions: `flowEditor.undo` and `flowEditor.redo` (Edit › Undo and Redo, Ctrl+Z, Ctrl+Y) and the pages' Undo bar's actions as today. The control API's `undo` and `redo` never reach that list (S70); every `bindings.*` write is one step of the API's journal (scope `api`), and undoing a step of one list does not undo a step of the other. While the profile is running `flowEditor.undo` is enabled only when the newest step is a move of boxes (16 S93); otherwise it is `enabled: false` with "The profile is running." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F, correction 9; questions 19, 20)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### undo.list

The steps Undo and Redo would take, per scope.

- MCP tool: `gremlin_undo_list`
- Example: `gremlin-ctl call undo.list`

No arguments.

**Answer (MCP description):** What each undo history holds: the API's steps, modes, library.

**Spec:**

- **S70** **Undo.** There is no program-wide Undo stack, so the Undo calls name a scope (answer 7a): **`undo {scope?}`** and **`redo {scope?}`** (W-U), scope `api` (default: the journal of the API's own binding changes, S72, 50 steps, cleared when another profile opens, a new edit clears Redo; built like the plugin Applier's, 15 S9, with Redo), `modes` (Manage Modes' Undo, as its window does), `library` (the Device Library's last change, 10) or `search` (Search's binding fix); each answers {text, remaining_undo, remaining_redo}. A bare `undo` never reaches into a window's own Undo the user is looking at; a page's Undo is not reachable. A step made for another profile, or any step while the profile is running, is refused `not_ready` and kept. **`undo.list {}`** (R) answers each scope's step names. [user 2026-12-19, answer 7a, D-CONTROL-API-1] [test: `rs:app::api_journal::tests::*`, `rs:app::shell::data_calls::tests::undo_scopes`] [kept 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; correction 9), unchanged: the four scopes stay as they are, and the person's own binding edits in the Binding Flow Editor and on the binding pages are not a fifth scope; they are reached only through their window's own actions, S168] The `api` scope's Undo and Redo play a step with the rule of the shared list (16 S91): after a play, a box that nothing in the profile holds goes, so no step leaves a loose box (one owner of the rule, `let_go_of_unheld`) (not built yet: in the box's C chain) [test: to be written]. [changed 2026-12-24, lead's call (same rule, one owner), to be shown to the user] (was: the journal's steps named no rule for a box left loose)
- **S106** **`device.import {path, target?, device?, selection?, confirm?}`** (W, C, U) is the Import Device window's two steps. **Without `confirm: true` it is the preview only** (answer 1a): the window's plan as data (counts, what is left out, moves, drivers, what Replace would overwrite, warnings; 08 S64, S137, S139) and `applied: false`, and nothing is written. With `confirm: true` it runs the window's import: the refusal check, the autosave of a source device, then the new device or Replace onto `target`; a missing `selection` takes the window's default (every piece the file has). The answer is the window's applied report. The refusals pass through with their texts: "The profile is running." (08 S118) is `not_ready` and writes nothing (no autosave), a file that cannot be read or a pack for a missing mode is `refused`; an odd `selection` is `bad_args`, not the rules' internal text. It is recorded in History as "by API" and is **undoable with `undo {scope: "pack"}`** (a new Undo scope beside S70's: the window's Undo Import, one record, a second import replaces it, said in the answer; a device changed since the import answers `refused` with `force: true` to override); `undo.list` shows it. After an import the API's own binding Undo journal is cleared, as when another profile is opened (S70). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: `rs:app::shell::pack_calls::tests::import_without_confirm_is_a_preview_and_changes_nothing`, `rs:app::shell::pack_calls::tests::import_with_confirm_imports_and_says_how_to_undo`, `rs:app::shell::pack_calls::tests::import_is_not_ready_while_a_profile_runs_and_writes_nothing`, `rs:app::shell::pack_calls::tests::import_checks_the_selection_and_maps_a_missing_file_to_not_found`, `rs:app::shell::pack_calls::tests::undo_scope_pack_takes_the_import_back_or_asks_for_force`]
- **S107** **`library.save`, `library.copy`, `library.swap`** (W; copy and swap C) go through the Device Library's own owners (10 S1-S56, S71) next to `library.apply` (S75). `library.save {device, name?, description?, profile?, keep?}` adds a configuration for a device (`profile`: the open profile by default, `none` for no bindings, or a path that exists) and answers {key, device, title, active, warnings, name_cut} (a name over 40 characters is cut and says so; the new configuration becomes the active one as the window's Save does); with `key` and `keep` it keeps an autosaved configuration. It adds data and removes nothing, and the Library has no Undo for it (a configuration is deleted in the window; **no `library.delete`** in this batch). `library.copy {source, target, parts?, profiles?, modes?, choices?, confirm?}` and `library.swap {first, second, parts?, profiles?, confirm?}` **answer the plan without `confirm: true`** (answer 1a: {applied: false, plan}) and run only with it; both are **refused while the profile is running** (10 S71, "The profile is running.", `not_ready`, nothing written or autosaved), and an applied copy or swap says it is undone with the Library's own Undo (`undo {scope: "library"}`). They run on the main thread with the long limit; a `timeout` on them means the work may have run (`undo.list` shows it). [user 2026-12-19, answer 1a, D-CONTROL-API-2] [test: test_control_api_2.py::test_library_copy_without_confirm_is_a_preview_or_a_refusal]
- **S112** **`modes.add {name, parent?}`, `modes.rename {mode, name}` and `modes.remove {mode, confirm?}`** (W-U; remove C) edit the mode tree through Manage Modes' own owner, one Manage Modes Undo step each (`undo {scope: "modes"}` and `undo.list` already cover it, S70). The calls check what the page does silently: a blank or taken name is `bad_args` ("A mode named X is there already"), a missing mode `not_found`, the last mode `refused` ("A profile needs at least one mode"). **`modes.remove` needs `confirm: true` when the mode has bindings or is the Startup Mode** (answer 4a; the window asks with the count), even though its Undo restores them; the answer gives `bindings_lost`, `children_moved` and the way to undo. A rename moves every Change Mode action, script, the Startup Mode and the running mode with it; a removal closes panes that showed the mode. Refused while the profile runs or a box's settings dialog has edits not applied (S58 (4)). The API's Undo journal follows a rename (its steps name modes) and drops the steps that touched a removed mode, so a later `undo` does not fail on a mode that is gone. [user 2026-12-19, answer 4a, D-CONTROL-API-2] [test: `rs:app::shell::data_calls::parts_tests::modes_add_rename_remove_and_their_undo`, `rs:app::shell::data_calls::parts_tests::modes_pre_checks`, `rs:app::shell::data_calls::parts_tests::modes_remove_with_bindings_needs_confirm`, `rs:app::shell::data_calls::parts_tests::the_journal_follows_a_renamed_or_deleted_mode`, test_control_api_2.py::test_modes_add_rename_remove_and_undo, test_modes_remove_with_bindings_needs_confirm]

### updates.status

The update state without asking anyone: version, install kind, offline, the Update window's phase, the offered version, what a check found this session. Never checks, downloads or installs.

- MCP tool: `gremlin_updates_status`
- Example: `gremlin-ctl call updates.status`

No arguments.

**Answer (MCP description):** The update state: running version, offline, skipped version, phase, the newest version found, pending and failed updates. Never checks, downloads or installs.

**Spec:**

- **S96** **`updates.status {}`** (R) answers the update state **without checking, downloading or installing anything**: {version, install_kind, offline, check_on_start, skipped_version, last_run_version, phase (idle, checking, upToDate, available, downloading, ready, error, failed), latest_version, newer, can_install, download: {received, total?}, pending, failed, found: [{version, date}], feed: "default"|"custom"}. The Update window's phase is published into one process-wide snapshot each time it changes (the pattern the found releases already use), so before the window exists the phase is `idle`; the feed address is shown only as `default` or `custom`. There is **no `updates.check`, `updates.download` or `updates.install`** in this batch (S84: a check is a network call to GitHub; an install changes the user's program), and test mode reports `offline: true`. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::updates_status_reads_without_checking`, test_control_api_2.py::test_updates_status_and_whatsnew_read_without_a_check] `download` gains `total` (the size the server gave) in the code, when the server gives one. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### vjoy.read

What each vJoy device holds as this program set it (axes, buttons, hats); a device the running profile has not taken reports owned false and no values.

- MCP tool: `gremlin_vjoy_read`
- Example: `gremlin-ctl call vjoy.read`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `vjoy` | int, 1..16 | no | One vJoy device's number; none: every device. |

**Answer (MCP description):** What this program has written to its vJoy devices: axes, buttons, hats.

**Spec:**

- **S77** **Live values.** `vjoy.read {vjoy?}` (R) answers what the output layer holds for each vJoy device this program owns (axes, buttons, hats; a device it does not own says `owned: false` and no values: the driver is never asked about another program's device). `inputs.read {device}` (R) answers a device's current axes, buttons and hats as the input layer holds them (the values the Input Viewer shows; a control nobody moved reads its rest value and `seen: false`). `outputs.recent {after?, limit?, kinds?, clear?}` (R) answers the last outputs sent (vJoy changes, keys, mouse, Xbox) from a short ring (500 entries) that is **off until first asked** (answer 4a): the first call turns it on and answers {enabled_now: true, entries: []} so empty is never mistaken for nothing sent; it answers {entries: [{seq, t_ms, kind, id, value, source}], next, dropped}; typed keys appear, so it is local only. `outputs.held {}` (R) answers the keys, mouse buttons and vJoy buttons the Run holds down. `outputs.release_all {}` (W, C) lets all of them go through the Run's own release path on the input thread: it needs `confirm: true` outside test mode (answer 9a) because it can drop a key the user relies on, never forces, and answers {released: {keys, mouse}}; with no Run it answers zero. [user 2026-12-19, answers 4a, 9a, D-CONTROL-API-1] [test: `rs:app::test_mode::live::tests::vjoy_read_shows_what_the_run_holds_and_nothing_after_stop`, `rs:app::test_mode::live::tests::inputs_read_gives_the_devices_current_values`, `rs:app::test_mode::live::tests::recent_outputs_are_off_until_asked_then_kept_in_order`, `rs:app::outputs::tests::the_recent_outputs_ring_is_off_until_asked_and_bounded`, `rs:app::test_mode::live::tests::held_lists_the_vjoy_buttons_the_run_holds_down`]
- **S109** **`xbox.pads {}` and `xbox.read {pad}`** (R) read the Xbox output **without ever probing or plugging**: `xbox.pads` answers {driver (installed, missing, old), version, pads: [{pad, label, plugged, slot}], count, output (true / false, 03 S161)} from the output module's pad list (06 D-XBOX-PADS; pad 1 is always on) and the driver state `drivers.status` reads (S76); `xbox.read {pad}` answers the last report the program sent to that pad {plugged, buttons, dpad, left_stick, right_stick, left_trigger, right_trigger, raw}, decoded as `test.read_outputs` decodes it; an unplugged pad answers `plugged: false` and no values, a pad number over the maximum is `bad_args`. It never asks the bus whether it is available and never adds or updates a pad. A real bus keeps only what this program sent (not what a game read), like `vjoy.read`. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::xbox_calls_read_the_pads_and_never_plug_one`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]

### wait.idle

Waits until the program has settled (the window's queued work done) {timeout_s?}.

- MCP tool: `gremlin_wait_idle`
- Example: `gremlin-ctl call wait.idle`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `timeout_s` | float, 0.1..30 | no | The longest wait in seconds (10 if not given). |

**Answer (MCP description):** Wait until the program has nothing queued: no main-thread job, the input thread caught up, macros settled. Use it after a call that starts work instead of sleeping (or give that call wait true: its answer then has settled, true once settled, false when the wait ran out).

**Spec:**

- **S59** **Waits never block other calls** (answer 1a; changes S9's "one call at a time"). `wait.until`, `wait.idle`, `window.wait` and a call's `wait: true` flag (S64) wait on the API's own thread in real time, never the program's fake clock, in short steps (about 50 ms): each step is one short read (on the main thread where the answer lives in a Qt window or the profile) or one read of an event ring; between steps the call lets go of the API, so another caller's `state`, `log`, `program.exit` and the rest run at once, from the same client or another. A wait is bounded: its `timeout_s` (default 10, at most 30) is also its call limit, one limit covering everything (S9, S28); when it runs out the answer is the `timeout` error naming what it last saw, never a hang and never a late action. A wait takes no action: it only reads. Everything else stays one at a time. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:core::control::tests::a_waiting_call_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`] `window.wait` is declared a waiting call like the others (it lets other calls run), its limit is 30 s at most, and each look is clipped to the time that is left, so the call never runs past its limit. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S63** **`wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?, interval_ms?}`** (R) waits (S59) until a small declarative condition holds on a read call: `what` is the name of a call that only reads (`state`, `window.list`, `events.tail`, `outputs.recent`, ...; a call that isn't one is `refused`, an unknown name `unknown_call`), polled with `args` every `interval_ms` (default 50) without its log line; `field` is a dotted path into the result (numbers index lists; none: the whole result). The condition is `equals` (the value is that), `not_equals`, or `exists` (true: the path is present; false: absent); none given: the value is truthy, e.g. `{what: "state", field: "run", equals: "running"}`. No expressions. The answer is {met: true, waited_ms, value}; the limit passing (`timeout_s`, default 10, at most 30) is the `timeout` error whose text says what was last read. gremlin-ctl: `wait until state FIELD VALUE [SECONDS]` makes the `state` form; the other conditions are made with `call wait.until '{...}'`. [decision 2026-12-19: the code's design stands over the first draft's state/event/window/setting/output kinds] **`wait.idle {timeout_s?}`** (R) waits until the program has nothing pending on any path a test cares about, in this order, each bounded: the main-thread job queue empty, the input thread's queue empty, the pump caught up, macros settled (S35), keys sent, no window still opening or animating; it answers {idle: true, waited_ms}. In normal mode only the parts that exist are checked. Neither takes an action. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_idle_the_wait_flag_and_the_batch`]
- **S102** **`devices.info {device?}` and `devices.rescan {settle?}`.** `devices.info` (R, main thread) answers what Device Information shows, one row per device: {name, shown_name, guid, vid, pid, axes, axis_ids, buttons, hats, joystick_id, virtual, vjoy_id, twin_name, note, left_out (true when the note is the left-out note), own_pad, plugged}, with the unplugged known devices as in `devices` (S21). **`joystick_id` is `null`**: the Rust device list does not keep the driver's index and nothing is invented (CTL-B2-JOYSTICK-ID). `devices.rescan` (W, no PC change) re-reads the device list through the same update the hot-plug timer runs after its 0.2 s wait, run now with the pending timer cancelled, and answers {before, after, plugged, unplugged, layout_changed}; with `settle: true` it also waits for the device step of `wait.idle`. It runs off the main thread (the update hops to it for settings work), reads the driver's list only and **never resets or restarts a device** (no `pnputil`; a device restart can reboot the PC), and in test mode reads the fake driver so `test.plug` followed by `devices.rescan` is a deterministic hot-plug test. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::device_calls::tests::devices_info_lists_and_devices_rescan_reads_the_list_again_at_once`, test_control_api_2.py::test_devices_info_and_rescan_read_the_device_list] `twin_name` and the true/false `left_out` are the code's names (the spec had `twin_of` and `left_out_reason`). [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### wait.until

Waits until a read call's field meets a condition {what, field?, equals? | not_equals? | exists?, args?, timeout_s?}: met, value, waited_ms.

- MCP tool: `gremlin_wait_until`
- Example: `gremlin-ctl call wait.until '{"what": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `args` | object | no | The polled call's arguments. |
| `equals` | any | no | Met when the field is this. |
| `exists` | bool | no | Met when the field is there (true) or missing (false). |
| `field` | str | no | The field in its answer, dotted (run, windows.0.title); none: all of it. |
| `interval_ms` | int, 10..1000 | no | Time between polls (50 ms if not given). |
| `not_equals` | any | no | Met when the field is not this (or is missing). |
| `timeout_s` | float, 0.1..30 | no | The longest wait in seconds (10 if not given). |
| `what` | str | yes | The read call to poll, e.g. state (help lists the calls). |

**Answer (MCP description):** Wait, in real time, until a read call's answer meets a condition: its field equals a value, differs from it or exists. No condition: the value is truthy. Answers met, value and waited_ms. Other calls are still answered while it waits. No match in time is the error timeout.

**Spec:**

- **S59** **Waits never block other calls** (answer 1a; changes S9's "one call at a time"). `wait.until`, `wait.idle`, `window.wait` and a call's `wait: true` flag (S64) wait on the API's own thread in real time, never the program's fake clock, in short steps (about 50 ms): each step is one short read (on the main thread where the answer lives in a Qt window or the profile) or one read of an event ring; between steps the call lets go of the API, so another caller's `state`, `log`, `program.exit` and the rest run at once, from the same client or another. A wait is bounded: its `timeout_s` (default 10, at most 30) is also its call limit, one limit covering everything (S9, S28); when it runs out the answer is the `timeout` error naming what it last saw, never a hang and never a late action. A wait takes no action: it only reads. Everything else stays one at a time. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:core::control::tests::a_waiting_call_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`] `window.wait` is declared a waiting call like the others (it lets other calls run), its limit is 30 s at most, and each look is clipped to the time that is left, so the call never runs past its limit. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S63** **`wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?, interval_ms?}`** (R) waits (S59) until a small declarative condition holds on a read call: `what` is the name of a call that only reads (`state`, `window.list`, `events.tail`, `outputs.recent`, ...; a call that isn't one is `refused`, an unknown name `unknown_call`), polled with `args` every `interval_ms` (default 50) without its log line; `field` is a dotted path into the result (numbers index lists; none: the whole result). The condition is `equals` (the value is that), `not_equals`, or `exists` (true: the path is present; false: absent); none given: the value is truthy, e.g. `{what: "state", field: "run", equals: "running"}`. No expressions. The answer is {met: true, waited_ms, value}; the limit passing (`timeout_s`, default 10, at most 30) is the `timeout` error whose text says what was last read. gremlin-ctl: `wait until state FIELD VALUE [SECONDS]` makes the `state` form; the other conditions are made with `call wait.until '{...}'`. [decision 2026-12-19: the code's design stands over the first draft's state/event/window/setting/output kinds] **`wait.idle {timeout_s?}`** (R) waits until the program has nothing pending on any path a test cares about, in this order, each bounded: the main-thread job queue empty, the input thread's queue empty, the pump caught up, macros settled (S35), keys sent, no window still opening or animating; it answers {idle: true, waited_ms}. In normal mode only the parts that exist are checked. Neither takes an action. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_idle_the_wait_flag_and_the_batch`]
- **S92** **`program.ping {timeout_s?}`** (R, waits) tells a busy program from a dead API: {ok, api_ms, main: {answered, ms | waited_ms}, input: {running, answered, ms, silent_ms} | {running: false, answered: false}, window_silent_ms, watchdog: {running}, recent_stalls}. It posts one empty job to the main thread and one to the input thread and times each in real time; when the main thread does not answer within the limit (default 2 s, at most 10) the call does **not** fail: it answers `main.answered: false` and how long it waited, which is the useful answer when the window thread is frozen. `recent_stalls` is the text of the last up to 20 "Main window" and "Input thread" lines of the Window events (written only when the Log When Not Responding option is on); the full stacks stay in the system log, under its "Not responding for N s. Where every thread is:" line (`log {which: "system", lines: 2000}` reads the latest; changed 2026-12-20, user: "change S92's example": the old example `log.since {contains: "Not responding"}` is refused without `after` and finds only the heading line), and are not promised; `stacks` in the answer says this. It is declared a waiting call (S59) so it never blocks other callers, and it is read only, so `wait.until` can poll it. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::program_ping_answers_for_a_frozen_main_thread`] The call keeps to its own `timeout_s` limit (default 2 s, at most 10), and answers while the window thread is frozen because the API no longer holds its lock while it waits for that thread. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### whatsnew.get

One version's release notes {version, html?}: the Markdown text, or HTML.

- MCP tool: `gremlin_whatsnew_get`
- Example: `gremlin-ctl call whatsnew.get '{"version": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `html` | bool | no | true: also the notes as HTML. |
| `version` | str | yes | The version, e.g. 2.0.6. |

**Answer (MCP description):** One version's release notes as Markdown text. No notes for it is not_found.

**Spec:**

- **S97** **`whatsnew.list {limit?, offset?}` and `whatsnew.get {version, html?}`** (R) read the release notes shipped with the program (01 S203, S204): the list answers {current, banner: {shown, versions}, versions: [{version, date, latest, installed, newer_found, has_notes}], total} newest first, and the get answers {version, date, text, html?} from the notes file, or from the notes of a release the update check already found (never a new check); a version with no notes is `not_found`, and a program without a `release-notes` folder answers an empty list, not an error. `banner.shown` is what the start-up decided about the after-update bar, kept in the program from start-up (01 S204: it takes effect at the next start), not recomputed. The calls build their own Changelog and never use or move the What's New window's open state. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::whatsnew_lists_and_gets_the_shipped_notes`] `banner: {shown, versions}` is added to the `whatsnew.list` answer in the code, as this line says. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### whatsnew.list

The release notes versions, newest first {limit?, offset?}: shipped notes files plus newer releases a check found.

- MCP tool: `gremlin_whatsnew_list`
- Example: `gremlin-ctl call whatsnew.list`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `limit` | int, 1..200 | no | At most this many (default 20). |
| `offset` | int, 0.. | no | Skip this many. |

**Answer (MCP description):** The release notes the program ships: version, date, whether installed or newest.

**Spec:**

- **S97** **`whatsnew.list {limit?, offset?}` and `whatsnew.get {version, html?}`** (R) read the release notes shipped with the program (01 S203, S204): the list answers {current, banner: {shown, versions}, versions: [{version, date, latest, installed, newer_found, has_notes}], total} newest first, and the get answers {version, date, text, html?} from the notes file, or from the notes of a release the update check already found (never a new check); a version with no notes is `not_found`, and a program without a `release-notes` folder answers an empty list, not an error. `banner.shown` is what the start-up decided about the after-update bar, kept in the program from start-up (01 S204: it takes effect at the next start), not recomputed. The calls build their own Changelog and never use or move the What's New window's open state. [user 2026-12-19, "add everything, approved plus tier 1 and tier 2", D-CONTROL-API-2] [test: `rs:app::shell::diag_calls::tests::whatsnew_lists_and_gets_the_shipped_notes`] `banner: {shown, versions}` is added to the `whatsnew.list` answer in the code, as this line says. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]

### window.click

Clicks an item or a point in a window {window, at, button?, count?}.

- MCP tool: `gremlin_window_click`
- Example: `gremlin-ctl call window.click '{"at": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `at` | any | yes | an item's objectName or text, or a point [x, y] |
| `button` | str, one of `left`, `right`, `middle` | no | left (default), right or middle |
| `count` | int, 1..2 | no | 1 (default) or 2 for a double click |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Click an item (such as a list row with no button) or a point in a window, as the user's mouse would, but only inside the program. A right click opens the item's menu (read it with gremlin_window_read details). A point outside the window is bad_args; no such item is not_found; a turned-off item is refused.

**Spec:**

- **S38** **The window tools act only inside the program.** `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set` and the extra `window.read` details (S39-S44) hand their keys and mouse events to the program's own window through Qt's in-program window-system queue (the path Qt's own test tools use), never through Windows' input (SendInput) or a hook, so nothing reaches another program, the PC's pointer or the keyboard; they never take a picture of the screen. They are allowed in normal mode as the other window actions are (S6); each answers after the program has handled the event, and each that changes something writes a system log line "... by API" at Warning level (S8, S18). They are the program's own code shared by both programs: the C++ is in the Qt shim (`native/crates/ui_shim/src/window_tools.cpp`) and the rules in Rust (`native/crates/ui/src/window_plumbing/tools.rs`); the Rust program registers them at its shell (`native/crates/app/src/shell/window_calls.rs`, `register`, called from `shell/program.rs`; the window tools' rules stay in `window_plumbing/tools.rs`) (gap RUST-WINDOW-TOOLS). [changed 2026-12-13, user: D-END-Q-2-0-0 3a; factual correction, no behaviour change] Each is a gremlin-ctl command (`window key|click|drag|resize|set`, S10) and an MCP tool (S31). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S40** **`window.click {window, at, button?, count?}`** (W2) clicks in a window as the user's mouse would: `at` is an item (named as in S39, or any shown item with an objectName, such as a list row) clicked at its centre, or a point [x, y] in the window's own pixels (from S42's geometry); `button` is `left` (default), `right` or `middle`; `count` 1 (default) or 2 (a double click). A right click opens the item's menu where it has one (read with S42's `popup`). A point outside the window is `bad_args`; an item that isn't shown is `not_found`; a turned-off item is `refused`. It answers {clicked: the item's name or the point, at: [x, y]}. Log line "Clicked '<name or x,y>' in '<window>' by API". [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]

### window.close

Closes a window {window} (not the main window).

- MCP tool: `gremlin_window_close`
- Example: `gremlin-ctl call window.close '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Close a window; answers once it has closed. Refused for the main window and for a window that stays open (for example one asking about unsaved changes; the error gives the reason). No such window is not_found. With wait true the answer also has settled.

**Spec:**

- **S13** `window.close` refuses the main window. [user confirmed 2026-11-23: 3a]
- **S29** **Window actions say whether they worked.** `window.close` answers only after the window has closed; a window that stays open (e.g. it asks about unsaved changes) is `refused` with that reason. `window.type` checks the field kept the text; text the field refuses is `refused`. `window.open` with an id that isn't a main window command is `not_found` ("No command called '<id>'."), a command that can't be used now is `not_ready`, and a command that opens no window is `refused` and points to `run-command`. [user 2026-11-23, 6a and approved fix list, D-13-RESEARCH] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `window.open`'s `not_found` also covers an unknown open id (S143).
- **S53** **`window.list` also lists open popups** (D-CTL-API-ADDITIONS, Rust program): every popup that is open in a shown window (the Command Palette, a menu, a combo box's list) is a row {title: the popup's objectName, "popup" when it has none; visible: true; popup: true; window: the title of the window it is open in}. A window row has `popup: false`. Each popup row also says its kind (`popupKind`, S117 (built 2026-12-20, to-do 214)). Popups are listed so a test can see one left open; they are not windows: `window.read`, `window.close` and the other window calls name windows only and answer "no window" for a popup's name (read a popup through its window's details, where its rows carry `popup`, S42). [user 2026-12-13, D-CTL-API-ADDITIONS]

### window.close_all

Test mode: closes every window but the main one; lists the ones that stayed (asking) and the popups still open.

- MCP tool: `gremlin_window_close_all`
- Example: `gremlin-ctl call window.close_all`

No arguments.

**Answer (MCP description):** Close every window but the main one. Answers closed and stayed (a window asking about unsaved changes stays). Test mode only.

### window.drag

Drags from one item or point to another {window, from, to, button?}.

- MCP tool: `gremlin_window_drag`
- Example: `gremlin-ctl call window.drag '{"from": "...", "to": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `button` | str, one of `left`, `right`, `middle` | no | left (default), right or middle |
| `from` | any | yes | an item or a point [x, y] |
| `to` | any | yes | an item or a point [x, y] |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Drag from one item or point (start) to another (end) in a window: press, ten even moves, release, as a curve handle, card or canvas is dragged; only inside the program. A point outside the window is bad_args; no such item is not_found.

**Spec:**

- **S38** **The window tools act only inside the program.** `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set` and the extra `window.read` details (S39-S44) hand their keys and mouse events to the program's own window through Qt's in-program window-system queue (the path Qt's own test tools use), never through Windows' input (SendInput) or a hook, so nothing reaches another program, the PC's pointer or the keyboard; they never take a picture of the screen. They are allowed in normal mode as the other window actions are (S6); each answers after the program has handled the event, and each that changes something writes a system log line "... by API" at Warning level (S8, S18). They are the program's own code shared by both programs: the C++ is in the Qt shim (`native/crates/ui_shim/src/window_tools.cpp`) and the rules in Rust (`native/crates/ui/src/window_plumbing/tools.rs`); the Rust program registers them at its shell (`native/crates/app/src/shell/window_calls.rs`, `register`, called from `shell/program.rs`; the window tools' rules stay in `window_plumbing/tools.rs`) (gap RUST-WINDOW-TOOLS). [changed 2026-12-13, user: D-END-Q-2-0-0 3a; factual correction, no behaviour change] Each is a gremlin-ctl command (`window key|click|drag|resize|set`, S10) and an MCP tool (S31). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S41** **`window.drag {window, from, to, button?}`** (W2) presses at `from`, moves in 10 even steps and lets go at `to` (each an item or a point as in S40), the way a curve handle, a card or a canvas is dragged. It answers {from: [x, y], to: [x, y]}. Log line "Dragged from '<from>' to '<to>' in '<window>' by API". [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S125** **Shortcuts and drags** (answer 3). A keyboard shortcut that does what a button or menu item does runs that control's action (one action, several ways to start it). A drag that sets a value (a curve handle, a slider-like handle, a deadzone, a chip's size or place in the Device Mapping Editor) has an action that takes the value as an argument (for example `deviceMap.chip.move {row, x, y}`), and a drag that puts one thing on another (a library row onto a control's box, a control onto an open end, a file onto a list) has an action that takes the thing and the place as arguments; the Binding Flow Editor's drags are listed in S180, and a box's place is its saved place everywhere a box is named (`bindings.get` shows it), never a screen point; a point with no box yet (`flowEditor.select.area`, `flowEditor.box.add {x, y}`, a drop) is a drawn chart point, every place in the chart's data is a world point, and a move sends the drawn point (a gate's, less its control box's). [changed 2026-12-24, user: "2a, 3a" (question 3 a), D-16-WORLD-CANVAS] [changed 2026-12-24, lead: follows the user's answer 3a] (was: "(`bindings.get` shows it, `flowEditor.box.move` takes it)") (was: every box in the chart's data carries its `origin`, and the canvas sends the drawn point minus the origin for a move) [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 16); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] `window.key` and `window.drag` stay, for testing the key or the drag itself. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_device_map_actions.py::test_the_editor_lists_its_commands_and_window_actions`, `test_a_greyed_command_says_why_and_runs_after_edit_starts`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2, J; R20)] (not built yet: BINDING-FLOW stage 2) (was: S125 named only drags that set a value) (was: "the chart's places are the saved places"; now a box's place is its saved place and a point with no box yet is a drawn chart point)
- **S180** **Each drag is the same action as its button.** A library row onto empty chart or onto a control's box is `flowEditor.flow.insert` (S177); a control from the Setup tree onto an open end is `flowEditor.connection.fromSetup`; selected boxes onto Mine are `flowEditor.flow.save`; a `.gflow` file onto the Library is `actionLibrary.importFlow`; a library row onto a binding row is `<page>.row.insertItem` (S164); a box's move is `flowEditor.box.move`. `window.drag` stays for testing the drag itself (S125). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; R20)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

### window.errors

Qt warnings and QML errors since the program started (known harmless ones hidden) {since?, clear?, all?, window?, component?, allow?}.

- MCP tool: `gremlin_window_errors`
- Example: `gremlin-ctl call window.errors`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `all` | bool | no | also the known harmless messages |
| `allow` | list | no | more harmless texts for this call (parts of a line) |
| `clear` | bool | no | empty the list after reading it |
| `component` | str | no | only messages naming this QML file (a part) |
| `since` | int, 0.. | no | only messages after this number (the last answer's next) |
| `window` | str | no | only messages that name this window's QML file or title |

**Answer (MCP description):** QML warnings and errors the program logged (binding loops, type errors), known harmless ones hidden. Answers errors and next.

**Spec:**

- **S65** **`log.mark {text?}`** (W, harmless) writes one marker line to the system log ("API: mark <n> <text>") and answers {mark, n, file}: `mark` is the system log's size in bytes just before the line (give it to `log.since` as `after`), `n` the marker's count and `file` the log file's path. **`log.since {after, which?}`** (R) answers the lines of the system or trace log after a marker {lines, next, rotated}; `rotated: true` says the file was replaced and the answer starts from its beginning. Errors are not a separate call (answer 5a, one owner): the existing `log` call gains `which: "errors"`, which answers the Qt log's warning and error lines (`qt.log`'s ring, S54), the system log's Error lines and the Health count (S3) as `health` (null before Health is up), with `next`, the `qt.log` marker (S54), so the Qt part can be followed on. `window.errors` (S81) is the Qt part of the same ring, filtered to QML. [user 2026-12-19, answer 5a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::log_marks_since_and_the_errors_view`, `rs:app::shell::ctl_calls::log_calls::tests::the_errors_view_keeps_error_lines_and_qt_messages`] `log.since` notices a rotation by the log file itself (its identity), not by its size, and then answers the tail of the rotated file before the new one; `log.mark`'s answer takes the code's shape and the errors view gets the Health count and the marker. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] Rotation is noticed by the Windows file id (`gremlin_os_win::file_identity`), kept by `Markers` in `log_calls.rs`. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `log.since` gains the search mode (S155).

### window.find

Every shown item called {item} (objectName or text) with its position {window, item, by?, limit?}.

- MCP tool: `gremlin_window_find`
- Example: `gremlin-ctl call window.find '{"item": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `by` | str, one of `name`, `text` | no | only objectNames or only texts (default: names, else texts) |
| `item` | str | yes | an objectName or the shown text |
| `limit` | int, 1..500 | no | at most this many (default 50) |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Find every shown item called item (objectName or text) with its position. No match is an empty list, not an error (use gremlin_window_wait to make absence an error).

### window.key

Presses keys in a window {window, keys, item?}.

- MCP tool: `gremlin_window_key`
- Example: `gremlin-ctl call window.key '{"keys": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `item` | str | no | an item that takes the focus first |
| `keys` | str | yes | key names separated by spaces, e.g. "Ctrl+F Esc" |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Press keys in one of the program's windows, as the user's keyboard would, but only inside the program (never the PC's keyboard): shortcuts such as Ctrl+F work. Answers the keys sent and the item with the focus after. An unknown key name is bad_args; no such window or item is not_found; a turned-off item is refused.

**Spec:**

- **S38** **The window tools act only inside the program.** `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set` and the extra `window.read` details (S39-S44) hand their keys and mouse events to the program's own window through Qt's in-program window-system queue (the path Qt's own test tools use), never through Windows' input (SendInput) or a hook, so nothing reaches another program, the PC's pointer or the keyboard; they never take a picture of the screen. They are allowed in normal mode as the other window actions are (S6); each answers after the program has handled the event, and each that changes something writes a system log line "... by API" at Warning level (S8, S18). They are the program's own code shared by both programs: the C++ is in the Qt shim (`native/crates/ui_shim/src/window_tools.cpp`) and the rules in Rust (`native/crates/ui/src/window_plumbing/tools.rs`); the Rust program registers them at its shell (`native/crates/app/src/shell/window_calls.rs`, `register`, called from `shell/program.rs`; the window tools' rules stay in `window_plumbing/tools.rs`) (gap RUST-WINDOW-TOOLS). [changed 2026-12-13, user: D-END-Q-2-0-0 3a; factual correction, no behaviour change] Each is a gremlin-ctl command (`window key|click|drag|resize|set`, S10) and an MCP tool (S31). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S39** **`window.key {window, keys, item?}`** (W1) presses keys in a window, each pressed and let go in order. `keys` is one or more key names separated by spaces, each with optional modifiers joined by "+": "Ctrl+F", "Esc", "Shift+Tab", "Enter F2". Key names: a single character, `Enter` (`Return`), `Esc` (`Escape`), `Tab`, `Backspace`, `Delete` (`Del`), `Insert`, `Space`, `Up`, `Down`, `Left`, `Right`, `Home`, `End`, `PageUp`, `PageDown`, `F1`-`F12`, `Menu`; modifiers `Ctrl`, `Shift`, `Alt`, `Meta` (any case). With `item` (an objectName, or a button's, check's or text's shown text, or a field's placeholder) that item takes the keyboard focus first; without it the keys go to the item that has the focus, as the user's would, and the window's shortcuts (Ctrl+F, Ctrl+Z) work. The window is made the active window first. It answers {keys: [the names as sent], focused: the name of the item with the focus afterwards ("" for none)}. An unknown key name is `bad_args` ("No key called '<name>'."), more than 50 keys is `bad_args`, an unknown or turned-off `item` is `not_found` / `refused`. The log line is "Pressed keys '<keys>' in '<window>' by API". [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S125** **Shortcuts and drags** (answer 3). A keyboard shortcut that does what a button or menu item does runs that control's action (one action, several ways to start it). A drag that sets a value (a curve handle, a slider-like handle, a deadzone, a chip's size or place in the Device Mapping Editor) has an action that takes the value as an argument (for example `deviceMap.chip.move {row, x, y}`), and a drag that puts one thing on another (a library row onto a control's box, a control onto an open end, a file onto a list) has an action that takes the thing and the place as arguments; the Binding Flow Editor's drags are listed in S180, and a box's place is its saved place everywhere a box is named (`bindings.get` shows it), never a screen point; a point with no box yet (`flowEditor.select.area`, `flowEditor.box.add {x, y}`, a drop) is a drawn chart point, every place in the chart's data is a world point, and a move sends the drawn point (a gate's, less its control box's). [changed 2026-12-24, user: "2a, 3a" (question 3 a), D-16-WORLD-CANVAS] [changed 2026-12-24, lead: follows the user's answer 3a] (was: "(`bindings.get` shows it, `flowEditor.box.move` takes it)") (was: every box in the chart's data carries its `origin`, and the canvas sends the drawn point minus the origin for a move) [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 16); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] `window.key` and `window.drag` stay, for testing the key or the drag itself. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_device_map_actions.py::test_the_editor_lists_its_commands_and_window_actions`, `test_a_greyed_command_says_why_and_runs_after_edit_starts`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2, J; R20)] (not built yet: BINDING-FLOW stage 2) (was: S125 named only drags that set a value) (was: "the chart's places are the saved places"; now a box's place is its saved place and a point with no box yet is a drawn chart point)

### window.list

Every window: title and whether it is shown; also each open popup (popup: true, in window) (13 S53).

- MCP tool: `gremlin_windows`
- Example: `gremlin-ctl call window.list`

No arguments.

**Answer (MCP description):** The program's windows: shown title and whether each is visible. Use the titles with the other gremlin_window_* tools.

**Spec:**

- **S53** **`window.list` also lists open popups** (D-CTL-API-ADDITIONS, Rust program): every popup that is open in a shown window (the Command Palette, a menu, a combo box's list) is a row {title: the popup's objectName, "popup" when it has none; visible: true; popup: true; window: the title of the window it is open in}. A window row has `popup: false`. Each popup row also says its kind (`popupKind`, S117 (built 2026-12-20, to-do 214)). Popups are listed so a test can see one left open; they are not windows: `window.read`, `window.close` and the other window calls name windows only and answer "no window" for a popup's name (read a popup through its window's details, where its rows carry `popup`, S42). [user 2026-12-13, D-CTL-API-ADDITIONS]
- **S63** **`wait.until {what, field?, equals? | not_equals? | exists?, args?, timeout_s?, interval_ms?}`** (R) waits (S59) until a small declarative condition holds on a read call: `what` is the name of a call that only reads (`state`, `window.list`, `events.tail`, `outputs.recent`, ...; a call that isn't one is `refused`, an unknown name `unknown_call`), polled with `args` every `interval_ms` (default 50) without its log line; `field` is a dotted path into the result (numbers index lists; none: the whole result). The condition is `equals` (the value is that), `not_equals`, or `exists` (true: the path is present; false: absent); none given: the value is truthy, e.g. `{what: "state", field: "run", equals: "running"}`. No expressions. The answer is {met: true, waited_ms, value}; the limit passing (`timeout_s`, default 10, at most 30) is the `timeout` error whose text says what was last read. gremlin-ctl: `wait until state FIELD VALUE [SECONDS]` makes the `state` form; the other conditions are made with `call wait.until '{...}'`. [decision 2026-12-19: the code's design stands over the first draft's state/event/window/setting/output kinds] **`wait.idle {timeout_s?}`** (R) waits until the program has nothing pending on any path a test cares about, in this order, each bounded: the main-thread job queue empty, the input thread's queue empty, the pump caught up, macros settled (S35), keys sent, no window still opening or animating; it answers {idle: true, waited_ms}. In normal mode only the parts that exist are checked. Neither takes an action. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_idle_the_wait_flag_and_the_batch`]
- **S117** **Popups are named by their type.** Every popup row (`window.list` S53, `window.popups` S81, the `popup` field of details rows S42) gives `popupKind`: `message` (a box with a message or question and its buttons: ErrorDialog, ConfirmDialog, DismissibleDialog, TextInputDialog and every QML Dialog; the profile-load notice "<device>: 1 binding output not found." is one), `menu`, `tooltip`, `list` (a combo box's or drop-down's list), `palette` (the Command Palette) or `popup` (any other). The kind comes from the popup's Qt class where that tells it (Menu, ToolTip, Dialog, a ComboBox's popup) and otherwise from a `popupKind` property the popup declares (the program's message boxes are plain Popups); a test can wait for (`window.wait {popup}`) or answer a `message` without mistaking a tooltip left open for it. (built 2026-12-20, to-do 214). (tests: `rs:ui::window_plumbing::tools::tests::popups_carry_a_kind_in_the_list_the_popups_and_the_details`, `wait_for_a_popup_by_its_kind`, `test/parity_ui/test_action_list.py::test_popups_carry_their_kind`) [user 2026-12-20, to-do 214 "approved to build", "proceed with the next build", D-13-ACTION-LIST]
- **S161** **The three new windows are windows of the action list.** The Binding Flow Editor (window key `flowEditor`), the Action Library (`actionLibrary`) and the update window (`convert`, titled **Update your files for the Binding Flow Editor**) declare their actions in their own code when they load, as S119 says. `window.list`, `window.read` and `action.list {window}` name them by the window's own title (S6, 01 S57): "Binding Flow Editor", "Action Library" and "Update your files for the Binding Flow Editor". `action.list` on the first two while closed opens them first (S119); on the update window while closed it answers `not_ready` and says that the window opens only when there are files to update (16 S277). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, L; question 30)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### window.move

Moves one of the program's windows {window, x, y | screen}: to a position, kept inside a screen's area, or centred on a screen by its name (screens.list). Outside test mode it needs confirm: true (13 S142).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call window.move '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: needed outside test mode, because the call changes what is on the screen |
| `screen` | str | no | a screen's name from screens.list (instead of x and y) |
| `window` | str | yes | the window's shown title, any case; only the program's own windows |
| `x` | int | no | the left edge in desktop pixels (with y) |
| `y` | int | no | the top edge in desktop pixels (with x) |

**Spec:**

- **S142** **`window.move {window, x, y | screen}`** and **`window.state {window, state: normal|minimized|maximized|hidden}`** (W; C outside test mode, setting 12) place only the program's own windows. `window.move` keeps the window inside a screen's area, and `hidden` is refused for the main window, with a sentence that says why (setting 40). **`screens.list`** (R) answers each screen as {name, x, y, width, height, scale, refresh, primary, windows}; it is also the facts owner's `screens` section. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:ui::window_plumbing::tools::place::tests::*, rs:app::shell::window_place_calls::tests::*, test_future_calls.py]

### window.open

Opens a window by its menu command id, or a page or editor by its open id, {id, args?}; answers when it shows (commands lists the ids).

- MCP tool: `gremlin_window_open`
- Example: `gremlin-ctl call window.open '{"id": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `args` | object | no | the arguments an open id needs (its args in open_ids), such as device |
| `id` | str | yes | a menu command id or an open id from commands |
| `wait` | bool | no | true: answer once the program has settled after the call (wait.idle). |

**Answer (MCP description):** Open a window by running its menu command, or open a page or editor by its open id with args, where the program normally opens it. An id that isn't a main window command is not_found, a command that can't be used now is not_ready, and a command that opens no window is refused (use gremlin_run_command for it). With wait true the answer also has settled.

**Spec:**

- **S17** `commands` lists only the main window's commands (owner "main", 45 today), and `command.run` refuses other windows' commands. An id that isn't one of these commands (unknown, or another window's) is an error: the call fails with "No command called '<id>'" (gremlin-ctl exit 1); a known command that can't be used now answers {"ran": false}. `commands` and `command.run` stay as they are, for the main menu; every other window's buttons, menu items and links (and the main window's own) are reached with `action.list` / `action.run` (S118) (built 2026-12-20, to-do 214). [changed 2026-12-20, D-13-ACTION-LIST] [user confirmed 2026-11-23: a; unknown ids an error: user 2026-11-23, 1a, D-13-SWEEP] [test: rs:ctl::help_vs_python::help_json_lists_the_commands] [test-gap: partly - commands lists only main window's] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `commands` and `window.open` also take the page and editor open ids (S143).
- **S27** **One wording style.** Every message is one sentence ending in a full stop; names of windows, buttons, fields, commands, settings and files are in 'single quotes'; a missing argument reads "<call> needs <argument>."; the same thing has the same argument name in every call (the menu command id is `id` in `command.run` and `window.open`). [user 2026-11-23, 11a, D-13-RESEARCH]
- **S29** **Window actions say whether they worked.** `window.close` answers only after the window has closed; a window that stays open (e.g. it asks about unsaved changes) is `refused` with that reason. `window.type` checks the field kept the text; text the field refuses is `refused`. `window.open` with an id that isn't a main window command is `not_found` ("No command called '<id>'."), a command that can't be used now is `not_ready`, and a command that opens no window is `refused` and points to `run-command`. [user 2026-11-23, 6a and approved fix list, D-13-RESEARCH] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `window.open`'s `not_found` also covers an unknown open id (S143).
- **S57** **The plugin menu commands are in the command list.** `plugins.window` and one `plugin.open.<id>` for each plugin that is on (owner `plugins`) are in the command list, so `commands`, `command.run`, `window.open` and the window audit reach them (S5; 15 S3). [user 2026-12-19, "approve as recommended", D-PROGRAM-PLUGINS] [changed 2026-12-19, user: "approve as recommended", D-PROGRAM-PLUGINS] [test: planned, QML agent]
- **S119** **Declaration: a live list, each window adds its own** (answer 1). The list lives in `theme/Gremlin/Menus/commands.js` (the menu commands' registry, extended); each window, page, action editor and plugin window declares its actions in its own code when it loads and takes them away when it closes or unloads (its owner). An action's `run` is the same function the control's click calls, so a click and an action cannot drift; the control names its action with `actionId` (a menu item with `command:`, as today). The main window's menu commands are its entries in the same list (one record serves the menu, the palette, a shortcut, a button and the API). `action.list` on a window that is not open opens it first, as `window.open` does, and answers when it has loaded (bounded); a window that opens only for something (Module Setup or an Output View for a device) is opened by its parent's action with that argument, and `action.list` on it while it is closed answers `not_ready` naming that action. With `page` (the main window's pages: home, bindings, logical, keyboard, osc, outputView, xboxView) the page is shown first, as its own menu command does; without it the answer holds the window's own actions and those of the page shown now. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_action_list.py::test_list_on_a_closed_window_opens_it_first`, `test_action_list_view.py::test_window_lists_its_actions`, `test_setup_window_actions.py`, `test_device_map_actions.py`) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]
- **S143** **Every page and editor has an open id.** Each page (Keyboard, Output View, Logical Device, OSC, a device's Device Bindings) and each editor (a binding's action editor, Sensitivity) declares an open id, with the arguments it needs (device, binding), in a list of open ids beside the one command list; the menu, shortcuts and command palette never read it (setting 28). The Backend answers them with two calls of its own, `open_id_list` and `run_open_id`; open ids are not rows of the command list, so `command.run` with an open id answers `not_found`. The Device Mapping Editor and Calibration keep their existing window ids (`tools.deviceMappingEditor`, `tools.calibration`). `window.open {id, args?}` takes both kinds and answers when the page shows. An argument that names a device (a page's `device`) may be the device's id (any case, with or without braces, 04 S109) or its shown name, as S124 allows for rows; a name that several devices share is `bad_args` listing their ids. [changed 2026-12-24, user: 'all approved as recommended' (question 12 a of the 07:45 list)] (was: how a device argument is named not said; the program accepted both) [lead's reading, not in question 12 a's words: the several-devices rule copies S124's rule for rows, "matches several is `bad_args` listing them"] This changes the ui crate's `Commands` and `open_call`, Main.qml's handed-over list, and `commands` (S17) and `window.open`'s `not_found` (S29). A guard test fails on a page or editor with no open id. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [changed 2026-12-22, user: "7 thru 18 approved as recommended", D-FUTURE-ANSWERS] [test: test_open_ids.py, rs:ui::window_plumbing::tools::window_calls::tests::*, rs:app::shell::window_calls::tests::*, rs:app::shell::ctl_calls::tests::commands_lists_the_open_ids_beside_the_menu_commands, test_future_calls.py]
- **S162** **Opening the editor and the Library.** `tools.bindingFlowEditor` and `tools.actionLibrary` are menu commands of the main window (Tools › Mapping, the Command Palette) and open ids for `window.open` (S143); the toolbar's **Flow Editor** button runs the same action as `tools.bindingFlowEditor`. There is one Binding Flow Editor window: running the action again raises it. With no arguments it shows what it showed when it was closed (everything the first time); `window.open {id: "tools.bindingFlowEditor", args: {device, control, mode?}}` shows that control, named as S124 names rows (an unknown one is `not_found`, one that several share is `bad_args` listing them). Both commands work while the profile is running, the editor then opening for looking and moving only (04 S49; 16 S92). `tools.actionLibrary` comes with the Library (stage 2). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; questions 30, 31, 44)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### window.popups

Every open popup, menu and dialog with its entries {window?}.

- MCP tool: `gremlin_window_popups`
- Example: `gremlin-ctl call window.popups`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `window` | str | no | only this window (its shown title) |

**Answer (MCP description):** The open popups and menus in all windows, with their items.

**Spec:**

- **S117** **Popups are named by their type.** Every popup row (`window.list` S53, `window.popups` S81, the `popup` field of details rows S42) gives `popupKind`: `message` (a box with a message or question and its buttons: ErrorDialog, ConfirmDialog, DismissibleDialog, TextInputDialog and every QML Dialog; the profile-load notice "<device>: 1 binding output not found." is one), `menu`, `tooltip`, `list` (a combo box's or drop-down's list), `palette` (the Command Palette) or `popup` (any other). The kind comes from the popup's Qt class where that tells it (Menu, ToolTip, Dialog, a ComboBox's popup) and otherwise from a `popupKind` property the popup declares (the program's message boxes are plain Popups); a test can wait for (`window.wait {popup}`) or answer a `message` without mistaking a tooltip left open for it. (built 2026-12-20, to-do 214). (tests: `rs:ui::window_plumbing::tools::tests::popups_carry_a_kind_in_the_list_the_popups_and_the_details`, `wait_for_a_popup_by_its_kind`, `test/parity_ui/test_action_list.py::test_popups_carry_their_kind`) [user 2026-12-20, to-do 214 "approved to build", "proceed with the next build", D-13-ACTION-LIST]

### window.press

Presses a button {window, button} (text or objectName).

- MCP tool: `gremlin_window_press`
- Example: `gremlin-ctl call window.press '{"button": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `button` | str | yes | its text or objectName |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Press a button in a window, as if the user clicked it (it may change, delete or close things). The system log notes it was the API. No such window or button is not_found; a disabled button is refused.

**Spec:**

- **S14** A mouse area counts as a button for `window.read` and `window.press` only when it has an object name. [user confirmed 2026-11-23: 3a]
- **S16** `window.press` and `window.type` work on a hidden window when the item itself is set visible. [user confirmed 2026-11-23: 3a]
- **S44** **`window.set {window, item, value}`** (W5) sets a combo box (`value` its shown text, or its index as a number), a spin box or a slider (a number; clamped by the control as the user's typing or dragging is) or a tab bar (a tab's text or index) as the user picking it would: the control's own "the user changed it" signal runs (`activated`, `valueModified`, `moved`), so the program saves or applies the change as it does for the user. It answers {value: the value it shows afterwards}. A value the combo box or tab bar hasn't got is `not_found`; any other kind of item is `refused` ("'<name>' isn't a combo box, spin box, slider or tab bar."); a turned-off one is `refused`. Log line "Set '<item>' to '<value>' in '<window>' by API". Check boxes and switches use `window.press`. A range slider (two handles, `NumericalRangeSlider`'s `<name>Slider`) takes `[low, high]` or `"low..high"` and reads as `[low, high]` (anything else `bad_args`). A spin box that is the inner box of a decimal box (`FloatSpinBox`, named `<name>Field`) takes and reports its decimal value (0.25), not whole steps; `window.set` rounds to the box's decimals. [user 2026-12-20, to-do 223: "a"] [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S123** **Destructive actions ask the same question** (answer 4). An action whose click asks a question (Delete, Clear, Remove, Reset Devices, Replace, Swap, Restore from History, Exit; `Confirm.ask` and the program's other message boxes) is declared `destructive: true` (and `undoable` as its question says). `action.run` without `confirm` opens the same question a click would and answers {ran: true, asked: "<question title>"}; a test answers it with the question box's own actions (`message.yes`, `message.no`, `message.ok`, declared by the box, S117 `message`) or `window.press`. With `confirm: true` the question is answered Yes in the same step, and the log line says so ("API: action.run <window> <id> confirm: true, answered Yes: <question title>"). `confirm` on an action that is not destructive is `bad_args`. The S58 safety rule still holds: an action that touches the real PC (drivers, HidHide, device resets, displays off) keeps its own refusals outside test mode. **Restart Now** (`drivers.restartNow`, restarts Windows) is destructive: `action.run` refuses it unless the call passes `confirm: true`, and the program logs it [user 2026-12-20, "approved", answer a]. (built 2026-12-20, to-do 214). (tests: `test/parity_ui/test_action_list.py::test_a_destructive_action_asks_then_runs_with_confirm`, `test_confirm_on_an_action_that_does_not_ask_is_bad_args`, `test_setup_window_actions.py::test_manage_modes_add_and_confirmed_delete`, `test_device_map_actions.py::test_reset_layout_asks_unless_confirmed`, `test_actions_216_ask.py::test_main_window_close_question_answers_discard`, `test_module_setup_leave_question_answers_discard` (message.discard)) [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST]

### window.read

A window's shown text, buttons, checks and fields {window}; the Binding Flow Editor also gives its chart as flowEditor.

- MCP tool: `gremlin_window_read`
- Example: `gremlin-ctl call window.read '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `details` | bool | no | also geometry, colour, focus, selection, tool tips, popups, values, named items, visible, opacity and a side panel's open and panelWidth (13 S42, S52) |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** A window's visible text, buttons, fields and check boxes as a list (kind, name, text, enabled). Use it before gremlin_window_press or gremlin_window_type to find the names; with details, before gremlin_window_click, gremlin_window_drag or gremlin_window_set. No such window is not_found. On the Binding Flow Editor the answer also has flowEditor, the editor's chart (modes, bindings, central, guides, boxes, connections) as an object.

**Spec:**

- **S14** A mouse area counts as a button for `window.read` and `window.press` only when it has an object name. [user confirmed 2026-11-23: 3a]
- **S15** `window.read` rows also give "checked" for check boxes and "placeholder" for fields. [user confirmed 2026-11-23: 3a] (Each row gives only the state fields of its type, S116; named items with no text are listed, S115 (built 2026-12-20, to-do 214).)
- **S38** **The window tools act only inside the program.** `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set` and the extra `window.read` details (S39-S44) hand their keys and mouse events to the program's own window through Qt's in-program window-system queue (the path Qt's own test tools use), never through Windows' input (SendInput) or a hook, so nothing reaches another program, the PC's pointer or the keyboard; they never take a picture of the screen. They are allowed in normal mode as the other window actions are (S6); each answers after the program has handled the event, and each that changes something writes a system log line "... by API" at Warning level (S8, S18). They are the program's own code shared by both programs: the C++ is in the Qt shim (`native/crates/ui_shim/src/window_tools.cpp`) and the rules in Rust (`native/crates/ui/src/window_plumbing/tools.rs`); the Rust program registers them at its shell (`native/crates/app/src/shell/window_calls.rs`, `register`, called from `shell/program.rs`; the window tools' rules stay in `window_plumbing/tools.rs`) (gap RUST-WINDOW-TOOLS). [changed 2026-12-13, user: D-END-Q-2-0-0 3a; factual correction, no behaviour change] Each is a gremlin-ctl command (`window key|click|drag|resize|set`, S10) and an MCP tool (S31). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S42** **`window.read {window, details?}`** (W3, W6): without `details` the answer is unchanged (S6, S15). With `details: true` it also gives `geometry` {x, y, width, height} of the window, `focused` (the name of the item with the keyboard focus, "" for none), and on each row `x`, `y`, `width`, `height` (in the window's pixels, whole numbers), `focus` (has the keyboard focus), `color` (the item's own colour, else its background's, as "#rrggbb", "#aarrggbb" when not opaque, "" for none), `selected` (its `selected`, `highlighted` or `isCurrentItem`, false when it has none), `tooltip` (its tool tip text, "" for none), `popup` (the objectName of the open popup or menu the row is in, "popup" when it has none, "" when it isn't in one) and `value` (a combo box's shown text, a spin box's or slider's number, a tab bar's current tab); and rows of kind `item` for every other shown item that has an objectName (a list row, a card, a canvas), with the first shown text inside it. [user 2026-12-12, D-RUST-J-WINDOW-TOOLS] `window.read` on the Binding Flow Editor (window key `flowEditor`) also answers a top-level `flowEditor` key, the editor's current chart JSON as an object (its `layout`, `bounds`, `modes`, the top-level `bindings` and `central`, `guides`, `boxes` and `connections`: 16 S69's chart with no bands) [changed 2026-12-24, user: "with no bands" / "approved as recommended", D-16-NO-BANDS] (was: `lanes` with each lane's bindings), with or without `details`; it is read from the editor's one owner (the `chartJson` of its `FlowEditor`, the same string the canvas draws from, not a copy), read-only, and no other window has the key. [changed 2026-12-24, user: "approved as recommended" (question 35 a), D-13-FLOW-READ]
- **S52** **`window.read` details tell whether each row is shown and the editor side panels' state** (D-CTL-API-ADDITIONS, Rust program): with `details: true` every row also gives `visible` (the item's own `visible`) and `opacity` (its own opacity, 0 to 1). Items that are hidden or have opacity 0 are still left out of the answer with everything under them (S42), so a listed row has `visible: true` and an `opacity` above 0; the fields let a test see a fade (0 < opacity < 1) and a client that reads rows from another source tell hidden from shown. A row for an item that declares a panel (an item with the properties `open` and `panelWidth`: the Device Mapping Editor's `chipsSide` and `layersSide` side panels) also gives `open` (whether the panel is open) and `panelWidth` (its open width in pixels), so a test can check that a panel marked open is drawn as wide as it should be. The fields are added, nothing is removed: the API version stays 2. [user 2026-12-13, D-CTL-API-ADDITIONS: "add them all"]
- **S53** **`window.list` also lists open popups** (D-CTL-API-ADDITIONS, Rust program): every popup that is open in a shown window (the Command Palette, a menu, a combo box's list) is a row {title: the popup's objectName, "popup" when it has none; visible: true; popup: true; window: the title of the window it is open in}. A window row has `popup: false`. Each popup row also says its kind (`popupKind`, S117 (built 2026-12-20, to-do 214)). Popups are listed so a test can see one left open; they are not windows: `window.read`, `window.close` and the other window calls name windows only and answer "no window" for a popup's name (read a popup through its window's details, where its rows carry `popup`, S42). [user 2026-12-13, D-CTL-API-ADDITIONS]
- **S115** **`window.read` lists named items that have no text.** An item with an objectName is a row whether or not it shows text: a text or label with an objectName and no text (the vJoy Viewer's mode badge box while it is empty) is a row with `text: ""`, in the plain answer and with `details`. Unnamed items with no text are still left out, as before. Today a text row with no text is dropped even when it is named (`window_plumbing/windows.rs` `read_items`, `tools.rs` `detail_rows`), so a test cannot see that the box is there. (built 2026-12-20, to-do 214). (tests: `rs:ui::window_plumbing::tools::tests::a_named_text_with_no_text_is_listed_in_both_reads`, `test/parity_ui/test_action_list.py::test_a_named_item_with_no_text_is_listed`) [user 2026-12-20, to-do 214 "approved to build", "proceed with the next build", D-13-ACTION-LIST]
- **S127** **The guard: no control without an action.** Value controls (text fields, drop-down lists, number boxes, sliders, tab bars) stay on `window.set` / `window.type` and outside the guard; one gets an action only when changing it does more than set a value (tests: `rs:app::tests::action_guard::every_acting_control_has_an_action_or_a_reason`, `every_menu_row_built_in_code_names_its_action`, the live check in `native/crates/app/tests/window_audit.rs`, `test/parity_ui/test_action_list.py::test_window_read_rows_carry_the_action_and_exempt`) [user 2026-12-20: "as recommended", answer a]. Two tests fail on any Button, menu item, link (a mouse area or tap handler that acts) or acting check box that has no action: (1) a source scan, no Qt, over `qml/`, `action_plugins/`, `plugins/*/ui/` and `theme/` uses (not the style's own definitions): each such control sets `actionId` (a menu item `command:`), or sets `noAction` with a reason (only for a control that does nothing on its own, such as a label-like button that only shows a tooltip); (2) a live check in the window audit's style: for every window the command list reaches, each acting row of `window.read` gives an `action` field (the control's `actionId`) that is in that window's `action.list`, and every listed action's id is unique. `window.read` rows give `action` for this (S42 details and the plain answer), and `exempt: true` for a control that sets `noAction`. The pinned id list of S120 is a third test. **The Input Tester is exempt** as a separate program: its controls stay `noAction` with the reason, and it gets its own action list later (to-do 214) [user 2026-12-20, "approved"]. (built 2026-12-20, to-do 214). [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, ACTION-GUARD2, built, awaiting the batch build] The guard also checks the ids, as the section 11 line ACTION-GUARD2 says: every used id is declared, every id-like literal follows S120's pattern and every computed-id prefix names a window (computed suffixes are unchecked). [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; R20)] (not built yet: BINDING-FLOW stage 1) (was: the guard saw controls only; the editor's chart is drawn, not made of controls) Every gesture the Binding Flow Editor's chart takes (a press, a drag, a drop, a right-click item) has a declared action in the window's `action.list`, named in S169-S182, and the code that handles a press, a drag or a drop on the chart sets `actionId` or `noAction` like any other control.
- **S161** **The three new windows are windows of the action list.** The Binding Flow Editor (window key `flowEditor`), the Action Library (`actionLibrary`) and the update window (`convert`, titled **Update your files for the Binding Flow Editor**) declare their actions in their own code when they load, as S119 says. `window.list`, `window.read` and `action.list {window}` name them by the window's own title (S6, 01 S57): "Binding Flow Editor", "Action Library" and "Update your files for the Binding Flow Editor". `action.list` on the first two while closed opens them first (S119); on the update window while closed it answers `not_ready` and says that the window opens only when there are files to update (16 S277). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, L; question 30)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### window.resize

Resizes a window {window, width, height}.

- MCP tool: `gremlin_window_resize`
- Example: `gremlin-ctl call window.resize '{"height": 1, "width": 1, "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `height` | int, 1..10000 | yes | pixels |
| `width` | int, 1..10000 | yes | pixels |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Resize a window as dragging its edge would; its minimum and maximum sizes still apply. Answers the size it took. No such window is not_found.

**Spec:**

- **S38** **The window tools act only inside the program.** `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set` and the extra `window.read` details (S39-S44) hand their keys and mouse events to the program's own window through Qt's in-program window-system queue (the path Qt's own test tools use), never through Windows' input (SendInput) or a hook, so nothing reaches another program, the PC's pointer or the keyboard; they never take a picture of the screen. They are allowed in normal mode as the other window actions are (S6); each answers after the program has handled the event, and each that changes something writes a system log line "... by API" at Warning level (S8, S18). They are the program's own code shared by both programs: the C++ is in the Qt shim (`native/crates/ui_shim/src/window_tools.cpp`) and the rules in Rust (`native/crates/ui/src/window_plumbing/tools.rs`); the Rust program registers them at its shell (`native/crates/app/src/shell/window_calls.rs`, `register`, called from `shell/program.rs`; the window tools' rules stay in `window_plumbing/tools.rs`) (gap RUST-WINDOW-TOOLS). [changed 2026-12-13, user: D-END-Q-2-0-0 3a; factual correction, no behaviour change] Each is a gremlin-ctl command (`window key|click|drag|resize|set`, S10) and an MCP tool (S31). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S43** **`window.resize {window, width, height}`** (W4; each 1-10000) sets a window's size as dragging its edge would (its minimum and maximum sizes still apply) and answers the size it took {width, height}. The main window too. Log line "Resized '<window>' to <width>x<height> by API". [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]

### window.screenshot

A PNG of one window, or of one item {window, path, item?, margin?}.

- MCP tool: `gremlin_window_screenshot`
- Example: `gremlin-ctl call window.screenshot '{"path": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `item` | str | no | an item (objectName or text) to cut out |
| `margin` | int | no | pixels around the item, 0-200 (with item) |
| `path` | str | yes | the full path of a .png file |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Take a picture of one Gremlin window (the window only), or of one item in it, save it as a PNG file and return the picture itself, with the file's path and size. Refused for a short (relative) path ("Give the full path."); no such window is not_found; an item that isn't shown is not_ready.

**Spec:**

- **S30** **File paths are full paths.** `profile.load` and `window.screenshot` refuse a short (relative) path with "Give the full path." (`bad_args`); gremlin-ctl turns a typed short path into a full one before sending. [user 2026-11-23, 7a, D-13-RESEARCH]

### window.scroll

Scrolls a list {window, item?, to?, by?, target?}.

- MCP tool: `gremlin_window_scroll`
- Example: `gremlin-ctl call window.scroll '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `by` | any | no | pixels down (negative up), or "page" / "-page" |
| `item` | str | no | the list's objectName (default: the one around target, or the only one) |
| `target` | str | no | an item that must show (its name or text) |
| `to` | str, one of `top`, `bottom`, `item` | no | top, bottom, or item (until target shows) |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Scroll a list or area in a window to the top, the bottom or an item, or by pixels or a page; inside the program only.

### window.set

Sets a combo box, spin box, slider or tab bar {window, item, value}.

- MCP tool: `gremlin_window_set`
- Example: `gremlin-ctl call window.set '{"item": "...", "value": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `item` | str | yes | its objectName |
| `value` | any | yes | an entry's text or index, or a number |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Set a combo box, spin box, slider or tab bar as the user picking it would (the program saves or applies it as for the user). Answers the value shown after. An entry that isn't there is not_found; any other kind of item, or a turned-off one, is refused.

**Spec:**

- **S38** **The window tools act only inside the program.** `window.key`, `window.click`, `window.drag`, `window.resize`, `window.set` and the extra `window.read` details (S39-S44) hand their keys and mouse events to the program's own window through Qt's in-program window-system queue (the path Qt's own test tools use), never through Windows' input (SendInput) or a hook, so nothing reaches another program, the PC's pointer or the keyboard; they never take a picture of the screen. They are allowed in normal mode as the other window actions are (S6); each answers after the program has handled the event, and each that changes something writes a system log line "... by API" at Warning level (S8, S18). They are the program's own code shared by both programs: the C++ is in the Qt shim (`native/crates/ui_shim/src/window_tools.cpp`) and the rules in Rust (`native/crates/ui/src/window_plumbing/tools.rs`); the Rust program registers them at its shell (`native/crates/app/src/shell/window_calls.rs`, `register`, called from `shell/program.rs`; the window tools' rules stay in `window_plumbing/tools.rs`) (gap RUST-WINDOW-TOOLS). [changed 2026-12-13, user: D-END-Q-2-0-0 3a; factual correction, no behaviour change] Each is a gremlin-ctl command (`window key|click|drag|resize|set`, S10) and an MCP tool (S31). [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S44** **`window.set {window, item, value}`** (W5) sets a combo box (`value` its shown text, or its index as a number), a spin box or a slider (a number; clamped by the control as the user's typing or dragging is) or a tab bar (a tab's text or index) as the user picking it would: the control's own "the user changed it" signal runs (`activated`, `valueModified`, `moved`), so the program saves or applies the change as it does for the user. It answers {value: the value it shows afterwards}. A value the combo box or tab bar hasn't got is `not_found`; any other kind of item is `refused` ("'<name>' isn't a combo box, spin box, slider or tab bar."); a turned-off one is `refused`. Log line "Set '<item>' to '<value>' in '<window>' by API". Check boxes and switches use `window.press`. A range slider (two handles, `NumericalRangeSlider`'s `<name>Slider`) takes `[low, high]` or `"low..high"` and reads as `[low, high]` (anything else `bad_args`). A spin box that is the inner box of a decimal box (`FloatSpinBox`, named `<name>Field`) takes and reports its decimal value (0.25), not whole steps; `window.set` rounds to the box's decimals. [user 2026-12-20, to-do 223: "a"] [user 2026-12-12, D-RUST-J-WINDOW-TOOLS]
- **S127** **The guard: no control without an action.** Value controls (text fields, drop-down lists, number boxes, sliders, tab bars) stay on `window.set` / `window.type` and outside the guard; one gets an action only when changing it does more than set a value (tests: `rs:app::tests::action_guard::every_acting_control_has_an_action_or_a_reason`, `every_menu_row_built_in_code_names_its_action`, the live check in `native/crates/app/tests/window_audit.rs`, `test/parity_ui/test_action_list.py::test_window_read_rows_carry_the_action_and_exempt`) [user 2026-12-20: "as recommended", answer a]. Two tests fail on any Button, menu item, link (a mouse area or tap handler that acts) or acting check box that has no action: (1) a source scan, no Qt, over `qml/`, `action_plugins/`, `plugins/*/ui/` and `theme/` uses (not the style's own definitions): each such control sets `actionId` (a menu item `command:`), or sets `noAction` with a reason (only for a control that does nothing on its own, such as a label-like button that only shows a tooltip); (2) a live check in the window audit's style: for every window the command list reaches, each acting row of `window.read` gives an `action` field (the control's `actionId`) that is in that window's `action.list`, and every listed action's id is unique. `window.read` rows give `action` for this (S42 details and the plain answer), and `exempt: true` for a control that sets `noAction`. The pinned id list of S120 is a third test. **The Input Tester is exempt** as a separate program: its controls stay `noAction` with the reason, and it gets its own action list later (to-do 214) [user 2026-12-20, "approved"]. (built 2026-12-20, to-do 214). [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, ACTION-GUARD2, built, awaiting the batch build] The guard also checks the ids, as the section 11 line ACTION-GUARD2 says: every used id is declared, every id-like literal follows S120's pattern and every computed-id prefix names a window (computed suffixes are unchecked). [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; R20)] (not built yet: BINDING-FLOW stage 1) (was: the guard saw controls only; the editor's chart is drawn, not made of controls) Every gesture the Binding Flow Editor's chart takes (a press, a drag, a drop, a right-click item) has a declared action in the window's `action.list`, named in S169-S182, and the code that handles a press, a drag or a drop on the chart sets `actionId` or `noAction` like any other control.
- **S129** **Every value box is reachable.** A control that holds a value (text box, text area, drop-down, number box, slider) is covered when it has an `objectName` unique in its window, so `window.set` and `window.type` reach it without a click; it needs no action of its own. Buttons, checkboxes, choices, tabs and rows keep their declared actions (S119-S123). The action guard and the window audit check both rules; a value box with no name, or two with the same name in one window, fails them. [user 2026-12-20, "make every value box reachable, as recommended" (option a: name every unnamed box; named and settable counts as covered), to-do 216]
- **S152** (not used: two-handle sliders already work through `window.set`, S44, with the test `window_set_takes_both_ends_of_a_range_slider`; the number is kept so the rest do not move.) [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS]

### window.state

Puts one of the program's windows in a state {window, state}: normal, minimized, maximized or hidden (the main window can't be hidden; tray.set sends it to the tray). Outside test mode it needs confirm: true (13 S142).

- MCP tool: none (gremlin-ctl only)
- Example: `gremlin-ctl call window.state '{"state": "normal", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `confirm` | bool | no | true: needed outside test mode, because the call changes what is on the screen |
| `state` | str, one of `normal`, `minimized`, `maximized`, `hidden` | yes | normal, minimized, maximized or hidden |
| `window` | str | yes | the window's shown title, any case; only the program's own windows |

**Spec:**

- **S142** **`window.move {window, x, y | screen}`** and **`window.state {window, state: normal|minimized|maximized|hidden}`** (W; C outside test mode, setting 12) place only the program's own windows. `window.move` keeps the window inside a screen's area, and `hidden` is refused for the main window, with a sentence that says why (setting 40). **`screens.list`** (R) answers each screen as {name, x, y, width, height, scale, refresh, primary, windows}; it is also the facts owner's `screens` section. [new 2026-12-22, user: "Approved", D-FUTURE-TOOLS] [test: rs:ui::window_plumbing::tools::place::tests::*, rs:app::shell::window_place_calls::tests::*, test_future_calls.py]

### window.type

Types into a field {window, field, text}.

- MCP tool: `gremlin_window_type`
- Example: `gremlin-ctl call window.type '{"field": "...", "text": "...", "window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `field` | str | yes | its objectName or placeholder text |
| `text` | str | yes | the text; "" clears the field |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Type text into a field in a window, replacing its text. The system log notes it was the API. No such window or field is not_found; text the field doesn't keep is refused.

**Spec:**

- **S16** `window.press` and `window.type` work on a hidden window when the item itself is set visible. [user confirmed 2026-11-23: 3a]
- **S29** **Window actions say whether they worked.** `window.close` answers only after the window has closed; a window that stays open (e.g. it asks about unsaved changes) is `refused` with that reason. `window.type` checks the field kept the text; text the field refuses is `refused`. `window.open` with an id that isn't a main window command is `not_found` ("No command called '<id>'."), a command that can't be used now is `not_ready`, and a command that opens no window is `refused` and points to `run-command`. [user 2026-11-23, 6a and approved fix list, D-13-RESEARCH] [changed 2026-12-22, user: "Approved", D-FUTURE-TOOLS] `window.open`'s `not_found` also covers an unknown open id (S143).
- **S127** **The guard: no control without an action.** Value controls (text fields, drop-down lists, number boxes, sliders, tab bars) stay on `window.set` / `window.type` and outside the guard; one gets an action only when changing it does more than set a value (tests: `rs:app::tests::action_guard::every_acting_control_has_an_action_or_a_reason`, `every_menu_row_built_in_code_names_its_action`, the live check in `native/crates/app/tests/window_audit.rs`, `test/parity_ui/test_action_list.py::test_window_read_rows_carry_the_action_and_exempt`) [user 2026-12-20: "as recommended", answer a]. Two tests fail on any Button, menu item, link (a mouse area or tap handler that acts) or acting check box that has no action: (1) a source scan, no Qt, over `qml/`, `action_plugins/`, `plugins/*/ui/` and `theme/` uses (not the style's own definitions): each such control sets `actionId` (a menu item `command:`), or sets `noAction` with a reason (only for a control that does nothing on its own, such as a label-like button that only shows a tooltip); (2) a live check in the window audit's style: for every window the command list reaches, each acting row of `window.read` gives an `action` field (the control's `actionId`) that is in that window's `action.list`, and every listed action's id is unique. `window.read` rows give `action` for this (S42 details and the plain answer), and `exempt: true` for a control that sets `noAction`. The pinned id list of S120 is a third test. **The Input Tester is exempt** as a separate program: its controls stay `noAction` with the reason, and it gets its own action list later (to-do 214) [user 2026-12-20, "approved"]. (built 2026-12-20, to-do 214). [user 2026-12-20, "all as recommended" (action list audit answers 1-6), "proceed with the next build", D-13-ACTION-LIST] [changed 2026-12-23, ACTION-GUARD2, built, awaiting the batch build] The guard also checks the ids, as the section 11 line ACTION-GUARD2 says: every used id is declared, every id-like literal follows S120's pattern and every computed-id prefix names a window (computed suffixes are unchecked). [changed 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; R20)] (not built yet: BINDING-FLOW stage 1) (was: the guard saw controls only; the editor's chart is drawn, not made of controls) Every gesture the Binding Flow Editor's chart takes (a press, a drag, a drop, a right-click item) has a declared action in the window's `action.list`, named in S169-S182, and the code that handles a press, a drag or a drop on the chart sets `actionId` or `noAction` like any other control.
- **S129** **Every value box is reachable.** A control that holds a value (text box, text area, drop-down, number box, slider) is covered when it has an `objectName` unique in its window, so `window.set` and `window.type` reach it without a click; it needs no action of its own. Buttons, checkboxes, choices, tabs and rows keep their declared actions (S119-S123). The action guard and the window audit check both rules; a value box with no name, or two with the same name in one window, fails them. [user 2026-12-20, "make every value box reachable, as recommended" (option a: name every unnamed box; named and settable counts as covered), to-do 216]

### window.wait

Waits until a window shows an item or text, a popup, or a turned-on item, or an item is gone, or it stays still {window, item?, text?, popup?, enabled?, gone?, stable?, timeout_ms?}.

- MCP tool: `gremlin_window_wait`
- Example: `gremlin-ctl call window.wait '{"window": "..."}'`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `enabled` | bool | no | with item: it is turned on (true) or off (false) |
| `gone` | bool | no | the conditions turn false instead (no item: the window closes) |
| `item` | str | no | an objectName or shown text that shows |
| `popup` | str | no | a popup or menu name that is open |
| `stable` | bool | no | and two looks 40 ms apart show the same |
| `text` | str | no | a text (a part, any case) that shows anywhere |
| `timeout_ms` | int, 1..30000 | no | at most this long (default 10000, longest 30000) |
| `window` | str | yes | the window's shown title, any case |

**Answer (MCP description):** Wait until something in a window is true instead of sleeping. Other calls are still answered meanwhile. No match in time is the error timeout, with what was last seen.

**Spec:**

- **S59** **Waits never block other calls** (answer 1a; changes S9's "one call at a time"). `wait.until`, `wait.idle`, `window.wait` and a call's `wait: true` flag (S64) wait on the API's own thread in real time, never the program's fake clock, in short steps (about 50 ms): each step is one short read (on the main thread where the answer lives in a Qt window or the profile) or one read of an event ring; between steps the call lets go of the API, so another caller's `state`, `log`, `program.exit` and the rest run at once, from the same client or another. A wait is bounded: its `timeout_s` (default 10, at most 30) is also its call limit, one limit covering everything (S9, S28); when it runs out the answer is the `timeout` error naming what it last saw, never a hang and never a late action. A wait takes no action: it only reads. Everything else stays one at a time. [user 2026-12-19, answer 1a, D-CONTROL-API-1] [test: `rs:core::control::tests::a_waiting_call_lets_other_calls_run`, `rs:app::shell::ctl_calls::tests::wait_until_polls_a_read_call_and_lets_other_calls_run`] `window.wait` is declared a waiting call like the others (it lets other calls run), its limit is 30 s at most, and each look is clipped to the time that is left, so the call never runs past its limit. [changed 2026-12-20, user: all as recommended, D-AUDIT-FIXES]
- **S117** **Popups are named by their type.** Every popup row (`window.list` S53, `window.popups` S81, the `popup` field of details rows S42) gives `popupKind`: `message` (a box with a message or question and its buttons: ErrorDialog, ConfirmDialog, DismissibleDialog, TextInputDialog and every QML Dialog; the profile-load notice "<device>: 1 binding output not found." is one), `menu`, `tooltip`, `list` (a combo box's or drop-down's list), `palette` (the Command Palette) or `popup` (any other). The kind comes from the popup's Qt class where that tells it (Menu, ToolTip, Dialog, a ComboBox's popup) and otherwise from a `popupKind` property the popup declares (the program's message boxes are plain Popups); a test can wait for (`window.wait {popup}`) or answer a `message` without mistaking a tooltip left open for it. (built 2026-12-20, to-do 214). (tests: `rs:ui::window_plumbing::tools::tests::popups_carry_a_kind_in_the_list_the_popups_and_the_details`, `wait_for_a_popup_by_its_kind`, `test/parity_ui/test_action_list.py::test_popups_carry_their_kind`) [user 2026-12-20, to-do 214 "approved to build", "proceed with the next build", D-13-ACTION-LIST]

### xbox.pads

The Xbox pads the program sends to: each pad's name, whether it is plugged in now and its XInput slot. `output` says whether Xbox output is on in Xbox Setup. Never probes the ViGEm bus or plugs a pad.

- MCP tool: `gremlin_xbox_pads`
- Example: `gremlin-ctl call xbox.pads`

No arguments.

**Answer (MCP description):** The Xbox pads the program sends to: ViGEmBus state, each pad's label, whether it is plugged and its XInput slot. Never plugs a pad.

**Spec:**

- **S109** **`xbox.pads {}` and `xbox.read {pad}`** (R) read the Xbox output **without ever probing or plugging**: `xbox.pads` answers {driver (installed, missing, old), version, pads: [{pad, label, plugged, slot}], count, output (true / false, 03 S161)} from the output module's pad list (06 D-XBOX-PADS; pad 1 is always on) and the driver state `drivers.status` reads (S76); `xbox.read {pad}` answers the last report the program sent to that pad {plugged, buttons, dpad, left_stick, right_stick, left_trigger, right_trigger, raw}, decoded as `test.read_outputs` decodes it; an unplugged pad answers `plugged: false` and no values, a pad number over the maximum is `bad_args`. It never asks the bus whether it is available and never adds or updates a pad. A real bus keeps only what this program sent (not what a game read), like `vjoy.read`. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::xbox_calls_read_the_pads_and_never_plug_one`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]

### xbox.read

A pad's last report as the program sent it (buttons, D-pad, sticks, triggers, raw fields); a pad not plugged in reports plugged false. Never plugs a pad.

- MCP tool: `gremlin_xbox_read`
- Example: `gremlin-ctl call xbox.read`

| Argument | Type | Required | What it is |
|---|---|---|---|
| `pad` | int, 1..4 | no | The pad's number (default 1). |

**Answer (MCP description):** The last report the program sent to an Xbox pad: buttons, d-pad, sticks and triggers. An unplugged pad answers plugged false. Never plugs a pad.

**Spec:**

- **S109** **`xbox.pads {}` and `xbox.read {pad}`** (R) read the Xbox output **without ever probing or plugging**: `xbox.pads` answers {driver (installed, missing, old), version, pads: [{pad, label, plugged, slot}], count, output (true / false, 03 S161)} from the output module's pad list (06 D-XBOX-PADS; pad 1 is always on) and the driver state `drivers.status` reads (S76); `xbox.read {pad}` answers the last report the program sent to that pad {plugged, buttons, dpad, left_stick, right_stick, left_trigger, right_trigger, raw}, decoded as `test.read_outputs` decodes it; an unplugged pad answers `plugged: false` and no values, a pad number over the maximum is `bad_args`. It never asks the bus whether it is available and never adds or updates a pad. A real bus keeps only what this program sent (not what a game read), like `vjoy.read`. [user 2026-12-19, "all as recommended", D-CONTROL-API-2] [test: `rs:app::shell::live_calls::tests::xbox_calls_read_the_pads_and_never_plug_one`, test_control_api_2.py::test_logical_and_xbox_reads_plug_nothing]
