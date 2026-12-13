# Plans, contracts and decisions (index)

| Folder / file | What |
|---|---|
| `next-run-2026-10-12/` | The next-run list's code facts (Xbox Viewer merge, Home drag, card size, Library rows / thumbnails); items and answers in `claude/todo.md` D-NEXTLIST-1 |
| `device-image/` | Device Image (Add / Change / Remove Image for input modules): contract, split, spec draft, questions, the user's decisions |
| `bg-composite/` | The generated device picture (built in b4f3ff13): contract, split, spec draft, map lines |
| `ps-match-contract.md` | Photoshop-match handles and keys (built in 3515b8cd) |
| `click-zone-contract.md` | Whole-view click zone and the 1.2x grid (built in b4f3ff13) |
| `rust-port.md` | Plan 2026-12-11 (not approved to build): Rust port in stages (2a, 3a keep Python scripts, 4a this repo, 5b code freeze); builds on the 2026-11-18 study; first stages are probes and moving the input path off the Qt thread in Python; open: reason for Rust, freeze scope |
| `rust-port-temporary-code.md` | Tracker of `TEMP (TMP-n)` comments in code (temporary adapters, markers, test shims): what, files, when it goes (H25 part b rows TMP-251 to TMP-258) |
| `rust-port-process.md` | Proposal 2026-12-11 (stage D; approved as recommended 2026-12-11): Rust coding standards for AGENTS.md, program map and guard tests for Rust files, test tags, cargo in run_tests and CI, `native/` workspace layout |
| `rust-port-pipe-protocol.md` | Proposal 2026-12-11 (stage E; approved as recommended 2026-12-11, D-PIPE-PROTOCOL): one language-neutral pipe protocol (length + JSON, HMAC handshake) replacing multiprocessing.connection and pickle for the control API, gremlin-ctl and the Device Helper |
| `rust-port-screen-order.md` | Plan 2026-12-11 (stage H; approved as recommended 2026-12-11): order to move the UI screens to Rust one at a time; 26 screens with bridge sizes; pilot = What's New; risks (core imports 9 UI files, device.py types, Python signal hub) |
| `pipe-wire-contract.md` | Contract 2026-12-11 (D-PIPE-PROTOCOL, approved design): the API of `gremlin/pipe_wire.py` that the control API and Device Helper agents build against |
| `rust-port-core-ui-split.md` | Plan 2026-12-11, built 2026-12-11 (stage F prerequisite; approved as recommended 2026-12-11: 1a new core modules, 2a control API cut in stage F, 3a action models split in stage F): 45 core-to-UI import sites in 22 files (plus 78 in action_plugins), 16 splits in 4 waves (S1-S15 no behaviour change; S16 action editor models needs the user), a guard test against new core-to-UI imports; 3 open questions |
| `action-model-contract.md` | Contract 2026-12-11 (S16, user 3a): moving each action's editor to model.py and registering it through gremlin.ui.action_models |
| `rust-action-contract.md` | Contract 2026-12-11 (stage F, R-WIRING): how an action ports to Rust (ActionFactory builder per tag, the Action trait, Activation, Requests for mode changes, tests to mirror); left-for-later list (output context, timers, properties, feedback, script callbacks) |
| `rust-port-packaging.md` | Proposal 2026-12-11 (stage I, not decided): installed folder per phase, the four programs as Rust binaries, Qt via windeployqt with an allow-list, embedded Python (embeddable + ._pth), Inno Setup reading a program-files list, CI and release changes, risks with guards |
| `rust-port-stage-j.md` | Plan 2026-12-12 (stage J, not decided): what the Rust program is (app main owns the Qt loop, ui crate split `qt`/`pyext`, scripting the only GIL user); inventory of what Python still does (88 start-up steps, 24 shutdown steps, 31 rust_install backends over ~105 Python owners) with the Rust owner for each, port or wiring; groups J0-J3 and waves; parity gate and the switch; risks; effort from timings.md; 8 open questions |
| `rust-port-j0-contract.md` | Contract 2026-12-12 (stage J0, J0 agent): one owner per file and its trait, the J1 groups A-I, T, DOC and J1b D with the files each owns and the lines it may add to shared files, the order (B first), the facade pattern for D-RUST-J-HANDOVER (names, GIL rules, error map), the `gremlin_ui` feature split `qt_base`/`pyext`/`qt`, the J2 per-screen recipe; skeletons in `core/src/notices.rs`, `core/src/owners.rs`, `app/src/context.rs`, `app/src/runtime/`, `ui/src/facade.rs` |
| `rust-port-j3-assembly.md` | Plan and running list 2026-12-12 (J3-ASM): assembling the whole Rust program (`gremlin_app` normal mode = test mode over real drivers, `--features qt`): construction order, each screen's `install(..)` and what it needs, the blocker (Main.qml imports 20 Python QML types and the main window's pyext hosts), problems found and decisions needed |
| `rust-port-hook-feeds.md` | Study 2026-12-12 (HOOKS-STUDY): who owns the keyboard/mouse hooks, the listener and recorder feeds, input highlighting and OSC incoming in the Rust program; Python 23a1a322 rules, what Rust has, proposed HookHost + one ProgramBus, builder split, 6 open questions |
| `rust-port-window-tests.md` | List 2026-12-12 (stage J1, group T, J1-T): every window and journey test that drives PySide6 today (14 families, 250 files, 1405 tests), the control API window tools each needs, the 14 tools the API lacks (keys, row and canvas clicks, geometry and colour, selectors, test rig, dialog answers, timers, tray), the 16 journeys, the first converted family (History, Clear History, `test/parity_ui/`), order for the rest and open questions (D-RUST-J-WINDOW-TESTS) |
| `rust-middle-path-study.md` | Read-only study 2026-11-18: keep Python, move hot paths to Rust via PyO3 - evidence, candidates, build changes, staged plan |
| `fix-plans/README.md` | 2026-11-19 merged plan: blank window (tray) fix, Window/Timing tracing, controls on their own thread; 10 helper reports |
| `driver-setup-installer.md` | Planning 2026-11-21: vJoy, ViGEmBus, HidHide tick boxes in the installer (bundled + newer-version download, vJoy layout choice, update tick box); answers 1c 2c 3b 4b 5a 6a 7a 8a 9a 10a 11a 12a 13a 14a; spec written to 01 and 06 (page 12 held) |
| `vjoy-axis-picker.md` | Plan 2026-11-21 (saved, not started): option c, tick each vJoy axis by name in setup and Tools › Drivers; spec change to 01 S187, 06 S185-S188, 12 S25a goes to the user first |
| `vjoy-update-keeps-devices.md` | Planning 2026-11-22 (not built): a vJoy update checks the devices afterwards and offers Repair Now / Repair Later; before/after logged; info prompt before; 1.1.1 waits for it |
| `help-style-guide.md` | Draft 2026-11-22 for approval: Help voice, length, words, facts, page template, look, automatic check (from the Help review) |
| `help-rewrite-brief.md` | Shared brief for the 2026-11-22 Help page writers |
| `help-fix-brief.md` | Shared brief for the 2026-11-22 Help fixes from the fresh-reader test |
| `control-api.md` | Plan 2026-11-23 (not approved to build): API in the program over a private pipe, client library, `gremlin-ctl` CLI (ships) and MCP server (dev only); user answers recorded |
| `older-scripts-compat.md` | Plan 2026-11-23 (not approved): R13 script names (`gremlin.input_devices`, `gremlin.control_action`, `deadzone`, optional `gremlin.user_plugin`) as thin modules over `user_script`; spec draft S99-S105, Help, tests, split, 5 questions |
| `memory-qml-factory.md` | Plan 2026-11-23 (not approved to build): QML-made Python objects made by a `ModelFactory` with the QML item as Qt parent (PYSIDE-WRAPPERS, upstream 02a280e8 way); six biggest holders in stage 1, the other 55 QML files in stage 2, guard test, probe re-run; split tables, 8 questions |
| `options-profile-and-devices/contract.md` | Contract 2026-11-24 (approved, built): Profile Settings and Scripts as Options pages; the remembered Devices list |
| `controller-hold-contract.md` | Contract 2026-11-26 (approved, built): Screen Saver Mode hold while a game controller is in use (12 S7b): tracker, core hold, settings and window rows, e2e test, docs |
| `axis-sensitivity-plan-2.md` (+ `axis-sensitivity-mockups/`) | Plan 2026-12-05 (not approved): a Sensitivity window from an axis right-click that writes Axis Sensitivity actions (Normal, and Precision on a held button via Condition); plan 1 for comparison; 6 open questions; mock-ups from the user screenshots |
| `axis-sensitivity-stage1-contract.md` | Contract 2026-12-05 (approved, built): stage 1 of plan 2, the Axis Sensitivity action (05 S80a, S151-S154) |
| `axis-sensitivity-stage2-plan.md` | Plan 2026-12-05 (not approved): stage 2, the Sensitivity window — decisions D1-D9, what it adds (Switched on, menu item, window, what Save writes), upstream, effort, 8 open questions |
| `axis-sensitivity-stage2-contract.md` | Contract 2026-12-05 (approved, built): stage 2, the Sensitivity window and Switched on (05 S155-S161, 02 S41a) |
| `axis-sensitivity-window-redesign.md` + `axis-sensitivity-redesign-contract.md` (+ `axis-sensitivity-mockups/redesign/`) | Plan and contract 2026-12-06 (approved, built): Sensitivity window redesign rounds 1-8 (one chart, live bars, Advanced Response Curve, gripe lists 1-3, nothing moves between Basic and Advanced) |
| `curve-smooth-and-tracing-contract.md` | Contract 2026-12-06 (approved, built): smooth Advanced curves, error tracing (qt.log in the installed program), default S per Curve type, grab areas, Reset to Default, Shift+drag scaling, kept edits, hover hints, Curvature always lit (05 S155, S169-S181, 01 S98a/S101) |
| `sensitivity-on-cards-and-disconnected-cards.md` | Plan 2026-12-11, approved and built 2026-12-13 (D-NF2-BUILD; gaps closed after the user tried the installed build): Sensitivity… from the input module card (whole controller) and disconnected device cards with a show/hide filter; open questions 1-6, effort |
| `steam-controller-design.md` | Design 2026-11-06 (not approved): Steam Controller (2026) as an input device. **Dropped 2026-12-11, not built** (user: the Steam Controller "will be a dropped feature"); kept as a record only |
| `rust-port-handover-2026-12-12-b.md` | Rust port handover from 2026-12-12 06:55 (running agents, branches, merge queue, rules learned); continues `rust-port-handover-2026-12-11.md` |
| `rust-port-temporary-code.md` | Rust port temporary code (user rule 2026-12-12: no dead code in the final product): the `TEMP (TMP-n)` marker format, the tracker table of every bridge, adapter, hybrid test helper and frozen reference with where it is removed, and its guard test `test/unit/test_temporary_code.py` |
| `rust-port-packaging-check.md` | Check 2026-12-12 (J3 gate, DOCS-J3): each item of `rust-port-packaging.md` marked done / changed / missing against the code on fu21-j3 (package script still builds the `.pyd`, no icon or version resource, no `SetDefaultDllDirectories`, release workflow and installer still PyInstaller) |
| `rust-port-spec-rewording-draft.md` | DRAFT 2026-12-12 (J3 gate, DOCS-J3; not approved, spec pages not edited): current text and proposed Rust-program wording for 01 S100 (minidump), S98a (window-code errors and QML warnings) and S182 (input thread never waits on the window), with why and open points |
| `rust-port-hybrid-delete-list.md` | List 2026-12-12 (J3 gate, DOCS-J3; nothing deleted): every file, feature and test that goes with the hybrid, grouped by area from the temporary-code tracker, with nine flagged rows still used by the Rust program or by the golden generators, and four questions for the user |
| `rust-port-sensitivity-backend.md` | Rust port, J3 PACK-SENS: the contract for the Sensitivity window's Rust backend (the `c_*` call list with argument and answer shapes, the golden `backends/sensitivity/testdata/expected.json`, pieces B to F and who owns what) |
| `action-summary-chips/` | Action summary chips: mock-up and notes (older plan folder, indexed 2026-12-13) |
| `b3-mode-change-release.md` | B3 plan 2026-11-23: releases after a mode change |
| `b4-macro-manager.md` | B4 plan 2026-11-23: macro manager rebuilt on upstream's design |
| `b5-reference-default-profile.md` | B5 plan 2026-11-23: Reference pick list labels; default profile |
| `control-api-contract.md` | Contract 2026-11-23: the Control API batch |
| `driver-setup-contract.md` | Contract 2026-11-21: driver setup build |
| `drivers-batch-2-contract.md` | Contract 2026-11-22: Drivers pages batch 2 |
| `find-in-profile/` | Find in profile: code facts and UX facts (older) |
| `oled-idle-watcher-study.md` | Study: idle-timer blockers and an OLED idle watcher |
| `picture-reset/` | Picture reset: plan folder (older) |
| `profile-settings-restyle/` | Profile Settings restyle: plan and live pictures (older) |
| `runtime-parent-row-contract.md` | Contract 2026-11-21: the runtime as a required parent row, layout b |
| `screen-saver-mode/` | Screen Saver Mode: contracts 1-4 and build notes (2026-11-15 on) |
| `search-fix-binding-contract.md` | Contract 2026-11-22: fix a binding from Search; name unplugged devices |
| `search-health-contract.md` | Contract 2026-11-22: Search layout, Health, Turn displays off now |
| `start-with-windows-contract.md` | Contract 2026-11-22: Start with Windows; Test now ignores mouse movement |
| `vjoy-axis-picker-contract.md` | Contract 2026-11-21: vJoy axes by name, newest runtime box, prompt in front |
| `vjoy-button-countdown-contract.md` | Contract 2026-11-21: vJoy button countdown and the "alike" warning |
| `vjoy-update-keeps-devices-contract.md` | Contract 2026-11-22: a vJoy update keeps the devices |
| `voice-settings.md` | VOICE-STUDY (2026-12-13): a Voice Settings section for Options from the SC assistant (Windows, Piper, Kokoro, Microsoft online engines; speed, volume, test, downloads), licences, sizes, privacy, 9 questions; decided D-VOICE-SETTINGS. To-do 192. |
| `voice-settings-contract.md` | Contract 2026-12-13 (V-CONTRACT, New features batch, branch nf-voice): Voice Settings types, speech owner API, settings keys, Speed/Volume rules, sherpa-onnx neural owner, Microsoft online client and confirm, the download owner and pinned manifests, the six-agent file split, the unverified checks. |
| `rust-port-main-window.md` | Study 2026-12-12 (MAINWIN-STUDY): TMP-83 and TMP-661, the main window's stand-ins and the real engine; the 3 questions answered 2026-12-13 (Q8 mode edits refused while running, Q9 mapper later, Q10 Load Profile via the window) |
