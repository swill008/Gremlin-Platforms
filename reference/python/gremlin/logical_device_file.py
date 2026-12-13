# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-36): removed at J3 (the switch)

"""The Logical Device's own module file (decision D-04-LD-FILE).

Every profile uses one Logical Device layout, kept under "logical-device"
in its module file, <modules>/Logical Device/module.json (its own folder,
03 S128; found by its id); the file's other keys are left as they
are. Writes go through gremlin.modules.store, so module-file History
records them (08 S4, S46).

A version 14 profile's own rows are not read (D-04-LD-NOLEGACY): its
references find their control by uid, else by type and number.

Main thread only.

The file's owner is Rust (core::logical_store::LogicalFile, through
gremlin_ui.RustLogicalFile; stage J1-E): the cleaning rules, the file edit, the
controls put back and the reload notices. This module keeps the public names,
the rows (LogicalRows is Python's: live inputs the Run reads) and the seams the
program and the tests replace (path, _rows, store).
"""

from __future__ import annotations

import json
import logging
from pathlib import Path
from typing import TYPE_CHECKING, Any

from gremlin.modules import store
from gremlin.modules.store_bridge import StoreBridge

if TYPE_CHECKING:
    from gremlin.logical_device import LogicalRows

KEY = "logical-device"
WHO = "Logical Device"

syslog = logging.getLogger("system")


def _guid() -> str:
    from gremlin.modules import ids

    return str(ids.LOGICAL_DEVICE)


def path() -> Path:
    """The module file in the Logical Device's folder (may not exist yet)."""
    return store.module_file(WHO, _guid())


def _write_path() -> Path:
    """path(), its folder made first (with its device.json) for a write."""
    store.ensure_device_dir(WHO, _guid())
    return path()


def _rows(rows: LogicalRows | None) -> LogicalRows:
    if rows is not None:
        return rows
    from gremlin.logical_device import LogicalDevice

    return LogicalDevice()


_owner: Any = None


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui), loaded once: it holds the file's owner."""
    from gremlin import rust_ui

    return rust_ui.load()


class _Hooks(StoreBridge):
    """What the owner calls back. Each looks this module's current function up
    on every call, so a test's replacement of path or store takes effect at
    once."""

    def path(self) -> Path:
        return path()

    def write_path(self) -> Path:
        return _write_path()


def _files() -> Any:  # noqa: ANN401
    """The Rust owner of the Logical Device's file, made once."""
    global _owner
    if _owner is None:
        _owner = _rust().RustLogicalFile(_Hooks())
    return _owner


def _dump(value: object) -> str:
    return json.dumps(value, default=str)


def _clean(layout: object, *, every_control: bool = False) -> dict:
    """A layout with a controls list and a groups list, whatever was read.
    every_control keeps controls that aren't objects too (for loading: the
    rows skip and keep them, AD1)."""
    return json.loads(_rust().logical_file_clean(_dump(layout), every_control))


class _TooDeep(Exception):
    """The file exists but can't be read (bad text, not UTF-8 or nested too
    deeply); the reason is the exception's text."""


def _read_raw() -> dict:
    """The file's layout as it is; raises _TooDeep when it can't be read
    for its nesting."""
    reason = store.damage_of(path())
    if reason:
        raise _TooDeep(reason)
    try:
        return _clean(store.read_path(path()).get(KEY), every_control=True)
    except RecursionError:
        raise _TooDeep("it is nested too deeply") from None


def read_layout() -> dict:
    """The file's layout; empty when the file is missing or damaged."""
    try:
        return _clean(_read_raw())
    except _TooDeep:
        return _clean({})


def load(rows: LogicalRows | None = None) -> list[str]:
    """Fills the Logical Device (or rows) from the file. A missing file is an
    empty layout; the file is made on the first save. A control that can't
    be read is skipped and kept for Save (AD1). Returns a warning for the
    user per skipped control (also in the log); [] when all were read."""
    target = _rows(rows)
    try:
        layout = _read_raw()
    except _TooDeep as damaged:
        target.load_dict(_clean({}))
        target.mark_saved()
        warning = (
            f"The Logical Device file can't be read ({damaged}): "
            f"{path()}. It was left as it is and won't be saved over."
        )
        syslog.warning(warning)
        return [warning]
    target.load_dict(layout)
    target.mark_saved()
    warnings = list(getattr(target, "load_warnings", []) or [])
    for warning in warnings:
        syslog.warning(warning)
    return warnings


def save(rows: LogicalRows | None = None, who: str = "") -> bool:
    """Writes the layout into the file, keeping its other keys and the
    controls the last load couldn't read (AD1). False when a damaged file
    was refused (said in the error dialog) or can't be read for its nesting
    (logged; nothing written); raises OSError when the write failed."""
    source = _rows(rows)
    to_dict = _dump(source.to_dict())
    unreadable = _dump(
        [[index, entry] for index, entry in getattr(source, "unreadable", None) or []]
    )
    try:
        written = _files().save(to_dict, unreadable, who)
    except RecursionError:
        syslog.warning(
            "Nothing was saved: the Logical Device file is nested too deeply "
            "to read: %s",
            path(),
        )
        return False
    if not written:
        return False
    source.mark_saved()
    return True


def save_if_dirty(who: str = "") -> bool:
    """Saves the Logical Device when it changed; True when written."""
    rows = _rows(None)
    if not rows.dirty:
        return False
    return save(rows, who)


def reloaded(warnings: list[str]) -> None:
    """The Logical Device was read again after the file was replaced
    (store._reload_logical_device): the controls that couldn't be read are
    said, then the Logical page drops its Undo steps and redraws."""
    _files().reloaded([str(w) for w in warnings])
