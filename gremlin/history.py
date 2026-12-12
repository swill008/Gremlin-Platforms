# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-38): removed at J3 (the switch)

"""The program's history: every saved change, kept in its own files.

One file per area in the history folder (profile.jsonl, modules.jsonl,
device-mapping-editor.jsonl, settings.jsonl): one JSON line per entry, only ever
appended. Only one copy of the program runs at a time (its lock file), so
only this one writes them. A damaged line (a crash mid-write) is skipped.
Pictures an entry needs are kept once each in history/files, named by
their content. An entry holds what changed before and after, so it can be
looked at and put back (Restore).

record() only queues the entry. A writer thread appends what is queued and
ends by itself when nothing more comes. close() (at quit) writes what is
left and anything recorded after it at once. Entries older than the Options
limit, or past a file's size limit, go when the first entry of a session is
written.

J1-F2 (D-RUST-J-HANDOVER): the owner is core::history::History::shared, in
gremlin_ui. Its writer thread writes every entry and runs every queued job (a
module file's or a profile's save compared, pictures kept) without Python.
This module is its facade: it passes what only Python knows on each call
(the folder, clock.now(), made_by, the quit flag, the Options limits, whether
a profile runs) and keeps the names the program calls.
"""

from __future__ import annotations

import json
import logging
import shutil
import threading
import uuid
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any

from gremlin import clock

AREAS = {
    "profile": "Profile",
    "modules": "Module files",
    "device-mapping-editor": "Device Mapping Editor",
    "settings": "Settings",
    # Tools › History's own: the "History cleared" entries (08 S12b).
    "history": "History",
}
# A clearing of History (08 S12b): never removed by the clean-up.
CLEARED_KIND = "cleared"
GROUP_KIND = "group"
RESTORE_KIND = "restore"
# Options › History: how long entries are kept and how big a file may grow.
KEEP_DAYS = 90
MAX_MEGABYTES = 20
# Whole-profile copies kept per profile (the newest saves).
SNAPSHOTS = 20
REFUSED_RUNNING = "Stop the running profile before clearing History."

# The session's clean-up has been handed to the writer (it runs when the
# writer first starts); tests set it to leave their files as they are.
_pruned = False
# At quit (close()): entries are written at once, no writer is started.
_closing = False

syslog = logging.getLogger("system")

# Who made the changes recorded on this thread (made_by()): each entry gets
# {"by": who} and its title the mark, e.g. "(by API)" (13 decision 3a).
BY_MARKS = {"api": "(by API)"}
_by = threading.local()

# Told after a clearing (the Device Library's Undo steps empty).
_cleared_listeners: list[Callable[[], None]] = []


@contextmanager
def made_by(who: str) -> Iterator[None]:
    """Entries recorded on this thread inside it, and work queued from it,
    are marked as made by who (one of BY_MARKS)."""
    previous = getattr(_by, "who", None)
    _by.who = who
    try:
        yield
    finally:
        _by.who = previous


def _made_by() -> str | None:
    return getattr(_by, "who", None)


def folder() -> Path:
    from gremlin import util

    return util.history_dir()


def files_folder() -> Path:
    path = folder() / "files"
    path.mkdir(parents=True, exist_ok=True)
    return path


def _file(area: str) -> Path:
    return folder() / f"{area}.jsonl"


def _limits() -> tuple[int, int]:
    """(days, megabytes) from Options, or the defaults."""
    try:
        from gremlin.config import Configuration

        cfg = Configuration()
        days = int(cfg.value("global", "history", "keep-days"))
        megabytes = int(cfg.value("global", "history", "max-megabytes"))
        return max(1, days), max(1, megabytes)
    except Exception:
        return KEEP_DAYS, MAX_MEGABYTES


# --- the owner ------------------------------------------------------------------


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui): History's owner lives in it."""
    from gremlin import rust_ui

    return rust_ui.load()


_internal_given = False


def _owner(writing: bool = False) -> Any:  # noqa: ANN401
    """The owner, pointed at history.folder() (read on every call). A folder
    that can't be made raises, except when writing: then the write fails
    with that error when it is written (a warning, as before)."""
    global _internal_given
    rust = _rust()
    try:
        rust.history_use_folder(str(folder()))
    except OSError as exc:
        if not writing:
            raise
        rust.history_folder_failed(str(exc))
    if not _internal_given:
        rust.history_set_internal_inputs(_internal_inputs())
        _internal_given = True
    return rust


def _internal_inputs() -> dict[str, str]:
    """device_class.INTERNAL_INPUTS by lower-case id, for the profile
    comparison's device names."""
    try:
        from gremlin.modules.device_class import INTERNAL_INPUTS

        return {
            str(guid).lower(): name for guid, (name, _slug) in INTERNAL_INPUTS.items()
        }
    except Exception:
        return {}


def _session() -> Any:  # noqa: ANN401
    """The owner, told the quit flag and (once) the session's clean-up."""
    global _pruned
    rust = _owner(writing=True)
    cleanup = None
    if not _pruned:
        days, megabytes = _limits()
        cleanup = (clock.now() - days * 86400, megabytes * 1024 * 1024)
        _pruned = True
    rust.history_session(_closing, cleanup)
    return rust


def _logged(rust: Any) -> None:  # noqa: ANN401
    """The activity lines this thread's writes added wait for the log's write,
    as gremlin.activity_log.trace() asks for it on the same thread."""
    if rust.history_traced_here():
        from gremlin import activity_log, deferred_write

        deferred_write.schedule("activity-log", activity_log._write_buffer, hold=True)


def _queued() -> None:
    """After a request is queued: the writer's activity lines (added on its
    thread) wait for the log's next write, a flush or quitting, as trace()
    off the main thread did."""
    from gremlin import activity_log, deferred_write

    deferred_write.hold("activity-log", activity_log._write_buffer)


def _dumps(value: Any) -> str:  # noqa: ANN401
    return json.dumps(value, ensure_ascii=False)


def _unwritable_record(area: str, exc: Exception) -> str:
    """An entry that can't be written (json can't write it, or the folder
    can't be made): told as the writer told it."""
    from gremlin.activity_log import trace

    name = f"{area if area in AREAS else 'settings'}.jsonl"
    try:
        path: Path | str = folder() / name
    except OSError:
        path = name
    syslog.warning(f"History: could not write {path}: {exc}")
    trace("SAVE", "History", "record", path, "error")
    return uuid.uuid4().hex


# --- recording ------------------------------------------------------------------


def record(
    area: str,
    title: str,
    subject: dict,
    before: Any,  # noqa: ANN401
    after: Any,  # noqa: ANN401
    kind: str = "save",
) -> str:
    """Queues one entry; returns its id. area: one of AREAS. title: what
    happened, as the History window shows it. subject: what it was about
    (profile, device, input, mode, file...). before/after: the content."""
    try:
        texts = (_dumps(subject), _dumps(before), _dumps(after))
    except (TypeError, ValueError) as exc:
        return _unwritable_record(area, exc)
    rust = _session()
    entry_id = rust.history_record(area, title, *texts, kind, clock.now(), _made_by())
    _queued()
    _logged(rust)
    return str(entry_id)


def _make(
    area: str,
    title: str,
    subject: dict,
    before: Any,  # noqa: ANN401
    after: Any,  # noqa: ANN401
    kind: str,
) -> dict:
    rust = _rust()
    return json.loads(
        rust.history_make(
            area,
            title,
            _dumps(subject),
            _dumps(before),
            _dumps(after),
            kind,
            clock.now(),
            _made_by(),
        )
    )


def write_now(
    area: str,
    title: str,
    subject: dict,
    before: Any,  # noqa: ANN401
    after: Any,  # noqa: ANN401
    kind: str = "save",
) -> str:
    """Writes an entry at once (inside a group being written: held by it)."""
    try:
        texts = (_dumps(subject), _dumps(before), _dumps(after))
    except (TypeError, ValueError) as exc:
        return _unwritable_record(area, exc)
    rust = _owner(writing=True)
    entry_id = rust.history_write_now(
        area, title, *texts, kind, clock.now(), _made_by()
    )
    _logged(rust)
    return str(entry_id)


def _append(entry: dict) -> None:
    """Writes one whole entry now."""
    try:
        text = _dumps(entry)
    except (TypeError, ValueError) as exc:
        _unwritable_record(str(entry.get("area")), exc)
        return
    rust = _owner(writing=True)
    rust.history_append(text)
    _logged(rust)


# --- one action, one entry (10 S51, 08 S12a) -----------------------------------
#
# An action made of several steps that each record (Remove from Library:
# Delete Device's autosave, its module file, the Library's list) opens a
# group: what the opening thread records until the group ends is held, then
# written as one entry (kind "group") holding each part, so Restore puts
# them all back. Other threads record as usual.


def begin_group(title: str, area: str = "modules", extra: dict | None = None) -> str:
    """Opens a group named title; returns its token ("" when one is open
    already: what this records joins that one, and extra is added to it).
    extra: fields put on the written entry, e.g. a restore's link
    {"of", "restore", "ofAll"} (restore_title())."""
    text = _dumps(extra) if extra else None
    return str(_owner().history_begin_group(title, area, text))


def drop_link(token: str) -> None:
    """The open group (token) is no longer a restore's: a Restore that
    failed part way shows what it did change as a change of its own."""
    _owner().history_drop_link(token)


def end_group(token: str) -> None:
    """Ends the group begin_group() opened (a token "" or not the open
    one: nothing). What it held is written as one entry."""
    rust = _session()
    if rust.history_group_mine(token):
        _save_settings_now()
    rust.history_end_group(token, clock.now(), _made_by())
    _queued()


def _save_settings_now() -> None:
    """Settings changed in the group are saved (and so recorded) now, not
    a second later, so they join it."""
    try:
        from gremlin import deferred_write

        if deferred_write.pending("configuration"):
            deferred_write.flush("configuration")
    except Exception:  # noqa: BLE001 - the group ends either way
        syslog.exception("History: settings not saved with the change")


def group_entry(area: str, title: str, parts: list[dict]) -> dict:
    """One entry for several: before/after list each part's side."""
    return json.loads(
        _rust().history_group_entry(area, title, _dumps(parts), clock.now(), _made_by())
    )


# --- restores (08 History, D-TESTLIST-1 13/15) ---------------------------------
#
# A Restore from History is one entry linked to the entry it restored
# ("of"; "ofAll" when several were restored together) with "restore":
# "before" | "after". The window doesn't list it: it tags the original
# ("Restored · 19:47" / "Reapplied · 19:48").


def is_restore(entry: dict) -> bool:
    """An entry that records a Restore (hidden in the window)."""
    return bool(entry.get("of"))


def restore_word(which: str) -> str:
    """ "Restored" for a restore to before, "Reapplied" for one to after."""
    return str(_rust().history_restore_word(str(which)))


def original_title(entry: dict) -> str:
    """The entry's title without a restore's "Restored: " / "Reapplied: "
    nor its made_by() mark (a Restore is the user's own)."""
    fields = {"title": _plain(entry.get("title")), "by": _plain(entry.get("by"))}
    return str(_rust().history_original_title(json.dumps(fields)))


def _plain(value: Any) -> Any:  # noqa: ANN401
    """value as JSON carries it for str(value or ""): a falsy value is "", a
    str stays, anything else crosses as its str()."""
    if not value:
        return ""
    return value if isinstance(value, str) else str(value)


def restore_title(entry: dict, which: str) -> str:
    """A restore's title: "Restored: <original title>" or "Reapplied:
    <original title>", never stacked."""
    return f"{restore_word(which)}: {original_title(entry)}"


# --- the writer -------------------------------------------------------------------


def writer_running() -> bool:
    """True while the writer thread runs (it ends by itself when idle)."""
    return bool(_rust().history_writer_running())


def stop_writer(timeout: float = 2.0) -> bool:
    """Ends the writer now (what is queued is written first); the next
    entry starts a new one. False when it did not end in time."""
    return bool(_rust().history_stop_writer(timeout))


def flush() -> None:
    """Writes every queued entry now, on this thread (at quit, in tests).
    Bounded: a writer stuck on one item never holds up quit (S24)."""
    rust = _rust()
    rust.history_flush()
    _logged(rust)


def _settle() -> None:
    """Before reading: what is queued gets written (the writer is waited
    for, bounded; with no writer it is written here)."""
    rust = _rust()
    rust.history_settle()
    _logged(rust)


def close() -> None:
    """At quit: writes what is queued, and anything recorded from now on at
    once; waits (bounded) for a writer still writing. Never raises: quit goes
    on (an update to install, a restart) whatever History couldn't write."""
    global _closing
    _closing = True
    try:
        rust = _rust()
        rust.history_close()
        _logged(rust)
    except Exception:
        syslog.exception("History: could not write the last changes")


# --- reading ----------------------------------------------------------------------


def _parse(text: str) -> list[dict]:
    """The entries in a file's text, in order (the Rust owner's rules). A
    damaged line is skipped, the rest still read; lines are split at line
    ends only; an entry whose fields don't have the types the window reads,
    or that nests too deep, is damaged too (08 S21, SHAKE-DAMAGE-02)."""
    return json.loads(_rust().history_parse(text))


def _lines(area: str) -> list[dict]:
    """The file's entries, oldest first (the owner's read cache: only what
    was appended since is read, GL-041)."""
    return json.loads(_owner().history_lines(area))


def entries(area: str | None = None) -> list[dict]:
    """Every entry (of one area, or all), newest first."""
    rust = _owner()
    found = json.loads(rust.history_entries(area))
    _logged(rust)
    return found


def entry(entry_id: str) -> dict | None:
    for item in entries():
        if item.get("id") == entry_id:
            return item
    return None


# --- pictures ---------------------------------------------------------------


def keep_file(path: Path) -> str:
    """Keeps a copy of a file (once per content); returns its name in the
    history's files folder, "" when it can't be read."""
    try:
        data = Path(path).read_bytes()
    except OSError:
        return ""
    return str(_owner().history_keep_file(data, Path(path).name))


def _whole(path: Path) -> bool:
    """The kept copy is there and is the content its name (the SHA-1 of it)
    says: a short or changed one is not."""
    if not path.is_file():
        return False
    rust = _rust()
    if not rust.history_named_by_content(path.name):
        return True  # not named by its content: nothing to check
    try:
        data = path.read_bytes()
    except OSError:
        return False
    return bool(rust.history_whole(path.name, data))


def kept_file(name: str) -> Path | None:
    """The kept copy; None when it is gone or not whole (a short copy is
    never put back)."""
    path = files_folder() / Path(str(name)).name
    return path if _whole(path) else None


def restore_file(name: str, dest: Path) -> bool:
    src = kept_file(name)
    if src is None:
        return False
    Path(dest).parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dest)
    return True


# --- limits -----------------------------------------------------------------


def prune() -> None:
    """Drops entries older than the day limit, then the oldest until each
    file is under its size limit; then the kept files no entry needs (nor
    one waiting to be written: those kept this session)."""
    days, megabytes = _limits()
    failed = _owner().history_prune(clock.now() - days * 86400, megabytes * 1024 * 1024)
    if failed is not None:
        raise _unwritable(failed)


def _unwritable(failed: tuple[str, int, int, list[int]]) -> UnicodeEncodeError:
    """What encoding a line with a lone surrogate raised: Python made the
    line, then could not encode it as UTF-8."""
    _line, start, end, units = failed
    shown = " " * start + "".join(chr(unit) for unit in units)
    return UnicodeEncodeError("utf-8", shown, start, end, "surrogates not allowed")


# --- Clear History (08 S12b, D-08-CLEAR-HISTORY) -------------------------------


def add_cleared_listener(listener: Callable[[], None]) -> None:
    """listener() runs after every clearing of History."""
    if listener not in _cleared_listeners:
        _cleared_listeners.append(listener)


def summary() -> dict:
    """What Clear History would delete: {"entries", "bytes"} (every entry
    but the "History cleared" ones, and the kept copies)."""
    rust = _owner()
    count, size = rust.history_summary()
    _logged(rust)
    return {"entries": count, "bytes": size}


def _profile_running() -> bool:
    try:
        from gremlin import run_scope, shared_state

        return bool(run_scope.running() or shared_state.runtime_active())
    except Exception:  # noqa: BLE001 - not known: not running
        return False


def clear_all() -> dict:
    """Deletes every History entry and kept copy (only History's own files:
    the area files and the kept copies), refused while a profile runs. Then
    records one "History cleared" entry. {"ok", "error", "entries", "bytes"}:
    what was deleted."""
    if _profile_running():
        return {"ok": False, "error": REFUSED_RUNNING, "entries": 0, "bytes": 0}
    rust = _owner()
    ok, error, count, size, failed = rust.history_clear_all(False, clock.now())
    _logged(rust)
    if failed is not None:
        raise _unwritable(failed)
    for listener in list(_cleared_listeners):
        try:
            listener()
        except Exception:  # noqa: BLE001 - one listener never stops the rest
            syslog.exception("History: a clear listener failed")
    return {"ok": ok, "error": error, "entries": count, "bytes": size}


# --- queued jobs: module files and profiles ---------------------------------------
#
# A save's comparison runs on the writer (the save stays quick); what it needs
# is handed over as data: the texts, the device's id, the pictures each side
# names (the module store's rules), when and by whom.


def _enqueue(job: Callable[[Any], None]) -> None:
    rust = _session()
    job(rust)
    _queued()
    _logged(rust)


def module_pictures_known(path: Path) -> bool:
    """The pictures of the module file's last save are known."""
    return bool(_owner().history_module_knows(str(path)))


def module_before_change(path: Path, refs: list[str]) -> None:
    """The pictures the module file names now (refs) are kept as its next
    save's "before" (once per file)."""
    _owner().history_module_before_change(str(path), _dumps(refs))


def module_keep_pictures(path: Path, refs: list[str]) -> list[dict]:
    """Every picture refs names, kept: [{"ref", "keptFile"}] ("" when it
    could not be kept)."""
    return json.loads(_owner().history_module_keep(str(path), _dumps(refs)))


def module_saved(
    path: Path,
    text: str,
    old: str | None,
    device_id: str,
    old_refs: list[str],
    new_refs: list[str],
) -> None:
    """A module file was written: its comparison is queued."""
    _enqueue(
        lambda rust: rust.history_module_note_write(
            str(path),
            text,
            old,
            device_id,
            _dumps(old_refs),
            _dumps(new_refs),
            clock.now(),
            _made_by(),
        )
    )


def module_deleted(
    path: Path,
    old: str | None,
    pictures: list[dict],
    device_id: str,
    old_refs: list[str],
    moved_to: Path | None,
) -> None:
    """A module file was deleted (or moved aside, moved_to): its entry is
    queued."""
    _enqueue(
        lambda rust: rust.history_module_note_delete(
            str(path),
            old,
            _dumps(pictures),
            device_id,
            _dumps(old_refs),
            None if moved_to is None else str(moved_to),
            clock.now(),
            _made_by(),
        )
    )


def profile_saved(path: Path, before: str | None, after: str) -> None:
    """A profile was saved: its comparison is queued."""
    _enqueue(
        lambda rust: rust.history_profile_record_save(
            str(path), path.name, before, after, clock.now(), _made_by()
        )
    )
