# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Control tracing (Live Log Reader › Trace, D-01-TRACE): while it is on,
each ticked control is followed from the driver (RAW) through the wiring
(WIRING) to the vJoy write (OUTPUT/BLOCKED), with EVENT, HIDHIDE, SCREEN
SAVER (page 12 S16) and OUT OF STEP lines. Lines go to an
in-memory ring for the tab and to trace.log.
OSC is traced by area (D-09-OSC-TRACE): osc() writes OSC/BLOCKED lines for
the ticked areas; per-message lines are rate limited like axis lines and
repeated drops stop after 10 until osc_reset() (Run start, tracing on).
log_limited() bounds repeated system/user log lines the same way.

Tracing is always off at start and is never saved on; the ticks are saved.
Off, every tap costs one bool check and no file is opened. Nothing here
raises into the caller. Axis lines are rate limited like the Input Monitor:
at most one per axis_interval() (Axis lines: 1 to 10 per second), the latest
value in between kept and written when the stick goes still (AXIS_INTERVAL
without a change)."""

from __future__ import annotations

import collections
import json
import logging
import logging.handlers
import math
import pathlib
import re
import threading
import time
import uuid
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

from gremlin import clock, threads

# Points.
RAW = "RAW"
WIRING = "WIRING"
OUTPUT = "OUTPUT"
BLOCKED = "BLOCKED"
EVENT = "EVENT"
HIDHIDE = "HIDHIDE"
# Screen Saver Mode lines (page 12 S16), while its row is ticked.
SCREEN_SAVER = "SCREEN SAVER"
OSC = "OSC"
# Window lines (01 S176) and timing lines (01 S177), while their rows are ticked.
WINDOW = "WINDOW"
TIMING = "TIMING"
OUT_OF_STEP = "OUT OF STEP"

MAX_LINES = 5000
# The recent-lines ring kept even with Tracing off (01 S179).
RECENT_MAX = 200
AXIS_INTERVAL = 0.1
# The Axis lines choices, lines per second per axis (the first is the default).
AXIS_RATE_CHOICES = (10, 8, 6, 4, 3, 2, 1)
# What may be typed instead: lines per second, decimals too.
AXIS_RATE_RANGE = (0.1, 50.0)
FILE_NAME = "trace.log"
# The Max size choices for trace.log, in MB (the first is the default).
MAX_MB_CHOICES = (5, 10, 25, 50, 100, 250)
# What may be typed instead: whole MB.
MAX_MB_RANGE = (1, 1000)
FILE_BACKUPS = 1

KINDS = ("axis", "button", "hat")

# OSC areas (D-09-OSC-TRACE) and their Trace tab names.
OSC_AREAS = ("receive", "inputs", "output", "feedback", "setup")
OSC_AREA_NAMES = {
    "receive": "Receive",
    "inputs": "Inputs",
    "output": "Output",
    "feedback": "Feedback",
    "setup": "Setup and files",
}
# The same drop/refusal (or log line) is written at most this many times
# per Run, then one note and nothing more until osc_reset().
REPEAT_LIMIT = 10
OSC_REPEAT_NOTE = "(repeated; further lines not shown until the next Run)"
LOG_REPEAT_NOTE = "(further lines like this not logged until the next Run)"
# Counter tables are cleared when they reach this size (memory bound).
_MAX_KEYS = 4096

_CFG_SECTION = "debug"
_CFG_GROUP = "trace"
_CFG_TICKS = "ticks"
_CFG_OOS = "out-of-step"
_CFG_HIDHIDE = "hidhide"
_CFG_SCREEN_SAVER = "screen-saver-mode"
_CFG_OSC = "osc"
_CFG_WINDOW = "window"
_CFG_TIMING = "timing"
_CFG_MAX_MB = "max-mb"
_CFG_AXIS_RATE = "axis-rate"

_LOCK = threading.RLock()
_enabled = False
_since: float | None = None
_lines: collections.deque[tuple[str, str, str, str, bool]] = collections.deque(
    maxlen=MAX_LINES
)
_version = 0
_notice = ""
_hooks: list[Callable[[], None]] = []
_closing_hooks: list[Callable[[], None]] = []

# Ticks: device uuid -> {"axis": set, "button": set, "hat": set, "all": bool}.
_ticks: dict[uuid.UUID, dict[str, Any]] | None = None
_oos: set[uuid.UUID] = set()
_hidhide_on = False
_screen_saver_on = False
_window_on = False
_timing_on = False
_recent: collections.deque[str] = collections.deque(maxlen=RECENT_MAX)
_osc_areas: frozenset[str] = frozenset()

# OSC rate limit: (area, key) -> time last written; pending
# (control, point, detail, arrival, count). Repeat counts per
# (area, key, text); log_limited counts per (logger, key).
_osc_last: dict[tuple[str, str], float] = {}
_osc_pending: dict[tuple[str, str], tuple[str, str, str, float, int]] = {}
_osc_repeat: dict[tuple[str, str, str], int] = {}
_log_counts: dict[tuple[str, str], int] = {}

# Axis rate limit: key -> time last written; pending (line, arrival, count).
_axis_last: dict[tuple[Any, ...], float] = {}
_axis_pending: dict[tuple[Any, ...], tuple[str, str, str, float, int]] = {}
_flush_timer: threading.Timer | None = None

_last_raw: dict[tuple[Any, ...], tuple[float, float]] = {}
_last_written: dict[tuple[int, str, int], tuple[float, float]] = {}

_local = threading.local()

# The local date of the last date line ("--- YYYY-MM-DD ---"): one when
# tracing turns on and before the first line of each new day.
_last_date: str | None = None

_logger: logging.Logger | None = None
_handler: logging.handlers.RotatingFileHandler | None = None


# --- state -----------------------------------------------------------------


def enabled() -> bool:
    return _enabled


def set_enabled(on: bool) -> None:
    """Turns tracing on or off (never saved). Writes an EVENT line and runs
    the on_change hooks."""
    global _enabled, _since, _last_date
    on = bool(on)
    if not on and _enabled:
        # Closing hooks run while Tracing is still on, so a last line can be written.
        for hook in list(_closing_hooks):
            try:
                hook()
            except Exception:
                logging.getLogger("system").exception("Trace closing hook failed")
    with _LOCK:
        if on == _enabled:
            return
        if on:
            axis_rate()
            _open_file()
            osc_reset()
            _since = clock.now()
            _enabled = True
            _last_date = None  # the "Tracing on" line starts with a date line
            _add(EVENT, "", "Tracing on")
        else:
            _flush_pending(still=True)
            _add(EVENT, "", "Tracing off")
            _enabled = False
            _since = None
            _cancel_flush()
    if on:
        write_snapshot("tracing on")
    for hook in list(_hooks):
        try:
            hook()
        except Exception:
            logging.getLogger("system").exception("Trace on_change hook failed")


# --- state snapshot (01 S146-S150): what the program's settings and state are,
# written into the trace so a trace can be read on its own ------------------

STATE = "State"  # the control column of the snapshot lines
_CFG_KEEP_ON = "keep-on"
_providers: dict[str, Callable[[], list[str]]] = {}
# True/False while a Profile started/stopped line is being followed by the
# snapshot (the Stop line is written before the Run has let go).
run_hint: list[bool | None] = [None]


def register_snapshot(section: str, provider: Callable[[], list[str]]) -> None:
    """A section of the state snapshot: provider() returns its lines. A
    section registered again replaces the earlier provider."""
    with _LOCK:
        _providers[str(section)] = provider


def _section_lines(section: str) -> list[str]:
    """One section's lines; a provider that fails (or gives nothing usable)
    reads "<section>: not available"."""
    provider = _providers.get(section)
    try:
        if provider is None:
            raise LookupError(section)
        return [str(line) for line in provider()]
    except Exception:
        return [f"{section}: not available"]


def _write_section_lines(reason: str, sections: list[str]) -> None:
    if not _enabled:
        return
    try:
        _add(EVENT, STATE, f"State ({reason})")
        for section in sections:
            for line in _section_lines(section):
                _add(EVENT, STATE, line)
    except Exception:
        pass


def write_snapshot(reason: str) -> None:
    """Writes "State (<reason>)" and every section's lines into the trace
    (only while tracing is on). Called when tracing turns on and at start."""
    _write_section_lines(reason, list(_providers))


def snapshot_changed(section: str) -> None:
    """A section's state changed: its lines are written again."""
    if section in _providers:
        _write_section_lines(f"{section} changed", [section])


def snapshot_text() -> str:
    """Every section's lines, one per line (Save Diagnostics' state.txt)."""
    out: list[str] = []
    for section in list(_providers):
        out.extend(_section_lines(section))
    return "\n".join(out) + ("\n" if out else "")


def keep_on() -> bool:
    """Keep tracing on after a restart (global/trace/keep-on, off at first)."""
    return _saved_keep_on() is True


def _register_keep_on() -> None:
    from gremlin import config
    from gremlin.types import PropertyType

    config.Configuration().register(
        "global",
        "trace",
        _CFG_KEEP_ON,
        PropertyType.Bool,
        False,
        "Keep tracing on after a restart.",
        {},
        False,
    )


def _saved_keep_on() -> bool | None:
    try:
        from gremlin import config

        _register_keep_on()
        return bool(config.Configuration().value("global", "trace", _CFG_KEEP_ON))
    except Exception:
        return None


def set_keep_on(on: bool) -> None:
    try:
        from gremlin import config

        _register_keep_on()
        config.Configuration().set("global", "trace", _CFG_KEEP_ON, bool(on))
    except Exception:
        logging.getLogger("system").exception("Could not save Keep tracing on")
    snapshot_changed("Program")


def register_options() -> None:
    """Registers every trace setting (at start, before purge_unused)."""
    _ensure_options()
    _register_keep_on()


def restore_at_start() -> None:
    """At start: with Keep tracing on, tracing and the ticked rows come back
    (the rows are saved); tracing turning on writes the snapshot. With
    tracing already on, the snapshot is written (reason "start")."""
    if _enabled:
        write_snapshot("start")
    elif keep_on():
        set_enabled(True)


def on_closing(callback: Callable[[], None]) -> None:
    """Registers a hook run just before Tracing goes off, while it is still
    on (so it can write a last line, e.g. the closing TIMING summary)."""
    if callback not in _closing_hooks:
        _closing_hooks.append(callback)


def since() -> float | None:
    return _since


def on_change(callback: Callable[[], None]) -> None:
    """callback() runs after tracing turns on or off."""
    with _LOCK:
        if callback not in _hooks:
            _hooks.append(callback)


# --- ticks -----------------------------------------------------------------


def _key(device_uuid: object) -> uuid.UUID | None:
    uid = getattr(device_uuid, "uuid", device_uuid)
    if isinstance(uid, uuid.UUID):
        return uid
    try:
        return uuid.UUID(str(uid))
    except (ValueError, TypeError, AttributeError):
        return None


def _empty() -> dict[str, Any]:
    return {"axis": set(), "button": set(), "hat": set(), "all": False}


def _ensure_options() -> None:
    from gremlin import config
    from gremlin.types import PropertyType

    cfg = config.Configuration()
    for name, kind, initial, text, props in (
        (
            _CFG_TICKS,
            PropertyType.String,
            "{}",
            "Trace: ticked controls per device.",
            {},
        ),
        (
            _CFG_OOS,
            PropertyType.String,
            "[]",
            "Trace: devices with the out-of-step check.",
            {},
        ),
        (
            _CFG_HIDHIDE,
            PropertyType.String,
            "",
            "Trace: HidHide row ticked (on or empty).",
            {},
        ),
        (
            _CFG_SCREEN_SAVER,
            PropertyType.String,
            "",
            "Trace: Screen Saver Mode row ticked (on or empty).",
            {},
        ),
        (_CFG_OSC, PropertyType.String, "[]", "Trace: ticked OSC areas.", {}),
        (
            _CFG_WINDOW,
            PropertyType.String,
            "",
            "Trace: Window row ticked (on or empty).",
            {},
        ),
        (
            _CFG_TIMING,
            PropertyType.String,
            "",
            "Trace: Timing row ticked (on or empty).",
            {},
        ),
        (
            _CFG_MAX_MB,
            PropertyType.Int,
            MAX_MB_CHOICES[0],
            "Trace: trace.log max size in MB.",
            {"min": MAX_MB_RANGE[0], "max": MAX_MB_RANGE[1]},
        ),
        (
            _CFG_AXIS_RATE,
            PropertyType.Float,
            float(AXIS_RATE_CHOICES[0]),
            "Trace: axis lines per second.",
            {"min": AXIS_RATE_RANGE[0], "max": AXIS_RATE_RANGE[1]},
        ),
    ):
        # Always registered, a saved value too: purge_unused at start drops
        # what isn't registered (the ticks would not survive a restart).
        cfg.register(_CFG_SECTION, _CFG_GROUP, name, kind, initial, text, props, False)


def _load() -> dict[uuid.UUID, dict[str, Any]]:
    """The tick cache, read from the config once."""
    global _ticks, _hidhide_on, _screen_saver_on, _osc_areas
    global _window_on, _timing_on
    if _ticks is not None:
        return _ticks
    ticks: dict[uuid.UUID, dict[str, Any]] = {}
    oos: set[uuid.UUID] = set()
    hh = False
    ssm = False
    win = False
    tim = False
    areas: frozenset[str] = frozenset()
    try:
        from gremlin import config

        _ensure_options()
        cfg = config.Configuration()
        data = json.loads(str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_TICKS) or "{}"))
        if isinstance(data, dict):
            for dev, row in data.items():
                uid = _key(dev)
                if uid is None or not isinstance(row, dict):
                    continue
                entry = _empty()
                for kind in KINDS:
                    entry[kind] = {
                        int(i)
                        for i in row.get(kind, [])
                        if str(i).lstrip("-").isdigit()
                    }
                entry["all"] = bool(row.get("all"))
                ticks[uid] = entry
        rows = json.loads(str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_OOS) or "[]"))
        if isinstance(rows, list):
            oos = {u for r in rows if (u := _key(r)) is not None}
        hh = str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_HIDHIDE) or "") == "on"
        ssm = str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_SCREEN_SAVER) or "") == "on"
        win = str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_WINDOW) or "") == "on"
        tim = str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_TIMING) or "") == "on"
        osc_rows = json.loads(
            str(cfg.value(_CFG_SECTION, _CFG_GROUP, _CFG_OSC) or "[]")
        )
        if isinstance(osc_rows, list):
            areas = frozenset(a for a in osc_rows if a in OSC_AREAS)
    except Exception:
        logging.getLogger("system").exception("Could not read the trace ticks")
    _ticks = ticks
    _oos.clear()
    _oos.update(oos)
    _hidhide_on = hh
    _screen_saver_on = ssm
    _window_on = win
    _timing_on = tim
    _osc_areas = areas
    return ticks


def _save() -> None:
    try:
        from gremlin import config

        _ensure_options()
        cfg = config.Configuration()
        data = {
            str(uid): {
                **{kind: sorted(row[kind]) for kind in KINDS},
                "all": bool(row["all"]),
            }
            for uid, row in (_ticks or {}).items()
            if row["all"] or any(row[k] for k in KINDS)
        }
        cfg.set(_CFG_SECTION, _CFG_GROUP, _CFG_TICKS, json.dumps(data, sort_keys=True))
        cfg.set(
            _CFG_SECTION, _CFG_GROUP, _CFG_OOS, json.dumps(sorted(str(u) for u in _oos))
        )
        cfg.set(_CFG_SECTION, _CFG_GROUP, _CFG_HIDHIDE, "on" if _hidhide_on else "")
        cfg.set(
            _CFG_SECTION,
            _CFG_GROUP,
            _CFG_SCREEN_SAVER,
            "on" if _screen_saver_on else "",
        )
        cfg.set(_CFG_SECTION, _CFG_GROUP, _CFG_WINDOW, "on" if _window_on else "")
        cfg.set(_CFG_SECTION, _CFG_GROUP, _CFG_TIMING, "on" if _timing_on else "")
        cfg.set(
            _CFG_SECTION,
            _CFG_GROUP,
            _CFG_OSC,
            json.dumps([a for a in OSC_AREAS if a in _osc_areas]),
        )
    except Exception:
        logging.getLogger("system").exception("Could not save the trace ticks")


def ticked(device_uuid: object, kind: str, index: int) -> bool:
    try:
        row = _load().get(_key(device_uuid))  # type: ignore[arg-type]
        if row is None:
            return False
        return bool(row["all"]) or index in row.get(kind, ())
    except Exception:
        return False


def device_ticks(device_uuid: object) -> dict[str, Any]:
    with _LOCK:
        row = _load().get(_key(device_uuid))  # type: ignore[arg-type]
        if row is None:
            return _empty()
        return {k: set(row[k]) for k in KINDS} | {"all": bool(row["all"])}


def set_tick(device_uuid: object, kind: str, index: int, on: bool) -> None:
    uid = _key(device_uuid)
    if uid is None or kind not in KINDS:
        return
    with _LOCK:
        row = _load().setdefault(uid, _empty())
        if on:
            row[kind].add(int(index))
        else:
            row[kind].discard(int(index))
            row["all"] = False
        _save()


def set_device(device_uuid: object, on: bool) -> None:
    """A device tick: all its controls on, or every tick of it off."""
    uid = _key(device_uuid)
    if uid is None:
        return
    with _LOCK:
        ticks = _load()
        if on:
            ticks.setdefault(uid, _empty())["all"] = True
        else:
            ticks.pop(uid, None)
        _save()


def oos_ticked(device_uuid: object) -> bool:
    _load()
    return _key(device_uuid) in _oos


def set_oos(device_uuid: object, on: bool) -> None:
    uid = _key(device_uuid)
    if uid is None:
        return
    with _LOCK:
        _load()
        if on:
            _oos.add(uid)
        else:
            _oos.discard(uid)
        _save()


def hidhide_ticked() -> bool:
    _load()
    return _hidhide_on


def set_hidhide(on: bool) -> None:
    global _hidhide_on
    with _LOCK:
        _load()
        _hidhide_on = bool(on)
        _save()


def screen_saver_ticked() -> bool:
    """The Screen Saver Mode row is ticked (saved; off by default)."""
    _load()
    return _screen_saver_on


def screen_saver_on() -> bool:
    """Tracing is on and the Screen Saver Mode row is ticked (cheap; any
    thread): callers may skip building a line's text when False."""
    if not _enabled:
        return False
    try:
        _load()
        return _screen_saver_on
    except Exception:
        return False


def set_screen_saver(on: bool) -> None:
    """Ticks or unticks the Screen Saver Mode row (saved)."""
    global _screen_saver_on
    with _LOCK:
        _load()
        _screen_saver_on = bool(on)
        _save()


def screen_saver(text: str, ring: bool = True, t: float | None = None) -> None:
    """One SCREEN SAVER line (control "Screen Saver Mode"), only while
    tracing is on and the row is ticked; never raises. With ring the line
    also goes to the recent-lines ring, whatever the tick."""
    if ring:
        recent("Screen Saver Mode", text, t)
    if not screen_saver_on():
        return
    try:
        _add(SCREEN_SAVER, "Screen Saver Mode", str(text), t=t)
    except Exception:
        pass


def window_ticked() -> bool:
    """The Window row is ticked (saved; off by default)."""
    _load()
    return _window_on


def set_window(on: bool) -> None:
    """Ticks or unticks the Window row (saved); on_change hooks run."""
    global _window_on
    with _LOCK:
        _load()
        _window_on = bool(on)
        _save()
    _run_hooks()


def window_on() -> bool:
    """Tracing is on and the Window row is ticked (cheap; any thread)."""
    if not _enabled:
        return False
    try:
        _load()
        return _window_on
    except Exception:
        return False


def window(control: str, text: str) -> None:
    """One WINDOW line, only while tracing is on and Window is ticked;
    any thread; never raises."""
    if not window_on():
        return
    try:
        _add(WINDOW, str(control), str(text))
    except Exception:
        pass


def recent(control: str, text: str, t: float | None = None) -> None:
    """Keeps one line in the recent ring (last RECENT_MAX), always, whatever
    Tracing says; writes no file. Any thread; never raises. t is the wall
    time the line happened, when it is written later."""
    try:
        _recent.append(f"{_stamp(t)}  {control or '-'}  {text}")
    except Exception:
        pass


def recent_lines() -> list[str]:
    """The recent ring, oldest first, as 'HH:MM:SS.mmm  control  text'."""
    try:
        return list(_recent)
    except Exception:
        return []


def timing_ticked() -> bool:
    """The Timing row is ticked (saved; off by default)."""
    _load()
    return _timing_on


def set_timing(on: bool) -> None:
    """Ticks or unticks the Timing row (saved); on_change hooks run."""
    global _timing_on
    with _LOCK:
        _load()
        _timing_on = bool(on)
        _save()
    _run_hooks()


def timing_on() -> bool:
    """Tracing is on and the Timing row is ticked (cheap; any thread)."""
    if not _enabled:
        return False
    try:
        _load()
        return _timing_on
    except Exception:
        return False


def timing(text: str, warning: bool = False) -> None:
    """One TIMING line, only while tracing is on and Timing is ticked;
    never raises."""
    if not timing_on():
        return
    try:
        _add(TIMING, "Timing", str(text), warning)
    except Exception:
        pass


def _run_hooks() -> None:
    """The on_change hooks, as set_enabled runs them."""
    for hook in list(_hooks):
        try:
            hook()
        except Exception:
            logging.getLogger("system").exception("Trace on_change hook failed")


def osc_ticked() -> list[str]:
    """The ticked OSC areas, in OSC_AREAS order."""
    _load()
    return [a for a in OSC_AREAS if a in _osc_areas]


def set_osc(area: str, on: bool) -> None:
    global _osc_areas
    if area not in OSC_AREAS:
        return
    with _LOCK:
        _load()
        _osc_areas = _osc_areas | {area} if on else _osc_areas - {area}
        _save()


def set_osc_all(on: bool) -> None:
    """The OSC row's tick: every area on, or all off."""
    global _osc_areas
    with _LOCK:
        _load()
        _osc_areas = frozenset(OSC_AREAS) if on else frozenset()
        _save()


def osc_on(area: str) -> bool:
    """Tracing is on and the OSC area is ticked (cheap; any thread)."""
    if not _enabled:
        return False
    try:
        _load()
        return area in _osc_areas
    except Exception:
        return False


# --- the switchable categories ------------------------------------------------
#
# The Trace tab's on/off rows that aren't devices, for another program (the
# control API's trace.on / trace.off / trace.status). A new row with its own
# debug/trace setting is added here, or to NOT_CATEGORIES when it isn't an
# on/off row; test_trace_additions.py fails until it is.

# debug/trace settings that aren't on/off rows: per-device ticks and checks,
# the file size and the axis rate.
NOT_CATEGORIES = (_CFG_TICKS, _CFG_OOS, _CFG_MAX_MB, _CFG_AXIS_RATE)


@dataclass(frozen=True)
class Category:
    """One switchable row: its name, the debug/trace setting that saves it,
    whether it is ticked, and its setter."""

    name: str
    config_key: str
    ticked: Callable[[], bool]
    set: Callable[[bool], None]


def _osc_area(area: str) -> Category:
    return Category(
        f"osc/{area}",
        _CFG_OSC,
        lambda: area in osc_ticked(),
        lambda on: set_osc(area, on),
    )


def categories() -> list[Category]:
    """The switchable rows, in the Trace tab's order; then osc/<area> for
    each OSC area ("osc" is the OSC row: every area on, or all off)."""
    return [
        Category("hidhide", _CFG_HIDHIDE, hidhide_ticked, set_hidhide),
        Category(
            "screen-saver-mode",
            _CFG_SCREEN_SAVER,
            screen_saver_ticked,
            set_screen_saver,
        ),
        Category("window", _CFG_WINDOW, window_ticked, set_window),
        Category("timing", _CFG_TIMING, timing_ticked, set_timing),
        Category(
            "osc",
            _CFG_OSC,
            lambda: len(osc_ticked()) == len(OSC_AREAS),
            set_osc_all,
        ),
        *(_osc_area(area) for area in OSC_AREAS),
    ]


def ticked_devices() -> list[uuid.UUID]:
    with _LOCK:
        return [
            uid
            for uid, row in _load().items()
            if row["all"] or any(row[k] for k in KINDS)
        ]


def _reset_for_tests() -> None:
    """Turns tracing off (hooks run) and forgets the tick cache, lines and
    file (tests only). on_change hooks are kept."""
    global _ticks, _enabled, _since, _notice, _version, _logger, _handler, _max_mb
    global _axis_rate, _axis_interval, _osc_areas, _screen_saver_on
    global _window_on, _timing_on, _last_date
    set_enabled(False)
    with _LOCK:
        _cancel_flush()
        _ticks = None
        _osc_areas = frozenset()
        _screen_saver_on = False
        _window_on = False
        _timing_on = False
        _recent.clear()
        osc_reset()
        _max_mb = None
        _axis_rate = None
        _axis_interval = AXIS_INTERVAL
        _oos.clear()
        _enabled = False
        _since = None
        _notice = ""
        _lines.clear()
        _version += 1
        _axis_last.clear()
        _axis_pending.clear()
        _last_raw.clear()
        _last_written.clear()
        _last_date = None
        if _handler is not None and _logger is not None:
            _logger.removeHandler(_handler)
            _handler.close()
        _handler = None
        _logger = None


# --- writing ---------------------------------------------------------------


def _stamp(t: float | None = None) -> str:
    t = clock.now() if t is None else t
    return time.strftime("%H:%M:%S", time.localtime(t)) + f".{int(t * 1000) % 1000:03d}"


def _add(
    point: str, control: str, detail: str, warning: bool = False, t: float | None = None
) -> None:
    """Appends one line (caller holds _LOCK or doesn't need ordering)."""
    global _version, _last_date
    t = clock.now() if t is None else t
    line = (_stamp(t), control, point, detail, warning)
    with _LOCK:
        day = time.strftime("%Y-%m-%d", time.localtime(t))
        # Only forward: a held line stamped before midnight writes none.
        if _last_date is None or day > _last_date:
            _last_date = day
            _add_date_line(line[0], day)
        _lines.append(line)
        _version += 1
    if _logger is not None:
        try:
            text = f"{line[0]}  {control or '-'}  {point}  {detail}"
            _logger.log(logging.WARNING if warning else logging.INFO, text)
        except Exception:
            pass


def date_line(day: str) -> str:
    """The trace's date line, e.g. "--- 2026-11-23 ---"."""
    return f"--- {day} ---"


def is_date_line(text: str) -> bool:
    """True for a date line (a line's detail, or a trace.log line)."""
    return bool(re.fullmatch(r"--- \d{4}-\d{2}-\d{2} ---", str(text).strip()))


def _add_date_line(stamp: str, day: str) -> None:
    """Writes the date line (caller holds _LOCK): an EVENT in the view, the
    bare line in trace.log, so the times after it can be read as dates."""
    global _version
    text = date_line(day)
    _lines.append((stamp, "", EVENT, text, False))
    _version += 1
    if _logger is not None:
        try:
            _logger.info(text)
        except Exception:
            pass


def _value_text(kind: str, value: object, raw_value: object = None) -> str:
    if kind == "axis" and isinstance(value, (int, float)):
        text = f"{float(value):+.3f}"
        if raw_value is not None:
            text = f"raw {raw_value}  calibrated {text}"
        return text
    if kind == "button":
        return "pressed" if value else "released"
    return str(value)


def raw(
    device_uuid: object,
    kind: str,
    index: int,
    value: object,
    raw_value: object = None,
    label: str = "",
) -> None:
    """The value as received from the driver; axes rate limited."""
    if not _enabled:
        return
    try:
        if not ticked(device_uuid, kind, index):
            return
        now = clock.monotonic()
        uid = _key(device_uuid)
        key = (uid, kind, int(index))
        if isinstance(value, (int, float)):
            _last_raw[key] = (float(value), clock.now())
        control = label or control_label(device_uuid, kind, index)
        detail = _value_text(kind, value, raw_value)
        with _LOCK:
            if kind == "axis":
                if now - _axis_last.get(key, 0.0) < _axis_interval:
                    count = _axis_pending[key][4] + 1 if key in _axis_pending else 1
                    _axis_pending[key] = (control, detail, _stamp(), now, count)
                    _schedule_flush()
                    return
                pending = _axis_pending.pop(key, None)
                _axis_last[key] = now
                if pending is not None and pending[4] > 1:
                    detail += f"  ({pending[4] - 1} values between)"
            _add(RAW, control, detail)
    except Exception:
        pass


def _schedule_flush() -> None:
    global _flush_timer
    if _flush_timer is not None and _flush_timer.is_alive():
        return
    try:
        _flush_timer = threads.timer("trace axis flush", AXIS_INTERVAL, _on_flush)
    except Exception:
        _flush_timer = None


def _cancel_flush() -> None:
    global _flush_timer
    if _flush_timer is not None:
        try:
            _flush_timer.cancel()
        except Exception:
            pass
    _flush_timer = None


def _on_flush() -> None:
    global _flush_timer
    try:
        with _LOCK:
            _flush_timer = None
            if not _enabled:
                _axis_pending.clear()
                _osc_pending.clear()
                return
            _flush_pending(still=False)
            if _axis_pending or _osc_pending:
                _schedule_flush()
    except Exception:
        pass


def _flush_pending(still: bool) -> None:
    """Writes pending axis values: when the stick has been still for an
    interval (or still is True) and the interval since the last line passed."""
    now = clock.monotonic()
    for key, (control, detail, _stamp_text, arrived, count) in list(
        _axis_pending.items()
    ):
        quiet = still or now - arrived >= AXIS_INTERVAL
        if quiet:
            text = detail + "  (last value; stick still)"
        elif now - _axis_last.get(key, 0.0) >= _axis_interval:
            text = detail
        else:
            continue
        if count > 1:
            text += f"  ({count - 1} values between)"
        del _axis_pending[key]
        _axis_last[key] = now
        _add(RAW, control, text)
    for okey, (control, point, detail, _arrived, count) in list(_osc_pending.items()):
        if not (still or now - _osc_last.get(okey, 0.0) >= _axis_interval):
            continue
        if count > 1:
            detail += f"  {_between(count - 1)}"
        del _osc_pending[okey]
        _osc_last[okey] = now
        _add(point, control, detail)


def wiring(
    device_uuid: object, kind: str, index: int, text: str, label: str = ""
) -> None:
    if not _enabled:
        return
    try:
        if ticked(device_uuid, kind, index):
            _add(WIRING, label or control_label(device_uuid, kind, index), str(text))
    except Exception:
        pass


def begin_input(device_uuid: object, kind: str, index: int) -> None:
    if not _enabled:
        return
    try:
        _local.current = (_key(device_uuid), kind, int(index))
    except Exception:
        pass


def end_input() -> None:
    try:
        _local.current = None
    except Exception:
        pass


def current_input() -> tuple[Any, ...] | None:
    return getattr(_local, "current", None)


_KIND_TEXT = {"axis": "axis", "button": "Button", "hat": "Hat"}


def output(vjoy_id: int, kind: str, index: int, value: object, result: str) -> None:
    """A vJoy write and its result; logged only for a ticked current input.
    "written" also records the value for the out-of-step watch."""
    if not _enabled:
        return
    try:
        if result == "written" and isinstance(value, (int, float)):
            _last_written[(int(vjoy_id), kind, int(index))] = (
                float(value),
                clock.now(),
            )
        cur = current_input()
        if cur is None:
            return
        if kind == "axis":
            from gremlin import common
            from gremlin.types import InputType

            try:
                text = common.input_to_ui_string(InputType.JoystickAxis, int(index))
                name = "axis " + text.removesuffix(" Axis").strip()
            except Exception:
                name = f"axis {index}"
        else:
            name = f"{_KIND_TEXT.get(kind, kind)} {index}"
        head = result.split(" ")[0].rstrip(":") if result else ""
        point = BLOCKED if head in ("blocked", "missing") else OUTPUT
        shown = (
            f"{float(value):+.3f}"
            if kind == "axis" and isinstance(value, (int, float))
            else str(value)
        )
        _input_add(
            cur,
            point,
            f"vjoy {vjoy_id} {kind} {index}",
            f"vJoy {vjoy_id} {name} = {shown} · {result}",
        )
    except Exception:
        pass


def vjoy_keep_alive(vjoy_id: int, idle_s: float) -> None:
    """A held vJoy reset by the keep-alive (06 S54): one OUTPUT line, not
    tied to a ticked input."""
    if not _enabled:
        return
    try:
        vid = int(vjoy_id)
        _add(
            OUTPUT,
            f"vjoy {vid}",
            f"vJoy {vid} keep-alive reset (idle {round(float(idle_s))} s)",
        )
    except Exception:
        pass


def mouse(text: str) -> None:
    """A Map to Mouse output (06 S86, G-c): one line per change (motion set
    or stopped, a button pressed or released), never per motion tick; logged
    only for a ticked current input, like a vJoy write."""
    if not _enabled:
        return
    try:
        cur = current_input()
        if cur is None:
            return
        _input_add(cur, OUTPUT, "mouse", str(text))
    except Exception:
        pass


def action(text: str) -> None:
    """A change an action reports (a Condition's branch, 05 S160): one line
    per change, logged only for a ticked current input, like a mouse
    output."""
    if not _enabled:
        return
    try:
        cur = current_input()
        if cur is None:
            return
        _input_add(cur, OUTPUT, "action", str(text))
    except Exception:
        pass


def last_written(vjoy_id: int, kind: str, index: int) -> tuple[float, float] | None:
    return _last_written.get((int(vjoy_id), kind, int(index)))


def rested(vjoy_ids: object) -> None:
    """These vJoy devices were put at rest when released (06 S17: Stop, a
    restart, a device re-read): rest is what was last written (S86), so the
    out-of-step watch compares with it, not the profile's last value."""
    try:
        ids = {int(i) for i in vjoy_ids}  # type: ignore[union-attr]
        now = clock.now()
        with _LOCK:
            for key in list(_last_written):
                if key[0] in ids:
                    _last_written[key] = (0.0, now)
    except Exception:
        pass


def last_raw(device_uuid: object, kind: str, index: int) -> tuple[float, float] | None:
    return _last_raw.get((_key(device_uuid), kind, int(index)))


def event(text: str) -> None:
    if not _enabled:
        return
    try:
        _add(EVENT, "", str(text))
    except Exception:
        return
    # Run state is part of the Program section (profile running or not).
    text = str(text)
    if text in ("Profile stopped",) or text.startswith(
        ("Profile started", "Profile restarted")
    ):
        run_hint[0] = text != "Profile stopped"
        try:
            snapshot_changed("Program")
        finally:
            run_hint[0] = None


def hidhide(text: str, warning: bool = False) -> None:
    global _notice
    if not _enabled:
        return
    try:
        _add(HIDHIDE, "HidHide", str(text), warning)
        if warning:
            _notice = f"HidHide: {text}"
    except Exception:
        pass


def _between(n: int) -> str:
    return f"({n} message between)" if n == 1 else f"({n} messages between)"


def osc_reset() -> None:
    """Clears the OSC rate, repeat and log_limited counts (Run start, and
    when tracing is switched on)."""
    with _LOCK:
        _osc_last.clear()
        _osc_pending.clear()
        _osc_repeat.clear()
        _log_counts.clear()


def osc(
    area: str,
    text: str,
    *,
    blocked: bool = False,
    warning: bool = False,
    key: str | None = None,
    rate: bool = False,
) -> None:
    """One OSC line for area (D-09-OSC-TRACE); nothing unless osc_on(area).
    rate: a per-message line, limited per key to axis_rate() lines a second
    with "(N messages between)". blocked (an expected refusal or drop) with
    a key: never capped, rate-limited per key and text like rate lines
    (D-09-OSC-TRACE-ERRORS). warning (an error) with a key: the same
    (area, key, text) at most REPEAT_LIMIT times, then one note. Never
    raises."""
    global _notice
    if not _enabled:
        return
    try:
        if not osc_on(area):
            return
        point = BLOCKED if blocked else OSC
        control = f"OSC {OSC_AREA_NAMES.get(area, area)}"
        detail = str(text)
        with _LOCK:
            if warning and key is not None:
                rkey = (area, str(key), detail)
                if len(_osc_repeat) >= _MAX_KEYS and rkey not in _osc_repeat:
                    _osc_repeat.clear()
                count = _osc_repeat.get(rkey, 0) + 1
                if count > REPEAT_LIMIT + 1:
                    return
                _osc_repeat[rkey] = count
                if count == REPEAT_LIMIT + 1:
                    _add(point, control, f"{detail}  {OSC_REPEAT_NOTE}", warning)
                    return
            elif rate or (blocked and key is not None):
                # A refusal: per key and reason (another reason shows at once).
                okey = (
                    area,
                    f"blocked:{key}:{detail}"
                    if blocked
                    else ""
                    if key is None
                    else str(key),
                )
                limited = _rate_limited(okey, point, control, detail)
                if limited is None:
                    return
                detail = limited
            _add(point, control, detail, warning)
            if warning:
                _notice = f"{control}: {text}"
    except Exception:
        pass


def _rate_limited(
    okey: tuple[str, str], point: str, control: str, detail: str
) -> str | None:
    """The per-key Axis lines rate (caller holds _LOCK): None when the line
    is held back (counted; the next line or the flush writes it), else the
    text to write, with "(N messages between)" when some were held."""
    now = clock.monotonic()
    if now - _osc_last.get(okey, -math.inf) < _axis_interval:
        pending = _osc_pending.get(okey)
        if pending is None and len(_osc_pending) >= _MAX_KEYS:
            return None
        count = pending[4] + 1 if pending is not None else 1
        _osc_pending[okey] = (control, point, detail, now, count)
        _schedule_flush()
        return None
    pending = _osc_pending.pop(okey, None)
    if len(_osc_last) >= _MAX_KEYS and okey not in _osc_last:
        _osc_last.clear()
    _osc_last[okey] = now
    if pending is not None:
        detail += f"  {_between(pending[4])}"
    return detail


def osc_input_on(device_uuid: object) -> bool:
    """An OSC input's event while the OSC Inputs area is ticked: what its
    actions send is traced under it (D-09-OSC-TRACE, S166)."""
    if not _enabled:
        return False
    try:
        from gremlin.modules import ids

        return _key(device_uuid) == ids.OSC and osc_on("inputs")
    except Exception:
        return False


def _osc_input_label(kind: str, index: int) -> str:
    """The control column for an OSC input: "OSC Button 1", "OSC Axis 2"."""
    return f"OSC {'Axis' if kind == 'axis' else 'Button'} {index}"


def _input_add(cur: tuple[Any, ...], point: str, key: str, detail: str) -> None:
    """An output line for the current input: a ticked stick control, or an
    OSC input with the Inputs area ticked (rate limited per output key)."""
    if ticked(cur[0], cur[1], cur[2]):
        _add(point, control_label(cur[0], cur[1], cur[2]), detail)
    elif osc_input_on(cur[0]):
        control = _osc_input_label(cur[1], cur[2])
        with _LOCK:
            text = _rate_limited(("osc-out", key), point, control, detail)
            if text is not None:
                _add(point, control, text)


def log_limited(logger_name: str, key: str, level: int, text: str) -> None:
    """Logs text to logger_name at most REPEAT_LIMIT times per (logger, key)
    per Run, then one "further lines ... not logged" line; the counts are
    cleared by osc_reset(). Never raises."""
    try:
        ckey = (str(logger_name), str(key))
        with _LOCK:
            if len(_log_counts) >= _MAX_KEYS and ckey not in _log_counts:
                _log_counts.clear()
            count = _log_counts.get(ckey, 0) + 1
            if count > REPEAT_LIMIT + 1:
                return
            _log_counts[ckey] = count
        logger = logging.getLogger(str(logger_name))
        if count == REPEAT_LIMIT + 1:
            logger.log(level, "%s  %s", text, LOG_REPEAT_NOTE)
        else:
            logger.log(level, "%s", text)
    except Exception:
        pass


def warn(point: str, control: str, text: str) -> None:
    """A warning line; it raises the notice at the top of the tab."""
    global _notice
    if not _enabled:
        return
    try:
        _add(point, control, str(text), True)
        _notice = f"{control}: {text}" if control else str(text)
    except Exception:
        pass


def notice() -> str:
    return _notice


def clear_notice() -> None:
    global _notice, _version
    with _LOCK:
        _notice = ""
        _version += 1


# --- view ------------------------------------------------------------------


def lines() -> list[tuple[str, str, str, str, bool]]:
    with _LOCK:
        return list(_lines)


def version() -> int:
    return _version


def clear_view() -> None:
    """Empties the ring only; the file is untouched."""
    global _version
    with _LOCK:
        _lines.clear()
        _version += 1


def file_path() -> pathlib.Path:
    try:
        from gremlin import util

        return pathlib.Path(util.logs_dir()) / FILE_NAME
    except Exception:
        return pathlib.Path(FILE_NAME)


def file_size() -> int:
    try:
        return file_path().stat().st_size
    except OSError:
        return 0


_max_mb: int | None = None
_axis_rate: float | None = None
_axis_interval = AXIS_INTERVAL

MAX_MB_TEXT = "Max size is 1 to 1000 MB"
AXIS_RATE_TEXT = "Axis lines is 0.1 to 50 per second"


def _number(text: object) -> float | None:
    try:
        value = float(str(text).strip())
    except (TypeError, ValueError):
        return None
    return value if math.isfinite(value) else None


def _saved(name: str) -> object:
    try:
        from gremlin import config

        _ensure_options()
        return config.Configuration().value(_CFG_SECTION, _CFG_GROUP, name)
    except Exception:
        return None


def _save_value(name: str, value: object) -> None:
    try:
        from gremlin import config

        _ensure_options()
        config.Configuration().set(_CFG_SECTION, _CFG_GROUP, name, value)
    except Exception:
        logging.getLogger("system").exception("Could not save the trace %s", name)


def axis_rate() -> float:
    """Axis lines per second per axis (AXIS_RATE_RANGE), read once."""
    global _axis_rate, _axis_interval
    if _axis_rate is None:
        value = _number(_saved(_CFG_AXIS_RATE))
        low, high = AXIS_RATE_RANGE
        if value is None or not low <= value <= high:
            value = float(AXIS_RATE_CHOICES[0])
        _axis_rate = value
        _axis_interval = 1.0 / value
    return _axis_rate


def set_axis_rate(rate: object) -> str:
    """Saves the Axis lines rate (0.1 to 50 per second, decimals too) and
    applies it at once. Returns "" or why it was refused (nothing changes)."""
    global _axis_rate, _axis_interval
    value = _number(rate)
    low, high = AXIS_RATE_RANGE
    if value is None or not low <= value <= high:
        return AXIS_RATE_TEXT
    value = round(value, 3)
    _save_value(_CFG_AXIS_RATE, value)
    with _LOCK:
        _axis_rate = value
        _axis_interval = 1.0 / value
    return ""


def max_mb() -> int:
    """trace.log's max size in MB (MAX_MB_RANGE), read once."""
    global _max_mb
    if _max_mb is None:
        value = _number(_saved(_CFG_MAX_MB))
        low, high = MAX_MB_RANGE
        if value is None or value != int(value) or not low <= value <= high:
            value = MAX_MB_CHOICES[0]
        _max_mb = int(value)
    return _max_mb


def set_max_mb(mb: object) -> str:
    """Saves the max size (1 to 1000 MB, whole numbers) and applies it at
    once, also while tracing is on (a file already over it rolls over at the
    next line). Returns "" or why it was refused (nothing changes)."""
    global _max_mb
    value = _number(mb)
    low, high = MAX_MB_RANGE
    if value is None or value != int(value) or not low <= value <= high:
        return MAX_MB_TEXT
    _save_value(_CFG_MAX_MB, int(value))
    with _LOCK:
        _max_mb = int(value)
        if _handler is not None:
            _handler.maxBytes = _max_mb * 1024 * 1024
    return ""


def clear_file() -> str:
    """Empties trace.log, deletes trace.log.1 and clears the view. Returns ""
    when done, else the file and the reason (nothing else changes then).
    Works while tracing is on: the handler's stream is closed first so the
    next line starts at the top of the empty file."""
    path = file_path()
    older = path.with_name(FILE_NAME + ".1")
    with _LOCK:
        handler = _handler
        if handler is not None:
            handler.acquire()
        try:
            if handler is not None and handler.stream is not None:
                try:
                    handler.stream.close()
                except OSError:
                    pass
                # FileHandler reopens (append) on the next line.
                handler.stream = None  # type: ignore[assignment]
            try:
                if path.exists():
                    with open(path, "w", encoding="utf-8"):
                        pass
            except OSError as error:
                return f"{path}: {error.strerror or error}"
            try:
                older.unlink(missing_ok=True)
            except OSError as error:
                return f"{older}: {error.strerror or error}"
        finally:
            if handler is not None:
                handler.release()
        clear_view()
    event("Trace file cleared")
    return ""


def _open_file() -> None:
    """Opens trace.log on the first turn-on."""
    global _logger, _handler
    if _handler is not None:
        return
    try:
        path = file_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        handler = logging.handlers.RotatingFileHandler(
            path,
            maxBytes=max_mb() * 1024 * 1024,
            backupCount=FILE_BACKUPS,
            encoding="utf-8",
        )
        handler.setFormatter(logging.Formatter("%(message)s"))
        logger = logging.getLogger("trace")
        logger.propagate = False
        logger.setLevel(logging.INFO)
        logger.addHandler(handler)
        _handler, _logger = handler, logger
    except Exception:
        logging.getLogger("system").exception("Could not open the trace file")


def control_label(device_uuid: object, kind: str, index: int) -> str:
    """Short device name plus "Axis n" / "Button n" / "Hat n"."""
    try:
        from gremlin import input_monitor

        name = input_monitor.device_name(_key(device_uuid) or device_uuid)  # type: ignore[arg-type]
    except Exception:
        name = "Unknown device"
    return f"{name} {_KIND_TEXT.get(kind, kind).capitalize()} {index}"
