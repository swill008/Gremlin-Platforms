# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Is the frozen Python program (reference/python/) usable in this run?

Its settings (gremlin/config.py) live in the Rust module `gremlin_ui.pyd`,
which nothing builds any more (J3 gate). Without it nothing of the program
imports, so the fixtures and hooks of test/conftest.py and test/unit/conftest.py
that look after the program do nothing, and the tests that don't need the
program (tools, docs, the test runner) run as they are.
"""

from __future__ import annotations

import functools
import inspect
from collections.abc import Callable
from typing import Any

_available: bool | None = None


def available() -> bool:
    """True when the program's settings load (a gremlin_ui.pyd is in place)."""
    global _available
    if _available is None:
        try:
            import gremlin.config

            gremlin.config.Configuration()
            _available = True
        except Exception:  # noqa: BLE001 - RustUiError, ImportError: no module
            _available = False
    return _available


def program_only(fn: Callable[..., Any]) -> Callable[..., Any]:
    """A fixture or hook that does nothing when the program is not usable."""
    if inspect.isgeneratorfunction(fn):

        @functools.wraps(fn)
        def gen(*args: Any, **kwargs: Any) -> Any:  # noqa: ANN401
            if not available():
                yield None
                return None
            return (yield from fn(*args, **kwargs))

        return gen

    @functools.wraps(fn)
    def plain(*args: Any, **kwargs: Any) -> Any:  # noqa: ANN401
        return fn(*args, **kwargs) if available() else None

    return plain
