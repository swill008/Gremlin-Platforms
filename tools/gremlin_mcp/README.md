# gremlin MCP server (development only)

An MCP (Model Context Protocol) server that lets Claude Code read and control a
running Gremlin-Platforms through its control API. Plan:
`claude/plans/control-api.md`; contract: `claude/plans/control-api-contract.md`.

- Uses `mcp_ctl_client.py` (the one Python pipe client; the behaviour and parity-UI tests use it too) only; it knows nothing about the pipe.
- stdio transport. Claude Code starts it from the project's `.mcp.json`
  (server name `gremlin`) with the Poetry venv Python.
- The `mcp` package is a Poetry dev dependency
  (`[tool.poetry.group.dev.dependencies]`); the server is not in the installer.
- Gremlin-Platforms must be running with Options › General › "Allow control
  from other programs" on. Otherwise every tool returns an error with the
  client's message.

Run by hand (it waits for an MCP client on stdin):

    python tools/gremlin_mcp/server.py

## Tools

The full reference for every call (arguments with types and limits, answers, examples, spec lines) is `claude/control-api-reference.md`, made from the program's own `help` list by `tools/control_api_reference.py`.

One tool per API call (`@_tool` in the subject files whose tools `server.py` registers in its `_ORDER`: `window_tools.py`, `run_trace_tools.py`, `profile_tools.py`, `device_tools.py`, `library_tools.py`, `io_tools.py`, `plugin_tools.py`, `program_tools.py` and `diag_tools.py`; `more_tools.py` for the Future rows; the tool lines below are the batch 1 and 2 ones). Each returns the call's result as JSON text.

| Tool | API call | Arguments |
|---|---|---|
| gremlin_state | state | |
| gremlin_devices | devices | |
| gremlin_run_start | run.start | |
| gremlin_run_stop | run.stop | |
| gremlin_profile_load | profile.load | path (made absolute) |
| gremlin_profile_save | profile.save | |
| gremlin_commands | commands | |
| gremlin_run_command | command.run | id |
| gremlin_option_get | option.get | key (section/group/name) |
| gremlin_option_set | option.set | key, value |
| gremlin_options_list | options.list | |
| gremlin_trace_on | trace.on | category (optional) |
| gremlin_trace_off | trace.off | category (optional) |
| gremlin_trace_status | trace.status | |
| gremlin_log | log | which (system/trace/errors), lines |
| gremlin_windows | window.list | |
| gremlin_window_open | window.open | id |
| gremlin_window_close | window.close | window |
| gremlin_window_read | window.read | window, details (optional) |
| gremlin_window_screenshot | window.screenshot | window, path (made absolute), item (optional) |
| gremlin_window_press | window.press | window, button |
| gremlin_window_type | window.type | window, field, text |
| gremlin_window_key | window.key | window, keys, item (optional) |
| gremlin_window_click | window.click | window, at (an item or [x, y]), button, count (optional) |
| gremlin_window_drag | window.drag | window, start and end (sent as from and to), button (optional) |
| gremlin_window_resize | window.resize | window, width, height |
| gremlin_window_set | window.set | window, item, value |
| gremlin_program_exit | program.exit | save, discard (all optional) |
| gremlin_program_restart | program.restart | save, discard (all optional) |
| gremlin_program_version | program.version |  |
| gremlin_program_paths | program.paths |  |
| gremlin_events_tail | events.tail | after, kinds, limit (all optional) |
| gremlin_wait_until | wait.until | what (a read call), field, equals, not_equals, exists, args, timeout_s, interval_ms |
| gremlin_wait_idle | wait.idle | timeout_s (all optional) |
| gremlin_api_batch | api.batch | calls, stop_on_error |
| gremlin_log_mark | log.mark | text (all optional) |
| gremlin_log_since | log.since | after, which, contains, lines |
| gremlin_plugins_list | plugins.list |  |
| gremlin_plugins_enable | plugins.enable | plugin, confirm |
| gremlin_plugins_disable | plugins.disable | plugin |
| gremlin_plugins_call | plugins.call | plugin, method, args |
| gremlin_plugins_notices | plugins.notices | plugin (optional) |
| gremlin_plugins_dismiss | plugins.dismiss | id (a notice id) |
| gremlin_plugins_snapshots | plugins.snapshots | plugin (optional) |
| gremlin_plugins_events | plugins.events | plugin, limit (all optional) |
| gremlin_profile_state | profile.state |  |
| gremlin_profile_get | profile.get | part (summary/xml), keep_unfinished (all optional) |
| gremlin_profile_export | profile.export | path, overwrite, without_unfinished |
| gremlin_profile_import | profile.import | path, mode |
| gremlin_undo | undo | scope, plugin (all optional) |
| gremlin_redo | redo | scope (all optional) |
| gremlin_undo_list | undo.list |  |
| gremlin_bindings_list | bindings.list | device, mode, input, limit, offset (all optional) |
| gremlin_bindings_get | bindings.get | id |
| gremlin_bindings_add | bindings.add | device, input, action, mode, behavior, note, replace, wait |
| gremlin_bindings_set | bindings.set | id, settings, note, treat_as, confirm, wait |
| gremlin_bindings_remove | bindings.remove | id, wait |
| gremlin_bindings_move | bindings.move | id, to, wait |
| gremlin_bindings_connect | bindings.connect | from, point, to or action, order, wait |
| gremlin_bindings_disconnect | bindings.disconnect | id, wait |
| gremlin_actions_types | actions.types | input, details (all optional) |
| gremlin_modes_list | modes.list |  |
| gremlin_modes_switch | modes.switch | mode |
| gremlin_health_list | health.list | check, limit (all optional) |
| gremlin_history_list | history.list | area, limit, offset, since (all optional) |
| gremlin_history_restore | history.restore | id, which, outside_ok, discard |
| gremlin_search_query | search.query | query, source, case, word, regex, limit |
| gremlin_library_list | library.list | search (all optional) |
| gremlin_library_get | library.get | key, part (contents/edited/inputs/plan), choices |
| gremlin_library_apply | library.apply | key, edits, choices, confirm |
| gremlin_modules_get | modules.get | device (all optional) |
| gremlin_settings_get | settings.get | key, prefix (all optional) |
| gremlin_settings_flush | settings.flush |  |
| gremlin_drivers_status | drivers.status | devices (optional) |
| gremlin_osc_send | osc.send | target, address, args |
| gremlin_osc_recent | osc.recent | after, limit, direction (all optional) |
| gremlin_vjoy_read | vjoy.read | vjoy (all optional) |
| gremlin_inputs_read | inputs.read | device |
| gremlin_outputs_recent | outputs.recent | after, limit, kinds (vjoy/xbox/keyboard/mouse), clear (all optional) |
| gremlin_outputs_held | outputs.held |  |
| gremlin_outputs_release_all | outputs.release_all | confirm (all optional) |
| gremlin_input_simulate | input.simulate | device, kind (axis/button/hat), id, value |
| gremlin_run_pause | run.pause |  |
| gremlin_run_resume | run.resume |  |
| gremlin_window_popups | window.popups |  |
| gremlin_menu_read | menu.read | window, menu (all optional) |
| gremlin_window_errors | window.errors | window, since, clear, all, component, allow (all optional) |
| gremlin_window_wait | window.wait | window, item, text, popup, enabled, gone, stable, timeout_ms |
| gremlin_window_find | window.find | window, item, by, limit |
| gremlin_window_scroll | window.scroll | window, item, to, target, by |
| gremlin_window_close_all | window.close_all |  |
| gremlin_trace_read | trace.read | after, points, find, warnings, limit (all optional) |
| gremlin_trace_set | trace.set | devices, controls, rows, axis_rate, keep_on, osc (all optional) |
| gremlin_trace_controls | trace.controls | device (optional) |
| gremlin_perf_response | perf.response |  |
| gremlin_perf_latency | perf.latency | device, kind, id, value, count, confirm |
| gremlin_threads_list | threads.list |  |
| gremlin_program_ping | program.ping | timeout_s (optional) |
| gremlin_support_bundle | support.bundle | path, include_profile, overwrite, confirm (all optional) |
| gremlin_updates_status | updates.status |  |
| gremlin_whatsnew_list | whatsnew.list | limit, offset (all optional) |
| gremlin_whatsnew_get | whatsnew.get | version, html |
| gremlin_options_changed | options.changed | section, include_hidden (all optional) |
| gremlin_help_get | help.get | topic, html |
| gremlin_help_search | help.search | text, chapter, limit |
| gremlin_claims_list | claims.list | device, kind, check (all optional) |
| gremlin_module_set | module.set | device, claims, mode, names |
| gremlin_calibration_get | calibration.get | device, axis |
| gremlin_calibration_set | calibration.set | device, axis, low, high, center_low, center_high, with_center, save |
| gremlin_calibration_save | calibration.save | device, axis |
| gremlin_hidhide_state | hidhide.state | devices (optional) |
| gremlin_devices_info | devices.info | device (optional) |
| gremlin_devices_rescan | devices.rescan | settle (optional) |
| gremlin_ssm_status | ssm.status |  |
| gremlin_ssm_test | ssm.test | action, seconds (test mode only) |
| gremlin_device_export | device.export | device, path, modes, author, note, overwrite, peek |
| gremlin_device_import | device.import | path, device, target, selection, confirm |
| gremlin_library_save | library.save | device, name, description, profile, keep, key |
| gremlin_library_copy | library.copy | source, target, parts, profiles, modes, choices, confirm |
| gremlin_library_swap | library.swap | first, second, parts, profiles, confirm |
| gremlin_profile_settings | profile.settings | set (optional; none reads) |
| gremlin_scripts_list | scripts.list |  |
| gremlin_scripts_set | scripts.set | script, set, add, rename, remove, confirm |
| gremlin_modes_add | modes.add | name, parent |
| gremlin_modes_rename | modes.rename | mode, name |
| gremlin_modes_remove | modes.remove | mode, confirm |
| gremlin_logical_read | logical.read | control, kind (all optional) |
| gremlin_xbox_pads | xbox.pads |  |
| gremlin_xbox_read | xbox.read | pad |

Tests: `test/unit/test_gremlin_mcp.py`, `test/unit/test_gremlin_mcp_more.py`.

## Batches 1 and 2

Control API batch 1 (spec: `claude/program-map/13-control-api.md` S58-S84,
D-CONTROL-API-1) and batch 2 (Tier 2, S85 onwards, D-CONTROL-API-2) add the
calls above: program, events and waits, `api.batch`, profile and bindings,
History, Library, settings, live values, plugins, more window tools, then
trace and performance, support, Help, devices and modules, device packs,
profile parts, Logical Device and Xbox. Each call that is not a `test.*` call
has one tool here (read-only hint on reads, destructive hint on every write and
every call that needs `confirm: true`); the guard
`native/crates/app/tests/control_api_guard.rs` fails when one is missing. A
call without its own tool is still reachable as `gremlin-ctl call <name>
[json]`. Argument names follow the calls' own CallSpecs; the batch 2 rows were
rechecked against the real CallSpecs at the merge (2026-12-19).

## Future rows: `more_tools.py`, the caller name and the self-check

`server.py` holds the startup, the MCP object, the client helpers and the tool
order; its tools are in the subject files (split by subject, job 65; the shared
parts in `tool_kit.py` and `tool_types.py`). The tools of the Future rows (spec
13 S138-S158) are in `more_tools.py`, which `server.py` imports last and
registers through its own `_tool` and `_call`. The control API guard reads all
the tool files.

| Tool | API call | Arguments |
|---|---|---|
| gremlin_call | any call by name | name, args (an object) |
| gremlin_qt_log | qt.log | after |
| gremlin_hello | hello | |
| gremlin_help | help | |
| gremlin_doctor_run | doctor.run | area |
| gremlin_crash_list | crash.list | limit |
| gremlin_devices_history | devices.history | since, device, limit |
| gremlin_env_changes | env.changes | a, b |
| gremlin_env_events | env.events | since, limit |
| gremlin_window_move | window.move | window, x, y, screen, confirm |
| gremlin_window_state | window.state | window, state, confirm |
| gremlin_screens_list | screens.list | |
| gremlin_tray_set | tray.set | state, confirm |
| gremlin_tray_state | tray.state | |
| gremlin_perf_cpu | perf.cpu | seconds |
| gremlin_perf_frames | perf.frames | window, after |
| gremlin_binding_explain | binding.explain | device, control, value |
| gremlin_session_record | session.record | start or stop |
| gremlin_session_replay | session.replay | path, expect, confirm, status |
| gremlin_bindings_stats | bindings.stats | start, stop or read |
| gremlin_profile_diff | profile.diff | a, b |
| gremlin_history_diff | history.diff | a, b |
| gremlin_osc_diagnose | osc.diagnose | send_test, target |
| gremlin_program_stacks | program.stacks | |
| gremlin_program_dump | program.dump | confirm |

Changed tools: `gremlin_log_since` (`after` is optional; `pattern`, `since`,
`context` and `which: all` search the logs) and `gremlin_qml_debug_start`
(`now`). The `test.*` calls have no tools.

Caller name: every request from this server carries `"client": "mcp"`
(`mcp_ctl_client.connect(client_name="mcp")`), so the Trace tab's API row says
who called.

Self-check:

    python tools/gremlin_mcp/server.py --selftest
    python -m tools.gremlin_mcp.server --selftest
    python tools/gremlin_mcp/selftest.py     (also works without the `mcp` package)

It prints the Python in use, its import path, whether the `mcp` package is
found and whether the program answers on its pipe (exit 0 when it does).
