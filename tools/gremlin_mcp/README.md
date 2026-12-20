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

One tool per API call. Each returns the call's result as JSON text.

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
| gremlin_log | log | which (system/trace), lines |
| gremlin_windows | window.list | |
| gremlin_window_open | window.open | command |
| gremlin_window_close | window.close | window |
| gremlin_window_read | window.read | window, details (optional) |
| gremlin_window_screenshot | window.screenshot | window, path (made absolute) |
| gremlin_window_press | window.press | window, button |
| gremlin_window_type | window.type | window, field, text |
| gremlin_window_key | window.key | window, keys, item (optional) |
| gremlin_window_click | window.click | window, at (an item or [x, y]), button, count (optional) |
| gremlin_window_drag | window.drag | window, start and end (sent as from and to), button (optional) |
| gremlin_window_resize | window.resize | window, width, height |
| gremlin_window_set | window.set | window, item, value |
| gremlin_program_exit | program.exit | save, discard, force (all optional) |
| gremlin_program_restart | program.restart | save, discard (all optional) |
| gremlin_program_version | program.version |  |
| gremlin_program_paths | program.paths |  |
| gremlin_events_tail | events.tail | after, kinds, limit (all optional) |
| gremlin_wait_until | wait.until | what, field, equals, kind, after, title, visible, timeout_s |
| gremlin_wait_idle | wait.idle | timeout_s (all optional) |
| gremlin_api_batch | api.batch | calls, stop_on_error |
| gremlin_log_mark | log.mark | text (all optional) |
| gremlin_log_since | log.since | after, which, limit (all optional) |
| gremlin_plugins_list | plugins.list |  |
| gremlin_plugins_enable | plugins.enable | id, confirm |
| gremlin_plugins_disable | plugins.disable | id |
| gremlin_plugins_call | plugins.call | id, method, args |
| gremlin_plugins_notices | plugins.notices |  |
| gremlin_plugins_dismiss | plugins.dismiss | id (all optional) |
| gremlin_plugins_snapshots | plugins.snapshots | id (all optional) |
| gremlin_plugins_events | plugins.events | id, after (all optional) |
| gremlin_profile_state | profile.state |  |
| gremlin_profile_get | profile.get | part, keep_unfinished (all optional) |
| gremlin_profile_export | profile.export | path, overwrite |
| gremlin_profile_import | profile.import | path, mode, discard |
| gremlin_undo | undo | scope (all optional) |
| gremlin_redo | redo | scope (all optional) |
| gremlin_undo_list | undo.list |  |
| gremlin_bindings_list | bindings.list | device, mode, input, limit, offset (all optional) |
| gremlin_bindings_get | bindings.get | id |
| gremlin_bindings_add | bindings.add | device, input, action, mode, note, replace, preview |
| gremlin_bindings_set | bindings.set | id, settings, note, treat_as, confirm |
| gremlin_bindings_remove | bindings.remove | id |
| gremlin_bindings_move | bindings.move | id, to, parent, selector |
| gremlin_actions_types | actions.types | input, details (all optional) |
| gremlin_modes_list | modes.list |  |
| gremlin_modes_switch | modes.switch | mode |
| gremlin_health_list | health.list | check, limit (all optional) |
| gremlin_history_list | history.list | area, limit, offset, since (all optional) |
| gremlin_history_restore | history.restore | id, which, outside_ok |
| gremlin_search_query | search.query | query, source, case, word, regex, limit |
| gremlin_library_list | library.list | search (all optional) |
| gremlin_library_get | library.get | key, part, choices |
| gremlin_library_apply | library.apply | key, edits, choices, confirm |
| gremlin_modules_get | modules.get | device (all optional) |
| gremlin_settings_get | settings.get | key, prefix (all optional) |
| gremlin_settings_flush | settings.flush |  |
| gremlin_drivers_status | drivers.status |  |
| gremlin_osc_send | osc.send | target, address, args |
| gremlin_osc_recent | osc.recent | after, limit, direction (all optional) |
| gremlin_vjoy_read | vjoy.read | vjoy (all optional) |
| gremlin_inputs_read | inputs.read | device |
| gremlin_outputs_recent | outputs.recent | after, limit, kinds, clear (all optional) |
| gremlin_outputs_held | outputs.held |  |
| gremlin_outputs_release_all | outputs.release_all | confirm (all optional) |
| gremlin_input_simulate | input.simulate | device, kind, id, value |
| gremlin_run_pause | run.pause |  |
| gremlin_run_resume | run.resume |  |
| gremlin_window_popups | window.popups |  |
| gremlin_menu_read | menu.read | window (all optional) |
| gremlin_window_errors | window.errors | window, since, clear (all optional) |
| gremlin_window_wait | window.wait | window, item, text, enabled, visible, gone, stable, popup, timeout_ms |
| gremlin_window_find | window.find | window, item, text |
| gremlin_window_scroll | window.scroll | window, item, to, target, by |
| gremlin_window_close_all | window.close_all |  |

Tests: `test/unit/test_gremlin_mcp.py`.

## Batch 1 calls (planned, 2026-12-19)

Control API batch 1 (spec: `claude/program-map/13-control-api.md` S58-S84,
D-CONTROL-API-1) adds about 60 calls: program exit and version, events and
waits, `api.batch`, profile and bindings, History, Library, settings, live
values, plugins and more window tools. Each new call that is not a `test.*`
call gets one tool here (read-only hint on reads, destructive hint on every
write and every call that needs `confirm: true`); the guard
`native/crates/app/tests/control_api_guard.rs` fails when one is missing. A
call without its own tool is still reachable as `gremlin-ctl call <name>
[json]`. The table above is filled in when the batch is merged.

