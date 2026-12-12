# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import hashlib
import json
import logging
import os
import sys
from pathlib import Path
from typing import Callable

from PySide6 import (
    QtCore,
    QtGui,
    QtQuick,
)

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
    try:
        px = int(x * ratio)
        py = int(y * ratio)
    except (ValueError, OverflowError):
        return ""  # not a number, or infinite: no pixel there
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
    from gremlin import test_api

    if test_api.enabled():
        # Test mode (13 S48): no dialog; the queued answer prints to that PDF
        # file, or cancels (as no answer does).
        answer = test_api.take_dialog_answer("print")
        if answer is None:
            return False
        printer.setOutputFormat(QtPrintSupport.QPrinter.OutputFormat.PdfFormat)
        printer.setOutputFileName(answer)
        return print_image(printer, page)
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
    """A stored picture's file in another device's folder (the Device Pack):
    the device's own pictures, else one of the program's (what the Python
    HardwareProfile's _resolve_existing did for that folder, no edit)."""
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


# HardwareProfile, the QML object over these rules, is Rust (Gremlin.Backend,
# native/crates/ui/src/hardware_profile_model.rs, H23); its frozen copy is
# native/crates/ui/src/device_map/testdata/frozen_hardware_profile.py.

# The Device Mapping Editor's window (qml/DialogDeviceMappingEditor.qml) lists its devices
# with the Rust ViewerDeviceModel, whose Python backend is installed here, wherever this
# module is imported, so every page and test that loads that QML has it (installing
# again, as the app does at start-up, replaces the backend).
# TEMP (TMP-6): removed at J3 (the switch); hybrid install call
from gremlin.ui import rust_install  # noqa: E402

rust_install.install_viewer()
