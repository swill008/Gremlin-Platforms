# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Diagnostic logs level: its setting key, the names, and applying it to
the program's loggers. No UI imports; Options shows it (gremlin.ui.log_option)."""

from __future__ import annotations

import logging

from gremlin.config import Configuration

LOG_SECTION = "global"
LOG_GROUP = "general"
LOG_NAME = "log-level"

LEVEL_NAMES = ("Off", "ALL", "Info", "Warning", "Error")
DEFAULT_LEVEL = "Warning"
LOGGER_NAMES = ("system", "user", "event")

_LEVEL_MAP = {
    "Off": logging.CRITICAL + 1,
    "ALL": logging.DEBUG,
    "Info": logging.INFO,
    "Warning": logging.WARNING,
    "Error": logging.ERROR,
}


def normalize_level(value: object) -> str:
    raw = str(value or DEFAULT_LEVEL).strip()
    if raw.lower() in ("debug", "all"):
        return "ALL"
    text = raw.title()
    if text == "Warn":
        text = "Warning"
    if text not in LEVEL_NAMES:
        return DEFAULT_LEVEL
    return text


def apply_log_level(value: object | None = None) -> str:
    if value is None:
        cfg = Configuration()
        if cfg.exists(LOG_SECTION, LOG_GROUP, LOG_NAME):
            value = cfg.value(LOG_SECTION, LOG_GROUP, LOG_NAME)
        else:
            value = DEFAULT_LEVEL
    level_name = normalize_level(value)
    off = level_name == "Off"
    for name in LOGGER_NAMES:
        # Off still keeps errors (and crashes) in system.log: otherwise a
        # problem leaves no trace. The other logs stay silent.
        keep_errors = off and name == "system"
        py_level = logging.ERROR if keep_errors else _LEVEL_MAP[level_name]
        logger = logging.getLogger(name)
        logger.disabled = off and not keep_errors
        logger.setLevel(py_level)
        for handler in logger.handlers:
            # The Live feed's own catcher keeps catching everything.
            if getattr(handler, "live_feed", False):
                continue
            handler.setLevel(py_level)
    # While the Live feed runs, the loggers stay open; the files follow
    # the level above.
    from gremlin import log_feed

    log_feed.reassert()
    return level_name
