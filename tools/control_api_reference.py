# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Writes the control API reference (claude/control-api-reference.md).

The calls and their arguments come from the program's own `help` call, saved
in claude/control-api-help.json; what each call answers comes from its MCP
tool's description (tools/gremlin_mcp/server.py and its subject files, see
TOOL_FILES) and the spec lines that name
it (claude/program-map/13-control-api.md). So the reference can't drift from
the program: test/unit/test_control_api_reference.py fails when a registered
call is missing from the saved list or the reference is not the one these
three files make.

    python tools/control_api_reference.py            # write the reference
    python tools/control_api_reference.py --refresh  # first read `help` again

--refresh starts a test-mode copy of the program (so the test.* calls are
listed too) in a temporary user folder, through test/behaviour/harness.py:
set GREMLIN_BEHAVIOUR_PROGRAM to the built gremlin_app.exe and
GREMLIN_RESOURCE_DIR to its res folder.
"""

from __future__ import annotations

import argparse
import ast
import json
import pathlib
import re
import sys
import tempfile
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[1]
HELP_JSON = ROOT / "claude" / "control-api-help.json"
REFERENCE = ROOT / "claude" / "control-api-reference.md"
SERVER = ROOT / "tools" / "gremlin_mcp" / "server.py"
# server.py and the subject files that hold its tools (split by subject, job
# 65). more_tools.py and bindings_tools.py are not read: the reference lists
# server.py's own tools.
TOOL_FILES = tuple(
    SERVER.parent / name
    for name in (
        "server.py",
        "window_tools.py",
        "run_trace_tools.py",
        "profile_tools.py",
        "device_tools.py",
        "library_tools.py",
        "io_tools.py",
        "plugin_tools.py",
        "program_tools.py",
        "diag_tools.py",
    )
)
SPEC = ROOT / "claude" / "program-map" / "13-control-api.md"

# A spec line naming more calls than this is a list of calls (S10), not about
# one call: it is not quoted under each of them.
LIST_LINE_CALLS = 6

_NAME_CHAR = re.compile(r"[a-z0-9_.]")


def server_source() -> str:
    """The text of server.py and its subject files (TOOL_FILES), joined."""
    return "\n".join(path.read_text(encoding="utf-8") for path in TOOL_FILES)


def read_help() -> list[dict[str, Any]]:
    """The `help` list from a test-mode copy of the program, by name."""
    sys.path.insert(0, str(ROOT / "tools" / "gremlin_mcp"))
    sys.path.insert(0, str(ROOT / "test" / "behaviour"))
    sys.path.insert(0, str(ROOT / "test"))
    import harness  # pyright: ignore[reportMissingImports]  (test/behaviour)

    with tempfile.TemporaryDirectory(
        prefix="gremlin-api-help-", ignore_cleanup_errors=True
    ) as home:
        program = harness.Program(pathlib.Path(home))
        program.start()
        try:
            calls = program.call("help")
        finally:
            program.stop()
    return sorted(calls, key=lambda c: c["name"])


def mcp_tools(source: str) -> dict[str, tuple[str, str]]:
    """API call name -> (MCP tool name, its description), from server.py."""
    tools: dict[str, tuple[str, str]] = {}
    for node in ast.parse(source).body:
        if not isinstance(node, ast.FunctionDef):
            continue
        if not any(
            isinstance(d, ast.Call) and getattr(d.func, "id", "") == "_tool"
            for d in node.decorator_list
        ):
            continue
        call = None
        for sub in ast.walk(node):
            if (
                isinstance(sub, ast.Call)
                and getattr(sub.func, "id", "") in ("_call", "_call_raw")
                and sub.args
                and isinstance(sub.args[0], ast.Constant)
            ):
                call = sub.args[0].value
                break
        if isinstance(call, str):
            doc = " ".join((ast.get_docstring(node) or "").split())
            tools.setdefault(call, (node.name, doc))
    return tools


def spec_lines(page: str) -> list[tuple[str, str]]:
    """(S number, text) of each behaviour statement on the spec page."""
    found = []
    for line in page.splitlines():
        match = re.match(r"- \*\*(S\d+)\*\* (.*)", line)
        if match:
            found.append((match.group(1), match.group(2)))
    return found


def names_call(text: str, name: str) -> bool:
    """Whether `name` stands in `text` in backticks as a whole call name."""
    for match in re.finditer(r"`([^`]+)`", text):
        words = match.group(1).replace(" ", ".")
        if words == name or match.group(1).split(" ")[0] == name:
            return True
    return False


def _arg_type(arg: dict[str, Any]) -> str:
    parts = [arg.get("type") or "any"]
    if arg.get("min") is not None or arg.get("max") is not None:
        low = "" if arg.get("min") is None else _num(arg["min"])
        high = "" if arg.get("max") is None else _num(arg["max"])
        parts.append(f"{low}..{high}")
    if arg.get("choices"):
        parts.append("one of " + ", ".join(f"`{c}`" for c in arg["choices"]))
    return ", ".join(parts)


def _num(value: Any) -> str:  # noqa: ANN401
    return str(int(value)) if float(value).is_integer() else str(value)


def _cell(text: str) -> str:
    return text.replace("|", "\\|").replace("\n", " ")


def _example(call: dict[str, Any]) -> str:
    required = {
        name: _sample(arg) for name, arg in call["args"].items() if arg.get("required")
    }
    if not required:
        return f"gremlin-ctl call {call['name']}"
    return f"gremlin-ctl call {call['name']} '{json.dumps(required)}'"


def _sample(arg: dict[str, Any]) -> Any:  # noqa: ANN401
    if arg.get("choices"):
        return arg["choices"][0]
    kind = arg.get("type")
    if kind == "int":
        return int(arg["min"]) if arg.get("min") is not None else 1
    if kind == "float":
        return float(arg["min"]) if arg.get("min") is not None else 0.5
    if kind == "bool":
        return True
    if kind == "list":
        return []
    if kind == "object":
        return {}
    return "..."


def _group(name: str) -> str:
    return name.split(".")[0] if "." in name else "(single word)"


def render(help_list: list[dict[str, Any]], server: str, page: str) -> str:
    """The whole reference text."""
    tools = mcp_tools(server)
    statements = spec_lines(page)
    calls = sorted(help_list, key=lambda c: c["name"])
    out: list[str] = []
    add = out.append
    add("# Control API reference")
    add("")
    add(
        "<!-- Made by tools/control_api_reference.py; do not edit by hand. "
        "test/unit/test_control_api_reference.py fails when it is stale. -->"
    )
    add("")
    add(
        f"Every call of the control API ({len(calls)} calls, test-mode calls "
        "included), as the program's own `help` call lists them. The calls are "
        "reached with `gremlin-ctl call <name> '<json args>'` (add `--json` "
        "for the raw answer), or through the MCP server's tool of the same "
        "call (`tools/gremlin_mcp/README.md`). Control from other programs must "
        "be on (Options › General › Allow control from other programs)."
    )
    add("")
    add(
        "- Behaviour spec: `claude/program-map/13-control-api.md` "
        "(each call's spec lines are quoted below)."
    )
    add(
        '- Messages: a request `{"call", "args"}` (it may also carry the optional '
        '`client`, the caller\'s name, 13 S138) answers '
        '`{"ok": true, "result"}` or `{"ok": false, "error", "code"}` (S9).'
    )
    add(
        "- Error codes (S25): `bad_args`, `unknown_call`, `not_found`, "
        "`not_ready`, `refused`, `busy`, `timeout`, `too_large`, `failed`. "
        "gremlin-ctl's exit codes: S11."
    )
    add(
        "- `test.*` calls (and the few others marked test mode) exist only "
        "when the program runs in test mode (`--test-api`)."
    )
    add(
        "- To refresh after the calls change: "
        "`python tools/control_api_reference.py --refresh`."
    )
    add("")
    add("## Contents")
    add("")
    groups: dict[str, list[str]] = {}
    for call in calls:
        groups.setdefault(_group(call["name"]), []).append(call["name"])
    for group, names in groups.items():
        links = ", ".join(f"[`{n}`](#{_anchor(n)})" for n in names)
        add(f"- **{group}**: {links}")
    add("")
    add("## Calls")
    for call in calls:
        name = call["name"]
        add("")
        add(f"### {name}")
        add("")
        add(call.get("summary") or "(no summary)")
        add("")
        tool = tools.get(name)
        if tool:
            add(f"- MCP tool: `{tool[0]}`")
        elif name.startswith("test."):
            add("- MCP tool: none (test mode only)")
        else:
            add("- MCP tool: none (gremlin-ctl only)")
        add(f"- Example: `{_example(call)}`")
        add("")
        if call["args"]:
            add("| Argument | Type | Required | What it is |")
            add("|---|---|---|---|")
            for arg_name, arg in call["args"].items():
                add(
                    f"| `{arg_name}` | {_cell(_arg_type(arg))} | "
                    f"{'yes' if arg.get('required') else 'no'} | "
                    f"{_cell(arg.get('help') or '')} |"
                )
        else:
            add("No arguments.")
        if tool and tool[1]:
            add("")
            add(f"**Answer (MCP description):** {tool[1]}")
        quoted = [
            (number, text)
            for number, text in statements
            if names_call(text, name)
            and sum(1 for c in calls if names_call(text, c["name"])) <= LIST_LINE_CALLS
        ]
        if quoted:
            add("")
            add("**Spec:**")
            add("")
            for number, text in quoted:
                add(f"- **{number}** {text}")
    add("")
    return "\n".join(out)


def _anchor(name: str) -> str:
    return re.sub(r"[^a-z0-9_ -]", "", name.lower()).replace(" ", "-")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--refresh",
        action="store_true",
        help="read `help` from a test-mode copy of the program first",
    )
    options = parser.parse_args()
    if options.refresh:
        help_list = read_help()
        HELP_JSON.write_text(
            json.dumps(help_list, indent=1, sort_keys=True) + "\n", encoding="utf-8"
        )
        print(f"{len(help_list)} calls -> {HELP_JSON.relative_to(ROOT)}")
    help_list = json.loads(HELP_JSON.read_text(encoding="utf-8"))
    text = render(
        help_list,
        server_source(),
        SPEC.read_text(encoding="utf-8"),
    )
    REFERENCE.write_text(text, encoding="utf-8", newline="\n")
    print(f"{REFERENCE.relative_to(ROOT)} written")
    return 0


if __name__ == "__main__":
    sys.exit(main())
