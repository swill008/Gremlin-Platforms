# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""The saved HidHide setup: program list, device photos and links, list mode,
hidden devices, cloak, managed flag, and writing them to the driver.

The driver client is gremlin.hidhide_driver; the window is the Rust HidHideModel
(native/crates/ui, hidhide_window.rs)."""

from __future__ import annotations

import json
import logging
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

from PySide6 import QtCore

from gremlin import config
from gremlin.hidhide_driver import (
    _full_image_name,
    _gremlin_exe,
    _hh_log,
    driver_present,
    get_active,
    get_inverse,
    set_active,
    set_blacklist,
    set_inverse,
    set_whitelist,
)
from gremlin.types import PropertyType

CFG_SECTION = "display"
CFG_GROUP = "hidhide"
CFG_GAMES = "games"
CFG_PHOTOS = "photos"
CFG_LINKS = "module-links"
CFG_LIST_MODE = "list-mode"
CFG_HIDDEN = "hidden-devices"
CFG_CLOAK = "cloak"
CFG_MANAGED = "managed"
CFG_GAMING = "gaming-only"
CFG_WINDOW_W = "window-width"
CFG_WINDOW_H = "window-height"
CFG_SPLIT = "split-ratio"

def ensure_options() -> None:
    cfg = config.Configuration()
    try:
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_GAMES,
            PropertyType.String,
            "[]",
            "Hardware Hide game whitelist (name + exe path).",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_PHOTOS,
            PropertyType.String,
            "{}",
            "Hardware Hide device photos keyed by instance id.",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_LINKS,
            PropertyType.String,
            "{}",
            "Hardware Hide device to input or output module.",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_LIST_MODE,
            PropertyType.String,
            "",
            "Hardware Hide program list mode: allow or block.",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_HIDDEN,
            PropertyType.String,
            "",
            "Hardware Hide device instance ids that stay hidden.",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_CLOAK,
            PropertyType.String,
            "",
            "Hardware Hide enforcement: on or off.",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_MANAGED,
            PropertyType.String,
            "",
            "Set after the user saves HidHide Enabled. Empty means leave the driver alone.",
            {},
            False,
        )
        cfg.register(
            "global",
            "general",
            "hidhide-on-start",
            PropertyType.Bool,
            False,
            "Turn HidHide on when the program starts.",
            {},
            True,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_GAMING,
            PropertyType.String,
            "",
            "Limit the HidHide device list to game controllers.",
            {},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_WINDOW_W,
            PropertyType.Int,
            720,
            "Hardware Hide window width.",
            {"min": 480, "max": 8000},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_WINDOW_H,
            PropertyType.Int,
            640,
            "Hardware Hide window height.",
            {"min": 360, "max": 8000},
            False,
        )
        cfg.register(
            CFG_SECTION,
            CFG_GROUP,
            CFG_SPLIT,
            PropertyType.Int,
            600,
            "Hardware Hide device list share of the splitter, in thousandths.",
            {"min": 150, "max": 850},
            False,
        )
    except Exception:
        logging.getLogger("system").exception("HidHide settings not registered")


def load_games() -> list[dict]:
    ensure_options()
    raw = str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_GAMES) or "[]")
    try:
        data = json.loads(raw)
    except json.JSONDecodeError:
        return []
    out = []
    if isinstance(data, list):
        for row in data:
            if not isinstance(row, dict):
                continue
            path = str(row.get("path") or "").strip()
            if not path:
                continue
            name = str(row.get("name") or Path(path).stem)
            out.append({"name": name, "path": path})
    out.sort(key=lambda r: r["name"].lower())
    return out


# The last HidHide setting that could not be written ("" when all were).
_settings_error = ""


def settings_error() -> str:
    """The last HidHide setting that could not be saved ("" when none)."""
    return _settings_error


def clear_settings_error() -> None:
    global _settings_error
    _settings_error = ""


def _settings_write_failed(exc: Exception) -> None:
    global _settings_error
    _settings_error = f"Could not save the HidHide settings: {exc}"
    _hh_log(_settings_error, logging.WARNING)


def save_games(rows: list[dict]) -> None:
    ensure_options()
    packed = json.dumps(
        [{"name": r["name"], "path": r["path"]} for r in rows],
        ensure_ascii=True,
    )
    try:
        config.Configuration().set(CFG_SECTION, CFG_GROUP, CFG_GAMES, packed)
        _hh_log(f"saved games count={len(rows)}")
    except Exception as exc:
        _settings_write_failed(exc)



def card_photo(stored: str) -> str | None:
    """The picture for a device card: the picked file (a URL); "" when one
    was picked but is no longer there (no picture until another is picked);
    None when none was picked (the module's photo is shown)."""
    if not stored:
        return None
    text = str(stored)
    path = Path(QtCore.QUrl(text).toLocalFile() if text.startswith("file:") else text)
    return file_url(path) if path.is_file() else ""


def load_photos() -> dict[str, str]:
    ensure_options()
    raw = str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_PHOTOS) or "{}")
    try:
        data = json.loads(raw)
    except json.JSONDecodeError:
        return {}
    if not isinstance(data, dict):
        return {}
    return {str(k): str(v) for k, v in data.items() if k and v}


def save_photos(rows: dict[str, str]) -> None:
    ensure_options()
    try:
        config.Configuration().set(
            CFG_SECTION, CFG_GROUP, CFG_PHOTOS, json.dumps(rows, ensure_ascii=True)
        )
    except Exception as exc:
        _settings_write_failed(exc)


def load_links() -> dict[str, str]:
    ensure_options()
    raw = str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_LINKS) or "{}")
    try:
        data = json.loads(raw)
    except json.JSONDecodeError:
        return {}
    if not isinstance(data, dict):
        return {}
    return {str(k): str(v) for k, v in data.items() if k and v}


def save_links(rows: dict[str, str]) -> None:
    ensure_options()
    try:
        config.Configuration().set(
            CFG_SECTION, CFG_GROUP, CFG_LINKS, json.dumps(rows, ensure_ascii=True)
        )
    except Exception as exc:
        _settings_write_failed(exc)


def _drop_instances(rows: dict[str, str], instances: set[str]) -> bool:
    gone = [key for key in rows if key.upper() in instances]
    for key in gone:
        rows.pop(key)
    return bool(gone)


def forget_devices(label_gone: Callable[[str], bool]) -> None:
    """At a device scan: forgets the photo and link of every HidHide entry
    whose linked device label_gone(name) says is forgotten (no module file,
    not plugged in: D-02-GL243-FORGET). Only the program's own settings;
    the HidHide driver is not touched."""
    links = load_links()
    instances = {key.upper() for key, label in links.items() if label_gone(label)}
    if not instances:
        return
    _hh_log(f"forgot photo and link of {sorted(instances)}")
    photos = load_photos()
    _drop_instances(links, instances)
    save_links(links)
    if _drop_instances(photos, instances):
        save_photos(photos)


def forget_unlisted_photos(rows: list[dict]) -> None:
    """A photo of a device that isn't in the full HID list and has no link
    to a device (so no module file) is forgotten (D-02-GL243-FORGET)."""
    present = {
        str(i).upper()
        for row in rows
        for i in (row.get("instanceIds") or [row.get("instanceId")])
        if i
    }
    linked = {key.upper() for key in load_links()}
    photos = load_photos()
    gone = {key.upper() for key in photos} - present - linked
    if gone and _drop_instances(photos, gone):
        _hh_log(f"forgot photo of {sorted(gone)}")
        save_photos(photos)


def saved_block_list() -> bool | None:
    """True is Block list, False is Allow list, None if the user has not chosen."""
    ensure_options()
    raw = str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_LIST_MODE) or "").strip().lower()
    if raw == "block":
        return True
    if raw == "allow":
        return False
    return None


def save_list_mode(block: bool) -> None:
    ensure_options()
    try:
        config.Configuration().set(
            CFG_SECTION, CFG_GROUP, CFG_LIST_MODE, "block" if block else "allow"
        )
    except Exception as exc:
        _settings_write_failed(exc)


def _apply_saved_list_mode() -> bool:
    """Write Allow list until the user picks Block list."""
    choice = saved_block_list()
    if choice is None:
        choice = False
        save_list_mode(False)
    if bool(get_inverse()) != choice:
        if not set_inverse(choice):
            return bool(get_inverse())
    return choice


def saved_hidden() -> list[str] | None:
    """None means this install has not stored a device list yet."""
    ensure_options()
    raw = str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_HIDDEN) or "")
    if not raw.strip():
        return None
    try:
        loaded = json.loads(raw)
    except json.JSONDecodeError:
        return None
    if not isinstance(loaded, list):
        return None
    return [str(item) for item in loaded if str(item).strip()]


def save_hidden(ids: list[str]) -> None:
    ensure_options()
    kept: list[str] = []
    seen: set[str] = set()
    for item in ids:
        text = str(item).strip()
        key = text.upper()
        if not text or key in seen:
            continue
        seen.add(key)
        kept.append(text)
    try:
        config.Configuration().set(
            CFG_SECTION, CFG_GROUP, CFG_HIDDEN, json.dumps(kept, ensure_ascii=True)
        )
    except Exception as exc:
        _settings_write_failed(exc)


def _apply_saved_hidden() -> None:
    """Write the saved device list. A new install hides nothing."""
    saved = saved_hidden()
    if saved is None:
        saved = []
        save_hidden(saved)
    set_blacklist(saved)


def saved_cloak() -> bool | None:
    ensure_options()
    raw = str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_CLOAK) or "").strip().lower()
    if raw == "on":
        return True
    if raw == "off":
        return False
    return None


def save_cloak(on: bool) -> None:
    ensure_options()
    try:
        config.Configuration().set(CFG_SECTION, CFG_GROUP, CFG_CLOAK, "on" if on else "off")
    except Exception as exc:
        _settings_write_failed(exc)


def start_enabled() -> bool:
    ensure_options()
    return bool(config.Configuration().value("global", "general", "hidhide-on-start"))


def save_start(on: bool) -> None:
    ensure_options()
    try:
        config.Configuration().set("global", "general", "hidhide-on-start", bool(on))
    except Exception as exc:
        _settings_write_failed(exc)


def saved_gaming_only() -> bool:
    ensure_options()
    return str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_GAMING) or "").strip().lower() == "on"


def save_gaming_only(on: bool) -> None:
    ensure_options()
    try:
        config.Configuration().set(CFG_SECTION, CFG_GROUP, CFG_GAMING, "on" if on else "off")
    except Exception as exc:
        _settings_write_failed(exc)


def hidhide_managed() -> bool:
    ensure_options()
    return str(config.Configuration().value(CFG_SECTION, CFG_GROUP, CFG_MANAGED) or "").strip().lower() == "yes"


def mark_managed() -> None:
    _set_managed(True)


def clear_managed() -> None:
    _set_managed(False)


def _set_managed(on: bool) -> None:
    ensure_options()
    try:
        config.Configuration().set(CFG_SECTION, CFG_GROUP, CFG_MANAGED, "yes" if on else "")
    except Exception as exc:
        _settings_write_failed(exc)


def _apply_saved_cloak() -> bool:
    """Write HidHide Enabled. The unset value is off, and it is not taken from the driver."""
    choice = saved_cloak()
    if choice is None:
        choice = False
        save_cloak(False)
    if bool(get_active()) != choice:
        set_active(choice)
    return choice


def file_url(path: Path) -> str:
    if not path.is_file():
        return ""
    return path.resolve().as_uri()


def tester_link() -> ModuleType | None:
    """gremlin.input_tester_link, or None when it isn't there."""
    try:
        from gremlin import input_tester_link
    except ImportError:
        return None
    return input_tester_link


def tell_link_hidhide_changed(what: str = "settings") -> None:
    """Notes the change (what: program list, cloak, hidden devices, mode,
    settings); a running Input Tester gets a new expected.json."""
    link = tester_link()
    if link is None:
        return
    try:
        link.hidhide_changed(what)
    except Exception:
        logging.getLogger("system").exception("Input Tester expected list not updated")


def apply_on_start() -> None:
    """If Automatically Start is on, turn on Gremlin control and HidHide Enabled."""
    ensure_options()
    if not start_enabled():
        _hh_log("start skipped, Automatically Start is off", logging.INFO)
        return
    if not driver_present():
        _hh_log("start skipped, driver not present", logging.WARNING)
        return
    _hh_log("Automatically Start", logging.INFO)
    mark_managed()
    save_cloak(True)
    apply_saved_list()
    tell_link_hidhide_changed("settings")


def apply_saved_list() -> None:
    """Write Gremlin's saved HidHide settings after the user has saved HidHide Enabled."""
    if not driver_present():
        _hh_log("apply skipped, driver not present", logging.WARNING)
        return
    if not hidhide_managed():
        _hh_log("apply skipped, Gremlin control is off", logging.INFO)
        return
    _hh_log("apply saved list", logging.INFO)
    inverse = _apply_saved_list_mode()
    _hh_log(f"list mode block={inverse}", logging.INFO)
    gremlin = _gremlin_exe()
    gremlin_image = _full_image_name(gremlin)
    drop = set()
    if inverse:
        if gremlin:
            drop.add(gremlin.lower())
        if gremlin_image:
            drop.add(gremlin_image.lower())
    wanted = []
    for row in load_games():
        image = _full_image_name(row["path"])
        if image:
            wanted.append(image)
        else:
            _hh_log(f"game path not converted {row['path']}", logging.WARNING)
    if not inverse and gremlin_image:
        wanted.append(gremlin_image)
    elif not inverse and not gremlin_image:
        _hh_log(f"gremlin path not converted {gremlin}", logging.WARNING)
    merged = []
    seen = set()
    for item in wanted:
        key = item.lower()
        if key in seen or not item or key in drop:
            continue
        seen.add(key)
        merged.append(item)
    _hh_log(f"whitelist count={len(merged)} inverse={inverse}", logging.INFO)
    set_whitelist(merged)
    _apply_saved_hidden()
    cloak = _apply_saved_cloak()
    _hh_log(f"cloak={cloak}", logging.INFO)
    # Programs started before this need a restart (D-02 addendum item 4).
    link = tester_link()
    if link is not None:
        try:
            link.record_hidhide_change("settings")
        except Exception:
            logging.getLogger("system").exception("HidHide change not noted")
