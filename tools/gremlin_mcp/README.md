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

