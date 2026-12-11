# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""08 S15 / S44 (B7): the Diagnostic logs level chosen in Options is
recorded in History and can be put back. Uses the program's own
registration of the setting (joystick_gremlin.register_config_options),
which keeps it out of Options' "Other" rows (it has its own row)."""

from __future__ import annotations

import logging
from collections.abc import Iterator
from pathlib import Path

import pytest
import rust_models  # pyright: ignore[reportMissingImports]  (test/)

import joystick_gremlin
from gremlin import (
    clock,
    config,
    deferred_write,
    history,
    history_restore,
    log_level,
    settings_layout,
)
from gremlin.ui import log_option  # noqa: F401  (registers the setting)

_KEY = "global/general/log-level"


@pytest.fixture
def store(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Iterator[Path]:
    folder = tmp_path / "history"
    monkeypatch.setattr(history, "folder", lambda: folder)
    monkeypatch.setattr(history, "_pruned", True)
    yield folder
    _settle()


def _settle() -> list[dict]:
    # Bounded: the history writer finishes what is queued.
    deadline = clock.monotonic() + 5
    while history._writer is not None and clock.monotonic() < deadline:
        clock.sleep(0.02)
    return history.entries()


@pytest.fixture
def cfg(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> Iterator[config.Configuration]:
    monkeypatch.setattr(config, "_config_file_path", str(tmp_path / "c.json"))
    cfg = config.Configuration()
    # One shared object: its entries go back afterwards.
    monkeypatch.setattr(cfg, "_data", {k: dict(v) for k, v in cfg._data.items()})
    # History's view of the settings matches this copy from the start. An
    # earlier test that changed settings on a copy of its own (HidHide's,
    # say) left the view at its values: the save below then recorded those
    # as a change, an older entry in this test's History
    # (FLAKY-LOGLEVEL-HISTORY).
    monkeypatch.setattr(cfg, "_history_view", cfg._settings_view(), raising=False)
    # Every logger apply_log_level sets, and its handlers, go back afterwards.
    loggers = [logging.getLogger(name) for name in log_level.LOGGER_NAMES]
    saved = [
        (lg, lg.level, lg.disabled, [(h, h.level) for h in lg.handlers])
        for lg in loggers
    ]
    # The program's own registration, as at start.
    joystick_gremlin.register_config_options()
    cfg.set("global", "general", "log-level", "Warning")
    log_level.apply_log_level("Warning")
    cfg.save_now()
    monkeypatch.setattr(cfg, "_history_view", cfg._settings_view(), raising=False)
    try:
        yield cfg
    finally:
        # The settings save the change scheduled goes now, into this test's
        # files, not a later test's history.
        deferred_write.flush("configuration")
        for lg, level, disabled, handlers in saved:
            lg.setLevel(level)
            lg.disabled = disabled
            for handler, handler_level in handlers:
                handler.setLevel(handler_level)


def test_diagnostic_logs_from_options_is_saved_but_not_in_history(
    store: Path, cfg: config.Configuration
) -> None:
    """User 2026-11-20: troubleshooting settings are never in History. An
    older entry that has the key can still be put back."""
    rust_models.Made("LogLevelModel").call("setLevel('Error')")
    cfg.save_now()
    assert not [e for e in _settle() if e["area"] == "settings"]
    assert cfg.value("global", "general", "log-level") == "Error"
    assert logging.getLogger("system").level == logging.ERROR

    ok, _message = history_restore._restore_settings({_KEY: "Warning"})
    assert ok
    assert cfg.value("global", "general", "log-level") == "Warning"
    assert logging.getLogger("system").level == logging.WARNING


def test_diagnostic_logs_shows_only_through_its_own_row(
    cfg: config.Configuration,
) -> None:
    """Why the setting is registered unexposed: Options shows it through the
    "debug" row (Diagnostic logs), never as a raw text row of its own."""
    layout = settings_layout.main_layout()
    keys = [k for _s, groups in layout for _g, ks in groups for k in ks]
    assert ("global", "general", "debug") in keys
    assert ("global", "general", "log-level") not in keys
