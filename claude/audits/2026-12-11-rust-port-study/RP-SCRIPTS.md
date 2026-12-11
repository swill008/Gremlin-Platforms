# RP-SCRIPTS: the scripting system and the Rust port (read-only study)

Agent RP-SCRIPTS. Start 09:53, end 09:57 (2026-12-11). Read-only; no program code was changed or run.

Scope: `gremlin/user_script.py` and what it loads, script discovery/load/reload, the API a
script can touch, script variables on Options › This profile › Scripts, user plugins found on
the way, `claude/plans/older-scripts-compat.md`, the Scripts Help chapter
(`qml/help/options_profile.js`), the example scripts (`user_scripts/example.py`,
`test/fixtures/scripts/`, 19 scripts), and spec page `claude/program-map/04-profile-modes.md`
(S84-S99, Q13, D-04-EVENT-TYPES, D-04-SCRIPT-MODE).

## Verdict

Keeping user scripts in Python is workable, but the plan's line "`gremlin/user_script.py` (and
what it loads) stays Python" cannot be taken literally. `user_script.py` imports about 20 core
modules that move to Rust, uses PySide6 directly, and its objects (variables, registries,
`Script`) are read and written by the profile, the Scripts page, Swap Devices and mode rename,
all of which move to Rust. The plan needs a design decision on where the line runs: the
recommended cut is that the loader, registries and variable types become Rust (`#[pyclass]`),
and only a thin Python `gremlin` facade package plus the user's own script files stay Python.
The plan also misses one whole subsystem: **user action plugins** (Python + PySide6 + QML,
spec 05 S2/S3), which cannot survive the removal of PySide6 as they are designed today.

## Findings

| # | Finding | Evidence (file:line) | Impact on the port | Severity | What the plan must add |
|---|---|---|---|---|---|
| 1 | User action plugins are Python files loaded from the user plugin folder; each provides a PySide6 `QObject` model that is registered as a QML type. The plan says all actions move to Rust and PySide6 leaves; it never mentions user plugins. | `gremlin/plugin_manager.py:63-67` (user folder), `:208-214` (`QtQml.qmlRegisterType(action.model, ...)`); spec 05 S2, S3; option `global/files/plugin-directory` (05 map line 135); Help `options_profile.js:405` | With PySide6 gone, no existing or future user plugin can load. Either the feature is dropped (spec change S2/S3, Unknown Action handling 04 Q7 stays), or a new Rust-side plugin interface is designed (Python actions through PyO3 with a cxx-qt bridge model, or QML-only editors). | blocker (scope decision) | A decision from the user: drop user plugins, or design a Python action-plugin interface; spec 05 S2/S3 updated either way. |
| 2 | `user_script.py` is not a self-contained "script" file: it imports `dill`, `gremlin.keyboard`, `clock`, `error`, `osc_output`, `osc_pattern`, `run_scope`, `shared_state`, `threads`, `trace`, `util`, `edits`, `log_once`, `logical_device`, `modules.inputs`, `modules.output`, `osc`, `osc_rows`, `types`, and PySide6 `QtCore`. | `gremlin/user_script.py:35-63` | Every one of these moves to Rust, so "stays Python" means 2,021 lines rewritten against bindings. The plan's estimate does not count this. | major | Decide the split: Rust owns loader, registries, variables; Python keeps a thin facade. Count it in the estimate. |
| 3 | `user_script.py` uses PySide6 itself: `_StartNotifier(QtCore.QObject)` with queued signals and a `QTimer` ends a script's start on the main thread (D-04-Q13-NOWAIT). | `gremlin/user_script.py:688-722` | Breaks without PySide6. The start/time-limit notification must be done by Rust (cxx-qt signal or a Rust timer). | major | Move the start notifier and time limit to Rust. |
| 4 | Script variables are Python objects that the profile, UI and other systems read and write directly: `Script.from_xml/to_xml` with ElementTree, `ScriptVariableRegistry`, `copy.deepcopy`, `swap_uuid` (Swap Devices), `rename_mode_settings` (mode rename, S44), `EditNoted`/`note_edit` (History), and 11 QML models in `gremlin/ui/script.py` wrapping each variable type. | `user_script.py:510-590, 739-1090, 1090-1877`; `gremlin/ui/script.py:29-483`; `gremlin/swap_devices.py` (spec 04 S77); 04 map line 60 | If variables stay Python, the Rust profile loader, cxx-qt Scripts page, Swap Devices, mode rename and History all have to call into Python (GIL, PyObject handles in Rust models). If they become Rust `#[pyclass]` types constructed by scripts, all those systems stay pure Rust. | major | Recommend: the 11 variable types (Bool, Float, Integer, String, Selection, Mode, Keyboard, PhysicalInput, VirtualInput, LogicalDevice, OscInput) as Rust `#[pyclass]` with the same constructor signatures and properties; XML read/write in Rust. |
| 5 | Script callbacks receive the core `Event` object itself (`gremlin.types.Event`, D-04-EVENT-TYPES), and the event handler puts script callbacks in the same callback list as actions (including the Foreign-release path 06 S38a/b that clones the event). `Event` is used as a dict key (registry) through its `__hash__`/`__eq__`. | `gremlin/event_handler.py:792-850`; `gremlin/types.py:741-860`; `gremlin/code_runner.py:563-568`; `user_script.py:109-128` | The Rust event handler must build a Python `Event` per event for script-bound inputs, with the same field names (`event_type, identifier, device_guid, mode, value, is_pressed, raw_value, synthetic, osc_address, ld_chain`), `clone()`, hash and equality, and run the S38 release rules for scripts too. | major | Bind `Event` as a `#[pyclass]` (or build it per call); keep S38a/b for script callbacks in the Rust handler; test both. |
| 6 | Script callbacks run synchronously on the input thread (Help says so: "a script runs on the input thread"). Any script thread (periodic timer thread, a script's own `threading.Thread`, a top-level start still running) competes for the GIL. | `qml/help/options_profile.js:367-369`; `event_handler.py:813-815`; `user_script.py:230-274` (timer thread); `test/fixtures/scripts/encoder_periodic.py:13,31` (script uses `threading.Lock`) | In Rust, the input thread must take the GIL for each script-bound event; a busy Python thread can delay it by up to the switch interval (5 ms default, unverified for our config). Events without script callbacks must never touch the GIL. A script stuck in a callback stalls all input, as today. | major | Rule: the GIL is taken only for inputs that have script callbacks; measure GIL wait; consider `sys.setswitchinterval`; record the decision whether scripts stay on the input thread or move to a Python worker (that would change Help text and S91/S38 behaviour, so it needs the user). |
| 7 | Live core objects returned to scripts: `joy[guid]` forwards any unknown attribute to the `input_cache.JoystickWrapper` (`__getattr__`); `LogicalDeviceVariable.value` returns `LogicalDevice.Input`; `OscInputVariable.value` returns an `OscRow`; `KeyboardVariable.value` returns `gremlin.keyboard.Key`; `PhysicalInputVariable.value` returns an identifier object; `macro.MacroManager()` singleton and `macro.Macro` objects are used by scripts. | `gremlin/modules/inputs.py:122-148` (esp. `__getattr__` at `:139-140`); `user_script.py:1404, 1493, 1295, 1721`; `test/fixtures/scripts/macro_from_button.py:26-34` | These are the hard-to-bind parts: the `__getattr__` pass-through exposes an open-ended surface (name, axis_count, anything on the wrapper). Each must become a small snapshot or proxy `#[pyclass]` with a fixed, documented set of members. | major | Fix the exposed members of each object (list below); treat anything else as removed and say so in the spec. |
| 8 | Scripts import modules of the `gremlin` package directly: `from gremlin import types, user_script`, `macro`, `clock`; upstream scripts do the same, and `util.log` is upstream's script logger. Today the whole package is importable, so a script may reach any internal module. | imports tallied over `user_scripts/example.py` and `test/fixtures/scripts/*.py`: `user_script` 16, `types` 12, `macro` 1, `clock` 1; `gremlin/util.py:965-970`; D-04-EVENT-TYPES (04 line 462) | After the port, a Python package named `gremlin` must still exist inside the embedded interpreter with at least `types`, `user_script`, `macro`, `clock`, `util.log`, so that R14-style scripts load unchanged (that decision's purpose). Imports of other internal modules will fail where they work today. | major | A facade package `gremlin` (Python files or a PyO3 module registered under that name) with the agreed modules; a spec statement listing the script API exactly. |
| 9 | Embedding: today PyInstaller bundles only the stdlib modules the program itself imports, so scripts may already fail on stdlib modules it did not pick up (unverified). The scripts' folders are added to `sys.path` for one Run and put back at Stop (GL-062). There is no place for third-party packages. | `joystick_gremlin.spec:32-91` (hidden imports, excludes); `gremlin/code_runner.py:810-833` | The Rust program must ship `python313.dll`, the stdlib (zip plus `DLLs/*.pyd`: `_ctypes`, `_socket`, `_ssl`, ...), set `PYTHONHOME`/`sys.path` through an isolated `PyConfig` so a user's installed Python or `PYTHONPATH` cannot leak in, keep the per-Run `sys.path` rule, and decide whether a "script packages" folder exists. Installer size grows by roughly the stdlib (unverified, ~15-30 MB). | major | An embedding section: Python version pin, shipped files, isolated init, sys.path rule, packages policy, licence notices (PSF). |
| 10 | Errors: load errors are turned into text by `describe_load_error` (SyntaxError line, GremlinError text, type: message) and shown on the Scripts page (S29); callback and timer exceptions are written with traceback to the `system` log by `logging.exception`; `util.log` writes to `user.log`. | `user_script.py:591-603, 1016-1023, 256-261`; `event_handler.py:816-820, 846-849`; `joystick_gremlin.py:1017` | With logging in Rust, Python's `logging` (used by scripts and by the facade) needs a handler that forwards to the Rust log (system and user logs), and callback errors caught in Rust need the formatted Python traceback (`PyErr` + `traceback.format_exception`). Without this, script errors vanish. `print()` output also needs a destination (today unverified in the windowed build). | major | A logging bridge (Python `logging` → Rust) and traceback formatting at every Rust→Python call site; a test that a raising callback leaves a traceback in the system log. |
| 11 | Top-level code runs on its own thread with a 5 s limit; a script that overruns is marked failed but its thread keeps running until the code ends (Python threads cannot be killed). Each load uses a fresh module with a random name, not entered in `sys.modules`; helper modules a script imports from its folder stay cached across Runs. | `user_script.py:606-686, 1042-1054`; spec 04 Q13 (D-04-Q13-TIMELIMIT/RUNLIMIT/NOWAIT) | Same behaviour carries over to embedded Python; the Rust side must own the time limit and must not hold anything that waits for that thread at Stop or at exit (interpreter finalisation with a live script thread can hang, unverified). | minor | State at-exit handling (skip `Py_Finalize` or finalise with a bounded wait); keep the Q13 tests. |
| 12 | `_current_script_id` finds the running script by walking Python frames for a `_script_id` local injected into the module. | `user_script.py:82-98, 1030, 1053` | Works only while the loader and decorators run in Python frames. If registration moves to Rust, the script id must be passed explicitly (thread-local set by the Rust loader). | minor | Note it in the loader design. |
| 13 | No sandbox: scripts are executed with `exec_module` and full builtins; a script can import `ctypes`, open files, start threads, or call Windows APIs. | `user_script.py:643-652` (no restriction found in the loader) | Unchanged by the port, but the embedded interpreter will run inside the Rust process with its rights, and a crashing extension (e.g. bad `ctypes`) takes the whole program down as today. | minor (state, not a regression) | Record "scripts are trusted code, no sandbox" as a spec statement so it is a decision, not an accident. |
| 14 | The test suite drives scripts through Python (`test_user_script.py`, `test_script_suite.py` with 19 fixture scripts, `test_scripts_page_e2e.py`, `test_osc_scripts.py`, `test_script_mode_switch.py`). | 04 map lines 401-403 | These are the natural acceptance tests for the bindings: run them unchanged against the embedded interpreter. | minor | Keep the fixture scripts as the binding acceptance suite. |
| 15 | R13 compatibility is parked (to-do 151, converter); `older-scripts-compat.md` is a plan only, not approved. | `claude/plans/older-scripts-compat.md:3-4, 331-333`; `claude/todo.md:176` | No extra binding surface needed now. If the converter is built later, it can be pure Python run in the embedded interpreter. | minor | Nothing now; note it. |

## Binding surface (what the PyO3 layer must expose)

Module `gremlin.user_script`:
- Variable types with today's constructors and members: `BoolVariable`, `FloatVariable`
  (`min_value`, `max_value`), `IntegerVariable` (same), `StringVariable`, `SelectionVariable`
  (`options`), `ModeVariable`, `KeyboardVariable` (`.decorator(mode)`), `PhysicalInputVariable`
  (`device_guid`, `input_type`, `input_id`, `valid_types`, `.decorator(mode)`,
  `create_decorator`), `VirtualInputVariable` (`vjoy_id`, `input_id`, `input_type`,
  `remap(value)`), `LogicalDeviceVariable` (`uid`, `is_missing`, `.decorator(mode)`),
  `OscInputVariable` (`uid`, `choices`, `is_missing`, `.decorator(mode)`); all with `.value`,
  `.name`, `.description`, `.is_optional`, `.is_valid()`.
- Decorators: `keyboard(key, mode)`, `periodic(interval)`, `JoystickDecorator(name, guid,
  mode)` with `.axis(id)`, `.button(id)`, `.hat(id)`.
- Mode calls: `switch_mode(name)`, `previous_mode()`, `cycle_modes(names)` (S99).
- `clamp_value(value, min, max)`; `osc` (`ScriptOsc.send(target, address, *values, types=)`).
- Plugin objects passed by parameter name: `joy` (`joy[guid].axis(i).value`,
  `.button(i).is_pressed`, `.hat(i).direction`, plus a fixed list of device members to replace
  `__getattr__`), `vjoy` (`vjoy[id].axis(axis_id=, linear_index=).value` read/write,
  `.button(i).is_pressed` read/write, `.hat(i).direction` read/write), `keyboard`
  (`is_pressed(key)`), `osc`; also `VJoyPlugin.vjoy` and `JoystickPlugin.joystick` as class
  attributes (a fixture uses them).

Module `gremlin.types`: `Event` (fields listed in finding 5, `clone()`, hash, equality),
`InputType`, `HatDirection`, `NO_MODE`, and any other enum scripts annotate with
(`PropertyType` unverified as used by scripts).

Module `gremlin.macro`: `Macro` (`add_action`), `VJoyAction`, `PauseAction`, and
`MacroManager().run_macro(macro)`; whether key steps (`KeyAction` or similar) are exposed is
unverified.

Module `gremlin.clock`: `monotonic()`, `sleep()`.

Module `gremlin.util`: `log(msg)` (to `user.log`).

Module `gremlin.keyboard`: `Key`, `key_from_name(name)` (used by `KeyboardVariable` and the
`keyboard` decorator).

Also: `dill.UUID_Keyboard` / `GUID_Invalid` constants if scripts compare device ids
(unverified whether any script does); `uuid.UUID` conversion (PyO3 `uuid` feature).

## Not in the plan yet

1. User action plugins (finding 1): keep, redesign or drop; spec 05 S2/S3.
2. Where the Rust/Python line runs inside `user_script.py` (findings 2-4, 12), and that its
   2,021 lines are part of the port, not "kept".
3. The embedded interpreter: shipped files, isolated init, `sys.path`, third-party packages,
   licence, interpreter shutdown with live script threads (findings 9, 11).
4. The GIL rule on the input path and whether scripts stay on the input thread (finding 6).
5. A logging bridge and traceback capture for Python errors seen from Rust (finding 10).
6. The exact script API as a spec statement, including what stops being importable
   (findings 7-8), and "no sandbox" as a recorded decision (finding 13).
7. The fixture-script suite as the acceptance test for the bindings (finding 14).

## Unverified

- Whether PyInstaller today bundles enough of the stdlib for common script imports.
- GIL switch interval effects on input latency in our program.
- Installer size growth from shipping the full stdlib.
- What `print()` does in today's windowed build.
- Whether interpreter finalisation hangs with a script thread still running.
- PyO3 support details for the free-threaded Python 3.13 build (an option to reduce GIL
  waits), and for running PyO3 embedding next to cxx-qt in one process.
- Whether any user-facing script uses `PropertyType`, `dill` constants or macro key steps.
- No script in the repo imports PySide6 directly (checked: `user_scripts/`,
  `test/fixtures/scripts/`, `claude/audits/2026-11-23-script-examples/`); user scripts outside
  the repo could, and would break.
