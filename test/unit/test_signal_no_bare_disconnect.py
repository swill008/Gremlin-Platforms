# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""J1-B guard: nothing calls a bare `disconnect()` on a `gremlin.signal`
signal. It removes every slot, including the notice hub's forwarder that
`Signal.__init__` connects first (gremlin/signal.py), and the forwarder can't
be put back first, so that signal would stop reaching the Rust hub for the
rest of the process. Disconnect your own slot: `signal.<name>.disconnect(slot)`."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_BARE = re.compile(r"\bsignal\.\w+\.disconnect\(\s*\)")
_FOLDERS = ("gremlin", "action_plugins", "test")
_FILES = ("joystick_gremlin.py", "input_tester.py")


def _python_files() -> list[Path]:
    found = [_ROOT / name for name in _FILES if (_ROOT / name).exists()]
    for folder in _FOLDERS:
        found.extend(sorted((_ROOT / folder).rglob("*.py")))
    return found


def test_no_bare_disconnect_on_a_gremlin_signal() -> None:
    this = Path(__file__).resolve()
    bad = []
    for path in _python_files():
        if path.resolve() == this:
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        for number, line in enumerate(text.splitlines(), 1):
            if _BARE.search(line):
                bad.append(f"{path.relative_to(_ROOT)}:{number}: {line.strip()}")
    assert not bad, "bare disconnect() on gremlin.signal:\n" + "\n".join(bad)


def test_the_guard_sees_a_bare_disconnect() -> None:
    assert _BARE.search("        signal.showNotification.disconnect()")
    assert _BARE.search("gremlin.signal.signal.configChanged.disconnect( )")
    assert not _BARE.search("signal.configChanged.disconnect(slot)")
