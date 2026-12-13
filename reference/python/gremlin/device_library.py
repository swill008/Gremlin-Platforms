# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Device Library store (10 Device Library): the one writer of the
library list (library.json) and of the saved setups' packs.

- where:     folder (setting device-library-folder, default
             <data folder>\\device library), pack_path
- devices:   devices, device, find_device (S6-S9)
- keeping:   save_setup (S12), autosave (S16-S21, always on)
- editing:   rename, describe (S7, S13), delete (S15), add_history (S11)
- sharing:   import_pack (S35, S39), export_setup (S14)
- tidying:   tidy_preview, tidy (S38), size_bytes (S4), search (S5)
- settings:  settings, set_settings (S36-S37)
- undo:      set_last_change, last_change (S41)
- now:       inputs, note_seen (S8), photo (S11), current_pack (S22)

Every saved setup is the device folder zip Export makes (".gmap", S60,
08 S111), built with gremlin.modules.device_zip: a stick with no module
file here holds only its bindings, and a damaged module file is kept as it
is (S20a). An autosave adds the whole folder exactly under exact/ (S18), so
Undo puts it back as it was. Only .gmap files are written or read
(D-FIXLIST-B2: no .zip Device Pack). Bindings of a profile that isn't open
come from gremlin.library_profiles.read_profile. Device folders are only
read here (through gremlin.modules.store and registry);
Remove from Library removes the device's folder through store.delete
(S52). Nothing is read from the old deleted devices folder (S9, S37,
D-10-NO-DELETED-FOLDER).

Writes are atomic (module_file.write_bytes) and every read-modify-write of
library.json holds one lock. Building a pack reads the profile, so the
functions that build one (save_setup, autosave) run on the main thread;
size_bytes reads only files and is safe anywhere.
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import logging
import shutil
import threading
import uuid
import zipfile
import zlib
from collections.abc import Callable, Iterator
from datetime import datetime, timedelta
from pathlib import Path
from typing import TYPE_CHECKING, TypeVar

from gremlin import clock, util
from gremlin.modules import module_file
from gremlin.modules.ids import stored_guid_key

if TYPE_CHECKING:
    from gremlin.profile import Profile

syslog = logging.getLogger("system")

PARTS = ["setup", "device_map", "appearance", "calibration", "bindings"]
# A damaged module file kept exactly as it was (S20a): never copied or
# swapped onto another stick; only the setup's bindings can be. A .gmap
# keeps its bytes as its module.json.
DAMAGED_PART = "setup_damaged"
# An autosave also keeps the module file's bytes exactly, so Undo puts it
# back as it was, parts it lacked included (S25, S41); a .gmap autosave keeps
# every file of the device's folder there, by its path in the folder (S18).
EXACT_ENTRY = "exact/"
# Every saved setup is a device folder zip (S60) and holds this.
GMAP_JSON = "gmap.json"
GMAP_EXT = ".gmap"
GMAP_MODULE = "module.json"
GMAP_WIRES = "bindings/wires.json"
GMAP_OUTPUTS = "bindings/outputs/"
# The order holds are listed in.
HOLDS = ["setup", DAMAGED_PART, "device_map", "appearance", "calibration", "bindings"]
PART_LABELS = {
    DAMAGED_PART: "Setup (damaged file, kept as is)",
    "setup": "Setup",
    "device_map": "Device Map",
    "appearance": "Appearance",
    "calibration": "Calibration",
    "bindings": "Bindings",
}
# What Copy and Swap tick to start (S23, S36): Calibration off.
DEFAULT_PARTS = ["setup", "device_map", "appearance", "bindings"]
TRIGGERS = ("deleted", "module_file", "copy", "swap", "output", "pack")
DEFAULT_KEEP = 10
SETTING = "device-library-folder"
LIST_NAME = "library.json"
_FORMAT = 1

_LOCK = threading.RLock()


class LibraryDamaged(Exception):
    """library.json exists but can't be read: it is never written over."""


# --- small helpers ---------------------------------------------------------------


def _result(ok: bool = True, error: str = "", **extra: object) -> dict:
    out = {"ok": ok, "error": error, "warnings": [], "notes": []}
    out.update(extra)
    return out


def _now() -> datetime:
    return datetime.fromtimestamp(clock.now())


def _iso(moment: datetime | None = None) -> str:
    return (moment or _now()).isoformat(timespec="seconds")


def _parse_iso(text: str) -> datetime | None:
    try:
        return datetime.fromisoformat(str(text))
    except ValueError:
        return None


def _new_key(prefix: str) -> str:
    return f"{prefix}-{uuid.uuid4().hex[:8]}"


def _derived_key(name: str, guid: str) -> str:
    """A stable key for a device the list doesn't hold yet."""
    basis = stored_guid_key(guid) or "name:" + _collapsed(name)
    return "dev-" + hashlib.sha1(basis.encode("utf-8")).hexdigest()[:8]


def _collapsed(value: str) -> str:
    return " ".join(str(value or "").split()).lower()


def _clean(value: str) -> str:
    return " ".join(str(value or "").split())


# The longest folder or file name the Library makes from a name (a pack's
# exported name can be any length; Windows paths can't).
_NAME_MAX = 80


def _file_name(text: str) -> str:
    from gremlin.modules import store

    name = store.pack_file_name(text)
    return name[:_NAME_MAX].rstrip(" .") or "device"


# --- where -------------------------------------------------------------------------


def _register_setting() -> None:
    """Registers device-library-folder (01 Folders style) when nothing has."""
    from gremlin.config import Configuration
    from gremlin.types import PropertyType

    cfg = Configuration()
    if cfg.exists("global", "files", SETTING):
        return
    default = str(Path(util.data_folder()) / "device library")
    cfg.register(
        "global",
        "files",
        SETTING,
        PropertyType.Path,
        default,
        "The Device Library: saved setups and autosaves.",
        {"is_folder": True, "allow_reset": True, "default_path": default},
        True,
    )


def folder() -> Path:
    """The library folder: its own setting, default <data folder>\\device
    library (S37). Tests point it elsewhere by patching this function."""
    try:
        _register_setting()
    except Exception:  # noqa: BLE001 - no configuration yet: the default
        pass
    return Path(util._configured_child(SETTING, "device library"))


def _list_path() -> Path:
    return folder() / LIST_NAME


def _empty() -> dict:
    return {
        "format": _FORMAT,
        "settings": {"keep": DEFAULT_KEEP, "default_parts": list(DEFAULT_PARTS)},
        "devices": [],
        "lastChange": None,
    }


def _load() -> dict:
    """library.json, or an empty list when there is none. Raises
    LibraryDamaged when it can't be read."""
    path = _list_path()
    if not path.is_file():
        return _empty()
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError, RecursionError) as exc:
        raise LibraryDamaged(f"{path.name} could not be read: {exc}") from exc
    if not isinstance(doc, dict) or not isinstance(doc.get("devices", []), list):
        raise LibraryDamaged(f"{path.name} is not a library list.")
    base = _empty()
    base.update(doc)
    if not isinstance(base.get("settings"), dict):
        base["settings"] = _empty()["settings"]
    return base


def _save(doc: dict) -> None:
    data = (json.dumps(doc, indent=2) + "\n").encode("utf-8")
    with _action():
        _note_list()
        module_file.write_bytes(_list_path(), data)


@contextlib.contextmanager
def _editing(title: str = "", quiet: bool = False) -> Iterator[dict]:
    """The list to change, under the lock; written when the block ends
    without an error. title/quiet: its History entry (_action)."""
    with _LOCK, _action(title, quiet):
        doc = _load()
        yield doc
        _save(doc)


# --- History (S51, 08 S12a) --------------------------------------------------------
#
# Every write of the list and every pack written or removed is noted
# (_note_list, _note_file) inside an _action: one user action is one History
# entry (area "modules", kind "library") holding the list and each pack it
# touched as they were before and after, so Restore puts them back.

HISTORY_KIND = "library"
# The action being recorded; set only while _LOCK is held (a pack written by
# _bg on a program thread notes into it while the caller waits).
_current: dict | None = None


@contextlib.contextmanager
def _action(title: str = "", quiet: bool = False) -> Iterator[dict]:
    """One History entry for what the block changes. Nested: part of the
    outer one (its title offered to it). quiet: bookkeeping (when sticks
    were seen, Undo's last change, a saved setup's own log), no entry."""
    global _current
    with _LOCK:
        if _current is not None:
            _name_action(title)
            yield _current
            return
        act: dict = {"title": title, "titles": [], "files": {}, "quiet": quiet}
        _current = act
        try:
            yield act
        finally:
            _current = None
            if not quiet:
                try:
                    _finish(act)
                except Exception:  # noqa: BLE001 - History never stops a change
                    syslog.exception("Device Library: the change was not recorded")


def _name_action(title: str) -> None:
    """What the action open now did (its title when it was given none)."""
    if _current is not None and title:
        _current["titles"].append(title)


def _list_text() -> str | None:
    try:
        return _list_path().read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return None


def _note_list() -> None:
    if _current is not None and "list" not in _current:
        _current["list"] = _list_text()


def _rel(path: Path) -> str | None:
    try:
        return Path(path).resolve().relative_to(folder().resolve()).as_posix()
    except (OSError, ValueError):
        return None


def _kept(path: Path) -> dict:
    from gremlin import history

    if not Path(path).is_file():
        return {"exists": False, "keptFile": ""}
    return {"exists": True, "keptFile": history.keep_file(Path(path))}


def _note_file(path: Path) -> None:
    """A pack about to be written or removed: kept as it is now."""
    if _current is None:
        return
    rel = _rel(path)
    if rel and rel != LIST_NAME and rel not in _current["files"]:
        _current["files"][rel] = _kept(folder() / rel)


def _finish(act: dict) -> None:
    from gremlin import history

    before: dict = {"files": []}
    after: dict = {"files": []}
    changed = False
    if "list" in act:
        now = _list_text()
        before["text"], after["text"] = act["list"], now
        changed = act["list"] != now
    for rel, was in sorted(act["files"].items()):
        now = _kept(folder() / rel)
        before["files"].append({"file": rel, **was})
        after["files"].append({"file": rel, **now})
        changed = changed or now != was
    if not changed:
        return
    titles = list(dict.fromkeys(act["titles"]))
    if act["title"]:
        title = act["title"]
    elif len(titles) == 1:
        title = titles[0]
    elif titles:
        title = f"Changed {len(titles)} things in the Device Library"
    else:
        title = "Changed the Device Library"
    subject = {
        "library": str(folder()),
        "files": [f["file"] for f in after["files"]],
        "devices": _devices_changed(
            before.get("text"), after.get("text"), [f["file"] for f in after["files"]]
        ),
    }
    history.record("modules", title, subject, before, after, kind=HISTORY_KIND)


def _records(text: str | None) -> list[dict]:
    try:
        doc = json.loads(text) if text else None
    except (ValueError, RecursionError):
        return []
    found = doc.get("devices") if isinstance(doc, dict) else None
    return [r for r in found or [] if isinstance(r, dict)]


def _devices_changed(
    before: str | None, after: str | None, files: list[str]
) -> list[dict]:
    """The devices an entry is about (S56: Show in History): each record
    the list changed, and each whose saved setups are the packs touched,
    as {"guid", "name"} (its own name)."""
    was = {str(r.get("key") or ""): r for r in _records(before)}
    now = {str(r.get("key") or ""): r for r in _records(after)}
    touched = set(files)
    found: list[dict] = []
    for key in list(was) + [k for k in now if k not in was]:
        old, new = was.get(key), now.get(key)
        rec = new or old or {}
        packs = {
            str(s.get("file") or "")
            for r in (old, new)
            for s in (r or {}).get("setups") or []
            if isinstance(s, dict)
        }
        if old == new and not packs & touched:
            continue
        dev = {
            "guid": str(rec.get("guid") or ""),
            "name": str(rec.get("ownName") or rec.get("name") or ""),
        }
        if dev not in found:
            found.append(dev)
    return found


def history_text(side: dict | None) -> str:
    """A Library entry's side as the History window shows it: each device
    with its saved setups, then the packs."""
    if not side:
        return "Not there."
    lines: list[str] = []
    if "text" in side:
        text = side.get("text")
        try:
            doc = json.loads(text) if text is not None else None
        except (ValueError, RecursionError):
            doc = None
        if text is None:
            lines.append("No Device Library list.")
        elif not isinstance(doc, dict):
            lines.append("The Device Library list can't be read.")
        else:
            for rec in doc.get("devices") or []:
                if not isinstance(rec, dict):
                    continue
                lines.append(_clean(rec.get("name") or rec.get("ownName") or "?"))
                for setup in rec.get("setups") or []:
                    if isinstance(setup, dict):
                        lines.append(f"    {_clean(setup.get('name') or '?')}")
            if not lines:
                lines.append("No devices.")
    for item in side.get("files") or []:
        state = "" if item.get("exists") else " (not there)"
        lines.append(f"File {item.get('file')}{state}")
    return "\n".join(lines)


# A restore puts back only that entry's change (D-TESTLIST-1 item 14): the
# list as it is now, with what the entry changed undone (or done again);
# what changed after it stays.
_GONE = object()


def _keyed(value: object) -> bool:
    """A list of records or saved setups: dicts matched by their "key"."""
    return isinstance(value, list) and all(
        isinstance(v, dict) and v.get("key") for v in value
    )


def _merge(now: object, was: object, to: object) -> object:
    """now with the change was -> to applied; _GONE: not there. A value
    changed since (now neither was nor to) stays as it is now."""
    if was == to:
        return now
    if now == was:
        return to
    if now is _GONE:
        # Its device was removed since: it comes back with the setups the
        # change puts back, and only those.
        if isinstance(to, dict) and _keyed(to.get("setups")):
            old = was.get("setups") if isinstance(was, dict) else []
            back = _merge([], old if _keyed(old) else [], to["setups"])
            return {**to, "setups": back} if back else _GONE
        return _GONE
    if isinstance(now, dict) and isinstance(was, dict) and isinstance(to, dict):
        out = dict(now)
        for key in list(was) + [k for k in to if k not in was]:
            got = _merge(now.get(key, _GONE), was.get(key, _GONE), to.get(key, _GONE))
            if got is _GONE:
                out.pop(key, None)
            else:
                out[key] = got
        return out
    if _keyed(now) and _keyed(was) and _keyed(to):
        return _merge_keyed(now, was, to)  # type: ignore[arg-type]
    if to is _GONE and isinstance(now, dict) and isinstance(was, dict):
        # Added by the change, changed since: its own setups go; a device
        # that still holds later ones stays.
        if _keyed(now.get("setups")) and _keyed(was.get("setups")):
            mine = {s["key"] for s in was["setups"]}
            left = [s for s in now["setups"] if s["key"] not in mine]
            return {**now, "setups": left} if left else _GONE
        return _GONE
    return now


def _merge_keyed(now: list[dict], was: list[dict], to: list[dict]) -> list[dict]:
    was_by = {v["key"]: v for v in was}
    to_by = {v["key"]: v for v in to}
    out: list[dict] = []
    for item in now:
        key = item["key"]
        if key not in was_by and key not in to_by:
            out.append(item)
            continue
        got = _merge(item, was_by.get(key, _GONE), to_by.get(key, _GONE))
        if got is not _GONE:
            out.append(got)  # type: ignore[arg-type]
    have = {v["key"] for v in now}
    for index, item in enumerate(to):
        key = item["key"]
        if key in have:
            continue
        got = _merge(_GONE, was_by.get(key, _GONE), item)
        if got is _GONE:
            continue
        # After the one before it in that version, when it is still there.
        at = 0
        for prev in reversed(to[:index]):
            spot = next((i for i, v in enumerate(out) if v["key"] == prev["key"]), None)
            if spot is not None:
                at = spot + 1
                break
        out.insert(at, got)  # type: ignore[arg-type]
        have.add(key)
    return out


def _doc_of(text: object) -> dict | None:
    if text is None:
        return _empty()
    try:
        doc = json.loads(str(text))
    except (ValueError, RecursionError):
        return None
    return doc if isinstance(doc, dict) else None


def _merged_list(was_text: object, to_text: object) -> str | None:
    """library.json now with the entry's change of the list (was_text ->
    to_text) applied. None: the list is to be removed. Raises
    LibraryDamaged when a side or the list now can't be read."""
    was, to = _doc_of(was_text), _doc_of(to_text)
    if was is None or to is None:
        raise LibraryDamaged("that version of the list can't be read")
    now_text = _list_text()
    now = _load()
    if to_text is None and (now_text is None or now == was):
        return None
    merged = _merge(now, was, to)
    return json.dumps(merged, indent=2) + "\n"


def restore_history(entry: dict, side: dict | None) -> tuple[bool, str]:
    """Restore of a Library entry: only that entry's change is put back
    ("before") or done again ("after"): each pack it touched as it was on
    that side, and its change of the list undone in the list as it is now
    (D-TESTLIST-1 item 14). Later changes stay."""
    from gremlin import history

    if not side:
        return False, "There is nothing to put back."
    which = "before" if side is entry.get("before") else "after"
    other = entry.get("after" if which == "before" else "before") or {}
    base = folder()
    missing: list[str] = []
    with _LOCK, _action(history.restore_title(entry, which)):
        for item in side.get("files") or []:
            rel = str(item.get("file") or "")
            path = base / rel
            if not rel or rel == LIST_NAME or not util.is_inside(path, base):
                continue
            _note_file(path)
            try:
                if item.get("exists"):
                    kept = history.kept_file(str(item.get("keptFile") or ""))
                    if kept is None:
                        missing.append(rel)
                        continue
                    module_file.write_bytes(path, kept.read_bytes())
                elif path.is_file():
                    path.unlink()
            except OSError as exc:
                return False, f"{path.name} could not be put back. {exc}"
        if "text" in side:
            _note_list()
            text = side.get("text")
            try:
                if "text" in other:
                    try:
                        text = _merged_list(other.get("text"), text)
                    except LibraryDamaged as exc:
                        # Nothing to merge into: that version as it was.
                        syslog.warning(f"Device Library: whole list put back ({exc})")
                if text is None:
                    _list_path().unlink(missing_ok=True)
                else:
                    module_file.write_bytes(_list_path(), str(text).encode("utf-8"))
            except OSError as exc:
                return False, f"The Device Library list could not be put back. {exc}"
    _drop_empty_folders()
    done = "Restored" if which == "before" else "Reapplied"
    if missing:
        return True, (
            f"{done} that Device Library change, without these saved setups "
            f"(no copy was kept): {', '.join(missing)}."
        )
    return True, f"{done} that Device Library change; later changes stay."


def _read() -> dict:
    with _LOCK:
        try:
            return _load()
        except LibraryDamaged as exc:
            syslog.warning(f"Device Library: {exc}")
            return _empty()


# --- settings (S36-S37) ------------------------------------------------------------


def settings() -> dict:
    """{"keep", "default_parts", "folder"}. Autosaves are always on
    (D-10-STREAMLINE)."""
    stored = _read().get("settings") or {}
    keep = stored.get("keep", DEFAULT_KEEP)
    try:
        keep = max(1, int(keep))
    except (TypeError, ValueError):
        keep = DEFAULT_KEEP
    parts = [p for p in (stored.get("default_parts") or []) if p in PARTS]
    if not isinstance(stored.get("default_parts"), list):
        parts = list(DEFAULT_PARTS)
    return {"keep": keep, "default_parts": parts, "folder": str(folder())}


def set_settings(values: dict) -> None:
    """Changes any of keep, default_parts and folder. A new folder gets the
    library moved into it (Move…, S36); refused (ValueError) when it already
    holds another library."""
    values = dict(values or {})
    target = str(values.pop("folder", "") or "").strip()
    if target and Path(target) != folder():
        _move_to(Path(target))
    if not values:
        return
    removed: list[Path] = []
    with _editing("Changed the Device Library's settings") as doc:
        stored = doc.setdefault("settings", {})
        if "keep" in values:
            stored["keep"] = max(1, int(values["keep"]))
        if "default_parts" in values:
            stored["default_parts"] = [
                p for p in PARTS if p in list(values["default_parts"] or [])
            ]
        removed = _apply_limits(doc)
    # Only once the list without them is written (S19).
    _remove_files(removed)


_T = TypeVar("_T")


def _bg(name: str, fn: Callable[..., _T], *args: object) -> _T:
    """fn(*args) on a program thread while the window keeps painting
    (section 6; library_profiles.background). Only file work: fn never
    touches the open profile, the registry, device lists or settings."""
    from gremlin import library_profiles

    return library_profiles.background(name, fn, *args)


def _sync(source: Path, target: Path) -> None:
    """Copies what target lacks or holds differently (size or time)."""
    if not source.is_dir():
        return
    for item in source.rglob("*"):
        dest = target / item.relative_to(source)
        if item.is_dir():
            dest.mkdir(parents=True, exist_ok=True)
            continue
        try:
            mine, theirs = item.stat(), dest.stat()
            if (mine.st_size, mine.st_mtime_ns) == (theirs.st_size, theirs.st_mtime_ns):
                continue
        except OSError:
            pass
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(item, dest)


def _move_to(target: Path) -> None:
    """Move… (S36): the packs are copied without holding the lock, so an
    autosave on the main thread never waits for the whole copy; then, under
    the lock, only what changed meanwhile is copied and the folder switched.
    Refused into a folder inside the library folder."""
    from gremlin.config import Configuration

    source = folder()
    if util.is_inside(target, source):
        raise ValueError(
            f"{target} is inside the Device Library's folder: choose another folder."
        )
    if (target / LIST_NAME).exists():
        raise ValueError(f"{target} already holds a Device Library.")
    made = not target.exists()
    before: set[Path] = set()
    try:
        target.mkdir(parents=True, exist_ok=True)
        before = set(target.rglob("*"))
        _bg("copy Device Library", _sync, source, target)
        with _LOCK:
            _sync(source, target)
            _register_setting()
            Configuration().set("global", "files", SETTING, str(target))
    except BaseException:
        # What this copied goes again, so a later Move… isn't refused.
        _undo_copy(target, before, made)
        raise
    if source.is_dir() and source != target:
        _bg("remove old Device Library", _remove_own, source)


def _undo_copy(target: Path, before: set[Path], made: bool) -> None:
    """Removes what a failed Move… copied into target (only that)."""
    if not target.is_dir():
        return
    for path in sorted(target.rglob("*"), key=lambda p: len(p.parts), reverse=True):
        if path in before:
            continue
        try:
            if path.is_dir():
                path.rmdir()
            else:
                path.unlink()
        except OSError:
            pass
    if made:
        try:
            target.rmdir()
        except OSError:
            pass


def _remove_own(source: Path) -> None:
    """After Move…: the Library's own files leave the old folder, and the
    folder too when nothing else is in it (S36). Anything else stays."""
    files = _own_files(source)
    for path in files:
        try:
            path.unlink()
        except OSError:
            pass
    dirs = {p.parent for p in files if p.parent != source}
    for each in sorted(dirs, key=lambda p: len(p.parts), reverse=True):
        try:
            each.rmdir()
        except OSError:
            pass
    try:
        source.rmdir()
    except OSError:
        pass


# --- devices (S6-S9) ---------------------------------------------------------------


def _connected() -> list[tuple[str, str]]:
    """(name, guid) of each stick plugged in now (vJoy left out): its id in
    the live device list decides, never its name (03 S90a)."""
    from gremlin.modules import hardware, store

    found = []
    try:
        from gremlin import device_initialization

        for dev in device_initialization.physical_devices() or []:
            name = _clean(getattr(dev, "name", ""))
            guid = store.guid_text(getattr(dev, "device_guid", ""))
            if guid and hardware.plugged_in(guid, name):
                found.append((name, guid))
    except Exception:  # noqa: BLE001 - no device list yet
        pass
    return found


def _set_up() -> list[tuple[str, str, str]]:
    """(name, guid, slug) of each input module file here, the built-in
    inputs too (S6)."""
    return [(name, guid, slug) for name, guid, slug, _built in _modules()]


def _modules() -> list[tuple[str, str, str, bool]]:
    """(name, guid, slug, built-in) of each input module file here (S6):
    Keyboard, OSC and the Logical Device are built-in inputs
    (D-10-BUILTIN-SECTION, D-04-LD-FILE)."""
    from gremlin.modules import registry

    found = []
    for module in registry.inputs():
        doc = module.doc or {}
        if doc.get("kind") not in (None, "control.hardware"):
            continue
        found.append(
            (
                module.name,
                module.bound_guid,
                module.slug,
                registry.is_built_in_input(module),
            )
        )
    return found


def _module_path(folder_name: str) -> Path:
    """The module file of a device folder (a row's "module")."""
    from gremlin.modules import store

    return store.module_file_in(store.folder() / folder_name)


def is_built_in_guid(guid: str) -> bool:
    """True for the device id of a built-in input, Keyboard, OSC or the
    Logical Device (S6). By
    id only: a name never makes a device built-in here (03 S90b)."""
    from gremlin.modules import device_class, ids

    want = ids.guid_key(guid)
    return bool(want) and device_class.can("library_builtin", want)


def built_in_refusal(name: str, what: str) -> str:
    """Why an action isn't offered for a built-in input (S6)."""
    return f"{name or 'This'} is a built-in input: {what} isn't offered for it."


def _alias(guid: str, default: str) -> str:
    """The name the Home card shows (S7)."""
    if not guid:
        return default
    try:
        from gremlin import device_aliases as device_names

        return device_names.display_name(guid, default)
    except Exception:  # noqa: BLE001 - no settings: the device's own name
        return default


def own_name(name: str, guid: str = "") -> str:
    """The device's own name, which finds its module file, for the name a
    caller has (the Home card's alias, or its own) and its device id: the id
    decides (S7). Set up here: its module file's name; plugged in: the device
    list's; else the Library's record; else the name as given."""
    name = _clean(name)
    want = stored_guid_key(guid)
    if not want:
        return name
    try:
        for own, bound, _slug in _set_up():
            if own and stored_guid_key(bound) == want:
                return _clean(own)
    except Exception:  # noqa: BLE001 - no module list yet: the device list
        pass
    for own, plugged in _connected():
        if own and stored_guid_key(plugged) == want:
            return own
    for rec in _read().get("devices") or []:
        if isinstance(rec, dict) and stored_guid_key(rec.get("guid", "")) == want:
            return _clean(rec.get("ownName") or rec.get("name") or name) or name
    return name


def short_id(guid: str) -> str:
    """A few characters of a device id, to tell twins apart (as the list)."""
    return "".join(c for c in str(guid or "") if c.isalnum())[:8].upper()


def shown(name: str, guid: str = "") -> str:
    """The name the user reads for a device in autosave names, Undo labels
    and messages (S7, S17, S41): its Home card's name (the Library's row),
    never the internal own name; a twin (another device of the same name)
    with its short id, as the list shows it ("T.16000M [EEEE0006]")."""
    want = stored_guid_key(guid)
    label = _clean(name)
    if not want:
        return label
    try:
        rows = devices()
    except Exception:  # noqa: BLE001 - no list: the Home name alone
        rows = []
    row = next((r for r in rows if stored_guid_key(r.get("guid", "")) == want), None)
    if row is not None and row.get("name"):
        label = _clean(row["name"])
    else:
        label = _alias(guid, own_name(name, guid) or label) or label
    # Another device id with the same name: a twin.
    same = [r for r in rows if _collapsed(r.get("name", "")) == _collapsed(label)]
    others = {stored_guid_key(r.get("guid", "")) for r in same} - {want, ""}
    if others and short_id(guid):
        return f"{label} [{short_id(guid)}]"
    return label


def _set_alias(guid: str, name: str) -> str:
    """The Home card's name; "" when done, else why it was refused (its
    folder couldn't be renamed, 03 S131): then nothing changed."""
    from gremlin import device_aliases as device_names

    return str(device_names.set_alias(guid, name) or "")


def _match(records: list[dict], name: str, guid: str) -> dict | None:
    want = stored_guid_key(guid)
    if want:
        for rec in records:
            if stored_guid_key(rec.get("guid", "")) == want:
                return rec
    named = _collapsed(name)
    if not named:
        return None
    for rec in records:
        if want and rec.get("guid") and stored_guid_key(rec["guid"]) != want:
            continue
        if (
            _collapsed(rec.get("name", "")) == named
            or _collapsed(rec.get("ownName", "")) == named
        ):
            return rec
    return None


def _readable_setup(setup: object) -> bool:
    """A saved setup row of library.json that the list can show."""
    if not isinstance(setup, dict):
        return False
    lists = ("holds", "profiles", "history", "covers")
    return (
        isinstance(setup.get("key"), str)
        and bool(setup["key"])
        and isinstance(setup.get("file", ""), str)
        and all(isinstance(setup.get(k) or [], list) for k in lists)
        and isinstance(setup.get("vjoys") or {}, dict)
    )


def _readable_record(rec: object) -> bool:
    """A device row of library.json that the list can show."""
    return (
        isinstance(rec, dict)
        and isinstance(rec.get("key"), str)
        and bool(rec["key"])
        and all(
            isinstance(rec.get(k) or "", str)
            for k in ("name", "ownName", "guid", "description", "seen", "kind")
        )
    )


def _setup_out(rec: dict, setup: dict) -> dict:
    out = {
        "key": setup["key"],
        "device": rec["key"],
        "name": setup.get("name", ""),
        "description": setup.get("description", ""),
        "created": setup.get("created", ""),
        "origin": setup.get("origin", "user"),
        "own": bool(setup.get("own")),
        "reason": setup.get("reason", ""),
        "holds": [p for p in HOLDS if p in (setup.get("holds") or [])],
        "profiles": list(setup.get("profiles") or []),
        "vjoys": dict(setup.get("vjoys") or {}),
        "pack": str(folder() / setup.get("file", "")),
        "history": list(setup.get("history") or []),
    }
    if "covers" in setup:
        out["covers"] = list(setup.get("covers") or [])
        out["moduleFile"] = str(setup.get("moduleFile") or "")
    return out


def _view(doc: dict) -> list[dict]:
    """Every device: the list's records joined with the sticks set up here
    and the ones plugged in now."""
    # A row that can't be read is left out (and left in the file as it is),
    # never the whole list (SHAKE-DAMAGE-03).
    records = []
    for index, rec in enumerate(doc.get("devices") or []):
        if _readable_record(rec):
            records.append(rec)
        else:
            syslog.warning(
                f"Device Library: device row {index + 1} of {LIST_NAME} "
                "can't be read and is left out."
            )
    rows: dict[str, dict] = {}
    order: list[str] = []

    def row_for(rec: dict | None, name: str, guid: str) -> dict:
        key = rec["key"] if rec else _derived_key(name, guid)
        row = rows.get(key)
        if row is None:
            row = {
                "key": key,
                "name": (rec or {}).get("name") or name,
                "description": (rec or {}).get("description", ""),
                "state": "",
                "guid": (rec or {}).get("guid") or guid,
                "module": "",
                "builtIn": False,
                # The device's own name (the module file's, or the plugged-in
                # stick's): with the guid it finds the stick (S7).
                "ownName": (rec or {}).get("ownName")
                or (rec or {}).get("name")
                or name,
                "seen": (rec or {}).get("seen", ""),
                "setups": [],
                "_rec": rec,
            }
            rows[key] = row
            order.append(key)
        if guid and not row["guid"]:
            row["guid"] = guid
        return row

    for name, guid, slug, built in _modules():
        row = row_for(_match(records, name, guid), name, guid)
        row["module"] = slug
        row["ownName"] = name
        row["name"] = _alias(row["guid"], name)
        # A built-in input is never plugged in or unplugged (S6).
        row["builtIn"] = row["builtIn"] or built
        row["state"] = "builtin" if row["builtIn"] else row["state"] or "not_connected"
    for name, guid in _connected():
        # By id only (03 S90a): a record with no id, or another id (a
        # twin, another PC's pack), is never this stick.
        want = stored_guid_key(guid)
        row = next(
            (rows[k] for k in order if stored_guid_key(rows[k]["guid"]) == want),
            None,
        ) or row_for(_match(records, "", guid), name, guid)
        if not row["module"]:
            row["ownName"] = name
            row["name"] = _alias(guid, name)
        row["state"] = "connected"
        row["seen"] = "now"
    for rec in records:
        row = row_for(rec, rec.get("name", ""), rec.get("guid", ""))
        if is_built_in_guid(row["guid"]):
            row["builtIn"] = True
            row["state"] = "builtin"
        if not row["state"]:
            row["state"] = (
                "deleted" if rec.get("kind") == "deleted" else "not_connected"
            )
    _add_empty_built_ins(rows, order, row_for)
    seen_map = doc.get("seen")
    seen: dict = seen_map if isinstance(seen_map, dict) else {}
    out = []
    for key in order:
        row = rows[key]
        rec = row.pop("_rec")
        noted = str(seen.get(stored_guid_key(row["guid"]), "")) if row["guid"] else ""
        if row["seen"] != "now" and noted > str(row["seen"] or ""):
            row["seen"] = noted
        setups = []
        held = (rec or {}).get("setups") or []
        if not isinstance(held, list):
            syslog.warning(
                f"Device Library: the saved setups of {row['name']} can't be "
                "read and are left out."
            )
            held = []
        for setup in held:
            if _readable_setup(setup):
                setups.append(setup)
            else:
                label = setup.get("key") if isinstance(setup, dict) else ""
                syslog.warning(
                    f"Device Library: saved setup {label or '(no key)'} of "
                    f"{row['name']} can't be read and is left out."
                )
        setups = _newest_first(setups)
        row["setups"] = [_setup_out(row, s) for s in setups]
        out.append(row)
    # The built-in inputs come after every device (S6).
    out.sort(key=lambda r: (r["builtIn"], _collapsed(r["name"])))
    return out


def _add_empty_built_ins(
    rows: dict[str, dict],
    order: list[str],
    row_for: Callable[[dict | None, str, str], dict],
) -> None:
    """Keyboard, OSC and the Logical Device are always listed under INTERNAL
    INPUTS, even with no module file and no saved setup (S6, item 61): a row
    for display only, nothing is written."""
    from gremlin.modules import device_class

    listed = {
        device_class.device_kind(rows[k]["guid"], rows[k]["ownName"])
        for k in order
        if rows[k]["builtIn"]
    }
    for guid, (name, kind) in device_class.INTERNAL_INPUTS.items():
        if kind in listed or not device_class.can("library_builtin", guid):
            continue
        text = "{" + str(guid).upper() + "}"
        row = row_for(None, name, text)
        row["name"] = _alias(text, name)
        row["builtIn"] = True
        row["state"] = "builtin"


def devices() -> list[dict]:
    """S6, S9: set-up devices, connected ones, deleted ones (since the
    Library exists) and devices only from packs (Not connected)."""
    with _LOCK:
        return _view(_read())


def device(key: str) -> dict | None:
    for row in devices():
        if row["key"] == key:
            return row
    return None


def find_device(name: str, guid: str = "") -> dict | None:
    rows = devices()
    want = stored_guid_key(guid)
    if want:
        for row in rows:
            if stored_guid_key(row["guid"]) == want:
                return row
    named = _collapsed(name)
    for row in rows:
        if want and row["guid"] and stored_guid_key(row["guid"]) != want:
            continue
        if named and _collapsed(row["name"]) == named:
            return row
    return None


def _record(doc: dict, name: str, guid: str) -> dict:
    """The list's record for a device, made when there is none."""
    records = doc.setdefault("devices", [])
    rec = _match(records, name, guid)
    if rec is None:
        view = [r for r in _view(doc) if r["key"] == _derived_key(name, guid)]
        rec = {
            "key": view[0]["key"] if view else _derived_key(name, guid),
            "name": _clean(name),
            "ownName": _clean(name),
            "description": "",
            "guid": guid,
            "kind": "setup",
            "seen": "",
            "setups": [],
        }
        if any(r.get("key") == rec["key"] for r in records):
            rec["key"] = _new_key("dev")
        records.append(rec)
    if guid and not rec.get("guid"):
        rec["guid"] = guid
    return rec


def _pack_record(doc: dict, name: str) -> dict:
    """A Not connected device for a pack whose device isn't in the Library
    (S35): a record of its own, never another device's of the same name."""
    records = doc.setdefault("devices", [])
    for rec in records:
        if (
            rec.get("kind") == "pack"
            and not rec.get("guid")
            and _collapsed(rec.get("name", "")) == _collapsed(name)
        ):
            return rec
    taken = {r.get("key") for r in records} | {r["key"] for r in _view(doc)}
    key = _derived_key(name, "")
    rec = {
        "key": key if key not in taken else _new_key("dev"),
        "name": _clean(name),
        "ownName": _clean(name),
        "description": "",
        "guid": "",
        "kind": "pack",
        "seen": "",
        "setups": [],
    }
    records.append(rec)
    return rec


def _find_setup(doc: dict, key: str) -> tuple[dict, dict] | None:
    for rec in doc.get("devices") or []:
        for setup in rec.get("setups") or []:
            if setup.get("key") == key:
                return rec, setup
    return None


def _find_record(doc: dict, key: str) -> dict | None:
    for rec in doc.get("devices") or []:
        if rec.get("key") == key:
            return rec
    return None


# --- building packs ------------------------------------------------------------------


def read_profile(path: Path) -> Profile | str:
    """A profile that isn't open (LP's reader; a test may replace this)."""
    from gremlin.library_profiles import read_profile as lp_read

    return lp_read(path)


def _open_profile() -> Profile | None:
    from gremlin import shared_state

    return shared_state.current_profile


def _is_open(path: Path) -> bool:
    current = _open_profile()
    if current is None:
        return False
    if not str(path) or str(path) == ".":
        return current.fpath is None
    return util.same_path(current.fpath, path)


def _profile_for(path: Path) -> Profile | str:
    if _is_open(path):
        current = _open_profile()
        assert current is not None
        return current
    return read_profile(Path(path))


def _build(
    name: str, guid: str, profile: Profile | None, keep_damaged: bool = False
) -> tuple[bytes, dict] | str:
    """The saved setup of a device: the device folder zip Export makes
    (.gmap, S60, 08 S111) with its wires in every mode of profile (None: no
    bindings). A stick with no module file here: a .gmap of its bindings
    only. A str says why it can't.

    keep_damaged (autosaves, S20a): a damaged module file goes in exactly as
    it is (gmap.json["damaged"] says why); info["damaged"] is (entry, bytes)
    for the read-back. An autosave also holds the whole folder exactly
    (S18, _with_folder)."""
    from gremlin.modules import device_zip, store

    # Its own folder by its id: a twin's, never the other twin's (S41).
    path = store.module_file(name, guid)
    has_file = path.is_file()
    damaged = store.damage_of(path) if has_file else ""
    wires = None
    if profile is not None:
        from gremlin import device_pack

        wires = device_pack.collect_wires(guid, None, profile)
    built = device_zip.build_gmap(
        name, guid, wires, keep_damaged=keep_damaged, no_file_ok=True
    )
    if isinstance(built, str):
        return built
    data = bytes(built)
    info: dict = {}
    if damaged:
        try:
            info["damaged"] = (GMAP_MODULE, path.read_bytes())
        except OSError as exc:
            return f"{path.name} could not be read ({exc.strerror or exc})."
    if keep_damaged and has_file:
        whole = _with_folder(data, path.parent)
        if isinstance(whole, str):
            return whole
        data, exact = whole
        if not damaged:
            info.update(exact)
    return data, info


def _with_folder(data: bytes, where: Path) -> tuple[bytes, dict] | str:
    """data with every file of the device folder where added exactly under
    EXACT_ENTRY + its path in the folder (S18); info["exact"] is the module
    file's (entry, bytes) for the read-back."""
    from gremlin.modules import store

    files: list[tuple[str, bytes]] = []
    try:
        for item in sorted(where.rglob("*")):
            if item.is_file():
                files.append(
                    (
                        EXACT_ENTRY + item.relative_to(where).as_posix(),
                        item.read_bytes(),
                    )
                )
    except OSError as exc:
        return f"{where.name} could not be read ({exc.strerror or exc})."
    blob = io.BytesIO(data)
    with zipfile.ZipFile(blob, "a", compression=zipfile.ZIP_DEFLATED) as zf:
        for entry, raw in files:
            zf.writestr(entry, raw)
    module = EXACT_ENTRY + store.MODULE_FILE
    exact = next((f for f in files if f[0] == module), None)
    return blob.getvalue(), ({"exact": exact} if exact else {})


def _gmap_parts(zf: zipfile.ZipFile, names: list[str]) -> dict | str:
    """A device folder zip read as a pack is: its module.json as the map
    (with the device's name, a pack label and "damaged" from gmap.json) and
    its bindings/wires.json as the wires."""
    from gremlin.modules import pack_checks

    head = _json_part(zf, GMAP_JSON)
    if not isinstance(head, dict):
        return "Its gmap.json is not a document."
    # A damaged module file is kept as it is (S20a): never read as one.
    if GMAP_MODULE in names and not head.get("damaged"):
        doc = _json_part(zf, GMAP_MODULE)
        if not isinstance(doc, dict):
            return "Its module.json is not a document."
    else:
        doc = {}
    doc = dict(doc)
    device = _clean(head.get("device") or head.get("deviceName") or "")
    doc.setdefault("device", device)
    ident = str(head.get("id") or "")
    doc["pack"] = {
        "exportedName": device,
        "exportedGuid": "" if ident.startswith("name:") else ident,
        "author": _clean(head.get("madeBy") or ""),
        "note": str(head.get("note") or "").strip(),
    }
    damaged = head.get("damaged")
    if isinstance(damaged, dict):
        doc["damaged"] = damaged
    elif isinstance(damaged, str) and damaged:
        doc["damaged"] = {"file": GMAP_MODULE, "reason": damaged}
    wires: object = {}
    if GMAP_WIRES in names:
        wires = _json_part(zf, GMAP_WIRES)
        problem = pack_checks.wires_problem(wires)
        if problem:
            return problem
    for name in names:
        if name.startswith(GMAP_OUTPUTS) and name.lower().endswith(".json"):
            if not isinstance(_json_part(zf, name), dict):
                return f"Its {name} is not a JSON object."
    return {"map": doc, "wires": wires if isinstance(wires, dict) else {}, "gmap": head}


def _too_new(pack: dict) -> str:
    """Why a device folder zip from a newer program can't be read ("" when
    it can)."""
    head = pack["gmap"]
    try:
        version = int(head.get("version") or 1)
    except (TypeError, ValueError):
        version = 1
    if version <= 1:
        return ""
    program = str(head.get("app") or "").strip()
    by = f" (version {program})" if program else ""
    return (
        f"This file was made by a newer Gremlin-Platforms{by}. "
        "Update the program to import it."
    )


def _read_pack(data: bytes | Path) -> dict | str:
    """A device folder zip (S60) read as a pack: its module.json as the
    map, its bindings/wires.json as the wires and its gmap.json label; or
    why it can't be read (size, wires, outputs, damage). Anything else, an
    old .zip Device Pack too, is not a device file (D-FIXLIST-B2)."""
    from gremlin.modules import pack_checks

    try:
        source = io.BytesIO(data) if isinstance(data, bytes) else Path(data)
        with zipfile.ZipFile(source, "r") as zf:
            big = pack_checks.too_big(zf)
            if big:
                return big
            names = zf.namelist()
            if GMAP_JSON not in names:
                return "It has no gmap.json."
            got = _gmap_parts(zf, names)
            if not isinstance(got, str) and zf.testzip() is not None:
                return "It is damaged."
            return got
    except zlib.error:
        # A member's deflate stream is corrupt: a damaged member (S60).
        return "It is damaged."
    except (OSError, ValueError, RecursionError, zipfile.BadZipFile, KeyError) as exc:
        return f"It could not be read ({exc})."


def _json_part(zf: zipfile.ZipFile, name: str) -> object:
    try:
        return json.loads(zf.read(name).decode("utf-8"))
    except (ValueError, RecursionError) as exc:
        raise ValueError(f"its {name}: {exc}") from exc


def _contents(pack: dict) -> tuple[list[str], list[str], int, dict[str, int]]:
    """What a pack holds: parts, modes, inputs with bindings, inputs per vJoy."""
    from gremlin.modules import store

    doc = pack["map"]
    held = set()
    # The device image (03 S52) is part of the setup, not the map.
    if doc.get("claim") or doc.get("layout") or store.device_image_ref(doc):
        held.add("setup")
    if doc.get("nodes") or store.device_photo_ref(doc):
        held.add("device_map")
    if doc.get("view"):
        held.add("appearance")
    if doc.get("calibration"):
        held.add("calibration")
    if isinstance(doc.get("damaged"), dict):
        held.add(DAMAGED_PART)
    modes: list[str] = []
    actions = 0
    vjoys: dict[str, int] = {}
    for mode in pack["wires"].get("modes") or []:
        if not isinstance(mode, dict):
            continue
        modes.append(str(mode.get("name") or "Default"))
        for line in mode.get("lines") or []:
            actions += 1
            text = str(line)
            if "→" not in text:
                continue
            for label in text.split("→", 1)[1].split(" + "):
                words = label.split()
                if (
                    len(words) >= 2
                    and words[0].lower() == "vjoy"
                    and words[1].isdigit()
                ):
                    vjoys[words[1]] = vjoys.get(words[1], 0) + 1
    if modes:
        held.add("bindings")
    return [p for p in HOLDS if p in held], modes, actions, vjoys


def _unique_pack(device_name: str, setup_name: str, suffix: str = GMAP_EXT) -> Path:
    """A new file in the device's Library folder; folder and file names are
    cut to 80 characters (S57)."""
    base = folder() / _file_name(device_name)
    stamp = _now().strftime("%Y-%m-%d %H%M%S")
    stem = f"{_file_name(setup_name)} {stamp}"
    dest = base / f"{stem}{suffix}"
    number = 2
    while dest.exists():
        dest = base / f"{stem} {number}{suffix}"
        number += 1
    return dest


def _same_entry(dest: Path, entry: tuple[str, bytes] | None) -> bool:
    """The written pack holds entry's bytes exactly (None: nothing to check)."""
    if entry is None:
        return True
    try:
        with zipfile.ZipFile(dest, "r") as zf:
            return zf.read(entry[0]) == entry[1]
    except (OSError, KeyError, zipfile.BadZipFile):
        return False


def _write_pack(dest: Path, data: bytes, entry: tuple[str, bytes] | None = None) -> str:
    """Writes the pack and reads it back (and entry's bytes, when given);
    "" or why it failed (S20)."""
    _note_file(dest)
    try:
        module_file.write_bytes(dest, data)
    except OSError as exc:
        return f"{dest.name} could not be written ({exc.strerror or exc})."
    if isinstance(_read_pack(dest), str) or not _same_entry(dest, entry):
        try:
            dest.unlink()
        except OSError:
            pass
        return f"{dest.name} was written but could not be read back."
    return ""


def _remove_files(paths: list[Path]) -> None:
    for path in paths:
        _note_file(path)
        try:
            path.unlink()
        except OSError:
            pass


def _keep(
    device_name: str,
    guid: str,
    profiles: list[Path],
    *,
    origin: str,
    own: bool,
    reason: str,
    parts: list[str] | None,
    name: str = "",
    mark_deleted: bool = False,
    keep_damaged: bool = False,
) -> dict:
    """Builds, writes and reads back one saved setup per profile (module
    only when profiles is empty) and lists them; nothing is kept when one
    fails (S20)."""
    device_name = own_name(device_name, guid)
    if not device_name:
        return _result(False, "Choose a device.")
    wanted = [p for p in PARTS if p in (parts if parts is not None else PARTS)]
    entry_title = (
        f"Autosave: {reason}"
        if origin == "autosave"
        else f"Saved {shown(device_name, guid) or device_name} to the Device Library"
    )
    # One History entry: the new packs, the list and any autosave pruned.
    with _LOCK, _action(entry_title):
        try:
            doc = _load()
        except LibraryDamaged as exc:
            return _result(False, f"The Device Library list can't be read: {exc}")
        sources: list[tuple[Path | None, Profile | None]] = []
        warnings: list[str] = []
        for path in profiles:
            loaded = _profile_for(Path(path))
            if isinstance(loaded, str):
                return _result(False, loaded)
            sources.append((Path(path), loaded))
        if not sources:
            sources.append((None, None))
        written: list[Path] = []
        made: list[dict] = []
        for path, profile in sources:
            built = _build(device_name, guid, profile, keep_damaged)
            if isinstance(built, str):
                _remove_files(written)
                return _result(False, built)
            data, info = built
            pack = _bg("read device file", _read_pack, data)
            if isinstance(pack, str):
                _remove_files(written)
                return _result(False, pack)
            held, modes, actions, vjoys = _contents(pack)
            holds = [
                p
                for p in held
                if p in wanted or (p == DAMAGED_PART and "setup" in wanted)
            ]
            profile_name = (
                path.stem if path is not None and str(path) not in ("", ".") else ""
            )
            if path is not None and not profile_name:
                profile_name = "Open profile"
            title = (
                name
                or (reason if origin == "autosave" else "")
                or profile_name
                or device_name
            )
            # An autosave's file is "Autosave <time>": the list keeps its
            # full reason, and the long reason in the file name pushed the
            # path past Windows' 260-character limit in a deep user folder.
            dest = _unique_pack(
                device_name, "Autosave" if origin == "autosave" else title
            )
            entry = info.get("damaged") or info.get("exact")
            failed = _bg("write device file", _write_pack, dest, data, entry)
            if failed:
                _remove_files(written)
                return _result(False, failed)
            written.append(dest)
            created = _iso()
            made.append(
                {
                    "key": _new_key("set"),
                    "name": title,
                    "description": "",
                    "created": created,
                    "origin": origin,
                    "own": bool(own),
                    "reason": "" if own else reason,
                    "holds": holds,
                    "profiles": [
                        {
                            "name": profile_name,
                            "path": str(path),
                            "modes": modes,
                            "actions": actions,
                        }
                    ]
                    if path is not None
                    else [],
                    "vjoys": vjoys,
                    "file": dest.relative_to(folder()).as_posix(),
                    "history": [{"at": created, "text": reason or "Saved"}],
                }
            )
            if origin == "autosave":
                # What it was asked to keep: a part it doesn't hold is one
                # the stick didn't have, so Undo removes it (S25, S41).
                # moduleFile: the module file kept exactly, "damaged", or
                # "" (the stick had none).
                made[-1]["covers"] = list(wanted)
                made[-1]["moduleFile"] = (
                    "damaged"
                    if info.get("damaged")
                    else (Path(entry[0]).name if entry else "")
                )
        rec = _record(doc, device_name, guid)
        rec.setdefault("ownName", device_name)
        if mark_deleted:
            rec["kind"] = "deleted"
            rec["name"] = _alias(rec.get("guid", ""), rec.get("name") or device_name)
        rec["seen"] = _iso()
        rec.setdefault("setups", []).extend(made)
        try:
            _save(doc)
        except OSError as exc:
            _remove_files(written)
            return _result(
                False, f"The Device Library list could not be written ({exc})."
            )
        saved = _read()
        found = [_find_setup(saved, s["key"]) for s in made]
        if not all(found):
            return _result(False, "The Device Library list could not be read back.")
        rows = [_setup_out(r, s) for r, s in found if r]  # type: ignore[misc]
        # The limit only now, after the new ones are written and read back;
        # it never removes them or Undo's way back (S19, S41).
        try:
            with _editing() as again:
                removed = _apply_limits(again, {s["key"] for s in made})
        except (LibraryDamaged, OSError) as exc:
            removed = []
            warnings.append(f"Old autosaves were not removed ({exc}).")
        _remove_files(removed)
        return _result(
            True,
            "",
            warnings=warnings,
            setups=rows,
            setup=rows[0] if rows else None,
            keys=[s["key"] for s in rows],
            device=rec["key"],
            # Each pack written, its full path (for the log, item 9).
            paths=[str(Path(p).absolute()) for p in written],
        )


def _newest_first(setups: list[dict]) -> list[dict]:
    """Newest first; kept in the same second: the later one first."""
    order = sorted(
        enumerate(setups), key=lambda pair: (str(pair[1].get("created", "")), pair[0])
    )
    return [setup for _index, setup in reversed(order)]


def _apply_limits(doc: dict, keep_keys: set[str] | None = None) -> list[Path]:
    """Keeps the newest N autosaves per stick (S19); the user's own saved
    setups and pack setups stay, and so do keep_keys (the autosaves just
    kept) and the last change's autosaves (Undo's way back, S41). The
    removed setups' pack files."""
    try:
        keep = max(1, int((doc.get("settings") or {}).get("keep", DEFAULT_KEEP)))
    except (TypeError, ValueError):
        keep = DEFAULT_KEEP
    kept = set(keep_keys or ())
    last = doc.get("lastChange")
    if isinstance(last, dict):
        kept.update(str(k) for k in last.get("autosaves") or [])
    gone: list[Path] = []
    for rec in doc.get("devices") or []:
        setups = rec.get("setups") or []
        autos = [
            s for s in setups if s.get("origin") == "autosave" and not s.get("own")
        ]
        autos = _newest_first(autos)
        drop = {id(s) for s in autos[keep:] if s.get("key") not in kept}
        if not drop:
            continue
        for setup in setups:
            if id(setup) in drop:
                gone.append(folder() / setup.get("file", ""))
        rec["setups"] = [s for s in setups if id(s) not in drop]
    return gone


def save_setup(
    device_name: str,
    guid: str,
    profiles: list[Path],
    *,
    own: bool = True,
    reason: str = "",
    parts: list[str] | None = None,
) -> dict:
    """S12: a saved setup of the device: its module file now and its
    bindings from each profile given (one saved setup per profile, named
    after it). profiles=[]: the module file only. {"setups": [SavedSetup]}"""
    return _keep(
        device_name,
        guid,
        list(profiles or []),
        origin="user" if own else "autosave",
        own=own,
        reason=reason,
        parts=parts,
    )


def autosave(
    device_name: str, guid: str, trigger: str, reason: str, profiles: list[Path]
) -> dict:
    """S16-S20: an autosave of the stick, named after why it was kept, one
    per profile the action changes. Written and read back, then the limit
    applied. ok False: the caller must not go on (S20)."""
    if trigger not in TRIGGERS:
        return _result(False, f"Unknown autosave trigger {trigger!r}.")
    parts = ["setup"] if trigger == "module_file" else None
    reason = _clean(reason) or "Autosave"
    out = _keep(
        device_name,
        guid,
        [] if trigger == "module_file" else list(profiles or []),
        origin="autosave",
        own=False,
        reason=reason,
        parts=parts,
        mark_deleted=trigger in ("deleted", "module_file"),
        keep_damaged=True,
    )
    if not out["ok"]:
        out["error"] = f"The autosave could not be kept: {out['error']}"
    return out


# --- a device now (S8, S11, S22) -----------------------------------------------------


def note_seen(guids: list[str]) -> None:
    """S8: the sticks plugged in now (and the ones just unplugged) were
    seen now. Kept by device id; no device is added to the list for it."""
    keys = sorted({stored_guid_key(g) for g in guids or [] if stored_guid_key(g)})
    if not keys:
        return
    try:
        with _editing(quiet=True) as doc:
            kept = doc.get("seen")
            seen: dict = kept if isinstance(kept, dict) else {}
            now = _iso()
            for key in keys:
                seen[key] = now
            doc["seen"] = seen
    except (LibraryDamaged, OSError) as exc:
        syslog.warning(f"Device Library: when sticks were seen not kept ({exc})")


def _counts(buttons: object, axes: object, hats: object, source: str) -> dict:
    def size(value: object) -> int:
        try:
            return len(value)  # type: ignore[arg-type]
        except TypeError:
            return 0

    return {
        "buttons": size(buttons),
        "axes": size(axes),
        "hats": size(hats),
        "from": source,
    }


def inputs(key: str) -> dict:
    """S8: what inputs a device has: {"buttons", "axes", "hats", "from"}.
    From the device list when it is plugged in, else from its module file
    (what is set up), else from its newest saved setup; {} when unknown."""
    from gremlin.modules import store

    row = device(key)
    if row is None:
        return {}
    if row.get("state") == "connected" and row.get("guid"):
        try:
            live = store.connected_input_ids(row["guid"])
        except Exception:  # noqa: BLE001 - no device list: try the file
            live = None
        if live is not None:
            return _counts(*live, "device")
    if row.get("module"):
        doc = store.read_path(_module_path(row["module"]))
        claim = doc.get("claim") if isinstance(doc.get("claim"), dict) else None
        if claim is not None:
            return _counts(
                claim.get("buttons") or [],
                claim.get("axes") or [],
                claim.get("hats") or [],
                "module file",
            )
    for setup in row.get("setups") or []:
        pack = _read_pack(Path(setup.get("pack", "")))
        if isinstance(pack, str):
            continue
        claim = pack["map"].get("claim")
        if isinstance(claim, dict):
            return _counts(
                claim.get("buttons") or [],
                claim.get("axes") or [],
                claim.get("hats") or [],
                "saved setup",
            )
    return {}


def _photo_cache() -> Path:
    """Where saved setups' photos are taken out to be shown (not in the
    Library, so its size and Tidy never count them)."""
    import tempfile

    return Path(tempfile.gettempdir()) / "Gremlin Platforms" / "device library photos"


def photo(setup_key: str) -> str:
    """S11: the saved setup's Device Map photo as a file to show, taken out
    of its pack once; "" when it has none (or it can't be read)."""
    try:
        pack = pack_path(setup_key)
        stamp = pack.stat()
    except (KeyError, OSError):
        return ""
    try:
        with zipfile.ZipFile(pack, "r") as zf:
            # A device folder zip names its photo by its place in the
            # folder ("pictures/photo.png"), which is its place in the zip.
            doc = json.loads(zf.read(GMAP_MODULE).decode("utf-8"))
            # The saved setup's background picture (07 S157); its bottom
            # background picture when it has none (07 S127).
            from gremlin.modules import store

            names = set(zf.namelist())
            ref = store.shown_photo_ref(doc, lambda r: r in names)
            arc = ref if ref and ref in names else ""
            if not arc:
                return ""
            tag = hashlib.sha1(
                f"{pack}|{stamp.st_size}|{stamp.st_mtime_ns}|{arc}".encode("utf-8")
            ).hexdigest()[:16]
            dest = _photo_cache() / f"{tag}{Path(arc).suffix.lower()}"
            if not dest.is_file():
                module_file.write_bytes(dest, zf.read(arc))
    except (OSError, ValueError, RecursionError, KeyError, zipfile.BadZipFile) as exc:
        syslog.warning(f"Device Library: photo of {setup_key} not shown ({exc})")
        return ""
    return str(dest)


def device_photo(folder: str) -> str:
    """The photo a device folder shows (07 S127: its device image, else its
    background picture, else its bottom background picture) as a file URL
    with "?t=<mtime>" so a changed picture is read again; "" when it has
    none, or no folder or module file. Read only: it never asks for a
    picture to be made (the Device Library's thumbnails)."""
    from gremlin.modules import store

    if not folder:
        return ""
    # The Library's device rows give the folder's name (relative to the
    # modules folder); a full path is taken as it is.
    base = Path(folder)
    if not base.is_absolute():
        base = store.folder() / base
    try:
        doc = store.read_path(store.module_file_in(base))
        if not doc:
            return ""
        ref = store.shown_photo_ref(
            doc, lambda r: store.find_picture(base, r) is not None
        )
        found = store.find_picture(base, ref) if ref else None
        if found is None:
            return ""
        stamp = found.stat().st_mtime_ns
    except (OSError, ValueError) as exc:
        syslog.warning(f"Device Library: photo of {folder} not shown ({exc})")
        return ""
    return f"{found.as_uri()}?t={stamp}"


def _own_name(row: dict) -> str:
    """The device's own name (the module file's, or the plugged-in
    stick's), which finds its module file; the Library shows the Home
    card's name (S7)."""
    if row.get("module"):
        for name, _guid, slug in _set_up():
            if slug == row["module"]:
                return name
    want = stored_guid_key(row.get("guid", ""))
    if want:
        for name, guid in _connected():
            if stored_guid_key(guid) == want:
                return name
    return str(row.get("name") or "")


def current_pack(key: str, profile: Profile | None = None) -> dict:
    """S22: a device's current settings as a pack in memory, kept nowhere:
    its module file and pictures, and (profile given) its bindings in every
    mode of that profile. {"data": bytes, "holds", "modes", "name", "guid"}.
    A damaged module file goes in as it is (holds DAMAGED_PART, S20a), so
    only its bindings can be copied."""
    row = device(key)
    if row is None:
        return _result(False, "That device is no longer in the Device Library.")
    if not row.get("module") and row.get("state") != "connected":
        return _result(
            False,
            f"{row.get('name', '')} has no settings here now: copy one of its "
            "saved setups instead.",
        )
    built = _build(_own_name(row), str(row.get("guid") or ""), profile, True)
    if isinstance(built, str):
        return _result(False, built)
    data, _info = built
    pack = _read_pack(data)
    if isinstance(pack, str):
        return _result(False, pack)
    held, modes, _actions, vjoys = _contents(pack)
    return _result(
        True,
        "",
        data=data,
        holds=held,
        modes=modes,
        vjoys=vjoys,
        name=str(row.get("name") or ""),
        guid=str(row.get("guid") or ""),
        device=row["key"],
    )


# --- undo (S41) ----------------------------------------------------------------------


def set_last_change(
    op: str,
    autosave_keys: list[str],
    label: str,
    detail: dict | None = None,
    *,
    undone: bool = False,
) -> None:
    """S41: what Undo puts back. label describes the change ("Copy DCS F-16
    to Right stick"); the window shows "Undo " + label, or "Redo " + label
    while undone (right after an Undo, D-10-REDO-LABEL). detail (JSON) is what
    Undo needs beyond the autosaves (a swap: the sticks, parts, profiles and
    controls, to swap back)."""
    with _editing(quiet=True) as doc:
        doc["lastChange"] = {
            "op": str(op),
            "autosaves": [str(k) for k in autosave_keys],
            "label": str(label),
            "at": _iso(),
            "undone": bool(undone),
        }
        if detail:
            doc["lastChange"]["detail"] = json.loads(json.dumps(detail))


def last_change() -> dict | None:
    value = _read().get("lastChange")
    return dict(value) if isinstance(value, dict) else None


# --- names, descriptions, history (S7, S11, S13) -------------------------------------


def _history(setup: dict, text: str) -> None:
    setup.setdefault("history", []).append({"at": _iso(), "text": text})


def rename(key: str, name: str) -> dict:
    """A device or saved setup. A device set up here or plugged in has one
    name with its Home card (S7); renaming an autosave makes it the user's
    own (S13)."""
    name = _clean(name)
    if not name:
        return _result(False, "Type a name.")
    with _LOCK:
        try:
            # The Home card's name first: its folder is renamed with it, and
            # a refusal (a file in it open elsewhere, 03 S131) changes
            # nothing here either.
            before = _load()
            if not _find_setup(before, key):
                row = next((r for r in _view(before) if r["key"] == key), None)
                if row is None:
                    raise KeyError(key)
                if (row["state"] == "connected" or row["module"]) and row["guid"]:
                    refused = _set_alias(row["guid"], name)
                    if refused:
                        return _result(False, refused)
            with _editing() as doc:
                found = _find_setup(doc, key)
                if found:
                    _rec, setup = found
                    _name_action(
                        f"Renamed saved setup {_clean(setup.get('name', ''))} to {name}"
                    )
                    setup["name"] = name
                    setup["own"] = True
                    _history(setup, f"Renamed to {name}")
                    return _result()
                row = next((r for r in _view(doc) if r["key"] == key), None)
                if row is None:
                    raise KeyError(key)
                _name_action(f"Renamed {row['name']} to {name} in the Device Library")
                rec = _record(doc, row["name"], row["guid"])
                rec["name"] = name
        except KeyError:
            return _result(False, "That is no longer in the Device Library.")
        except LibraryDamaged as exc:
            return _result(False, str(exc))
    return _result()


def describe(key: str, text: str) -> dict:
    text = str(text or "").strip()
    with _LOCK:
        try:
            with _editing() as doc:
                found = _find_setup(doc, key)
                if found:
                    _rec, setup = found
                    _name_action(
                        "Edited the description of saved setup "
                        f"{_clean(setup.get('name', ''))}"
                    )
                    setup["description"] = text
                    setup["own"] = True
                    _history(setup, "Description edited")
                    return _result()
                row = next((r for r in _view(doc) if r["key"] == key), None)
                if row is None:
                    raise KeyError(key)
                _name_action(f"Edited the description of {row['name']}")
                rec = _record(doc, row["name"], row["guid"])
                rec["description"] = text
        except KeyError:
            return _result(False, "That is no longer in the Device Library.")
        except LibraryDamaged as exc:
            return _result(False, str(exc))
    return _result()


def add_history(setup_key: str, text: str) -> None:
    with _editing(quiet=True) as doc:
        found = _find_setup(doc, setup_key)
        if found:
            _history(found[1], str(text))


def module_bytes(setup_key: str) -> bytes | None:
    """The module file an autosave kept exactly (S41); None when it kept
    none that way (an older autosave, or a damaged file). KeyError when the
    saved setup is gone."""
    found = _find_setup(_read(), setup_key)
    if not found:
        raise KeyError(setup_key)
    entry = str(found[1].get("moduleFile") or "")
    if not entry or entry == "damaged":
        return None
    try:
        with zipfile.ZipFile(folder() / found[1].get("file", ""), "r") as zf:
            return zf.read(EXACT_ENTRY + entry)
    except (OSError, KeyError, zipfile.BadZipFile):
        return None


def folder_files(setup_key: str) -> dict[str, bytes]:
    """The device folder an autosave kept exactly (S18): {path in the
    folder: bytes}; {} for an autosave kept before device folders, or one
    of a stick with no folder. KeyError when the saved setup is gone."""
    found = _find_setup(_read(), setup_key)
    if not found:
        raise KeyError(setup_key)
    out: dict[str, bytes] = {}
    try:
        with zipfile.ZipFile(folder() / found[1].get("file", ""), "r") as zf:
            if GMAP_JSON not in zf.namelist():
                return {}
            for name in zf.namelist():
                if name.startswith(EXACT_ENTRY) and not name.endswith("/"):
                    out[name[len(EXACT_ENTRY) :]] = zf.read(name)
    except (OSError, KeyError, zipfile.BadZipFile):
        return {}
    return out


def pack_path(setup_key: str) -> Path:
    found = _find_setup(_read(), setup_key)
    if not found:
        raise KeyError(setup_key)
    return folder() / found[1].get("file", "")


def setup_wires(setup_key: str) -> dict | str:
    """A saved setup's bindings/wires.json ({} when it holds none), or why
    it can't be read (gone, damaged, wrong wires)."""
    found = _find_setup(_read(), setup_key)
    if not found:
        return "The saved setup is gone."
    pack = _read_pack(folder() / found[1].get("file", ""))
    if isinstance(pack, str):
        return pack
    wires = pack.get("wires")
    return wires if isinstance(wires, dict) else {}


# --- delete (S15) and tidy (S38) ------------------------------------------------------


def delete(key: str) -> dict:
    """A saved setup, or a device with all its saved setups. A connected
    device is refused (S15: Clear Setup… or Delete Saved Setups…); a
    set-up device that isn't plugged in stays (Remove from Library runs
    Delete Device first); only its saved setups go."""
    return _delete(key)


def _plugged_in(name: str) -> str:
    return f"{name} is plugged in: use Clear Setup… or Delete Saved Setups… instead."


def _delete(key: str, setups_only: bool = False) -> dict:
    """delete(); setups_only: a device keeps its record, plugged in or not
    (Delete Saved Setups…, S15)."""
    with _LOCK, _action():
        try:
            doc = _load()
        except LibraryDamaged as exc:
            return _result(False, str(exc))
        files: list[Path] = []
        notes: list[str] = []
        found = _find_setup(doc, key)
        if found:
            rec, setup = found
            rec["setups"] = [s for s in rec["setups"] if s is not setup]
            files.append(folder() / setup.get("file", ""))
            _name_action(f"Deleted saved setup {_clean(setup.get('name', ''))}")
        else:
            row = next((r for r in _view(doc) if r["key"] == key), None)
            if row is None:
                return _result(False, "That is no longer in the Device Library.")
            if row["builtIn"]:
                return _result(
                    False,
                    built_in_refusal(
                        row["name"],
                        "Delete Saved Setups" if setups_only else "Remove from Library",
                    ),
                )
            if row["state"] == "connected" and not setups_only:
                return _result(False, _plugged_in(row["name"]))
            label = shown(row["name"], row["guid"]) or row["name"]
            _name_action(
                f"Deleted the saved setups of {label}"
                if setups_only or row["module"]
                else f"Removed {label} from the Device Library"
            )
            rec = _find_record(doc, key)
            if rec is not None:
                files.extend(
                    folder() / s.get("file", "") for s in rec.get("setups") or []
                )
                if setups_only:
                    rec["setups"] = []
                elif row["module"]:
                    rec["setups"] = []
                    notes.append(
                        f"{row['name']} stays: it is set up here "
                        "(Delete Device removes it). Its saved setups were removed."
                    )
                else:
                    doc["devices"] = [r for r in doc["devices"] if r is not rec]
        try:
            _save(doc)
        except OSError as exc:
            return _result(
                False, f"The Device Library list could not be written ({exc})."
            )
        _remove_files(files)
        # Only the folders of the packs removed, when left empty.
        base = folder()
        _drop_empty_folders(
            {
                f.relative_to(base).parts[0]
                for f in files
                if f.parent != base and f != base
            }
        )
        return _result(True, "", notes=notes)


# --- the context menus (S15, S44, S49, S50) -------------------------------------------


def removal_plan(key: str) -> dict:
    """What Remove from Library… would remove (S15, S47), for the question
    and for the caller to run Delete Device first when the device still has
    a module file here: {"name", "shown", "setups", "module_file",
    "connected"}."""
    row = device(key)
    if row is None:
        return _result(False, "That device is no longer in the Device Library.")
    if row.get("builtIn"):
        return _result(
            False, built_in_refusal(str(row.get("name") or ""), "Remove from Library")
        )
    return _result(
        True,
        "",
        name=str(row.get("name") or ""),
        shown=shown(str(row.get("name") or ""), str(row.get("guid") or "")),
        setups=len(row.get("setups") or []),
        module_file=bool(row.get("module")),
        connected=row.get("state") == "connected",
    )


def remove_device(key: str) -> dict:
    """Remove from Library… (S15, D-10-REMOVE): a device that isn't plugged
    in, with all its saved setups (the "stick deleted" autosave too).
    Refused while it is plugged in, and while it still has a module file
    here (module_file True: the caller runs Delete Device first)."""
    plan = removal_plan(key)
    if not plan["ok"]:
        return plan
    if plan["connected"]:
        return _result(False, _plugged_in(plan["shown"]))
    if plan["module_file"]:
        return _result(
            False,
            f"{plan['shown']} still has a module file here: Delete Device "
            "removes it first.",
            module_file=True,
        )
    # S52: the rest of its folder (pictures, recovery copy, imported
    # files) goes with it, through the store (its History entry).
    gone = _remove_folder(key)
    if gone:
        return _result(False, gone)
    return _delete(key)


def _remove_folder(key: str) -> str:
    """The device's folder, removed whole (store.delete, pictures=True);
    "" when done or it has none, else why not."""
    from gremlin.modules import store

    row = device(key)
    if row is None:
        return ""
    name = str(row.get("ownName") or row.get("name") or "")
    guid = str(row.get("guid") or "")
    if not name and not guid:
        return ""
    try:
        if not store.device_dir(name, guid).is_dir():
            return ""
        failed = store.delete(name, guid, pictures=True, who="Device Library")
    except OSError as exc:
        failed = str(exc.strerror or exc)
    if failed:
        return (
            f"{shown(name, guid) or name}'s folder could not be removed "
            f"({str(failed).rstrip('.')}). Nothing was removed from the Library."
        )
    return ""


def delete_saved_setups(key: str) -> dict:
    """Delete Saved Setups… (S15): every saved setup of a device plugged in
    (or set up here) goes; the device and its settings stay."""
    row = device(key)
    if row is None:
        return _result(False, "That device is no longer in the Device Library.")
    if row.get("builtIn"):
        return _result(
            False, built_in_refusal(str(row.get("name") or ""), "Delete Saved Setups")
        )
    if row.get("state") != "connected" and not row.get("module"):
        return _result(
            False,
            f"{row.get('name', '')} isn't plugged in: use Remove from Library… "
            "instead.",
        )
    return _delete(key, setups_only=True)


def keep(setup_key: str) -> dict:
    """Keep This Autosave (S49): the autosave becomes the user's own, as
    renaming or describing it does (S13), so the limit never removes it."""
    with _LOCK:
        try:
            with _editing() as doc:
                found = _find_setup(doc, setup_key)
                if not found:
                    raise KeyError(setup_key)
                _rec, setup = found
                if setup.get("origin") != "autosave":
                    return _result(False, "Only an autosave can be kept this way.")
                if not setup.get("own"):
                    _name_action(
                        f"Kept autosave {_clean(setup.get('name', ''))} as your own"
                    )
                    setup["own"] = True
                    _history(setup, "Kept as your own")
        except KeyError:
            return _result(False, "That is no longer in the Device Library.")
        except LibraryDamaged as exc:
            return _result(False, str(exc))
    return _result()


def delete_many(keys: list[str]) -> dict:
    """Delete… / Remove from Library… on several rows (S50): each by the
    rules of delete (a saved setup) or remove_device (a device); saved
    setups first. ok when anything went; "removed" lists the keys that
    went, "refused" [{"key", "error"}] the others (also in warnings)."""
    wanted = list(dict.fromkeys(str(k) for k in keys or []))
    doc = _read()
    setups = [k for k in wanted if _find_setup(doc, k)]
    removed: list[str] = []
    refused: list[dict] = []
    # One History entry for the lot (each removal names itself in it).
    with _action():
        for key in setups + [k for k in wanted if k not in setups]:
            out = delete(key) if key in setups else remove_device(key)
            if out["ok"]:
                removed.append(key)
            else:
                refused.append({"key": key, "error": str(out["error"])})
    warnings = [r["error"] for r in refused]
    if not removed:
        return _result(
            False,
            " ".join(warnings) or "Nothing was chosen.",
            removed=removed,
            refused=refused,
        )
    return _result(True, "", warnings=warnings, removed=removed, refused=refused)


def export_current(device_key: str, dest: Path) -> dict:
    """Export Current Setup… (S44): a device file (.gmap) of the device's current
    settings (its module file, and its bindings in the open profile),
    written where the user picked as Export Saved Setup… is (S14, 08 S57).
    No saved setup is kept. Reads the open profile: call on the main
    thread."""
    from gremlin import device_pack
    from gremlin.modules import store

    built = current_pack(device_key, _open_profile())
    if not built["ok"]:
        return built
    data = built["data"]
    dest = _export_name(Path(dest))
    if store.is_inside(dest):
        return _result(False, "A device file can't be saved inside the modules folder.")
    info = {"device": built["name"], "sizeText": device_pack.size_text(len(data))}
    out = _bg("export device file", device_pack.save_pack, data, info, dest)
    base = _result(bool(out.get("ok")), str(out.get("error") or ""))
    base.update({k: v for k, v in out.items() if k not in ("ok", "error")})
    return base


def _own_dirs(doc: dict) -> set[str]:
    """The device folders the Library made (its packs' folders), lower
    case: a library folder may hold other things (Move… into Documents,
    S36)."""
    found: set[str] = set()
    for rec in doc.get("devices") or []:
        if not isinstance(rec, dict):
            continue
        found.add(_file_name(rec.get("name", "")).lower())
        for setup in rec.get("setups") or []:
            parts = Path(str(setup.get("file") or "")).parts
            if len(parts) > 1:
                found.add(parts[0].lower())
    found.discard("")
    return found


def _list_of(base: Path) -> dict:
    try:
        doc = json.loads((base / LIST_NAME).read_text(encoding="utf-8"))
    except (OSError, ValueError, RecursionError):
        return {}
    return doc if isinstance(doc, dict) else {}


def _own_files(base: Path, doc: dict | None = None) -> list[Path]:
    """The Library's own files in base: library.json and the files in its
    device folders (S4: the size counts only these)."""
    if not base.is_dir():
        return []
    mine = _own_dirs(_list_of(base) if doc is None else doc)
    out = [base / LIST_NAME] if (base / LIST_NAME).is_file() else []
    for child in base.iterdir():
        if child.is_dir() and child.name.lower() in mine:
            out.extend(p for p in child.rglob("*") if p.is_file())
    return out


def _drop_empty_folders(gone: set[str] | None = None) -> None:
    """Removes the Library's own device folders left empty (gone: folders
    of the devices just removed from the list); never another folder."""
    base = folder()
    if not base.is_dir():
        return
    mine = _own_dirs(_list_of(base)) | {g.lower() for g in gone or set()}
    for child in base.iterdir():
        if child.is_dir() and child.name.lower() in mine:
            try:
                child.rmdir()
            except OSError:
                pass


def _file_bytes(path: Path) -> int:
    try:
        return path.stat().st_size
    except OSError:
        return 0


def tidy_preview(months: int) -> list[dict]:
    """S38: what Tidy would remove: autosaves older than months, and deleted
    devices with no saved setups. [{"key", "label", "bytes"}]"""
    cutoff = _now() - timedelta(days=30.44 * max(0, int(months)))
    rows = []
    for row in devices():
        for setup in row["setups"]:
            if setup["origin"] != "autosave" or setup["own"]:
                continue
            made = _parse_iso(setup["created"])
            if made is not None and made < cutoff:
                rows.append(
                    {
                        "key": setup["key"],
                        "label": f"{row['name']} › {setup['name']} "
                        f"({setup['created'][:10]})",
                        "bytes": _file_bytes(Path(setup["pack"])),
                    }
                )
        if row["state"] == "deleted" and not row["setups"]:
            rows.append(
                {"key": row["key"], "label": f"{row['name']} (deleted)", "bytes": 0}
            )
    return rows


def tidy(keys: list[str]) -> dict:
    """Removes what tidy_preview listed and the user confirmed: autosaves
    and deleted devices without saved setups only."""
    wanted = set(keys or [])
    by_key = {}
    for row in devices():
        by_key[row["key"]] = ("device", row)
        for setup in row["setups"]:
            by_key[setup["key"]] = ("setup", setup)
    warnings = []
    removed = 0
    with _action("Tidied the Device Library"):
        removed, warnings = _tidy(wanted, by_key)
    return _result(True, "", warnings=warnings, removed=removed)


def _tidy(wanted: set[str], by_key: dict) -> tuple[int, list[str]]:
    warnings: list[str] = []
    removed = 0
    for key in wanted:
        kind, item = by_key.get(key, ("", None))
        allowed = (
            kind == "setup" and item["origin"] == "autosave" and not item["own"]
        ) or (kind == "device" and item["state"] == "deleted" and not item["setups"])
        if not allowed:
            warnings.append(
                f"{key} was left: Tidy removes only old autosaves and "
                "empty deleted devices."
            )
            continue
        out = delete(key)
        if out["ok"]:
            removed += 1
        else:
            warnings.append(out["error"])
    return removed, warnings


def size_bytes() -> int:
    """S4: the library folder's size on disk (files only; no Qt)."""
    return sum(_file_bytes(path) for path in _own_files(folder()))


# --- search (S5) ---------------------------------------------------------------


def search(text: str) -> list[str]:
    """S5: the keys of devices and saved setups that match (a saved setup's
    device is listed too, so it can be shown under it)."""
    want = _collapsed(text)
    if not want:
        return []
    hits: list[str] = []
    for row in devices():
        device_hit = want in _collapsed(f"{row['name']} {row['description']}")
        setup_hits = []
        for setup in row["setups"]:
            words = [setup["name"], setup["description"], setup["reason"]]
            words += [PART_LABELS[p] for p in setup["holds"]]
            for profile in setup["profiles"]:
                words.append(profile.get("name", ""))
                words += list(profile.get("modes") or [])
            words += [f"vJoy {number}" for number in setup["vjoys"]]
            if want in _collapsed(" | ".join(words)):
                setup_hits.append(setup["key"])
        if device_hit or setup_hits:
            hits.append(row["key"])
            hits.extend(setup_hits)
    return hits


# --- sharing (S14, S35, S39) ----------------------------------------------------


def import_pack(path: Path) -> dict:
    """S35, S39: the pack becomes a saved setup under the device it was made
    from when that device is in the Library, otherwise under a new Not
    connected device named after the pack. {"setup": SavedSetup}"""

    path = Path(path)
    if path.suffix.lower() != GMAP_EXT:
        return _result(False, f"{path.name} is not a device file (.gmap).")
    try:
        data = _bg("read device file", path.read_bytes)
    except OSError as exc:
        return _result(False, f"{path.name} could not be read ({exc.strerror or exc}).")
    pack = _bg("read device file", _read_pack, data)
    if isinstance(pack, str):
        return _result(
            False, f"{path.name} is not a device file (.gmap) it can read. {pack}"
        )
    newer = _too_new(pack)
    if newer:
        return _result(False, newer)
    label = pack["map"].get("pack") if isinstance(pack["map"].get("pack"), dict) else {}
    made_from = (
        _clean(label.get("exportedName") or pack["map"].get("device") or "")
        or path.stem
    )
    guid = str(label.get("exportedGuid") or "")
    author = _clean(label.get("author") or "")
    note = str(label.get("note") or "").strip()
    held, modes, actions, vjoys = _contents(pack)
    with _LOCK, _action(f"Imported {path.name} into the Device Library"):
        try:
            doc = _load()
        except LibraryDamaged as exc:
            return _result(False, str(exc))
        # The device it was made from: by its id; by its name only when the
        # pack has no id, so a twin's pack never lands under the other twin
        # (S35).
        row = None
        want = stored_guid_key(guid)
        for each in _view(doc):
            if (want and stored_guid_key(each["guid"]) == want) or (
                not want and _collapsed(each["name"]) == _collapsed(made_from)
            ):
                row = each
                break
        if row is not None:
            rec = _record(doc, row["name"], row["guid"])
        else:
            rec = _pack_record(doc, made_from)
        device_name = rec.get("name") or made_from
        dest = _unique_pack(device_name, path.stem)
        failed = _bg("write device file", _write_pack, dest, data)
        if failed:
            return _result(False, failed)
        created = _iso()
        reason = f"From {author}'s device file" if author else "From a device file"
        setup = {
            "key": _new_key("set"),
            "name": path.stem,
            "description": note,
            "created": created,
            "origin": "pack",
            "own": False,
            "reason": reason,
            "holds": held,
            "profiles": [{"name": "", "path": "", "modes": modes, "actions": actions}]
            if modes
            else [],
            "vjoys": vjoys,
            "file": dest.relative_to(folder()).as_posix(),
            "history": [{"at": created, "text": f"Imported from {path.name}"}],
        }
        rec.setdefault("setups", []).append(setup)
        try:
            _save(doc)
        except OSError as exc:
            _remove_files([dest])
            return _result(
                False, f"The Device Library list could not be written ({exc})."
            )
        return _result(True, "", setup=_setup_out(rec, setup), device=rec["key"])


def _export_name(dest: Path) -> Path:
    """dest ending in ".gmap" (S60): added when it has another extension."""
    if dest.suffix.lower() == GMAP_EXT:
        return dest
    return dest.with_name(dest.name + GMAP_EXT)


def export_setup(key: str, dest: Path) -> dict:
    """S14: the saved setup's device file, written where the user picked
    (08 S57: not inside the modules folder; ".gmap" added when missing),
    then read back."""
    from gremlin import device_pack
    from gremlin.modules import store

    try:
        source = pack_path(key)
        data = source.read_bytes()
    except KeyError:
        return _result(False, "That saved setup is no longer in the Device Library.")
    except OSError as exc:
        return _result(
            False, f"The saved setup's pack could not be read ({exc.strerror or exc})."
        )
    dest = _export_name(Path(dest))
    if store.is_inside(dest):
        return _result(False, "A device file can't be saved inside the modules folder.")
    found = _find_setup(_read(), key)
    name = found[0].get("name", "") if found else ""
    info = {"device": name, "sizeText": device_pack.size_text(len(data))}
    out = _bg("export device file", device_pack.save_pack, data, info, dest)
    if out.get("ok"):
        add_history(key, f"Exported to {dest.name}")
    base = _result(bool(out.get("ok")), str(out.get("error") or ""))
    base.update({k: v for k, v in out.items() if k not in ("ok", "error")})
    return base
