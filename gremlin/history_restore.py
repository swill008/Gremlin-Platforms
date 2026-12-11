# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""What the History window shows for an entry (describe) and Restore (restore).

Restore puts a version back through the normal save paths. What it saves
is kept as one entry linked to the entry restored ("of"). An input's actions
go back into the open profile as an unsaved change. A module file or a
setting is saved at once, as its editor does. A whole profile is written as
a copy next to the profile. No UI imports: a setting that must act at once
(Diagnostic logs, UI scale) registers its own "apply now" callback with
register_apply_now, which the Options module does when it loads.
"""

from __future__ import annotations

import json
import logging
import re
import zlib
from collections.abc import Callable
from datetime import date, datetime, timedelta
from pathlib import Path
from xml.etree import ElementTree

from gremlin import clock, history, history_profile, shared_state, text_diff, util
from gremlin.settings_layout import entry_title

_UUID = re.compile(
    r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$"
)
# 08 S12b: a Device Library entry's area, and what Restore of one does.
LIBRARY_AREA = "Device Library"
LIBRARY_NOTE = (
    "Restoring puts back the Device Library's list and its saved setups together."
)
CLEARED_NOTE = (
    "Everything in History before this point was deleted. "
    "Nothing before it can be restored or undone."
)


# Settings that act at once when put back: (section, group, name) -> a
# callback taking the value, returning False for "not handled, set it as an
# ordinary setting". The UI modules that own them fill this in when loaded.
_APPLY_NOW: dict[tuple[str, str, str], Callable[[object], bool]] = {}


def register_apply_now(
    key: tuple[str, str, str], callback: Callable[[object], bool]
) -> None:
    """Puts the setting back through callback (01 Q7, GL-115)."""
    _APPLY_NOW[key] = callback


def _when(at: float) -> str:
    try:
        return datetime.fromtimestamp(float(at)).strftime("%Y-%m-%d %H:%M")
    except (TypeError, ValueError, OSError, OverflowError):
        return ""


def _time(at: float) -> str:
    try:
        return datetime.fromtimestamp(float(at)).strftime("%H:%M")
    except (TypeError, ValueError, OSError, OverflowError):
        return ""


def _day(at: float, today: date | None = None) -> str:
    """ "Today", "Yesterday" or the date ("2026-10-09")."""
    try:
        day = datetime.fromtimestamp(float(at)).date()
    except (TypeError, ValueError, OSError, OverflowError):
        return ""
    today = today or datetime.fromtimestamp(clock.now()).date()
    if day == today:
        return "Today"
    if day == today - timedelta(days=1):
        return "Yesterday"
    return day.isoformat()


def _thing(entry: dict) -> str:
    """What an entry changed, for folding repeated changes to it into one
    row; "" never folds (a group, a clearing)."""
    kind, area = entry.get("kind"), str(entry.get("area") or "")
    subject = entry.get("subject") or {}
    if kind in (history.GROUP_KIND, history.CLEARED_KIND, history.RESTORE_KIND):
        return ""
    if area == "profile" and kind == "input":
        parts = ("profile", "deviceId", "inputType", "inputId", "mode")
        return "input|" + "|".join(_norm(subject.get(k)) for k in parts)
    if area == "profile":
        return f"profile|{kind}|{_norm(subject.get('profile'))}"
    if area == "settings":
        keys = subject.get("keys")
        keys = sorted(str(k) for k in keys) if isinstance(keys, list) else []
        return "settings|" + ",".join(keys) if keys else ""
    if kind == "library":
        return "library|" + _norm(entry.get("title"))
    # A module file is one thing whichever area its save landed in (a
    # map-only change is "Device Mapping Editor", others "Module files"):
    # S28 folds by the file, never by the area.
    device = _id(subject.get("deviceId")) or _norm(subject.get("fileName"))
    return f"module|{device}" if device else ""


def _side(value: object) -> dict | None:
    """A side the window reads as an object; any other type (a hand-edited
    or damaged line) reads as not there (08 S21)."""
    return value if isinstance(value, dict) else None


def _unpacked(side: object) -> str | None:
    """A profile side's packed text; None when it can't be unpacked."""
    try:
        return history_profile.unpack_text((_side(side) or {}).get("packed"))
    except (ValueError, TypeError, zlib.error):
        return None


def _norm(value: object) -> str:
    """For comparing: case, spacing and a GUID's braces don't matter."""
    return " ".join(str(value or "").split()).strip("{}").lower()


def _subjects(entry: dict) -> list[dict]:
    """The entry's subject and, for a group, each part's."""
    found = [entry.get("subject") or {}]
    if entry.get("kind") == "group":
        for side in (entry.get("after"), entry.get("before")):
            for part in side if isinstance(side, list) else []:
                if isinstance(part, dict) and isinstance(part.get("subject"), dict):
                    found.append(part["subject"])
    return found


def _id(value: object) -> str:
    """A device id for comparing: a GUID however written ("{abcd-ef}") and
    its id key ("ABCDEF") are the same."""
    return _norm(value).replace("-", "")


def _of_device_id(subject: dict, device_id: str, name: str) -> bool:
    """08 S43: a module-file entry (it has a fileName) of the device with
    this id. An entry from before device folders has no id: its device
    name decides."""
    if not subject.get("fileName"):
        return False
    theirs = _id(subject.get("deviceId"))
    if theirs:
        return bool(device_id) and theirs == _id(device_id)
    return bool(name) and _norm(subject.get("device")) == _norm(name)


def _about_device(subject: dict, want: dict) -> bool:
    """10 S56: a change to the device's module file, or a Device Library
    change that lists it (subject "devices": [{guid, name}]), by its id
    (by name only when either has no id)."""
    file_name = _norm(want.get("fileName"))
    if file_name and _norm(subject.get("fileName")) == file_name:
        return True
    device_id = str(want.get("deviceId") or want.get("guid") or "")
    if (device_id or want.get("name")) and _of_device_id(
        subject, device_id, str(want.get("name") or "")
    ):
        return True
    guid, name = _norm(want.get("guid")), _norm(want.get("name"))
    for dev in subject.get("devices") or []:
        if not isinstance(dev, dict):
            continue
        theirs = _norm(dev.get("guid"))
        if guid and theirs:
            if theirs == guid:
                return True
        elif name and _norm(dev.get("name")) == name:
            return True
    return False


def _matches(entry: dict, wanted: dict) -> bool:
    subject = entry.get("subject") or {}
    for key, value in wanted.items():
        if key == "area":
            if value and entry.get("area") != value:
                return False
            continue
        if key == "profile":
            # A path however written (case, slashes, relative): GL-194.
            if not util.same_path(subject.get("profile"), value):
                return False
            continue
        if key == "ofDevice":
            want = value if isinstance(value, dict) else {}
            if not any(_about_device(s, want) for s in _subjects(entry)):
                return False
            continue
        if key == "deviceName":
            continue  # only the fallback of "deviceId" for old entries
        if key == "deviceId":
            if subject.get("deviceId"):
                if _id(subject.get("deviceId")) != _id(value):
                    return False
            elif not _of_device_id(subject, "", str(wanted.get("deviceName") or "")):
                return False
            continue
        if _norm(subject.get(key, "")) != _norm(value):
            return False
    return True


# --- readable before / after -------------------------------------------------


def _plugin_name(tag: str) -> str:
    try:
        from gremlin.plugin_manager import PluginManager

        return str(PluginManager().tag_map[tag].name)
    except Exception:
        return tag


def _action_lines(
    node: ElementTree.Element, actions: dict[str, ElementTree.Element], depth: int
) -> list[str]:
    props = []
    for prop in node.findall("property"):
        name = (prop.findtext("name") or "").strip()
        if name in ("action-label", "activation-mode") or not name:
            continue
        props.append(
            f"{name.replace('-', ' ')} {(prop.findtext('value') or '').strip()}"
        )
    line = "  " * depth + _plugin_name(node.get("type") or "")
    if props:
        line += " (" + ", ".join(props) + ")"
    lines = [line]
    for element in node.iter():
        if element is node:
            continue
        text = (element.text or "").strip().lower()
        if _UUID.match(text) and text in actions:
            lines.extend(_action_lines(actions[text], actions, depth + 1))
    return lines


def _input_text(doc: object) -> str:
    if not doc:
        return "No actions."
    if not isinstance(doc, dict) or not isinstance(doc.get("actions") or [], list):
        return "Can't be read."
    try:
        node = ElementTree.fromstring(doc["input"])
        actions = {}
        for block in doc.get("actions") or []:
            action = ElementTree.fromstring(block)
            actions[(action.get("id") or "").lower()] = action
    except (ElementTree.ParseError, KeyError, TypeError):
        return "Can't be read."
    lines = []
    for config in node.findall("action-configuration"):
        root_id = (config.findtext("root-action") or "").strip().lower()
        if root_id in actions:
            lines.extend(_action_lines(actions[root_id], actions, 0))
    return "\n".join(lines) or "No actions."


def _module_text(side: object, parts: list[str]) -> str:
    side = _side(side)
    if not side or side.get("text") is None:
        return "No file."
    try:
        doc = json.loads(str(side["text"]))
    except (ValueError, RecursionError):
        return "Can't be read."
    if not isinstance(doc, dict):
        return "Can't be read."
    # In the Device Pack's words, not raw JSON (08 Q13, GL-192).
    from gremlin.device_pack import module_text

    shown = [key for key in parts if key in doc] if parts else None
    return module_text(doc, shown) or "Not set."


def _settings_text(side: object) -> str:
    side = _side(side)
    if not side:
        return ""
    from gremlin.settings_layout import shown_choice

    def shown(key: str, value: object) -> object:
        parts = key.split("/")
        if len(parts) != 3:
            return value
        return shown_choice((parts[0], parts[1], parts[2]), value)

    # Each setting by the name and choice Options shows ("Logs folder",
    # "Stop" for a stored "Disable").
    return "\n".join(
        f"{entry_title(key.rsplit('/', 1)[-1], key)}: {shown(key, value)}"
        for key, value in side.items()
    )


def _title(entry: dict) -> str:
    """An entry's title. A settings entry's is made from its keys, so one
    written before a name changed reads as a new one does."""
    keys = (entry.get("subject") or {}).get("keys")
    if entry.get("area") == "settings" and keys and isinstance(keys, list):
        from gremlin.config import settings_history_title

        return settings_history_title(keys)
    return str(entry.get("title", ""))


def _is_library(entry: dict) -> bool:
    """A Device Library entry, or a group with one among its parts."""
    if entry.get("kind") == "library":
        return True
    if entry.get("kind") == history.GROUP_KIND:
        return any(p.get("kind") == "library" for p in _parts(entry))
    return False


def _area_name(entry: dict) -> str:
    """The area the window shows: "Device Library" for its entries."""
    if _is_library(entry):
        return LIBRARY_AREA
    area = str(entry.get("area") or "")
    return history.AREAS.get(area, area)


def _size_text(size: int) -> str:
    if size >= 1024 * 1024:
        return f"{round(size / (1024 * 1024))} MB"
    if size >= 1024:
        return f"{round(size / 1024)} KB"
    return f"{size} bytes"


def describe(entry: dict) -> dict:
    """What the window shows for an entry, and what can be put back."""
    kind = entry.get("kind")
    area = entry.get("area")
    before, after = entry.get("before"), entry.get("after")
    note = ""
    panes = False
    danger = False
    if kind == history.CLEARED_KIND:
        # 08 S12b: what was deleted; nothing to put back.
        subject = entry.get("subject") or {}
        count = int(subject.get("entries") or 0)
        deleted = (
            f"{count} change{'' if count == 1 else 's'} and "
            f"{_size_text(int(subject.get('bytes') or 0))} of kept copies deleted."
        )
        texts = (deleted, deleted)
        can = (False, False)
        note = CLEARED_NOTE
        danger = True
    elif kind == history.GROUP_KIND:
        # One action of several steps (10 S51): each step under its title.
        parts = [describe(part) for part in _parts(entry)]
        texts = tuple(
            "\n\n".join(f"{p['title']}\n{p[which]}" for p in parts)
            for which in ("before", "after")
        )
        can = (
            any(p["canRestoreBefore"] for p in parts),
            any(p["canRestoreAfter"] for p in parts),
        )
        note = "Puts back every part of it at once."
        if _is_library(entry):
            note = LIBRARY_NOTE
        panes = any(p["closesPanes"] for p in parts)
    elif area == "profile" and kind == "input":
        texts = (_input_text(before), _input_text(after))
        can = (True, True)
        note = "Goes back into the open profile, unsaved."
        # The action panes close first (05 Q8): a pane's OK would write
        # its old copy back over the restored actions.
        panes = True
    elif area == "profile" and kind == "section":
        texts = (before or "Not there.", after or "Not there.")
        can = (False, False)
        note = "Put this back with Restore on the profile's save, below it in the list."
    elif area == "profile":
        size = [len(_unpacked(side) or "") for side in (before, after)]
        texts = tuple(
            f"The whole profile ({round(n / 1024)} KB)." if n else "Not kept."
            for n in size
        )
        can = (size[0] > 0, size[1] > 0)
        note = (
            "Written as a copy next to the profile, to open with File > Load Profile."
        )
    elif area == "settings":
        texts = (_settings_text(before), _settings_text(after))
        can = (bool(_side(before)), bool(_side(after)))
        note = "Saved at once."
    elif kind == "library":
        # The Device Library's list and saved setups (10 S51, 08 S12a).
        from gremlin import device_library

        before, after = _side(before), _side(after)
        texts = (
            device_library.history_text(before),
            device_library.history_text(after),
        )
        can = (before is not None, after is not None)
        note = LIBRARY_NOTE
    else:
        named = (entry.get("subject") or {}).get("parts")
        parts = [str(p) for p in named] if isinstance(named, list) else []
        before, after = _side(before), _side(after)
        texts = (_module_text(before, parts), _module_text(after, parts))
        can = (
            bool(before and before.get("text") is not None),
            bool(after and after.get("text") is not None),
        )
        note = "Saved at once, with its pictures."
    # What changed, row for row and word by word (08 S104).
    diff = text_diff.rows(texts[0], texts[1])
    effects = tuple(
        _effect(entry, which, ok)
        for which, ok in zip(("before", "after"), can, strict=True)
    )
    return {
        "title": _title(entry),
        "when": _when(entry.get("at", 0)),
        "area": _area_name(entry),
        "danger": danger,
        "before": texts[0],
        "after": texts[1],
        "canRestoreBefore": can[0],
        "canRestoreAfter": can[1],
        "note": note,
        "closesPanes": panes,
        "diffRows": diff,
        "diffBlocks": text_diff.blocks(diff),
        "effect": effects[0],
        "effectAfter": effects[1],
    }


def _thing_words(entry: dict) -> str:
    """What the entry is about, in a few words ("EVO OT L's module file")."""
    kind, area = entry.get("kind"), entry.get("area")
    subject = entry.get("subject") or {}
    if area == "profile" and kind == "input":
        name = subject.get("profileName") or "the profile"
        return f"this input's actions in {name}"
    if area == "profile":
        return f"{subject.get('profileName') or 'the profile'}"
    if area == "settings":
        keys = subject.get("keys")
        names = [
            entry_title(str(k).rsplit("/", 1)[-1], str(k))
            for k in (keys if isinstance(keys, list) else [])
        ]
        if len(names) == 1:
            return f"the setting {names[0]}"
        return "the settings " + ", ".join(names) if names else "these settings"
    if kind == "library":
        return "the Device Library's setups and files this change touched"
    device = " ".join(str(subject.get("device") or "").split())
    if not device and subject.get("fileName"):
        device = Path(str(subject.get("fileName"))).stem
    return f"{device}'s module file" if device else "the module file"


def _effect(entry: dict, which: str, can: bool) -> str:
    """In plain words, what Restore to before (or after) this change does."""
    if entry.get("kind") == history.CLEARED_KIND:
        return "Nothing to restore: History before this point was deleted."
    if entry.get("area") == "profile" and entry.get("kind") == "section":
        return (
            "This part can't be restored on its own. Restore the profile's "
            "save below it in the list."
        )
    if not can:
        return f"There is no version from {which} this change to put back."
    when = f"as it was {which} this change"
    kind, area = entry.get("kind"), entry.get("area")
    if kind == history.GROUP_KIND:
        count = len(_parts(entry))
        return f"Puts back all {count} parts of this change, {when}, at once."
    if area == "profile" and kind == "input":
        return (
            f"Puts {_thing_words(entry)} back {when}, into the open profile. "
            "Save the profile to keep it."
        )
    if area == "profile":
        return (
            f"Writes {_thing_words(entry)} {when} as a copy next to it, to "
            "open with File > Load Profile. The profile itself is not changed."
        )
    if area == "settings":
        return f"Sets {_thing_words(entry)} back {when}. Saved at once."
    if kind == "library":
        return (
            f"Puts {_thing_words(entry)} back {when}. Later changes stay. "
            "Saved at once."
        )
    return f"Puts {_thing_words(entry)} back {when}, with its pictures. Saved at once."


# --- restore -------------------------------------------------------------------


def _changed_everywhere() -> None:
    from gremlin.signal import signal

    signal.configChanged.emit()
    signal.profileChanged.emit()


def _restore_input(entry: dict, side: dict | None) -> tuple[bool, str]:
    from gremlin.pairing import parse_guid
    from gremlin.types import InputType

    profile = shared_state.current_profile
    subject = entry.get("subject") or {}
    if profile is None:
        return False, "No profile is open."
    if not util.same_path(profile.fpath, subject.get("profile")):
        return False, f"Open {subject.get('profileName') or 'that profile'} first."
    uid = parse_guid(str(subject.get("deviceId") or ""))
    if uid is None:
        return False, "That device isn't known."
    kind = InputType.to_enum(str(subject.get("inputType")))
    number = int(str(subject.get("inputId")))
    mode = str(subject.get("mode") or "Default")
    profile.put_input(uid, kind, number, mode, side)
    _changed_everywhere()
    return True, "Put back into the open profile. Save the profile to keep it."


def _restore_profile(entry: dict, side: dict | None, which: str) -> tuple[bool, str]:
    from gremlin.modules import module_file

    text = _unpacked(side)
    if not text:
        return False, "That version of the profile isn't kept any more."
    original = _profile_path(entry)
    stamp = datetime.fromtimestamp(float(entry.get("at") or 0)).strftime(
        "%Y-%m-%d %H.%M.%S"
    )
    # Its own name: Before and After (and two saves in one second) never
    # overwrite each other or another file.
    base = f"{original.stem} (history {stamp} {which})"
    copy = original.with_name(base + original.suffix)
    number = 2
    while copy.exists():
        copy = original.with_name(f"{base} {number}{original.suffix}")
        number += 1
    module_file.write_text(copy, text, encoding="utf-8-sig", newline="")
    # The copy is the user's: kept until they delete it (as Delete File
    # copies, 08 Q17; GL-277).
    return True, (
        f"Written as {copy}. Open it with File > Load Profile. "
        "It stays next to the profile until you delete it."
    )


def _profile_path(entry: dict) -> Path:
    return Path(str((entry.get("subject") or {}).get("profile") or "profile.xml"))


def _outside_folders(entry: dict) -> list[Path]:
    """AD6: the folders a profile Restore of this entry (or its parts) would
    write into that are neither the profiles folder nor the folder the
    profile is still in. An entry's path is only what its line says."""
    found: list[Path] = []
    for item in _parts(entry) if entry.get("kind") == history.GROUP_KIND else [entry]:
        if item.get("area") != "profile" or item.get("kind") == "input":
            continue
        original = _profile_path(item)
        folder = original.parent
        if original.is_file() or util.is_inside(folder, util.profiles_dir()):
            continue
        if folder not in found:
            found.append(folder)
    return found


def _restore_target(subject: dict, doc: dict) -> Path:
    """08 S43: the device's folder today, found by its id (it may have been
    renamed since), else the folder named after the device (made now)."""
    from gremlin.modules import store

    guid = str(doc.get("boundGuidLocal") or "").strip()
    device_id = str(subject.get("deviceId") or "").strip()
    for key in (guid, device_id):
        found = store.dir_of_id(key) if key else None
        if found is not None:
            return found
    device = (
        " ".join(str(subject.get("device") or doc.get("device") or "").split())
        or Path(str(subject.get("fileName") or "Device")).stem
    )
    if not guid and device_id and not device_id.startswith("name:"):
        guid = device_id
    return store.ensure_device_dir(device, guid)


def _swap_refs(node: object, refs: dict[str, str]) -> object:
    """The document with each picture ref ("image", an image shape's "src")
    swapped for its new form."""
    if isinstance(node, list):
        return [_swap_refs(item, refs) for item in node]
    if not isinstance(node, dict):
        return node
    out = {}
    for key, value in node.items():
        if key in ("image", "src") and isinstance(value, str) and value in refs:
            out[key] = refs[value]
        else:
            out[key] = _swap_refs(value, refs)
    return out


def _restore_module(entry: dict, side: dict | None) -> tuple[bool, str]:
    from gremlin.modules import store

    if not side or side.get("text") is None:
        return False, "There is no file to put back."
    subject = entry.get("subject") or {}
    text = str(side["text"])
    try:
        doc = json.loads(text)
    except (ValueError, RecursionError):
        doc = None
    doc = doc if isinstance(doc, dict) else None
    folder = _restore_target(subject, doc or {})
    path = store.module_file_in(folder)
    # Refs from before device folders ("<slug>/photo.png") as they are
    # today ("pictures/photo.png"); exactly that version otherwise, also a
    # damaged file (one way to mend it).
    refs = {}
    if doc is not None:
        refs = {
            ref: store.normal_ref(ref)
            for ref in store.named_refs(doc)
            if store.normal_ref(ref) != ref
        }
        if refs:
            text = json.dumps(_swap_refs(doc, refs), indent=2) + "\n"
    missing = []
    # What each picture was, to put back when the module file can't be
    # written: its pictures then still match it (AUD-FILES-05).
    was: dict[Path, bytes | None] = {}
    for picture in side.get("pictures") or []:
        if not isinstance(picture, dict):
            continue
        ref = str(picture.get("ref") or "")
        kept = history.kept_file(str(picture.get("keptFile") or ""))
        try:
            if kept is None:
                raise FileNotFoundError(ref)
            dest = store.picture_path(folder, store.normal_ref(ref))
            if dest not in was:
                was[dest] = dest.read_bytes() if dest.is_file() else None
            store.put_picture_at(dest, kept)
        except OSError:
            # The device's background picture is made again from the map
            # after the restore (07 S157), so a missing copy of it is no loss.
            if store.normal_ref(ref) != store.picture_ref(store.DEVICE_PHOTO):
                missing.append(ref)
    shown = f"{folder.name}/{path.name}"
    try:
        # History keeps the restore as a new entry.
        store.write_text(path, text, "History")
    except OSError as exc:
        _put_pictures_back(was)
        return False, f"{shown} could not be put back. {exc}"
    _changed_everywhere()
    if missing:
        return True, (
            f"Put back {shown}, without these pictures (no copy was "
            f"kept): {', '.join(missing)}."
        )
    return True, f"Put back {shown}."


def _put_pictures_back(was: dict[Path, bytes | None]) -> None:
    """The pictures as they were before a Restore that failed (no History:
    nothing was changed in the end)."""
    from gremlin.modules import module_file

    for dest, data in was.items():
        try:
            if data is None:
                dest.unlink(missing_ok=True)
            else:
                module_file.write_bytes(dest, data)
        except OSError:
            logging.getLogger("system").exception(
                "History: %s could not be put back as it was", dest
            )


def _restore_settings(side: dict | None) -> tuple[bool, str]:
    from gremlin.config import Configuration
    from gremlin.signal import signal
    from gremlin.util import _property_from_string, property_from_string

    cfg = Configuration()
    # Every value is worked out first: one that can't be read puts back
    # nothing (it used to apply the ones before it).
    values = []
    for key, value in (side or {}).items():
        section, group, name = key.split("/", 2)
        if not cfg.exists(section, group, name):
            continue
        kind = cfg.data_type(section, group, name)
        if kind in _property_from_string:
            text = json.dumps(value) if not isinstance(value, str) else value
            value = property_from_string(kind, text)
        # A list or a dict (action priorities) is kept as itself.
        values.append((section, group, name, value))
    for section, group, name, value in values:
        if not _apply_at_once(section, group, name, value):
            cfg.set(section, group, name, value)
    # device_aliases announces names that changed (D-01-OWNER-NOTICES).
    signal.configChanged.emit()
    return True, "Settings put back."


def _apply_at_once(section: str, group: str, name: str, value: object) -> bool:
    """A setting that acts at once (Diagnostic logs, UI scale) is put back
    through its Options control, so it applies now as it does there (01 Q7,
    GL-115). False: an ordinary setting, for Configuration.set."""
    callback = _APPLY_NOW.get((section, group, name))
    return callback(value) if callback is not None else False


def _parts(entry: dict) -> list[dict]:
    """A group entry's parts as entries of their own, in the order made."""
    befores = entry.get("before") or []
    afters = entry.get("after") or []
    parts = []
    for first, second in zip(befores, afters, strict=False):
        if not isinstance(first, dict) or not isinstance(second, dict):
            continue  # history._sound keeps these out; a part never raises
        parts.append(
            {
                "id": entry.get("id"),
                "at": entry.get("at"),
                "area": first.get("area"),
                "kind": first.get("kind"),
                "title": first.get("title"),
                "subject": first.get("subject"),
                "before": first.get("side"),
                "after": second.get("side"),
            }
        )
    return parts


def _restore_group(entry: dict, which: str) -> tuple[bool, str]:
    """Each part that can be put back, as one new entry: "before" from the
    last step back to the first, "after" from the first on."""
    parts = _parts(entry)
    if which == "before":
        parts.reverse()
    key = "canRestoreBefore" if which == "before" else "canRestoreAfter"
    token = history.begin_group(history.restore_title(entry, which))
    messages: list[str] = []
    try:
        for part in parts:
            if not describe(part)[key]:
                continue
            ok, message = _restore_one(part, which)
            if not ok:
                return False, message
            messages.append(message)
    finally:
        history.end_group(token)
    return True, " ".join(messages) or "Put back."


def _restore_one(entry: dict, which: str) -> tuple[bool, str]:
    side = entry.get(which)
    area, kind = entry.get("area"), entry.get("kind")
    if kind == history.GROUP_KIND:
        return _restore_group(entry, which)
    if area == "profile" and kind == "input":
        return _restore_input(entry, side)
    if area == "profile":
        return _restore_profile(entry, side, which)
    if area == "settings":
        return _restore_settings(side)
    if kind == "library":
        from gremlin import device_library

        return device_library.restore_history(entry, side)
    return _restore_module(entry, side)


def restore(entry_id: str, which: str, outside_ok: bool = False) -> dict:
    """Puts back the "before" or "after" version of an entry. A profile copy
    for a folder outside the profiles folder, where the profile isn't any
    more, is asked about first (AD6): {"ok": False, "ask": True, "message"}
    and nothing is written; outside_ok is the user's yes."""
    entry = history.entry(entry_id)
    if entry is None:
        return {"ok": False, "message": "That change isn't in the history any more."}
    if not describe(entry)[
        "canRestoreBefore" if which == "before" else "canRestoreAfter"
    ]:
        return {"ok": False, "message": "That version can't be put back."}
    outside = [] if outside_ok else _outside_folders(entry)
    if outside:
        where = ", ".join(str(f) for f in outside)
        return {
            "ok": False,
            "ask": True,
            "message": (
                f"Write the restored profile to {where}? It is outside your "
                "profiles folder and the profile's own folder."
            ),
        }
    # One entry for the restore, linked to the entry it restored (a restore
    # of a restore names the first original): the window tags that one.
    original_id = str(entry.get("of") or entry_id)
    original = history.entry(original_id) if entry.get("of") else entry
    token = history.begin_group(
        history.restore_title(original or entry, which),
        str(entry.get("area") or "modules"),
        extra={"of": original_id, "restore": which},
    )
    ok = False
    try:
        ok, message = _restore_one(entry, which)
    except Exception as exc:
        message = f"It couldn't be put back: {exc}"
    finally:
        if not ok:
            history.drop_link(token)
        history.end_group(token)
    return {"ok": ok, "message": message}


def _tags(entries: list[dict]) -> dict[str, str]:
    """Each restored entry's tag from its latest restore: "Restored · 19:47"
    or "Reapplied · 19:48"."""
    tags: dict[str, tuple[float, str]] = {}
    for item in entries:
        if not history.is_restore(item):
            continue
        at = float(item.get("at") or 0)
        word = history.restore_word(str(item.get("restore") or "before"))
        ids = item.get("ofAll")
        ids = [str(i) for i in ids] if isinstance(ids, list) else []
        ids.append(str(item.get("of")))
        for entry_id in ids:
            if entry_id not in tags or tags[entry_id][0] < at:
                tags[entry_id] = (at, f"{word} · {_time(at)}")
    return {key: value[1] for key, value in tags.items()}
