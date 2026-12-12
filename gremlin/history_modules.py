# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-38): removed at J3 (the switch)

"""History of module files: each save or delete of a device's module file.

Only the module file store (gremlin.modules.store) calls these: its writes
call before_change() first (the pictures the file names are kept before
anything replaces them) and note_write() after; its deletes and Start Fresh
go through deleting() (delete_before() before, note_delete() after). An
entry keeps
the file as it was and as it became, and the pictures it uses (kept once
each by content), so it can be put back. A change to the Device Mapping
Editor's view only (zoom, pan, grid, guides, print area) isn't kept: it
changes all the time. A save that changes only the device map is filed
under Device Mapping Editor, others under Module files.

J1-F2: the comparison runs on History's writer in Rust
(core::history_modules::ModuleHistory), which keeps the pictures of each
file's last save. This module does the checks and names the pictures each
side uses (the store's rules) on the caller's thread.
"""

from __future__ import annotations

import json
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from gremlin import history


def _modules() -> Path:
    from gremlin.modules import store

    return store.folder().resolve()


def is_module_file(path: Path) -> bool:
    """True for <modules>/<Device Folder>/module.json (not a reserved folder)."""
    from gremlin.modules import store

    path = Path(path)
    try:
        return (
            path.name == store.MODULE_FILE
            and path.parent.parent.resolve() == _modules()
            and path.parent.name.lower() not in store.RESERVED
        )
    except OSError:
        return False


def _doc(text: str | None) -> dict | None:
    if text is None:
        return None
    try:
        doc = json.loads(text)
    except (ValueError, RecursionError):
        return None
    return doc if isinstance(doc, dict) else None


def _read(path: Path) -> str | None:
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None


def text_before(path: Path) -> str | None:
    """A module file's text before it is written (None: no file yet)."""
    path = Path(path)
    if not is_module_file(path) or not path.is_file():
        return None
    return _read(path)


def before_change(path: Path) -> None:
    """Called before a module file or one of its pictures changes: the
    pictures the file names now are kept as the next save's "before" (once
    per file; later saves know them from the save before). The first save
    of a session read them after the write, so a picture replaced under the
    same name was kept as its own "before" (08 S8, GL-082)."""
    path = Path(path)
    if history.module_pictures_known(path):
        return
    if not is_module_file(path) or not path.is_file():
        return
    history.module_before_change(path, _picture_refs(_doc(_read(path))))


def note_write(path: Path, text: str, old: str | None) -> None:
    """A module file was written with text (old: text_before() it). Called
    after the write: a write that failed is no History entry."""
    path = Path(path)
    if not is_module_file(path):
        return
    if old == text:
        return
    history.module_saved(
        path,
        text,
        old,
        _device_id(path),
        _picture_refs(_doc(old)),
        _picture_refs(_doc(text)),
    )


def delete_before(path: Path) -> dict | None:
    """A module file about to be deleted, as it is (None: not a module file,
    or no file). Its pictures are kept now: they go with it."""
    path = Path(path)
    if not is_module_file(path) or not path.is_file():
        return None
    old = _read(path)
    return {
        "text": old,
        "pictures": history.module_keep_pictures(path, _picture_refs(_doc(old))),
        # Read now: a delete of the whole folder takes device.json with it.
        "deviceId": _device_id(path),
    }


# note_delete(path) without before: the old way, called before the delete
# (an entry even when the delete then fails). Use deleting().
_NOW = object()


def note_delete(
    path: Path, before: dict | None | object = _NOW, moved_to: Path | None = None
) -> None:
    """A module file was deleted (before: delete_before() it), or moved
    aside by Start Fresh (moved_to: where it went). Called after the
    delete: a delete that failed is no History entry."""
    path = Path(path)
    if before is _NOW:
        before = delete_before(path)
    if not isinstance(before, dict):
        return
    old = before.get("text")
    history.module_deleted(
        path,
        old,
        list(before.get("pictures") or []),
        str(before.get("deviceId") or ""),
        _picture_refs(_doc(old)),
        moved_to,
    )


@contextmanager
def deleting(path: Path, moved_to: Path | None = None) -> Iterator[None]:
    """Around a module file's delete: History records it once the delete
    went through (a locked file that stays is no "Deleted" entry)::

        with history_modules.deleting(path):
            path.unlink()

    moved_to: Start Fresh moves the file there instead (kept, not deleted).
    """
    before = delete_before(path)
    yield
    if Path(path).exists():
        return  # the delete or move did not go through
    note_delete(path, before, moved_to)


def _device_id(path: Path) -> str:
    """The id key in the device folder's device.json ("" when none)."""
    from gremlin.modules import store

    doc = _doc(_read(Path(path).parent / store.ID_FILE))
    return str((doc or {}).get("id") or "").strip()


def _picture_refs(doc: dict | None) -> list[str]:
    from gremlin.modules import store

    if not doc:
        return []
    return sorted(
        ref for ref in store.named_refs(doc) if ref and not ref.startswith("file:")
    )
