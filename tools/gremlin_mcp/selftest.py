# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""MCP self-check: `python tools/gremlin_mcp/server.py --selftest` (or
`python -m tools.gremlin_mcp.server --selftest`, or this file alone, which
also works when the `mcp` package is missing).

Prints the Python in use, its import path, whether the `mcp` package imports,
and whether the program answers on its control pipe. Exit 0 when the program
answers, 1 when it does not. Starts nothing and changes nothing.
"""

from __future__ import annotations

import importlib.util
import pathlib
import sys
from collections.abc import Callable
from typing import Any

_HERE = str(pathlib.Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)


def _connect() -> Any:  # noqa: ANN401
    import mcp_ctl_client

    return mcp_ctl_client.connect(client_name="mcp")


def report(connect: Callable[[], Any] | None = None) -> tuple[list[str], bool]:
    """The lines to print and whether the program answered. `connect` is
    the client factory (a fake in tests)."""
    lines = [
        f"python: {sys.executable}",
        f"version: {sys.version.split()[0]}",
        "import path:",
    ]
    lines += [f"  {entry}" for entry in sys.path]
    try:
        have_mcp = importlib.util.find_spec("mcp.server.mcpserver") is not None
    except (ImportError, ValueError):
        have_mcp = False
    lines.append(f"mcp package: {'found' if have_mcp else 'MISSING (pip install mcp)'}")
    answered = False
    try:
        client = (connect or _connect)()
        try:
            hello = client.call("hello")
        finally:
            close = getattr(client, "close", None)
            if callable(close):
                close()
        program = hello.get("program_version") if isinstance(hello, dict) else None
        lines.append(f"program: answers (version {program})")
        answered = True
    except Exception as exc:  # the client's own errors carry a code
        code = getattr(exc, "code", None)
        text = str(exc) or type(exc).__name__
        lines.append(
            f"program: no answer: {text}" + (f" (code: {code})" if code else "")
        )
    return lines, answered


def run(
    connect: Callable[[], Any] | None = None, out: Callable[[str], Any] = print
) -> int:
    """Prints the report; 0 when the program answers, else 1."""
    lines, answered = report(connect)
    for line in lines:
        out(line)
    return 0 if answered else 1


if __name__ == "__main__":
    sys.exit(run())
