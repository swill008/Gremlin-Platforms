# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Live Log Reader's settings and the reads its Rust models
(native/crates/ui live_debug_model.rs: LiveLog, DebugLog, InputMonitor)
make through gremlin.ui.rust_install: the choices kept (last tab, Log and
Show), Live's Start empty, whether Diagnostic logs is on and whether a
profile runs. The rules are Rust's (live_log_window.rs)."""

from __future__ import annotations

# The Debug tab's diagnostic log files by their Log dropdown key.
DEBUG_FILES = {
    "system": "system.log",
    "user": "user.log",
    "event": "event.log",
    # Qt's own messages (gremlin.qt_log); not in Live, which follows the
    # program's logging.
    "qt": "qt.log",
}

_CHOICES = {"tab": "live-log-tab", "file": "live-log-file", "level": "live-log-level"}


def _choice_key(name: str) -> tuple[str, str, str]:
    from gremlin.config import Configuration
    from gremlin.types import PropertyType

    key = _CHOICES[name]
    # Registered when first used; registering again changes nothing.
    Configuration().register(
        "global", "internal", key, PropertyType.String, "",
        "Live Log Reader: the last " + name + " chosen.", {}, False,
    )
    return ("global", "internal", key)


_START_EMPTY = ("global", "internal", "live-start-empty")


def _start_empty_key() -> tuple[str, str, str]:
    """The one definition of Live's Start empty setting (registering again
    changes nothing)."""
    from gremlin.config import Configuration
    from gremlin.types import PropertyType

    Configuration().register(
        *_START_EMPTY, PropertyType.Bool, False,
        "Live Log Reader: Live starts with an empty view.", {}, False,
    )
    return _START_EMPTY


def register_options() -> None:
    """At start, before unused settings are purged: every Live Log Reader
    setting (the choices kept and Start empty)."""
    for name in _CHOICES:
        _choice_key(name)
    _start_empty_key()


def _load_choice(name: str, default: str) -> str:
    from gremlin.config import Configuration

    value = Configuration().value(*_choice_key(name))
    return str(value) if value else default


def _save_choice(name: str, value: str) -> None:
    from gremlin.config import Configuration

    Configuration().set(*_choice_key(name), str(value))


def start_empty() -> bool:
    """Live starts with an empty view (False until set)."""
    from gremlin.config import Configuration

    cfg = Configuration()
    return bool(cfg.value(*_START_EMPTY)) if cfg.exists(*_START_EMPTY) else False


def set_start_empty(value: bool) -> None:
    from gremlin.config import Configuration

    Configuration().set(*_start_empty_key(), bool(value))


def logging_on() -> bool:
    """Diagnostic logs is not Off."""
    from gremlin.config import Configuration
    from gremlin.log_level import (
        DEFAULT_LEVEL,
        LOG_GROUP,
        LOG_NAME,
        LOG_SECTION,
        normalize_level,
    )

    cfg = Configuration()
    value = (
        cfg.value(LOG_SECTION, LOG_GROUP, LOG_NAME)
        if cfg.exists(LOG_SECTION, LOG_GROUP, LOG_NAME) else DEFAULT_LEVEL
    )
    return normalize_level(value) != "Off"


def _profile_running() -> bool:
    from gremlin.event_handler import EventListener

    # Never create the listener here (it hooks the keyboard); read it if it exists.
    listener = EventListener.instance
    return bool(listener is not None and listener.gremlin_active)
