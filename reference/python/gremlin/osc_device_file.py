# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-36): removed at J3 (the switch)

"""OSC's own module file (decision D-09-OSC-FILE).

Every profile uses one OSC address list, kept under "inputs" in
its module file, <modules>/OSC/module.json (its own folder, 03 S128; found by
its id; "OSC/module.json" in trace lines), with the server and behaviour settings
under "server";
the file's other keys are left as they are. Writes go through
gremlin.modules.store, so module-file History records them.

Main thread only.

The file's owner is Rust (core::osc_files::OscFiles, through
gremlin_ui.RustOscFiles; stage J1-E): the cleaning rules, the file edits, the
trace lines, the notices and the engine's `osc_file_changed`. This module keeps
the public names, the page's rows (OscRows is Python's until its own move) and
the seams the program and the tests replace (path, _rows, new_id, trace, store).
"""

from __future__ import annotations

import json
import logging
import re
import uuid
from pathlib import Path
from typing import TYPE_CHECKING, Any

from gremlin import trace
from gremlin.error import quiet
from gremlin.modules import store
from gremlin.modules.store_bridge import StoreBridge

if TYPE_CHECKING:
    from gremlin.osc_rows import OscRows

KEY = "inputs"
SERVER_KEY = "server"
WHO = "OSC"
# Your names for OSC's inputs are the claim's friendly names under this.
NAME_PREFIX = "osc:"

SERVER_DEFAULTS: dict[str, Any] = {
    "enabled": True,
    "host": "",
    "port": 8001,
    "autorelease_no_arg": True,
    "autorelease_delay_ms": 250,
    "pad_args": False,
    # Output, feedback and discovery (D-09-OSC-OUTPUT/FEEDBACK/DISCOVERY).
    "output_enabled": True,
    "reply_to_sender": True,
    "announce": False,
    "find_devices": False,
    "feedback_enabled": True,
    "resend_run": True,
    "resend_mode": True,
    "resend_profile": True,
    "sync_enabled": True,
    "sync_address": "/gremlin/sync",
    "feedback_rate": 50,
    # Senders OSC accepts (S160): IP addresses and CIDR ranges; empty =
    # everyone.
    "allow_senders": [],
}

TARGETS_KEY = "targets"
FEEDBACK_KEY = "feedback"
REPLY = "reply"
DEFAULT_TARGET = "Default"
DEFAULT_TARGET_HOST = "127.0.0.1"
DEFAULT_TARGET_PORT = 8000
# Keys of the old layout, not read or kept (AD7, unreleased program).
_OLD_SERVER_KEYS = ("output_host", "output_port")
# action_state: an action's on/off by action id (S157); paused: the
# profile's Running / Paused, on while paused.
SOURCE_KINDS = (
    "mode",
    "vjoy_button",
    "vjoy_axis",
    "logical",
    "osc_input",
    "action_state",
    "paused",
)
VALUE_TYPES = ("auto", "int", "float", "bool", "text")
# Feedback row templates (D-09-OSC-COMPANION).
TEMPLATES = ("companion_variable", "companion_text", "companion_color")
# Companion's OSC API (Settings > OSC > OSC Listener).
COMPANION_TARGET = "Companion"
COMPANION_HOST = "127.0.0.1"
COMPANION_PORT = 12321
_BOOL_KEYS = (
    "output_enabled",
    "reply_to_sender",
    "announce",
    "find_devices",
    "feedback_enabled",
    "resend_run",
    "resend_mode",
    "resend_profile",
    "sync_enabled",
)


def path() -> Path:
    """The module file in OSC's folder (may not exist yet)."""
    return store.module_file(WHO, str(_osc_id()))


def _write_path() -> Path:
    """path(), its folder made first (with its device.json) for a write."""
    store.ensure_device_dir(WHO, str(_osc_id()))
    return path()


def _osc_id() -> uuid.UUID:
    from gremlin.modules import ids

    return ids.OSC


def _trace(text: str, **kwargs: object) -> None:
    """A "Setup and files" trace line (D-09-OSC-TRACE)."""
    trace.osc("setup", text, **kwargs)  # type: ignore[arg-type]


_WHY = re.compile(r"\): (.*?)\.? It is kept in the file")


def _rows(rows: OscRows | None) -> OscRows:
    if rows is not None:
        return rows
    from gremlin.osc import OscDevice

    return OscDevice().rows


def _dump(value: object) -> str:
    """A value as the JSON text the owner takes (an object JSON can't hold is
    given as its text, as the cleaners' str() would read it)."""
    return json.dumps(value, default=str)


_owner: Any = None


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui), loaded once: it holds OSC's file owner."""
    from gremlin import rust_ui

    return rust_ui.load()


def _files() -> Any:  # noqa: ANN401
    """The Rust owner of OSC's file, made once, over this module's hooks."""
    global _owner
    if _owner is None:
        _owner = _rust().RustOscFiles(_Hooks())
    return _owner


class _Hooks(StoreBridge):
    """What the owner calls back. Each looks this module's current function up
    on every call, so a test's replacement of path, new_id, trace or store
    takes effect at once."""

    def path(self) -> Path:
        return path()

    def write_path(self) -> Path:
        return _write_path()

    def trace_on(self) -> bool:
        return trace.osc_on("setup")

    def trace(self, text: str, warning: bool | None) -> None:
        if warning is None:
            _trace(text)
        else:
            _trace(text, warning=warning)

    def new_id(self) -> str:
        return new_id()


def _raw(inputs: object) -> list:
    """The file's input entries as they are, unreadable ones too (AD1)."""
    if isinstance(inputs, dict):
        inputs = inputs.get(KEY)
    return list(inputs) if isinstance(inputs, list) else []


def clean_server(raw: object) -> dict:
    """Server settings with every key, defaults for missing or bad values;
    unknown keys are kept, the old layout's keys dropped (AD7)."""
    return json.loads(_rust().osc_file_clean_server(_dump(raw)))


def sender_entry(text: object) -> str | None:
    """An allow-list entry in its usual form ("192.168.1.5",
    "192.168.1.0/24"), or None when it is neither an IP address nor a CIDR
    range. Host bits of a range are dropped (192.168.1.7/24 is the /24)."""
    return _rust().osc_file_sender_entry(_dump(text))


def clean_senders(raw: object) -> list[str]:
    """The allow-list: entries in their usual form, bad ones dropped, each
    once, in the order given."""
    return json.loads(_rust().osc_file_clean_senders(_dump(raw)))


def new_id() -> str:
    return uuid.uuid4().hex


def default_target() -> dict:
    """The "Default" target, 127.0.0.1:8000 (S9, S96)."""
    return json.loads(_rust().osc_file_default_target())


def clean_targets(raw: object) -> list[dict]:
    """Targets as {id, name, host, port}: rows that aren't dicts are dropped,
    a missing id is made, a bad port becomes 8000; ids are unique."""
    return json.loads(_rust().osc_file_clean_targets(_dump(raw), new_id))


def clean_feedback(raw: object) -> list[dict]:
    """Feedback rows with every key (see the OSC contract); defaults for
    missing or bad values; unknown keys are kept."""
    return json.loads(_rust().osc_file_clean_feedback(_dump(raw), new_id))


def find_companion_target(targets: list[dict] | None = None) -> dict | None:
    """The target named "Companion", else one at 127.0.0.1:12321."""
    targets = read_targets() if targets is None else targets
    found = _rust().osc_file_find_companion_target(_dump(targets))
    return None if found is None else json.loads(found)


def ensure_companion_target(who: str = "") -> dict:
    """The Companion target, added (127.0.0.1:12321) when there is none.
    Raises OSError when the write failed."""
    return json.loads(_files().ensure_companion_target(who))


def read_inputs() -> list[dict]:
    """The file's input rows; empty when the file is missing or damaged."""
    return json.loads(_files().read_inputs())


def read_server() -> dict:
    """The file's server settings, defaults filled in (all defaults when the
    file is missing or damaged)."""
    return json.loads(_files().read_server())


def read_targets() -> list[dict]:
    """The file's targets. A file without "targets" gives the one "Default"
    target (written on the next write)."""
    return json.loads(_files().read_targets())


def read_feedback() -> list[dict]:
    """The file's feedback rows; empty when there are none."""
    return json.loads(_files().read_feedback())


def write_targets(targets: list[dict], who: str = "") -> bool:
    """Writes the targets list, keeping the rest of the file. True when
    written; False when unchanged or a damaged file was refused. Raises
    OSError when the write failed. Says oscServerSettingsChanged."""
    return _files().write_targets(_dump(targets), who)


def write_feedback(rows: list[dict], who: str = "") -> bool:
    """Writes the feedback rows, keeping the rest of the file. True when
    written; False when unchanged or a damaged file was refused. Raises
    OSError when the write failed. Says oscFeedbackChanged."""
    return _files().write_feedback(_dump(rows), who)


def write_server(settings: dict, who: str = "") -> bool:
    """Writes the server settings (missing keys get defaults), keeping the
    rest of the file. True when written; False when unchanged or a damaged
    file was refused. Raises OSError when the write failed. Says
    oscServerSettingsChanged so the server applies them at once."""
    return _files().write_server(_dump(settings), who)


def load(rows: OscRows | None = None) -> dict:
    """Fills OSC's rows (or rows) from the file and gives the server
    settings. A missing file is an empty list; the file is made on the
    first save. An entry that can't be read is skipped (named in the rows'
    load_warnings, also logged) and kept for Save (AD1)."""
    file = path()
    doc = store.read_path(file)
    if not file.exists():
        _trace("OSC/module.json missing: defaults used (made on the first save)")
    target = _rows(rows)
    # Each unreadable row is said once, below; no error traceback per row.
    with quiet():
        target.load_dict({KEY: _raw(doc.get(KEY))})
    warnings = list(getattr(target, "load_warnings", []) or [])
    places = [i for i, _ in getattr(target, "unreadable", None) or []]
    for n, warning in enumerate(warnings):
        logging.getLogger("system").warning(warning)
        found = _WHY.search(warning)
        place = places[n] + 1 if n < len(places) else n + 1
        why = found.group(1) if found else warning
        _trace(f"row {place} unreadable: {why} (kept in the file)", warning=True)
    _files().trace_cleaned(_dump(doc.get(SERVER_KEY)))
    _files().trace_loaded(_dump(doc), len(places))
    target.layout = store.normalize_layout(doc.get(store.LAYOUT_KEY))
    target.names = json.loads(_rust().osc_file_read_names(_dump(doc)))
    # What the file held: a save writes only the names the page changed,
    # so names written another way (Module Setup, Device Pack) are kept.
    target.names_loaded = dict(target.names)
    target.mark_saved()
    return clean_server(doc.get(SERVER_KEY))


def save(rows: OscRows | None = None, who: str = "") -> bool:
    """Writes the input rows into the file, keeping its other keys (the
    server settings too) and the entries the last load couldn't read, in
    their places (AD1). False when a damaged file was refused (said in the
    error dialog); raises OSError when the write failed."""
    source = _rows(rows)
    given = {
        "to_dict": source.to_dict(),
        "unreadable": [[i, e] for i, e in getattr(source, "unreadable", None) or []],
    }
    layout = store.normalize_layout(source.layout)
    names = dict(source.names)
    loaded = dict(getattr(source, "names_loaded", {}) or {})
    given.update({"layout": layout, "names": names, "loaded": loaded})
    if not _files().save(_dump(given), who):
        return False
    source.names_loaded = names
    source.mark_saved()
    return True


def save_if_dirty(who: str = "") -> bool:
    """Saves OSC's rows when they changed; True when written."""
    rows = _rows(None)
    if not rows.dirty:
        return False
    return save(rows, who)


def reloaded(warnings: list[str]) -> None:
    """OSC's rows were read again after the file was replaced (store._reload_osc):
    the inputs that couldn't be read are said, screens redraw, the server applies
    the settings at once."""
    _files().reloaded([str(w) for w in warnings])
