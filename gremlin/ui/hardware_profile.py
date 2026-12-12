# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import hashlib
import json
import logging
import os
import shutil
import sys
import weakref
from datetime import datetime
from pathlib import Path
from typing import Any, Callable

from PySide6 import (
    QtCore,
    QtGui,
    QtQuick,
)

import gremlin.ui.type_aliases as ta
from gremlin.activity_log import trace
from gremlin.modules import module_file, registry, store
from gremlin.modules.claim import claim_ids
from gremlin.modules.registry import is_output_name
from gremlin.signal import signal
from gremlin.ui.util import to_local_path
from gremlin.write_failure import export_failure

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1

_IMAGE_EXT = store.PICTURE_EXT

syslog = logging.getLogger("system")

# The Device Mapping Editor page every position is a fraction of, and the photo frame
# in its middle (07 S68, Q14): the one place it is written. Save stamps it
# into the map (VkbRigEditor's world page follows it).
PAGE_SIZE = {"page": 32000, "pageW": 32000, "pageH": 18000, "photoWell": 0.75}


# Off unless someone is tracing a save. Same idea as the HidHide log switch.
_persist_log = False


def persist_log(message: str) -> None:
    if _persist_log:
        print(message, flush=True)


def _write_map(path: Path, change: Callable[[dict], object]) -> bool:
    """store.update_path for the Device Mapping Editor's slots: a failed write is False
    (the window says "Not written"), logged once; the old file stays whole
    (07 S20, S23)."""
    try:
        return store.update_path(path, change, "Device Mapping Editor")
    except OSError as exc:
        syslog.warning(f"Device Mapping Editor not written to {path}: {exc}")
        return False


_RECENT_COLOURS = 10


def _recent_count() -> int:
    """How many recent colours to keep (Device Map Options → Colours)."""
    try:
        from gremlin.ui import device_map_options

        return max(1, int(device_map_options.value("recent-colours")))
    except Exception:
        return _RECENT_COLOURS


# A PDF without a paper (Print & Export's Freeform (As Drawn)): the page is the
# picture at 96 pixels an inch, as Windows shows things at 100%.
PDF_PPI = 96


def exact_page(image: QtGui.QImage, width: int, height: int) -> QtGui.QImage | None:
    """The picture of the print area (RigRenderer's grab, already on its
    background) at exactly width x height pixels, opaque. A grab comes back
    at the screen's scale, a pixel or so off the size asked for."""
    if image is None or image.isNull() or width < 1 or height < 1:
        return None
    page = image.convertToFormat(QtGui.QImage.Format.Format_RGB32)
    page.setDevicePixelRatio(1.0)
    if page.width() != width or page.height() != height:
        page = page.scaled(
            int(width),
            int(height),
            QtCore.Qt.AspectRatioMode.IgnoreAspectRatio,
            QtCore.Qt.TransformationMode.SmoothTransformation,
        )
    return page


def save_area(
    image: QtGui.QImage,
    width: int,
    height: int,
    path: Path,
    fmt: str,
    setup: dict | None = None,
) -> bool:
    """Writes the print area as PNG, JPG or a one-page PDF, width x height
    pixels. A PDF goes on the paper of setup (page_layout), filling the
    space inside the margins, or with no paper on a page of its own shape
    at PDF_PPI."""
    page = exact_page(image, width, height)
    if page is None:
        return False
    kind = str(fmt or "png").lower()
    if kind == "pdf":
        from gremlin.ui.util import page_layout, save_images_as_pdf

        return save_images_as_pdf([page], path, PDF_PPI / 72, page_layout(setup))
    return _save_image(page, path, kind)


def _export_in_background(
    page: QtGui.QImage,
    width: int,
    height: int,
    path: Path,
    fmt: str,
    setup: dict,
    done: Callable[[bool, str], None],
) -> None:
    """saveAreaAsync's worker: writes the file, then done(ok, error) with
    the Q19 text on failure. Touches no window."""
    try:
        ok = bool(save_area(page, width, height, path, fmt, setup))
    except Exception:
        logging.getLogger("system").exception(f"Export of {path} failed")
        ok = False
    error = ""
    if not ok:
        try:
            error = export_failure(path)
        except Exception:
            error = f"Export failed. {Path(path).name} could not be written."
    try:
        done(ok, error)
    except RuntimeError:
        # The Device Mapping Editor closed while it ran: nobody to tell.
        pass


def _pack_in_background(
    write: Callable[[dict, Path], dict],
    plan: dict,
    dest: Path,
    done: Callable[[str], None],
) -> None:
    """exportPackAsync's worker: write(plan, dest) builds, writes and reads
    back the .gmap; then done(result JSON). Touches no window or profile."""
    try:
        result = write(plan, dest)
    except Exception:
        logging.getLogger("system").exception(f"Export of {dest} failed")
        try:
            error = export_failure(dest, fallback="the file could not be written there")
        except Exception:
            error = f"Export failed. {Path(dest).name} could not be written."
        result = {"ok": False, "error": error}
    try:
        done(json.dumps(result))
    except RuntimeError:
        # The Device Pack window closed while it ran: nobody to tell.
        pass


def _missing_template(lead: str, path: Path | None, name: str) -> str:
    """A template that can't be read (gone or damaged): which, where."""
    if path is None:
        return f"{lead} {name} is not a name a template file can have."
    return (
        f"{lead} {path.name} could not be read in {path.parent}: "
        "it is missing or damaged."
    )


_TEMPLATE_FILE_PROBLEM = "the file could not be written there"


def _setup(setup_json: str) -> dict:
    """Print & Export's settings from QML (JSON), or {} when unreadable."""
    try:
        setup = json.loads(setup_json or "{}")
    except (TypeError, ValueError):
        return {}
    return setup if isinstance(setup, dict) else {}


def _save_image(page: QtGui.QImage, path: Path, kind: str) -> bool:
    if kind in ("jpg", "jpeg"):
        return page.save(str(path), "JPG", 92)
    return page.save(str(path), "PNG")


def adjust_photo(
    image: QtGui.QImage, bright: float, contrast: float, grey: float
) -> QtGui.QImage:
    """The photo with its look applied (Photo > Adjust photo): greyscale
    0..1 blends towards grey; contrast -1..1 flattens towards mid grey or
    deepens with an overlay of itself; brightness -1..1 washes towards white
    or black. Transparent parts stay transparent."""
    out = image.convertToFormat(QtGui.QImage.Format.Format_ARGB32_Premultiplied)
    painter = QtGui.QPainter(out)
    mode = QtGui.QPainter.CompositionMode
    if grey > 0:
        flat = image.convertToFormat(QtGui.QImage.Format.Format_Grayscale8)
        painter.setCompositionMode(mode.CompositionMode_SourceAtop)
        painter.setOpacity(min(1.0, grey))
        painter.drawImage(0, 0, flat.convertToFormat(QtGui.QImage.Format.Format_ARGB32))
    if contrast > 0:
        copy = out.copy()
        painter.setCompositionMode(mode.CompositionMode_Overlay)
        painter.setOpacity(min(1.0, contrast))
        painter.drawImage(0, 0, copy)
    elif contrast < 0:
        painter.setCompositionMode(mode.CompositionMode_SourceAtop)
        painter.setOpacity(min(1.0, -contrast) * 0.8)
        painter.fillRect(out.rect(), QtGui.QColor(128, 128, 128))
    if bright:
        painter.setCompositionMode(mode.CompositionMode_SourceAtop)
        painter.setOpacity(min(1.0, abs(bright)) * 0.8)
        wash = QtGui.QColor(255, 255, 255) if bright > 0 else QtGui.QColor(0, 0, 0)
        painter.fillRect(out.rect(), wash)
    painter.end()
    return out


def _look_values(look: object) -> tuple[float, float, float]:
    """(bright, contrast, grey) from a picture layer's "look" (a dict, or a
    JavaScript object from QML); missing or bad values are neutral."""
    if hasattr(look, "toVariant"):
        look = look.toVariant()  # type: ignore[union-attr]
    source = look if isinstance(look, dict) else {}

    def number(key: str) -> float:
        try:
            value = float(source.get(key) or 0)
        except (TypeError, ValueError):
            return 0.0
        return max(-1.0, min(1.0, value)) if value == value else 0.0

    return number("bright"), number("contrast"), max(0.0, number("grey"))


# How many adjusted photos the cache keeps.
_LOOK_CACHE = 12

# pictureSize's answers by (path, modification time); cleared when full.
_PICTURE_SIZES: dict[tuple[str, int], tuple[int, int]] = {}
_PICTURE_SIZE_CACHE = 256


def _file_picture_size(path: Path) -> tuple[int, int]:
    """A picture file's size in pixels through store.picture_size (the
    shared reader); (0, 0) when it can't be read."""
    path = Path(path).absolute()
    return store.picture_size(path.parent, str(path))


def print_image(printer: QtGui.QPagedPaintDevice, image: QtGui.QImage) -> bool:
    """Draws image as large as fits on the printer's page (inside its
    margins), keeping its shape, centred."""
    if image is None or image.isNull():
        return False
    from gremlin.ui.util import paint_fitted

    painter = QtGui.QPainter()
    if not painter.begin(printer):
        return False
    paint_fitted(painter, image)
    return painter.end()


# A template folder's layout file (07 S110).
TEMPLATE_FILE = "template.json"


def _read_template(path: Path) -> dict | None:
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError, RecursionError):
        return None
    if not isinstance(doc, dict) or not isinstance(doc.get("nodes"), list):
        return None
    if not doc["nodes"]:
        return None
    return doc


def _is_picture(value: dict) -> bool:
    """A map item that shows a picture file (store.named_refs' rule)."""
    kind = value.get("shape") == "image" or value.get("kind") == "image"
    return bool(kind and value.get("src"))


def _is_hex_colour(value: object) -> bool:
    text = str(value or "")
    return (
        len(text) == 7
        and text.startswith("#")
        and all(ch in "0123456789abcdefABCDEF" for ch in text[1:])
    )


def _as_urls(items: object) -> list[QtCore.QUrl]:
    """Dropped or chosen URLs as QUrls. A drag from QML arrives as QUrl
    objects, whose str() is their repr ("PySide6.QtCore.QUrl('file:…')"),
    not the address: only text is turned into a QUrl."""
    if hasattr(items, "toVariant"):  # a JavaScript array (QJSValue)
        items = items.toVariant()  # type: ignore[union-attr]
    found = list(items) if isinstance(items, (list, tuple)) else []
    return [u if isinstance(u, QtCore.QUrl) else QtCore.QUrl(str(u)) for u in found]


def _image_files(urls: list[QtCore.QUrl]) -> list[Path]:
    """The local picture files among these URLs, in order."""
    out: list[Path] = []
    for url in urls:
        if not url.isLocalFile():
            continue
        path = Path(url.toLocalFile())
        if path.suffix.lower() in _IMAGE_EXT and path.is_file():
            out.append(path)
    return out


def _clipboard() -> QtGui.QClipboard | None:
    app = QtGui.QGuiApplication.instance()
    return app.clipboard() if isinstance(app, QtGui.QGuiApplication) else None


def _install_root() -> Path:
    return Path(os.path.normcase(os.path.dirname(os.path.abspath(sys.argv[0]))))


_match_pack_device = store.match_known_device
_device_input_ids = store.device_input_ids


# --- Delete File and Delete Device ---------------------------------------------


def _open_profile_paths() -> list[Path]:
    """The open profile, for an autosave's bindings (10 S18): its file, or
    Path("") (the Library's mark for the open profile) when it has never
    been saved; none when no profile is open."""
    from gremlin.shared_state import current_profile

    if current_profile is None:
        return []
    fpath = getattr(current_profile, "fpath", None)
    return [Path(fpath) if fpath else Path("")]


def _autosave(name: str, guid: str, trigger: str, reason: str,
              profiles: list[Path]) -> str:
    """Keeps an autosave in the Device Library (10 S16-S21). Why it could
    not be kept, or "" (the caller must not go on, 10 S20)."""
    from gremlin import device_library as library

    try:
        result = library.autosave(name, guid, trigger, reason, profiles)
    except Exception as exc:  # noqa: BLE001 - any failure refuses the delete
        result = {"ok": False, "error": str(exc) or type(exc).__name__}
    if isinstance(result, dict) and result.get("ok"):
        # The packs written, with their full paths (a bare name would be
        # shown as a path in the program folder).
        written = "; ".join(result.get("paths") or []) or name
        trace("SAVE", "Device Library", trigger, written, "ok")
        return ""
    trace("SAVE", "Device Library", trigger, name, "error")
    error = str(result.get("error", "") if isinstance(result, dict) else "")
    if not error.startswith("The autosave could not be kept"):
        error = "The autosave could not be kept: " + (
            error or "it could not be written or read back."
        )
    return error


def _autosave_before_pack(
    gmap_path: Path, target_name: str, target_guid: str = ""
) -> str:
    """Import Device onto a stick: a "before Import Device <file>"
    autosave first (10 S16-S17), named after the .gmap's file. Why it could
    not be kept, or "". An output device has none (S16: of a stick).
    target_guid: the chosen row's id (twins share a name, 08 S106a)."""
    from gremlin import device_pack

    name = " ".join(str(target_name or "").split())
    if not name:
        return ""  # apply_zip refuses it
    target_guid = str(target_guid or "").strip()
    if target_guid:
        match = device_pack._match_pack_device(name, target_guid)
        name = str(match.get("name") or name) if match else name
        guid = str(match.get("guid") or target_guid) if match else target_guid
    else:
        match = device_pack._match_pack_device(name)
        guid = str(match["guid"]) if match and match.get("guid") else ""
    if store.direction_for(name, guid) != "source":
        return ""
    return _autosave(
        name, guid, "pack", f"Autosave: before Import Device {gmap_path.stem}",
        _open_profile_paths(),
    )


def delete_module_file(device_name: str, guid: str) -> str:
    """Delete File: deletes this device's module.json, keeping a "module
    file deleted" autosave in the Device Library first (03 S62, 10 S16);
    nothing is deleted when it can't be kept. The pictures stay (03 Q14)."""
    name = " ".join(str(device_name or "").split())
    path = store.module_file(name, guid)
    if path.is_file():
        failed = _autosave(
            name, guid, "module_file", "Autosave: module file deleted", []
        )
        if failed:
            return f"The module file was not deleted. {failed}"
    return store.delete(name, guid, pictures=False, who="Configure Module")


def _device_stays_listed(device_name: str, guid: str) -> bool:
    """Plugged in (or built in) now, so its card stays (03 S90a, S96): by its
    id in the live device list, never by its name."""
    from gremlin.modules import hardware

    return hardware.plugged_in(guid, device_name)


_STOP_FIRST = (
    "Stop the profile first. A device can't be deleted while the profile is running."
)


def delete_preview(device_name: str, guid: str) -> str:
    name = " ".join(str(device_name or "").split())
    path = store.module_file(name, guid)
    running = _profile_running()
    return json.dumps({
        "name": name,
        # Delete Device is refused while running (03 Q6): said up front.
        "running": running,
        "runningText": _STOP_FIRST if running else "",
        "canPack": path.is_file(),
        "listed": _device_stays_listed(name, guid),
        "keepModule": is_output_name(name),
    })


def _drop_inputs(profile, uid) -> None:
    """The device's inputs leave the profile, with the actions only they
    used (the library's one removal rule)."""
    profile.drop_inputs(uid, list(profile.inputs.get(uid, []) or []))
    profile.inputs.pop(uid, None)


def _prune_empty_inputs(profile) -> None:
    for key, items in list(profile.inputs.items()):
        empty = [item for item in items if not getattr(item, "action_sequences", None)]
        if empty:
            profile.drop_inputs(key, empty)
        if not profile.inputs.get(key):
            profile.inputs.pop(key, None)


def _drop_profile_wires(device_name: str, guid: str) -> None:
    """The device's actions leave the profile in memory; the profile is left
    unsaved, so its own Save (with its unfinished-actions check) keeps the
    removal (03 Q4)."""
    from gremlin.pairing import parse_guid
    from gremlin.shared_state import current_profile

    profile = current_profile
    if profile is None:
        return
    text = str(guid or "").strip() or registry.guid_for_name(device_name)
    uid = parse_guid(text)
    with profile.library.change():
        if uid is not None:
            _drop_inputs(profile, uid)
        _prune_empty_inputs(profile)
    signal.profileChanged.emit()


def _profile_running() -> bool:
    from gremlin import run_scope, shared_state

    return bool(run_scope.running() or shared_state.runtime_active())


def delete_device(device_name: str, guid: str) -> str:
    """Delete Device: a "stick deleted" autosave in the Device Library first
    (10 S16-S21, 03 S91: refused when it can't be written or read back),
    then the device's wires (in memory, the profile left unsaved, 03 Q4)
    and its whole folder: module file, pictures, recovery copy and any
    edit's temporary folder (03 S92). An output module's folder stays.
    Refused while running (03 Q6)."""
    from gremlin.shared_state import current_profile

    name = " ".join(str(device_name or "").split())
    if not name:
        return json.dumps({"ok": False, "error": "Choose a device."})
    # It changes the running profile (03 Q6).
    if _profile_running():
        return json.dumps({"ok": False, "error": _STOP_FIRST})
    failed = _autosave(
        name, guid, "deleted", "Autosave: stick deleted", _open_profile_paths()
    )
    if failed:
        return json.dumps({
            "ok": False,
            "error": f"The device was not deleted. {failed}",
        })
    _drop_profile_wires(name, guid)
    own_path = store.module_file(name, guid)
    protected = is_output_name(name)
    file_error = ""
    if not protected:
        file_error = store.delete(name, guid, pictures=True, who="Delete Device")
    own_left = own_path.is_file()
    profile = current_profile
    # The removal is in memory only: Save the profile to keep it.
    saved = profile is None or not profile.has_unsaved_changes()
    if file_error and own_left:
        return json.dumps({
            "ok": False,
            "error": (
                "The wires were removed, but the module file could not be deleted. "
                f"{file_error}"
            ),
            "autosaved": True,
        })
    listed = _device_stays_listed(name, guid)
    return json.dumps({
        "ok": True,
        "name": name,
        "autosaved": True,
        "keptFile": bool(protected and own_left),
        "keepModule": protected,
        "stub": listed and not own_left,
        "listed": listed,
        "profileSaved": saved,
    })


_PICTURE_FOLDER = ("global", "internal", "device-map-picture-folder")


def register_options() -> None:
    """Registers the last picture folder's setting. Called at start with the
    other settings (joystick_gremlin.register_config_options), so the
    start-up purge_unused keeps a saved folder (D-TESTLIST-1 item 2)."""
    from gremlin.config import Configuration
    from gremlin.types import PropertyType

    Configuration().register(
        *_PICTURE_FOLDER, PropertyType.String, "",
        "Folder Choose Photo and Import Picture last took a picture from.", {},
    )


def _picture_folder_config():  # noqa: ANN202 - Configuration, imported late
    """The settings, with the last picture folder's entry in them."""
    from gremlin.config import Configuration

    register_options()
    return Configuration()


def _picture_folder() -> Path:
    """The last folder a picture was chosen from (when it is still there),
    else Pictures, else the home folder."""
    try:
        last = str(_picture_folder_config().value(*_PICTURE_FOLDER) or "")
    except Exception:
        last = ""
    if last and Path(last).is_dir():
        return Path(last)
    pictures = QtCore.QStandardPaths.writableLocation(
        QtCore.QStandardPaths.StandardLocation.PicturesLocation
    )
    if pictures and Path(pictures).is_dir():
        return Path(pictures)
    return Path.home()


def _export_dir() -> Path:
    from gremlin.util import export_dir

    return export_dir()


def _outside_maps(path: Path) -> bool:
    return not store.is_inside(path)


def _profile_input_ids(guid: str) -> tuple[list[int], list[int], list[int]]:
    from gremlin import pairing
    from gremlin.types import InputType

    buttons: list[int] = []
    axes: list[int] = []
    hats: list[int] = []
    for item in pairing.items_for_guid(guid):
        try:
            number = int(item.input_id)
        except (TypeError, ValueError):
            continue
        if number <= 0:
            continue
        kind = getattr(item, "input_type", None)
        if kind == InputType.JoystickAxis:
            axes.append(number)
        elif kind == InputType.JoystickHat:
            hats.append(number)
        elif kind == InputType.JoystickButton:
            buttons.append(number)
    return sorted(set(buttons)), sorted(set(axes)), sorted(set(hats))


def _output_labels(item) -> str:
    from gremlin import pairing

    labels: list[str] = []
    seen: set[str] = set()

    def add(text: object) -> None:
        label = str(text or "").strip()
        if not label or label in seen:
            return
        seen.add(label)
        labels.append(label)

    for text in pairing.dest_labels_for_item(item):
        add(text)
    if item is None:
        return ""
    for seq in getattr(item, "action_sequences", []) or []:
        root = getattr(seq, "root_action", None)
        if root is None:
            continue
        for action in pairing.walk_actions(root):
            tag = str(getattr(action, "tag", "") or "")
            if tag in ("", "root", "map-to-vjoy", "map-to-xbox"):
                continue
            add(getattr(action, "name", "") or tag.replace("-", " "))
    return " + ".join(labels)


def _label_for(guid: str, kind: str, hw_id: int) -> str:
    from gremlin import pairing
    from gremlin.types import InputType

    wanted = {
        "axis": InputType.JoystickAxis,
        "hat": InputType.JoystickHat,
    }.get(kind, InputType.JoystickButton)
    labels: list[str] = []
    for item in pairing.items_for_guid(guid):
        try:
            number = int(item.input_id)
        except (TypeError, ValueError):
            continue
        if number != hw_id or getattr(item, "input_type", None) != wanted:
            continue
        text = _output_labels(item)
        if text:
            labels.append(text)
    return " + ".join(labels)


# How long the chips wait after an action edit before they read the
# profile again (07 S73).
_LABELS_DELAY_MS = 100

# Bumped when the profile, its modes or its actions change: the pool rows'
# labels come from the profile (07 RB8).
_profile_generation = 0
_generation_hooked = False


def _profile_changed() -> None:
    global _profile_generation
    _profile_generation += 1


def _hook_profile_generation() -> None:
    global _generation_hooked
    if _generation_hooked:
        return
    _generation_hooked = True
    signal.profileChanged.connect(_profile_changed)
    signal.modesChanged.connect(_profile_changed)
    signal.actionsChanged.connect(_profile_changed)
    signal.inputItemChanged.connect(lambda _index: _profile_changed())
    # Everything else that changes what drives what (Logical Device, OSC,
    # Library Swap): pairing's notice (D-01-OWNER-NOTICES).
    signal.bindingsChanged.connect(_profile_changed)


def chips_key(guid: str) -> str:
    """What the pool rows of chips_for_guid depend on, cheaply: the module
    file (its time and size), the profile's generation and what the device
    reports. The same key: the same rows, so a live press need not read the
    module file and the profile again (07 RB8, S14)."""
    text = str(guid or "").strip()
    if not text:
        return ""
    from gremlin import pairing

    name = pairing.device_name(text)
    stamp = "-"
    if name:
        try:
            stat = store.module_file(name, text).stat()
            stamp = f"{stat.st_mtime_ns}:{stat.st_size}"
        except OSError:
            stamp = "missing"
    # OSC's addresses: a renamed address renames its chips.
    osc = _osc_names(text)
    osc_part = f"|{sorted(osc.items())}" if osc else ""
    return f"{text}|{name}|{stamp}|{_profile_generation}|{_device_input_ids(text)}{osc_part}"


def chips_for_guid(guid: str) -> list[dict]:
    """One chip per input this device's module reports, labeled from its outputs."""
    text = str(guid or "").strip()
    if not text:
        return []
    from gremlin import pairing

    name = pairing.device_name(text)
    doc = store.read(name, text) if name else {}
    claim = doc.get("claim") if isinstance(doc.get("claim"), dict) else {}
    reported = _device_input_ids(text)
    stored = _profile_input_ids(text)
    groups = (
        ("btn", claim_ids(claim, "button"), reported[0], stored[0]),
        ("axis", claim_ids(claim, "axis"), reported[1], stored[1]),
        ("hat", claim_ids(claim, "hat"), reported[2], stored[2]),
    )
    names = _osc_names(text)
    rows: list[dict] = []
    for kind, claimed, live, saved in groups:
        ids = claimed or live or saved
        for hw_id in ids:
            row = {
                "kind": kind,
                "hwId": int(hw_id),
                "dest": _label_for(text, kind, int(hw_id)),
            }
            # An OSC input is known by its address, not "Button 1".
            address = names.get(f"{kind}:{int(hw_id)}")
            if address:
                row["hwName"] = address
            rows.append(row)
    return rows


def _osc_names(guid: str) -> dict[str, str]:
    """{"btn:1": "/fire"} for OSC's guid; {} for any other device."""
    from gremlin.modules import ids

    if ids.guid_key(guid) != ids.guid_key(str(ids.OSC)):
        return {}
    try:
        from gremlin.osc_persist import osc_addresses

        return osc_addresses()
    except Exception:  # noqa: BLE001 - no OSC rows: plain names
        return {}


def color_at(window: QtCore.QObject, x: float, y: float) -> str:
    """The colour on screen at a point of a window (the eyedropper): colorAt."""
    import shiboken6

    try:
        quick = window
        if not isinstance(quick, QtQuick.QQuickWindow):
            # A wrapper made before QtQuick loaded: view it as one.
            quick = shiboken6.wrapInstance(
                shiboken6.getCppPointer(window)[0], QtQuick.QQuickWindow
            )
        # The red debug frame is not part of what the user picks from.
        from gremlin.ui.debug_mode import hidden_frames

        with hidden_frames(quick):
            image = quick.grabWindow()
    except Exception:
        return ""
    if image.isNull():
        return ""
    ratio = image.devicePixelRatio() or 1.0
    px = int(x * ratio)
    py = int(y * ratio)
    if not (0 <= px < image.width() and 0 <= py < image.height()):
        return ""
    return image.pixelColor(px, py).name().upper()


def start_area_export(
    image: QtGui.QImage,
    width: int,
    height: int,
    url: str,
    fmt: str,
    setup_json: str,
    done: Callable[[bool, str], None],
) -> bool:
    """saveAreaAsync's worker start: a copy of the picture written in the
    background, done(ok, error) from the worker. False when it can't start."""
    from gremlin import threads

    # A copy: the window may draw on its picture again meanwhile.
    page = QtGui.QImage(image).copy()
    try:
        threads.start(
            "Device Map export",
            _export_in_background,
            page,
            int(width),
            int(height),
            to_local_path(url),
            str(fmt),
            _setup(setup_json),
            done,
        )
    except Exception:
        logging.getLogger("system").exception("Could not start the export")
        return False
    return True


def print_area(
    image: QtGui.QImage, width: int, height: int, title: str, setup_json: str
) -> bool:
    """printImage: the printer dialog, then the area on the paper."""
    from PySide6 import QtPrintSupport

    from gremlin.ui.util import page_layout

    page = exact_page(image, width, height)
    if page is None:
        return False
    printer = QtPrintSupport.QPrinter(
        QtPrintSupport.QPrinter.PrinterMode.HighResolution
    )
    printer.setDocName(title or "Device Map")
    layout = page_layout(_setup(setup_json))
    if layout is not None:
        printer.setPageLayout(layout)
    else:
        printer.setPageOrientation(
            QtGui.QPageLayout.Orientation.Landscape
            if page.width() > page.height()
            else QtGui.QPageLayout.Orientation.Portrait
        )
    dialog = QtPrintSupport.QPrintDialog(printer)
    dialog.setWindowTitle("Print Device Map")
    if dialog.exec() != QtPrintSupport.QPrintDialog.DialogCode.Accepted:
        return False
    return print_image(printer, page)


def clipboard_has_image() -> bool:
    """The clipboard holds a picture the Device Mapping Editor can paste: picture
    data, or picture files copied in Explorer (clipboardHasImage)."""
    clipboard = _clipboard()
    data = clipboard.mimeData() if clipboard is not None else None
    if data is None:
        return False
    return data.hasImage() or bool(_image_files(data.urls()))


def clipboard_pictures() -> tuple[bool, list[Path], QtGui.QImage]:
    """pasteClipboardPictures' reading: (data there, picture files, picture)."""
    clipboard = _clipboard()
    data = clipboard.mimeData() if clipboard is not None else None
    if data is None:
        return False, [], QtGui.QImage()
    files = _image_files(data.urls())
    if files:
        return True, files, QtGui.QImage()
    image = clipboard.image() if clipboard is not None else QtGui.QImage()
    return True, [], image


def png_bytes(image: QtGui.QImage | None) -> bytes | None:
    """savePastedImage's PNG of a picture; None for none or a failed save."""
    if image is None or image.isNull():
        return None
    data = QtCore.QByteArray()
    buffer = QtCore.QBuffer(data)
    buffer.open(QtCore.QIODevice.OpenModeFlag.WriteOnly)
    saved = image.save(buffer, "PNG")
    buffer.close()
    if not saved:
        return None
    return bytes(data.data())


def adjusted_photo_url(url: str, look: object) -> str:
    """adjustedPhotoUrl: a copy of a picture with its look applied, kept in a
    cache beside the module files; "" when nothing is changed or it can't be
    read."""
    bright, contrast, grey = _look_values(look)
    if not (bright or contrast or grey):
        return ""
    text = str(url or "")
    source = text[len("qrc"):] if text.startswith("qrc:") else to_local_path(text)
    image = QtGui.QImage(str(source))
    if image.isNull():
        return ""
    stamp = ""
    try:
        stamp = str(Path(source).stat().st_mtime_ns)
    except OSError:
        pass
    key = hashlib.sha1(
        f"{source}|{stamp}|{bright:.3f}|{contrast:.3f}|{grey:.3f}".encode()
    ).hexdigest()[:16]
    folder = store.folder() / "cache" / "look"
    target = folder / f"photo-{key}.png"
    # A copy cut short (a crash while it was written) is made again.
    if not target.is_file() or QtGui.QImage(str(target)).isNull():
        data = QtCore.QByteArray()
        buffer = QtCore.QBuffer(data)
        buffer.open(QtCore.QIODevice.OpenModeFlag.WriteOnly)
        if not adjust_photo(image, bright, contrast, grey).save(buffer, "PNG"):
            return ""
        try:
            module_file.write_bytes(target, bytes(data.data()))
        except OSError:
            return ""
        # Only the latest few are kept.
        old = sorted(folder.glob("photo-*.png"), key=lambda f: f.stat().st_mtime)
        for stale in old[:-_LOOK_CACHE]:
            try:
                stale.unlink()
            except OSError:
                pass
    return QtCore.QUrl.fromLocalFile(str(target)).toString()


def _resolver_for(device_name: str, guid: str) -> Callable[[str], Path | None]:
    """A stored picture's file in another device's folder (Device Pack): the
    device's own pictures, or one of the program's (HardwareProfile's
    _resolve_existing with that folder and no edit)."""
    name = " ".join(str(device_name or "").split())

    def resolve(stored: str) -> Path | None:
        found = store.find_picture(store.device_dir(name, guid), stored, None)
        if found is not None:
            return found
        s = (stored or "").strip().replace("\\", "/")
        if not s or s.startswith("file:") or Path(s).is_absolute():
            return None
        installed = _install_root() / s
        if installed.is_file():
            return installed
        return None

    return resolve


def _call_if(ref: Callable[[], Any], call: Callable[[Any], object]) -> None:
    """call(obj) when the weak reference still has its object."""
    obj = ref()
    if obj is not None:
        call(obj)


class PackSlots:
    """The Device Pack slots of the Device Mapping Editor's HardwareProfile
    (08), one owner for the Python and the Rust HardwareProfile until the
    Device Pack moves to its own model (H23B). device_guid: the owner's
    device id now; done: the export worker's result (any thread; the owner
    queues it to the main thread); changed: packExportingChanged, at once."""

    def __init__(
        self,
        device_guid: Callable[[], str],
        done: Callable[[str], None],
        changed: Callable[[], None],
    ) -> None:
        self._device_guid = device_guid
        self._done = done
        self._changed = changed
        self._pack_exporting = False

    def defaultExportUrl(self, device_name: str) -> str:
        name = " ".join(str(device_name or "").split()) or "Device"
        stem = store.folder_name_for(store.shown_name_of(name, self._device_guid()))
        path = _export_dir() / f"{stem}.gmap"
        return path.as_uri()

    def packDevices(self) -> str:
        """Device Pack's list: each row says whether it can be exported and
        is marked "(file damaged)" when its module file can't be read
        (08 S106)."""
        from gremlin.device_pack import pack_devices

        return json.dumps({"ok": True, "devices": pack_devices()})

    def peekPackDeviceById(self, device_name: str, device_guid: str) -> str:
        """Device Pack's export preview: the device, its photo, its modes and
        about how large the pack will be. The size is estimated from the
        files' sizes; the .gmap is built only by Export (08 S49, GL-196: this
        runs at every device change, on the UI thread). With the row's id the
        chosen twin's own file is previewed (08 S106a)."""
        from gremlin.device_pack import export_refusal, pack_modes, size_text

        name = " ".join(str(device_name or "").split())
        if not name:
            return json.dumps({"ok": False, "error": "Choose a device.", "device": device_name})
        # The file the pack takes (device_pack.assemble's rule): by the row's
        # id when it has one, else by name.
        guid = str(device_guid or "")
        if not guid:
            match = _match_pack_device(name)
            guid = str(match["guid"]) if match and match.get("guid") else ""
        path = store.module_file(name, guid)
        resolve = _resolver_for(name, guid)
        # None yet, or damaged (08 S51, Q19).
        refused = export_refusal(path)
        doc = {} if refused else store.read_path(path)
        if not doc:
            return json.dumps({
                "ok": False,
                "error": refused or "This device has no module file yet.",
                "device": device_name,
            })
        estimate = path.stat().st_size
        seen: set[Path] = set()
        # The device's photo as shown everywhere (07 S127, 08 S107).
        image = store.shown_photo_ref(doc, lambda r: resolve(r) is not None)
        photo = resolve(image) if image else None
        for ref in sorted(store.named_refs(doc)):
            found = resolve(ref)
            if found is None or found in seen:
                continue
            seen.add(found)
            try:
                estimate += found.stat().st_size
            except OSError:
                continue
        return json.dumps({
            "ok": True,
            "device": name,
            "photoUrl": photo.as_uri() if photo else "",
            "sizeText": "about " + size_text(estimate),
            "bytes": estimate,
            # The modes in which it has wires, for Export's choice.
            "modes": pack_modes(guid),
        })

    def peekPackZip(self, zip_url: str) -> str:
        from gremlin.device_pack import describe_zip

        try:
            src = to_local_path(zip_url)
        except Exception:
            return json.dumps({"ok": False, "error": "Cannot read that file."})
        if not src or not src.is_file():
            return json.dumps({"ok": False, "error": "File not found."})
        described = describe_zip(Path(src))
        if isinstance(described, str):
            return json.dumps({"ok": False, "error": described})
        return json.dumps(described)

    @staticmethod
    def _pack_dest(dest_url: str) -> Path | str:
        """Where Export writes the .gmap (".gmap" in place of any other
        extension, D-FIXLIST-B2), or why it can't."""
        from gremlin.modules.device_zip import GMAP_EXT

        try:
            dest = to_local_path(dest_url)
        except Exception:
            return "Cannot write that path."
        if not dest or not str(dest).strip() or dest.name in ("", GMAP_EXT):
            return "Cannot write that path."
        if dest.suffix.lower() != GMAP_EXT:
            dest = dest.with_suffix(GMAP_EXT)
        if not _outside_maps(dest):
            return "Save the file outside the module folder."
        return dest

    @staticmethod
    def _pack_options(options: str) -> tuple[list[str] | None, dict, str]:
        """options: {"modes": [...] (or absent: all), "author", "note",
        "guid": the chosen row's id (08 S106a; "" or absent: by name)}."""
        try:
            chosen = json.loads(options) if str(options or "").strip() else {}
        except json.JSONDecodeError:
            chosen = {}
        if not isinstance(chosen, dict):
            chosen = {}
        modes = chosen.get("modes")
        guid = chosen.get("guid")
        return (
            [str(m) for m in modes] if isinstance(modes, list) else None,
            {"author": chosen.get("author"), "note": chosen.get("note")},
            str(guid).strip() if isinstance(guid, str) else "",
        )

    def exportPack(self, device_name: str, dest_url: str, options: str) -> str:
        """Export on the calling thread (scripts and tests); the window uses
        exportPackAsync. options: {"modes": [...] (or absent: all),
        "author", "note", "guid"}: with a guid, that device by its id
        (twins, 08 S106a); without, by name (refused for twins)."""
        from gremlin.device_pack import assemble, save_pack

        modes, notes, guid = self._pack_options(options)
        built = assemble(
            device_name, _resolver_for(device_name, guid), modes, notes, guid=guid
        )
        if isinstance(built, str):
            return json.dumps({"ok": False, "error": built})
        data, info = built
        dest = self._pack_dest(dest_url)
        if isinstance(dest, str):
            return json.dumps({"ok": False, "error": dest})
        return json.dumps(save_pack(data, info, dest))

    def exportPackAsync(self, device_name: str, dest_url: str, options: str) -> str:
        """Export in the background (08 S107, D-08-PACK-BG). What the pack
        takes from the profile and the module files is read here, on the main
        thread; the .gmap is built, written and read back on a program thread,
        and packExported(result JSON) is announced on the main thread.
        Returns at once: {ok: True, started: True}; {ok: False, error} when
        it can't be exported (nothing started); {ok: False, busy: True}
        while another export runs (one at a time)."""
        from gremlin import threads
        from gremlin.device_pack import plan_pack, write_pack

        if self._pack_exporting:
            return json.dumps({
                "ok": False,
                "busy": True,
                "error": "An export is still being written.",
            })
        modes, notes, guid = self._pack_options(options)
        plan = plan_pack(
            device_name, _resolver_for(device_name, guid), modes, notes, guid=guid
        )
        if isinstance(plan, str):
            return json.dumps({"ok": False, "error": plan})
        dest = self._pack_dest(dest_url)
        if isinstance(dest, str):
            return json.dumps({"ok": False, "error": dest})
        self._pack_exporting = True
        try:
            threads.start(
                "Export / Import Device export",
                _pack_in_background,
                write_pack,
                plan,
                dest,
                self._done,
            )
        except Exception:
            logging.getLogger("system").exception("Could not start the export")
            self._pack_exporting = False
            return json.dumps({
                "ok": False,
                "error": "Export failed: it could not be started.",
            })
        self._changed()
        return json.dumps({"ok": True, "started": True})

    def pack_done(self) -> None:
        """The pack worker's result reached the main thread: the export is
        over (the owner then sends packExportingChanged and packExported)."""
        self._pack_exporting = False

    def packExporting(self) -> bool:  # noqa: N802
        """A Device Pack export started by exportPackAsync has not announced
        its result."""
        return self._pack_exporting

    def importPack(self, zip_url: str, target_name: str, selection: str) -> str:
        try:
            src = to_local_path(zip_url)
        except Exception:
            return json.dumps({"ok": False, "error": "Cannot read that file."})
        if not src or not src.is_file():
            return json.dumps({"ok": False, "error": "File not found."})
        # Nothing unexpected reaches QML: a pack that breaks the reader or
        # the import is an error the window shows, and the log has why.
        try:
            return self._import_pack(Path(src), target_name, selection)
        except Exception as exc:
            syslog.exception(f"Export / Import Device: import of {src} failed")
            error = f"This file can't be read ({exc})."
            return json.dumps({"ok": False, "error": error})

    def _import_pack(self, src: Path, target_name: str, selection: str) -> str:
        """selection: {"target": "new" | "existing" (absent: "existing"),
        "items", "outputs", "targetGuid", "createLogical"}; empty: every
        piece the file has onto target_name. "new": a new device folder
        (target_name / targetGuid: "" = the file's device), D-FIXLIST-B2."""
        from gremlin.device_pack import apply_zip, describe_zip, import_as_new

        chosen: dict | None
        if str(selection or "").strip():
            try:
                chosen = json.loads(selection)
            except json.JSONDecodeError:
                return json.dumps({"ok": False, "error": "The selection could not be read."})
        else:
            described = describe_zip(src)
            if isinstance(described, str):
                return json.dumps({"ok": False, "error": described})
            items = []
            outputs = {}
            for section in described.get("sections") or []:
                if str(section.get("id", "")).startswith("out:"):
                    slug = str(section["id"])[4:]
                    outputs[slug] = section.get("target") or section.get("title") or ""
                for item in section.get("items") or []:
                    if item.get("checked") is False:
                        continue
                    items.append(item["id"])
            chosen = {"items": items, "outputs": outputs}
        chosen = chosen if isinstance(chosen, dict) else {}
        if chosen.get("target") == "new":
            # Nothing here is replaced, so there is no autosave to keep.
            return json.dumps(import_as_new(src, target_name, chosen))
        # The "Put this pack on" row's id (08 S106a); "" goes by the name.
        target_guid = str(chosen.get("targetGuid") or "").strip()
        failed = _autosave_before_pack(src, target_name, target_guid)
        if failed:
            return json.dumps({"ok": False, "error": f"Nothing was imported. {failed}"})
        result = apply_zip(src, target_name, chosen, target_guid=target_guid)
        return json.dumps(result)

    def previewPackImport(self, zip_url: str, target_name: str, selection: str) -> str:
        """What Import would replace, for the warning before it.
        selection["target"]: "new" | "existing" (absent: "existing")."""
        from gremlin.device_pack import preview_import, preview_new

        try:
            src = to_local_path(zip_url)
            chosen = json.loads(selection) if str(selection or "").strip() else {}
        except Exception:
            error = "The file or the selection could not be read."
            return json.dumps({"ok": False, "error": error})
        if not src or not src.is_file():
            return json.dumps({"ok": False, "error": "File not found."})
        chosen = chosen if isinstance(chosen, dict) else {}
        if chosen.get("target") == "new":
            return json.dumps(preview_new(Path(src), target_name, chosen))
        target_guid = str(chosen.get("targetGuid") or "").strip()
        return json.dumps(
            preview_import(Path(src), target_name, chosen, target_guid=target_guid)
        )

    def undoPackImport(self, force: bool = False) -> str:  # noqa: N802
        """Restore Import. A file saved again since the import makes it ask
        first ({"ask": True, "changed": [...]}); force: the user said yes."""
        from gremlin.device_pack import undo_import

        return json.dumps(undo_import(bool(force)))

    def keepPackImport(self) -> None:
        """The last import stays: Restore Import is no longer offered."""
        from gremlin.device_pack import drop_import_undo

        drop_import_undo()

    def dropPackPreview(self) -> None:
        """The Device Pack window closed: its preview pictures go."""
        from gremlin.device_pack import drop_preview

        drop_preview()

    def canUndoPackImport(self) -> bool:
        from gremlin.device_pack import can_undo_import

        return can_undo_import()


@ta.QmlElement
class HardwareProfile(QtCore.QObject):
    """Load / save a control.hardware JSON beside the Device Mapping Editor."""

    documentChanged = QtCore.Signal()
    pathChanged = QtCore.Signal()
    clipboardChanged = QtCore.Signal()
    recentColoursChanged = QtCore.Signal()
    # The profile's actions or modes changed: chip action labels are stale.
    profileLabelsChanged = QtCore.Signal()
    # A background export (saveAreaAsync) started or announced its result.
    exportingChanged = QtCore.Signal()
    # A background export is done, on the main thread: ok, and the Q19 text
    # when it failed ("" when it worked).
    areaSaved = QtCore.Signal(bool, str)
    # The export worker's result, queued to the main thread.
    _exportDone = QtCore.Signal(bool, str)
    # Device Pack: a background export (exportPackAsync) started or ended;
    # its result as JSON, on the main thread (08 S107).
    packExportingChanged = QtCore.Signal()
    packExported = QtCore.Signal(str)
    # The pack worker's result, queued to the main thread.
    _packDone = QtCore.Signal(str)

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._device_name = "VKBsim Gladiator EVO R"
        self._text = "{}"
        self._path = ""
        self._peek_photo = ""
        self._device_guid = ""
        # Which window's edit this object's pictures wait in: "" the Button
        # Map, "setup" Module Setup (store.edit_temp_dir's owner).
        self._owner = ""
        self._export_error = ""
        # Why the last template rename or export failed (07 S80).
        self._template_error = ""
        self._exporting = False
        self._exportDone.connect(
            self._export_done, QtCore.Qt.ConnectionType.QueuedConnection
        )
        # Through a weak reference: a closure holding self would be a cycle,
        # freed later by the cycle collector on whatever thread it runs.
        me = weakref.ref(self)
        self._pack = PackSlots(
            lambda: me()._device_guid if me() is not None else "",  # type: ignore[union-attr]
            lambda result: _call_if(me, lambda o: o._packDone.emit(result)),
            lambda: _call_if(me, lambda o: o.packExportingChanged.emit()),
        )
        self._packDone.connect(
            self._pack_done, QtCore.Qt.ConnectionType.QueuedConnection
        )
        # Counts clipboard changes, so Ctrl+V can tell a picture copied after
        # the last chip copy from an old one.
        self._clipboard_serial = 0
        clipboard = _clipboard()
        if clipboard is not None:
            clipboard.dataChanged.connect(self._clipboard_changed)
        # First: the generation is new before any card asks for its rows.
        _hook_profile_generation()
        # What drives what changed (profile, modes, actions, Logical Device,
        # OSC, Library Swap; pairing's one notice, D-01-OWNER-NOTICES):
        # the chips follow once the edits stop (07 S73), not on every key
        # typed.
        self._labels_timer = QtCore.QTimer(self)
        self._labels_timer.setSingleShot(True)
        self._labels_timer.setInterval(_LABELS_DELAY_MS)
        self._labels_timer.timeout.connect(self.profileLabelsChanged)
        signal.bindingsChanged.connect(self._bindings_changed)

    @QtCore.Slot()
    def _bindings_changed(self) -> None:
        self._labels_timer.start()

    @QtCore.Slot(str, str, bool, bool, result="QVariantMap")
    def actionLabels(
        self, guid: str, mode: str, prefer_description: bool, join_all: bool
    ) -> dict[str, str]:
        """What each control of a device does in a mode: {"btn:5": "Gear up"}."""
        from gremlin import shared_state
        from gremlin.ui.device_map_labels import action_labels

        return action_labels(
            shared_state.current_profile, guid, mode, prefer_description, join_all
        )

    @QtCore.Slot(result=list)
    def profileModes(self) -> list:
        """The loaded profile's modes, parents before their children."""
        from gremlin import shared_state
        from gremlin.ui.device_map_labels import mode_order

        return mode_order(shared_state.current_profile)

    @QtCore.Property(list, notify=recentColoursChanged)
    def recentColours(self) -> list:
        """Colours last applied in the editor, newest first (all devices)."""
        from gremlin.config import Configuration

        stored = Configuration().value(
            "global", "internal", "device-map-recent-colours"
        )
        return [str(c) for c in (stored or []) if _is_hex_colour(c)][:_recent_count()]

    @QtCore.Slot(str)
    def noteColour(self, hex_colour: str) -> None:
        """Puts a colour first in the recent colours (once, at most ten)."""
        from gremlin.config import Configuration

        colour = str(hex_colour or "").strip().upper()
        if not _is_hex_colour(colour):
            return
        recent = [c for c in self.recentColours if c.upper() != colour]
        recent = [colour, *recent][:_recent_count()]
        Configuration().set("global", "internal", "device-map-recent-colours", recent)
        self.recentColoursChanged.emit()

    @QtCore.Slot(QtCore.QObject, float, float, result=str)
    def colorAt(self, window: QtCore.QObject, x: float, y: float) -> str:
        """The colour on screen at a point of a window (the eyedropper)."""
        return color_at(window, x, y)

    @QtCore.Slot(QtGui.QImage, int, int, str, str, str, result=bool)
    def saveAreaAsync(
        self,
        image: QtGui.QImage,
        width: int,
        height: int,
        url: str,
        fmt: str,
        setup_json: str,
    ) -> bool:
        """Saves the print area (Print & Export) in the background (07 S101):
        image is RigRenderer's picture of it, written at width x height
        pixels; setup_json the paper for a PDF. Returns True at once and
        announces the result with areaSaved(ok, error) on the main thread.
        Returns False, starting nothing, while an export is running."""
        if self._exporting:
            return False
        self._exporting = True
        self._export_error = ""
        if not start_area_export(
            image, width, height, url, fmt, setup_json, self._exportDone.emit
        ):
            self._exporting = False
            return False
        self.exportingChanged.emit()
        return True

    @QtCore.Slot(bool, str)
    def _export_done(self, ok: bool, error: str) -> None:
        """The worker's result, on the main thread (queued)."""
        self._export_error = "" if ok else error
        self._exporting = False
        self.exportingChanged.emit()
        self.areaSaved.emit(ok, "" if ok else error)

    @QtCore.Property(bool, notify=exportingChanged)
    def exporting(self) -> bool:
        """An export started by saveAreaAsync has not announced its result."""
        return self._exporting

    @QtCore.Slot(result=str)
    def exportError(self) -> str:
        """Why the last export failed, naming the file ("" after one that
        worked)."""
        return self._export_error

    # --- printing (Print & Export > Print) ------------------------------------

    @QtCore.Slot(QtGui.QImage, int, int, str, str, result=bool)
    def printImage(
        self,
        image: QtGui.QImage,
        width: int,
        height: int,
        title: str,
        setup_json: str,
    ) -> bool:
        """Prints the print area: the printer dialog first (its paper,
        orientation and margins from Print & Export), then the area filling
        the space inside the margins. With no paper chosen it goes on the
        printer's own paper, turned to landscape when wider than tall."""
        return print_area(image, width, height, title, setup_json)

    @QtCore.Slot()
    def _clipboard_changed(self) -> None:
        self._clipboard_serial += 1
        self.clipboardChanged.emit()

    @QtCore.Property(int, notify=clipboardChanged)
    def clipboardSerial(self) -> int:
        return self._clipboard_serial

    @QtCore.Property(bool, notify=clipboardChanged)
    def clipboardHasImage(self) -> bool:
        """The clipboard holds a picture the Device Mapping Editor can paste: picture
        data, or picture files copied in Explorer."""
        return clipboard_has_image()

    @QtCore.Slot(str, result=list)
    def pasteClipboardPictures(self, device_name: str) -> list[str]:
        """The clipboard's pictures as layer pictures for the device: copied
        files first (each one), else the picture data. Stored paths."""
        there, files, image = clipboard_pictures()
        if not there:
            return []
        if files:
            return self.importPictureFiles([f.as_uri() for f in files], device_name)
        rel = self.savePastedImage(image, device_name)
        return [rel] if rel else []

    @QtCore.Slot(list, str, result=list)
    def importPictureFiles(self, urls: list, device_name: str) -> list[str]:
        """Copies dropped or pasted picture files in as layer pictures; skips
        anything that is not a picture file. Stored paths."""
        out: list[str] = []
        for path in _image_files(_as_urls(urls)):
            rel = self.copyOverlay(path.as_uri(), device_name)
            if rel:
                out.append(rel)
        return out

    @QtCore.Slot("QVariant", result=bool)
    def hasPictureFiles(self, urls: object) -> bool:
        """Some of these dropped URLs are picture files."""
        return bool(_image_files(_as_urls(urls)))

    @QtCore.Slot(str, result=float)
    def imageAspect(self, stored: str) -> float:
        """Width / height of a stored picture (1 when unknown)."""
        found = self._resolve_existing(stored)
        if not found:
            return 1.0
        width, height = _file_picture_size(found)
        if width <= 0 or height <= 0:
            return 1.0
        return width / height

    def savePastedImage(self, image: QtGui.QImage, device_name: str) -> str:
        """Keeps a pasted picture in the edit's temporary folder as
        pasted.png, pasted_1.png... (07 S62, S107): the device's folder gets
        it on Save. Its reference, or "" if none."""
        data = png_bytes(image)
        if data is None:
            return ""
        return self._stage(device_name, data, "pasted.png")

    # --- the device this object works on, and its edit (07 S107) -------------

    def _name(self, device_name: str = "") -> str:
        """The device a slot is about (this object's last one when "")."""
        name = " ".join(str(device_name or "").split())
        if name:
            self._device_name = name
        return self._device_name

    def _dir(self, device_name: str = "") -> Path:
        """The device's folder, by the store's one rule with the id this
        object was given (a stale id is filtered out there)."""
        return store.device_dir(self._name(device_name), self._device_guid)

    def _file_for(self, device_name: str) -> Path:
        return store.module_file(self._name(device_name), self._device_guid)

    def _editing(self, device_name: str = "", owner: str | None = None) -> bool:
        """An edit of the device is open (its temporary folder exists)."""
        temp = store.edit_temp_dir(
            self._name(device_name), self._device_guid,
            self._owner if owner is None else owner,
        )
        return (temp / store.STATE_FILE).is_file()

    def _staged(self, device_name: str = "") -> Path | None:
        """The edit's added/ folder (pictures waiting for Save), or None."""
        name = self._name(device_name)
        added = store.staged_dir(name, self._device_guid, self._owner)
        return added if added.is_dir() else None

    def _stage(self, device_name: str, src: Path | bytes, as_name: str) -> str:
        """A picture added during the edit, kept in its temporary folder
        until Save (07 S107). Its reference, or "" when it can't be kept."""
        name = self._name(device_name)
        try:
            ref = store.stage_picture(
                name, self._device_guid, src, as_name, self._owner
            )
        except OSError as exc:
            syslog.warning(f"Device map picture not kept for {name}: {exc}")
            return ""
        trace("SAVE", "Device Mapping Editor", "stage", ref, "ok")
        return ref

    def _resolve_existing(
        self, stored: str, base: Path | None = None, staged: Path | None = None
    ) -> Path | None:
        """The file of a stored picture: the edit's waiting pictures first,
        then the device's own folder (never another device's, 07 S11), or one
        of the program's own pictures. None when it is missing. (No stock
        photos ship, 07 Q12.) base: the device folder (this object's device,
        with its edit's pictures, when None)."""
        if base is None:
            base = self._dir()
            staged = self._staged()
        found = store.find_picture(base, stored, staged)
        if found is not None:
            return found
        s = (stored or "").strip().replace("\\", "/")
        if not s or s.startswith("file:") or Path(s).is_absolute():
            return None
        installed = _install_root() / s
        if installed.is_file():
            return installed
        return None

    def _own_refs(self, device_name: str, payload: dict) -> dict:
        """Points the document's pictures at the device's folder: every
        reference becomes "pictures/<file>". A picture from outside it (a
        file: URL, an absolute path, a program picture) is kept in the edit
        so Save copies it in; a missing one keeps its file name, shown as
        "Picture missing" in Edit (07 S108)."""
        name = self._name(device_name)
        base = self._dir(name)

        def own(found: Path) -> bool:
            places = [base / store.PICTURES]
            staged = self._staged(name)
            if staged is not None:
                places.append(staged)
            try:
                parent = found.parent.resolve()
                return any(parent == place.resolve() for place in places)
            except OSError:
                return False

        def fix(ref: object) -> str:
            text = str(ref or "").strip()
            if not text:
                return ""
            found = self._resolve_existing(text, base, self._staged(name))
            if found is None:
                plain = text.replace("\\", "/").split("?")[0].rstrip("/")
                tail = plain.rsplit("/", 1)[-1]
                return store.picture_ref(tail) if tail else ""
            if own(found):
                return store.picture_ref(found.name)
            return self._stage(name, found, found.name) or store.picture_ref(found.name)

        # A loop, not a recursive closure: a closure that calls itself is a
        # reference cycle holding self (through fix), so this object would
        # be freed later by the cycle collector, on whatever thread it runs
        # (the History thread), with its labels timer still registered on
        # the main thread: an access violation at the timer's next tick.
        stack: list[object] = [payload.get("nodes")]
        while stack:
            value = stack.pop()
            if isinstance(value, dict):
                if _is_picture(value):
                    value["src"] = fix(value.get("src"))
                    # Screen-only: the file's URL and its look's copy.
                    value.pop("srcUrl", None)
                    value.pop("lookUrl", None)
                stack.extend(value.values())
            elif isinstance(value, list):
                stack.extend(value)
        return payload

    @staticmethod
    def _rewrite_refs(value: object, moved: dict[str, str]) -> None:
        """Pictures named by moved's old references get the new ones."""
        if isinstance(value, dict):
            if _is_picture(value):
                new = moved.get(str(value["src"]).strip())
                if new:
                    value["src"] = new
                value.pop("srcUrl", None)
                value.pop("lookUrl", None)
            for inner in value.values():
                HardwareProfile._rewrite_refs(inner, moved)
        elif isinstance(value, list):
            for inner in value:
                HardwareProfile._rewrite_refs(inner, moved)

    def _stage_from(self, device_name: str, src_dir: Path, nodes: list) -> list:
        """A layout from another device or a template, its pictures kept in
        this device's edit (copied into its folder on Save, 07 S109)."""
        name = " ".join(str(device_name or "").split())
        if not name:
            return nodes
        self._name(name)
        refs = store.named_refs({"nodes": nodes})
        if not refs:
            return nodes
        try:
            moved = store.stage_copied(
                name, self._device_guid, src_dir, refs, self._owner
            )
        except OSError as exc:
            syslog.warning(f"Pictures of {src_dir} not copied for {name}: {exc}")
            moved = {}
        self._rewrite_refs(nodes, moved)
        return nodes

    @QtCore.Slot(result=str)
    def exportFolderUrl(self) -> str:
        return _export_dir().as_uri()

    @QtCore.Slot(str, result=str)
    def defaultExportUrl(self, device_name: str) -> str:
        return self._pack.defaultExportUrl(device_name)

    @QtCore.Slot(result=str)
    def packDevices(self) -> str:
        return self._pack.packDevices()

    @QtCore.Slot(str, str, result=str)
    def peekPackDeviceById(self, device_name: str, device_guid: str) -> str:
        return self._pack.peekPackDeviceById(device_name, device_guid)

    @QtCore.Slot(str, result=str)
    def peekPackZip(self, zip_url: str) -> str:
        return self._pack.peekPackZip(zip_url)

    @QtCore.Slot(str, str, str, result=str)
    def exportPack(self, device_name: str, dest_url: str, options: str) -> str:
        return self._pack.exportPack(device_name, dest_url, options)

    @QtCore.Slot(str, str, str, result=str)
    def exportPackAsync(self, device_name: str, dest_url: str, options: str) -> str:
        return self._pack.exportPackAsync(device_name, dest_url, options)

    @QtCore.Slot(str)
    def _pack_done(self, result: str) -> None:
        """The pack worker's result, on the main thread (queued)."""
        self._pack.pack_done()
        self.packExportingChanged.emit()
        self.packExported.emit(result)

    @QtCore.Property(bool, notify=packExportingChanged)
    def packExporting(self) -> bool:
        return self._pack.packExporting()

    @QtCore.Slot(str, str, str, result=str)
    def importPack(self, zip_url: str, target_name: str, selection: str) -> str:
        return self._pack.importPack(zip_url, target_name, selection)

    @QtCore.Slot(str, str, str, result=str)
    def previewPackImport(self, zip_url: str, target_name: str, selection: str) -> str:
        return self._pack.previewPackImport(zip_url, target_name, selection)

    @QtCore.Slot(result=str)
    @QtCore.Slot(bool, result=str)
    def undoPackImport(self, force: bool = False) -> str:
        return self._pack.undoPackImport(force)

    @QtCore.Slot()
    def keepPackImport(self) -> None:
        self._pack.keepPackImport()

    @QtCore.Slot()
    def dropPackPreview(self) -> None:
        self._pack.dropPackPreview()

    @QtCore.Slot(result=bool)
    def canUndoPackImport(self) -> bool:
        return self._pack.canUndoPackImport()

    @QtCore.Slot(str)
    def showFolder(self, folder_url: str) -> None:
        """Opens a folder in Explorer (Show Folder after Export)."""
        QtGui.QDesktopServices.openUrl(QtCore.QUrl(folder_url))

    @QtCore.Slot(str, result="QVariant")
    def chips(self, guid: str):
        return chips_for_guid(guid)

    @QtCore.Slot(str, result=str)
    def chipsKey(self, guid: str) -> str:
        """chips_key: the pool rows are read again only when it changes."""
        return chips_key(guid)

    @QtCore.Slot(str)
    def setDeviceGuid(self, guid: str) -> None:
        self._device_guid = str(guid or "")

    # --- the photo's look (Photo > Adjust photo) ---------------------------------

    @QtCore.Slot(str, "QVariant", result=str)
    def adjustedPhotoUrl(self, url: str, look: object) -> str:
        """A copy of a picture with its look applied (a picture layer's
        "look": bright and contrast -1..1, grey 0..1), kept in a cache
        beside the module files; "" when nothing is changed or the picture
        cannot be read."""
        return adjusted_photo_url(url, look)

    # --- layouts of other devices (Edit > Copy Device Map from Device) ---

    @QtCore.Slot(str, result=list)
    def savedLayouts(self, device_name: str) -> list:
        """Other devices' module files that hold a device map layout, as
        [{name, slug}] by name (slug: the device's folder name);
        device_name's own folder is left out."""
        own = self._dir(device_name) if device_name else None
        rows = []
        for path in store.module_files():
            folder = path.parent
            if own is not None and folder == own:
                continue
            doc = store.read_path(path)
            if not doc.get("nodes"):
                continue
            name = str(doc.get("device") or folder.name)
            rows.append({"name": name, "slug": folder.name})
        rows.sort(key=lambda row: row["name"].lower())
        return rows

    @staticmethod
    def _layout_dir(slug: str) -> Path | None:
        """Another device's folder by its folder name (savedLayouts' slug)."""
        text = str(slug or "")
        if not text or any(c in text for c in ("/", "\\", ":")) or text in (".", ".."):
            return None
        if text.lower() in store.RESERVED:
            return None
        path = store.folder() / text
        return path if path.is_dir() else None

    @QtCore.Slot(str, result=str)
    @QtCore.Slot(str, str, result=str)
    def layoutNodes(self, slug: str, device_name: str = "") -> str:
        """The layout (nodes) in another device's module file, as JSON text;
        "" when there is none. With device_name (Copy Device Map from
        Device), the pictures it uses wait in that device's edit and are
        copied into its folder on Save (07 S109)."""
        folder = self._layout_dir(slug)
        if folder is None:
            return ""
        nodes = store.read_path(store.module_file_in(folder)).get("nodes")
        if not isinstance(nodes, list) or not nodes:
            return ""
        return json.dumps(self._stage_from(device_name, folder, nodes))

    # --- layout templates (File > Templates; 07 S80, S110) -------------------
    # A template is its own folder: templates/<name>/template.json and the
    # pictures it uses in pictures/, shared as one ".gtemplate" file.

    @staticmethod
    def _template_dir(name: str) -> Path | None:
        if not str(name or "").strip():
            return None
        return store.template_dir(str(name).strip())

    def _template_file(self, name: str) -> Path | None:
        folder = self._template_dir(name)
        return folder / TEMPLATE_FILE if folder is not None else None

    @QtCore.Slot(result=list)
    def templates(self) -> list:
        """Saved layout templates by name: [{name, savedAt, count}]."""
        rows = []
        folder = store.templates_dir()
        found = sorted(folder.iterdir()) if folder.is_dir() else []
        for sub in found:
            doc = _read_template(sub / TEMPLATE_FILE) if sub.is_dir() else None
            if doc is None:
                continue
            rows.append({
                "name": str(doc.get("name") or sub.name),
                "savedAt": str(doc.get("savedAt") or ""),
                "count": len(doc["nodes"]),
            })
        rows.sort(key=lambda row: row["name"].lower())
        return rows

    @QtCore.Slot(str, result=bool)
    def templateExists(self, name: str) -> bool:
        path = self._template_file(name)
        return bool(path and path.is_file())

    @QtCore.Slot(str, str, str, result=bool)
    def saveTemplate(self, name: str, nodes_json: str, device_name: str) -> bool:
        """Saves a layout under a name, replacing a template of that name,
        with its own copies of the pictures it uses (07 S110)."""
        folder = self._template_dir(name)
        try:
            nodes = json.loads(nodes_json)
        except ValueError:
            return False
        if folder is None or not isinstance(nodes, list) or not nodes:
            return False
        dev = self._name(device_name)
        base = self._dir(dev)
        staged = self._staged(dev)
        pictures = folder / store.PICTURES
        kept: set[str] = set()
        moved: dict[str, str] = {}
        try:
            for ref in sorted(store.named_refs({"nodes": nodes})):
                src = self._resolve_existing(ref, base, staged)
                if src is None:
                    continue
                file_name = store.safe_picture_name(src.name, "picture.png")
                store.put_picture_at(pictures / file_name, src)
                kept.add(file_name.casefold())
                moved[ref] = store.picture_ref(file_name)
            self._rewrite_refs(nodes, moved)
            doc = {
                "kind": "device-map-template",
                "name": str(name).strip(),
                "device": dev,
                "savedAt": datetime.now().isoformat(timespec="seconds"),
                "nodes": nodes,
            }
            module_file.write_bytes(
                folder / TEMPLATE_FILE, json.dumps(doc, indent=1).encode("utf-8")
            )
        except OSError:
            return False
        # A replaced template's pictures it no longer uses go.
        if pictures.is_dir():
            for old in pictures.iterdir():
                if old.is_file() and old.name.casefold() not in kept:
                    try:
                        old.unlink()
                    except OSError:
                        pass
        return True

    @QtCore.Slot(str, result=str)
    @QtCore.Slot(str, str, result=str)
    def templateNodes(self, name: str, device_name: str = "") -> str:
        """A template's layout as JSON text ("" when there is none). With
        device_name (Apply Template), its pictures wait in that device's
        edit and are copied into its folder on Save (07 S109)."""
        path = self._template_file(name)
        doc = _read_template(path) if path else None
        if doc is None or path is None:
            return ""
        return json.dumps(self._stage_from(device_name, path.parent, doc["nodes"]))

    @QtCore.Slot(str, result="QVariantMap")
    def deviceControls(self, guid: str) -> dict:
        """The controls a device has, for "N chips are for controls this
        device does not have" (07 Q8): what it reports when connected, else
        its pool's controls. {"known": False} when nothing is known."""
        text = str(guid or "").strip()
        reported = store.connected_input_ids(text) if text else None
        if reported is not None:
            buttons, axes, hats = (sorted(ids) for ids in reported)
        else:
            rows = chips_for_guid(text) if text else []
            buttons = sorted({r["hwId"] for r in rows if r["kind"] == "btn"})
            axes = sorted({r["hwId"] for r in rows if r["kind"] == "axis"})
            hats = sorted({r["hwId"] for r in rows if r["kind"] == "hat"})
        known = bool(buttons or axes or hats)
        return {"known": known, "btn": buttons, "axis": axes, "hat": hats}

    @QtCore.Slot(str, result=bool)
    def deleteTemplate(self, name: str) -> bool:
        path = self._template_file(name)
        if not path or not path.is_file():
            return False
        try:
            shutil.rmtree(path.parent)
        except OSError:
            return False
        return True

    @QtCore.Slot(result=str)
    def templateError(self) -> str:
        """Why the last template rename or export failed: file, folder and
        reason ("" after one that worked, 07 S80)."""
        return self._template_error

    @QtCore.Slot(str, str, result=bool)
    def renameTemplate(self, name: str, new_name: str) -> bool:
        """Renames a template's folder and the name inside it."""
        lead = "Rename failed."
        self._template_error = ""
        path = self._template_file(name)
        target = self._template_file(new_name)
        doc = _read_template(path) if path else None
        if doc is None or path is None:
            self._template_error = _missing_template(lead, path, name)
            return False
        if target is None:
            self._template_error = _missing_template(lead, None, new_name)
            return False
        same = target.parent.name.casefold() == path.parent.name.casefold()
        if target.parent.exists() and not same:
            self._template_error = export_failure(
                target.parent, lead, "a template already has that name"
            )
            return False
        # The name is written first and the folder moved second, so a
        # failure at either step leaves the template as it was.
        old_name = doc.get("name")
        doc["name"] = str(new_name).strip()
        try:
            module_file.write_bytes(path, json.dumps(doc, indent=1).encode("utf-8"))
        except OSError:
            self._template_error = export_failure(
                path, lead, fallback=_TEMPLATE_FILE_PROBLEM
            )
            return False
        if target.parent.name != path.parent.name:
            try:
                os.rename(path.parent, target.parent)
            except OSError as exc:
                self._template_error = export_failure(
                    target.parent, lead, str(exc.strerror or exc)
                )
                doc["name"] = old_name
                try:
                    module_file.write_bytes(
                        path, json.dumps(doc, indent=1).encode("utf-8")
                    )
                except OSError:
                    pass  # the error above already names the folder
                return False
        return True

    @QtCore.Slot(str, str, result=bool)
    def exportTemplate(self, name: str, url: str) -> bool:
        """Writes a template and its pictures to one ".gtemplate" file to
        share (07 S80)."""
        from gremlin.modules import device_zip

        lead = "Export failed."
        self._template_error = ""
        path = self._template_file(name)
        if not path or _read_template(path) is None:
            self._template_error = _missing_template(lead, path, name)
            return False
        out = Path(to_local_path(url))
        if out.suffix.lower() != device_zip.GTEMPLATE_EXT:
            out = out.with_name(out.name + device_zip.GTEMPLATE_EXT)
        try:
            # The user's chosen folder must exist; the writer would make it.
            if not out.parent.is_dir():
                raise FileNotFoundError(str(out.parent))
            data = device_zip.build_gtemplate(str(name).strip())
            if not isinstance(data, (bytes, bytearray)):
                self._template_error = export_failure(out, lead, str(data))
                return False
            module_file.write_bytes(out, bytes(data))
        except OSError:
            self._template_error = export_failure(
                out, lead, fallback=_TEMPLATE_FILE_PROBLEM
            )
            return False
        return True

    @QtCore.Slot(str, result=str)
    def importTemplate(self, url: str) -> str:
        """Adds a shared ".gtemplate" file with its pictures; returns its
        name ("" when the file is not a template). A name already taken gets
        a number."""
        from gremlin.modules import device_zip

        try:
            name = device_zip.import_gtemplate(Path(to_local_path(url)))
        except Exception:  # noqa: BLE001 - any unreadable file is "not a template"
            syslog.exception(f"Template import of {url} failed")
            return ""
        return name if name and self.templateExists(name) else ""

    # --- recovery copies (Device Map Options > Recovery copies, 07 S32) ----

    def _recovery_file(self, device_name: str) -> Path:
        return store.recovery_path(self._name(device_name), self._device_guid)

    @QtCore.Slot(str, str, result=bool)
    def saveRecovery(self, device_name: str, payload: str) -> bool:
        """Keeps a copy of unsaved Device Mapping Editor edits in the device's folder,
        stamped with the time.

        payload is the editor's {nodes}. The module file is not
        touched; Save or Discard removes the copy.
        """
        try:
            doc = json.loads(payload)
        except ValueError:
            return False
        if not isinstance(doc, dict) or not isinstance(doc.get("nodes"), list):
            return False
        name = self._name(device_name)
        doc["device"] = name
        doc["savedAt"] = datetime.now().isoformat(timespec="seconds")
        try:
            store.ensure_device_dir(name, self._device_guid)
            module_file.write_bytes(
                self._recovery_file(name), json.dumps(doc).encode("utf-8")
            )
        except OSError:
            return False
        return True

    @QtCore.Slot(str, result=str)
    def loadRecovery(self, device_name: str) -> str:
        """The recovery copy for a device as JSON text, or "" when none."""
        path = self._recovery_file(device_name)
        try:
            text = path.read_text(encoding="utf-8")
            doc = json.loads(text)
        except (OSError, ValueError, RecursionError):
            return ""
        if not isinstance(doc, dict) or not isinstance(doc.get("nodes"), list):
            return ""
        return text

    @QtCore.Slot(str)
    def clearRecovery(self, device_name: str) -> None:
        try:
            self._recovery_file(device_name).unlink(missing_ok=True)
        except OSError:
            pass

    @QtCore.Slot(str, result=str)
    def load(self, device_name: str) -> str:
        name = self._name(device_name)
        path = self._file_for(name)
        self._path = str(path)
        self.pathChanged.emit()
        if path.is_file():
            text = store.read_text(path)
            # Not UTF-8 (damaged): shown empty; saving into it is refused.
            self._text = text if text is not None else ""
            state = "ok" if text is not None else "damaged"
            trace("READ", "Device Mapping Editor", "load", path, state)
        else:
            self._text = ""
            trace("READ", "Device Mapping Editor", "load", path, "missing")
        persist_log(
            f"Persist map load name={name!r} guid={self._device_guid!r} path={path} bytes={len(self._text)}"
        )
        self.documentChanged.emit()
        return self._text

    def _after_save(self, path: Path) -> None:
        self._path = str(path)
        self._text = store.read_text(path) or ""
        self.pathChanged.emit()
        self.documentChanged.emit()

    @QtCore.Slot(str, str, result=bool)
    def save(self, device_name: str, json_text: str) -> bool:
        name = self._name(device_name)
        path = self._file_for(name)
        try:
            payload = json.loads(json_text)
        except json.JSONDecodeError:
            return False
        if not isinstance(payload, dict):
            return False
        payload["kind"] = "control.hardware"
        payload["device"] = name
        payload["space"] = "world"
        payload.update(PAGE_SIZE)
        # The device image is not the editor's (07 S127): the file's own
        # key always stays, so an image set on Home while the editor was
        # open is not undone by this Save.
        payload.pop(store.DEVICE_IMAGE_KEY, None)
        # A damaged module file refuses the save before any picture moves
        # into the device; the edit stays open with its pictures (07 S12,
        # GL-079).
        reason = store.damage_of(path)
        if reason:
            trace("SAVE", "Device Mapping Editor", "save", path, "damaged")
            module_file.report_refused(module_file.ModuleFileDamaged(path, reason))
            return False
        # Every picture named "pictures/<file>"; one from outside the device
        # waits in the edit with the others (07 S107).
        packed = self._own_refs(name, payload)

        def change(doc: dict) -> None:
            # The Device Mapping Editor writes its own keys; everything else in the
            # file (claims, names, calibration, Appearance...) stays.
            for key, value in doc.items():
                packed.setdefault(key, value)
            if is_output_name(name):
                packed["direction"] = "dest"
            doc.clear()
            doc.update(packed)

        if self._editing(name):
            # The edit's pictures go into the device's folder, the map is
            # written and pictures nothing names go (07 S106, S107).
            error = store.commit_edit(
                name, self._device_guid, change, self._owner, "Device Mapping Editor"
            )
            if error:
                syslog.warning(f"Device Mapping Editor not written to {path}: {error}")
                return False
        else:
            try:
                store.ensure_device_dir(name, self._device_guid)
            except OSError as exc:
                syslog.warning(f"Device Mapping Editor not written to {path}: {exc}")
                return False
            if not _write_map(path, change):
                return False
            store.remove_unused_pictures(name, self._device_guid)
        path = self._file_for(name)
        kept = payload.get("claim") if isinstance(payload.get("claim"), dict) else {}
        persist_log(
            f"Persist map save name={name!r} guid={self._device_guid!r} path={path} "
            f"nodes={len(payload.get('nodes') or [])} "
            f"claimButtons={len(kept.get('buttons') or [])} "
            f"claimAxes={len(kept.get('axes') or [])}"
        )
        self._after_save(path)
        return True

    @QtCore.Slot(str, str, result=bool)
    def saveUi(self, device_name: str, json_text: str) -> bool:
        """Write only the ui block. Do not stamp page size or rewrite nodes.
        With no module file nothing is written: the ui block waits in the
        window until Save (07 S29, S96)."""
        name = self._name(device_name)
        path = self._file_for(name)
        try:
            incoming = json.loads(json_text)
        except json.JSONDecodeError:
            return False
        if not isinstance(incoming, dict) or not path.is_file():
            return False

        def change(doc: dict) -> None:
            doc["ui"] = incoming.get("ui", doc.get("ui") or {})

        if not _write_map(path, change):
            return False
        persist_log(f"Persist map ui name={name!r} guid={self._device_guid!r} path={path}")
        self._after_save(path)
        return True

    @QtCore.Slot(str, str, result=str)
    def copyOverlay(self, source_url: str, device_name: str) -> str:
        """Import Picture / a dropped file: the picture waits in the edit's
        temporary folder until Save (07 S62, S107). Its reference."""
        src = to_local_path(source_url)
        if not src.is_file():
            return ""
        ext = src.suffix.lower() or ".png"
        if ext not in _IMAGE_EXT:
            ext = ".png"
        as_name = store.safe_picture_name(src.stem + ext, src.name)
        return self._stage(device_name, src, as_name)

    def _local_image(self, source_url: str) -> Path | None:
        raw = str(source_url or "").strip().split("?")[0].split("#")[0]
        if not raw:
            return None
        try:
            if raw.startswith("file:"):
                local = QtCore.QUrl(raw).toLocalFile()
                src = Path(local) if local else Path()
            else:
                src = to_local_path(raw)
        except Exception:
            src = Path(raw)
        return src if src.is_file() else None

    @QtCore.Slot(str, str, result=str)
    def keepImage(self, device_name: str, source_url: str) -> str:
        """Module Setup's Add Image… / Change Image… on an input module: the
        picture waits in the window's edit as device-image.<ext> (a free
        name when that one is taken) until Save names it as the device image
        (03 S52); the device map is not touched. A damaged module file is
        refused before anything is kept (03 S64). Its reference, or ""."""
        src = self._local_image(source_url)
        if src is None:
            return ""
        name = self._name(device_name)
        path = self._file_for(name)
        reason = store.damage_of(path)
        if reason:
            trace("SAVE", "Configure Module", "keepImage", path, "damaged")
            module_file.report_refused(module_file.ModuleFileDamaged(path, reason))
            return ""
        rel = self._stage(name, src, store.device_image_name(src))
        if rel:
            persist_log(
                f"Persist device image name={name!r} guid={self._device_guid!r} "
                f"path={path} image={rel!r}"
            )
        return rel

    @QtCore.Slot(str, str, result=str)
    def keepPhoto(self, device_name: str, source_url: str) -> str:
        """Output Module Setup's Import Image (unchanged: the bottom
        background picture)."""
        return self.copyImage(source_url, device_name)

    @QtCore.Slot(str, str, result=str)
    def copyImage(self, source_url: str, device_name: str) -> str:
        """Choose Photo / Import Image: the picture waits in the edit's
        temporary folder as photo.<ext> (photo_<n>.<ext> when that name is
        taken), its reference for the window's Save (07 S40, S107). A
        damaged module file is refused before anything is kept (03 S64,
        GL-070). The device's own photo again is the same file (03 Q3)."""
        src = self._local_image(source_url)
        if src is None:
            return ""
        ext = src.suffix.lower() or ".jpg"
        if ext not in _IMAGE_EXT:
            ext = ".jpg"
        name = self._name(device_name)
        path = self._file_for(name)
        reason = store.damage_of(path)
        if reason:
            trace("SAVE", "Device Mapping Editor", "copyImage", path, "damaged")
            module_file.report_refused(module_file.ModuleFileDamaged(path, reason))
            return ""
        rel = self._stage(name, src, f"photo{ext}")
        if not rel:
            return ""
        # The module file's photo layer is written by the window's Save, not
        # here: nothing in the module file or History until Save (07 Q2).
        persist_log(
            f"Persist photo name={name!r} guid={self._device_guid!r} "
            f"path={path} image={rel!r}"
        )
        self._path = str(path)
        self.pathChanged.emit()
        self.documentChanged.emit()
        return rel

    # --- a missing picture (07 S108) ----------------------------------------

    @QtCore.Slot(str, str, result=str)
    def choosePictureFor(self, ref: str, url: str) -> str:
        """Choose Picture… on a missing picture: the chosen file waits in the
        edit like any added picture; the reference to put in place of ref
        ("" when it can't be kept)."""
        del ref  # the node keeps its place; only its file changes
        src = self._local_image(url)
        if src is None or src.suffix.lower() not in _IMAGE_EXT:
            return ""
        as_name = store.safe_picture_name(src.name, src.name)
        return self._stage(self._device_name, src, as_name)

    # --- the edit's temporary folder (07 S26 S36 S107) ----------------------
    # Pictures added in an edit (Choose Photo, Import Picture, Paste, a copied
    # map or template) wait in cache/edit[-<owner>]/<id key>/ until Save
    # (commit_edit); Cancel drops the folder, so nothing is left behind. The
    # device's folder is not touched until Save. owner: "" the Device Mapping Editor,
    # "setup" Module Setup.

    @QtCore.Slot(str, str)
    def beginEditFor(self, device_name: str, owner: str) -> None:
        """An edit starts (or goes on: one already open is kept)."""
        self._owner = str(owner or "")
        name = self._name(device_name)
        if self._editing(name):
            return
        try:
            store.begin_edit(name, self._device_guid, self._owner)
        except OSError as exc:
            syslog.warning(f"Edit of {name}: no temporary folder ({exc})")

    @QtCore.Slot(str, str, result=bool)
    def editActiveFor(self, device_name: str, owner: str) -> bool:
        return self._editing(device_name, str(owner or ""))

    @QtCore.Slot(str, result=bool)
    def cancelEdit(self, device_name: str) -> bool:
        return self.cancelEditFor(device_name, "")

    @QtCore.Slot(str, str, result=bool)
    def cancelEditFor(self, device_name: str, owner: str) -> bool:
        """Cancel, Discard or closing: the edit's temporary folder goes and
        with it every picture the edit added. True when there was one."""
        owner = str(owner or "")
        name = self._name(device_name)
        had = self._editing(name, owner)
        store.cancel_edit(name, self._device_guid, owner)
        if had:
            who = "Configure Module" if owner else "Device Mapping Editor"
            trace("SAVE", who, "cancelEdit", name, "ok")
        return had

    @QtCore.Slot(str, result=str)
    def recoverEdit(self, device_name: str) -> str:
        return self.recoverEditFor(device_name, "")

    @QtCore.Slot(str, str, result=str)
    def recoverEditFor(self, device_name: str, owner: str) -> str:
        """After a crash (the window opens): an edit with a recovery copy
        waiting is kept, any other is dropped, a Save cut short is put back
        (07 S36). store.recover_edit's word, "" when there was none."""
        name = self._name(device_name)
        return store.recover_edit(name, self._device_guid, str(owner or ""))

    @QtCore.Slot(str, str, result=str)
    def commitEditFor(self, device_name: str, owner: str) -> str:
        """Module Setup's Save or Delete File: whatever of its edit is left
        (saveClaim has already committed the pictures it names, 03 S52)
        is finished with no change of its own; pictures nothing names go.
        The error, or "". With no module file (Delete File) the edit is
        dropped."""
        owner = str(owner or "")
        name = self._name(device_name)
        if not self._editing(name, owner):
            return ""
        if not self._file_for(name).is_file():
            store.cancel_edit(name, self._device_guid, owner)
            return ""
        who = "Configure Module" if owner else "Device Mapping Editor"
        return store.commit_edit(
            name, self._device_guid, lambda _doc: False, owner, who
        )

    @QtCore.Slot(result=str)
    def imagesFolderUrl(self) -> str:
        """Where Choose Photo and Import Picture open: the last folder a
        picture was chosen from, else the user's Pictures folder. No folder
        is made, never in the program's own folder (07 Q13)."""
        return QtCore.QUrl.fromLocalFile(str(_picture_folder())).toString()

    @QtCore.Slot(str)
    def notePictureFolder(self, file_url: str) -> None:
        """A picture was chosen: its folder is where the next one opens."""
        try:
            folder = to_local_path(str(file_url or "")).parent
        except Exception:
            return
        if not folder.is_dir():
            return
        try:
            _picture_folder_config().set(*_PICTURE_FOLDER, str(folder))
        except Exception:
            persist_log(f"Persist picture folder failed folder={folder}")

    @QtCore.Slot(str, result=str)
    def imageUrl(self, stored: str) -> str:
        found = self._resolve_existing(stored)
        if found and found.is_file():
            return found.as_uri()
        s = (stored or "").strip().replace("\\", "/")
        if not s:
            return ""
        if s.startswith("file:") or s.startswith("qrc:"):
            return s
        return ""

    @QtCore.Slot(str, result=str)
    @QtCore.Slot(str, str, result=str)
    def profilePhotoUrl(self, device_name: str, guid: str | None = None) -> str:
        """The device's photo; with guid, for the device with that id (it
        becomes this object's device)."""
        if guid is not None:
            self.setDeviceGuid(guid)
        # Read only: asking for the photo doesn't change this object's
        # document (07 S11, GL-271). The saved map's photo, from the
        # device's own pictures/ only (never another device's).
        return self._photo_url(device_name, with_image=True)

    @QtCore.Slot(str, result=bool)
    def hasDeviceImage(self, device_name: str) -> bool:
        """The saved module file names a device image whose file is in the
        device's folder (03 S52): Module Setup's Change Image… / Remove
        Image."""
        base = self._dir(device_name)
        ref = store.device_image_ref(store.read_path(store.module_file_in(base)))
        return bool(ref) and store.find_picture(base, ref) is not None

    @QtCore.Slot(str, result=str)
    def generatedPhotoUrl(self, device_name: str) -> str:
        """The device's photo as it would be without its device image (07
        S127 from the second step): Module Setup's preview after a Remove
        Image that waits for Save."""
        return self._photo_url(device_name, with_image=False)

    def _photo_url(self, device_name: str, with_image: bool) -> str:
        # Read only: asking for the photo doesn't change this object's
        # document (07 S11, GL-271). The saved map's photo, from the
        # device's own pictures/ only (never another device's).
        base = self._dir(device_name)
        own = base / store.PICTURES
        doc = store.read_path(store.module_file_in(base))
        if not isinstance(doc, dict):
            doc = {}

        def exists(ref: str) -> bool:
            return store.find_picture(base, ref) is not None

        # The device image, else the device's background picture (07 S157),
        # else the bottom background picture while that is being made or
        # missing (07 S127). The background part is asked for even when the
        # image wins: the background picture is still made (07 S157).
        background = {k: v for k, v in doc.items() if k != store.DEVICE_IMAGE_KEY}
        generated = store.shown_photo_ref(background, exists)
        self._want_device_photo(device_name, base, doc, generated)
        ref = store.shown_photo_ref(doc, exists) if with_image else generated
        found = store.find_picture(base, ref) if ref else None
        if found is not None:
            try:
                if found.resolve().parent == own.resolve():
                    return found.as_uri() + f"?t={int(found.stat().st_mtime_ns)}"
            except OSError:
                pass
        # No photo: none, never another device's (07 S11; no stock photos
        # ship, 07 Q12).
        return ""

    def _want_device_photo(
        self, device_name: str, base: Path, doc: dict, shown: str
    ) -> None:
        """Asks for the device's background picture to be made again when
        it is missing or no longer matches the background (07 S157): the
        safety net for a write that sent no module-files notice."""
        made = shown == store.picture_ref(store.DEVICE_PHOTO)
        if made:
            stale = not store.device_photo_current(base, doc)
        else:
            # Outputs and the Logical Device get none (makes_device_photo);
            # a file left in their folder is removed by the maker.
            stale = (
                bool(store.visible_background(doc))
                and store.makes_device_photo(doc, base)
            ) or (
                store.device_photo_path(base).is_file()
            )
        if stale:
            from gremlin.ui import device_photo

            device_photo.want(device_name, self._device_guid)

    @QtCore.Slot(str, result="QVariant")
    def pictureSize(self, url: str) -> dict:
        """A picture's own size in pixels, {w, h}, from its file's header;
        {0, 0} when it can't be read (07 S83: what 100 % scale is set by)."""
        text = str(url or "").strip()
        if not text:
            return {"w": 0, "h": 0}
        if text.startswith("qrc:"):
            source = text[len("qrc"):]
            stamp = 0
        else:
            source = str(to_local_path(text))
            try:
                stamp = Path(source).stat().st_mtime_ns
            except (OSError, ValueError):
                return {"w": 0, "h": 0}
        key = (source, stamp)
        size = _PICTURE_SIZES.get(key)
        if size is None:
            if not text.startswith("qrc:"):
                size = _file_picture_size(Path(source))
            else:
                # A program resource (qrc:) is no file store.picture_size
                # can find, so Qt reads it.
                read = QtGui.QImageReader(source).size()
                ok = read.isValid() and read.width() > 0 and read.height() > 0
                size = (read.width(), read.height()) if ok else (0, 0)
            if len(_PICTURE_SIZES) >= _PICTURE_SIZE_CACHE:
                _PICTURE_SIZES.clear()
            _PICTURE_SIZES[key] = size
        return {"w": size[0], "h": size[1]}

    @QtCore.Property(str, notify=pathChanged)
    def path(self) -> str:
        return self._path

    @QtCore.Property(str, notify=documentChanged)
    def text(self) -> str:
        return self._text
