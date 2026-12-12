# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import json
from pathlib import Path

from PySide6 import QtCore, QtGui

from gremlin import (
    clock,
    config,
)
from gremlin.activity_log import trace
from gremlin.modules import hardware, ids, module_file, store
from gremlin.modules.claim import (
    read_claim,
)
from gremlin.modules.ids import guid_key
from gremlin.modules.registry import (
    is_gremlin_xbox_name,
    read_doc,
    vjoy_id_from_name,
)
from gremlin.signal import signal
from gremlin.types import PropertyType
from gremlin.ui.hardware_profile import (
    persist_log,
)

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1

# Built-in device rows; upper-case text as already written to module files.
KEYBOARD_GUID = str(ids.KEYBOARD).upper()
OSC_GUID = str(ids.OSC).upper()
XBOX_GUID = str(ids.XBOX).upper()
LOGICAL_GUID = str(ids.LOGICAL_DEVICE).upper()


def osc_friendly_key(uid: str) -> str:
    """Where an OSC input's friendly name is kept in OSC's claim: by its
    permanent uid (D-09-OSC-FILE point 2)."""
    return f"osc:{uid}"


# The window Module Setup's imports (and their Undo) belong to.
_IMPORT_WINDOW = "Configure Module"

_CFG_SECTION = "display"
_CFG_GROUP = "status"
_CFG_HIDDEN = "hidden-slugs"
_CFG_ORDER = "card-order"
_CFG_SHOW_STUBS = "show-stubs"
_CFG_SPLIT = "split-mode"
_CFG_COMPACT = "compact-view"
_CFG_SPLIT_RATIO = "split-ratio"
_CFG_STACKS = "card-stacks"
_CFG_SIZES = "card-sizes"
_CFG_KEPT_STUBS = "kept-stubs"


def _ensure_display_options() -> None:
    cfg = config.Configuration()

    def _reg(name, dtype, initial, desc, props=None, expose: bool = True) -> None:
        try:
            cfg.register(
                _CFG_SECTION,
                _CFG_GROUP,
                name,
                dtype,
                initial,
                desc,
                props or {},
                expose,
            )
        except Exception as exc:
            import logging
            logging.getLogger("system").warning("status option %s: %s", name, exc)

    _reg(_CFG_HIDDEN, PropertyType.String, "", "Ignored Status card slugs (comma separated).", expose=False)
    _reg(
        _CFG_SHOW_STUBS,
        PropertyType.Bool,
        True,
        "Show a card for each device without a module.",
    )
    _reg(_CFG_ORDER, PropertyType.String, "", "Status card order (comma separated slugs).", expose=False)
    _reg(
        _CFG_COMPACT,
        PropertyType.Bool,
        False,
        "Status compact cards: text only, no photo.",
    )
    _reg(
        _CFG_SPLIT,
        PropertyType.String,
        "none",
        "Status split: none, vertical, or horizontal.",
        expose=False,
    )
    _reg(
        _CFG_SPLIT_RATIO,
        PropertyType.Float,
        0.5,
        "Status splitter position (0.2–0.8).",
        {"min": 0.2, "max": 0.8},
        expose=False,
    )
    _reg(_CFG_STACKS, PropertyType.String, "", "Status card stacks (slug+slug|slug).", expose=False)
    _reg(_CFG_SIZES, PropertyType.String, "", "Status card sizes (slug=WxH).", expose=False)
    _reg(
        _CFG_KEPT_STUBS,
        PropertyType.String,
        "",
        "Devices kept visible as stubs after Delete Device.",
        expose=False,
    )


def _write_status(name: str, value) -> None:
    _ensure_display_options()
    try:
        config.Configuration().set(_CFG_SECTION, _CFG_GROUP, name, value)
    except Exception as exc:
        import logging
        logging.getLogger("system").warning("status save %s: %s", name, exc)


def _hidden_slugs() -> set[str]:
    _ensure_display_options()
    raw = str(config.Configuration().value(_CFG_SECTION, _CFG_GROUP, _CFG_HIDDEN) or "")
    return {p.strip() for p in raw.split(",") if p.strip()}


def _kept_stubs() -> set[str]:
    _ensure_display_options()
    raw = str(config.Configuration().value(_CFG_SECTION, _CFG_GROUP, _CFG_KEPT_STUBS) or "")
    return {p.strip() for p in raw.split(",") if p.strip()}


def _set_kept_stubs(slugs: set[str]) -> None:
    _write_status(_CFG_KEPT_STUBS, ",".join(sorted(slugs)))


def _remember_stub(slug: str) -> None:
    if not slug:
        return
    kept = _kept_stubs()
    if slug in kept:
        return
    kept.add(slug)
    _set_kept_stubs(kept)


def _show_unconfigured(
    slug: str, saved: bool, show_stubs: bool, kept: set[str], released: set[str]
) -> bool:
    """Whether a device's card shows. Reads only: a kept card whose device
    has a module again goes into released, written after the reload."""
    if saved:
        if slug in kept:
            released.add(slug)
        return True
    return show_stubs or slug in kept


def _set_hidden(slugs: set[str]) -> None:
    _ensure_display_options()
    _write_status(_CFG_HIDDEN, ",".join(sorted(slugs)))


def collect_bound_names(
    source_guid_to_name: dict[str, str],
    dest_vjoy_to_name: dict[int, str],
    xbox_name: str,
    maps: list[tuple[str, str, int]],
) -> tuple[dict[str, list[str]], dict[str, list[str]]]:
    """Group profile wires into unique device names per source GUID and dest key."""
    src_bound: dict[str, list[str]] = {}
    dest_bound: dict[str, list[str]] = {}

    def add(bucket: dict[str, list[str]], key: str, value: str) -> None:
        if not key or not value:
            return
        items = bucket.setdefault(key, [])
        if value not in items:
            items.append(value)

    for guid, kind, dest_id in maps:
        src_name = source_guid_to_name.get(guid, "")
        if kind == "xbox":
            dest_name = xbox_name or "Xbox 360 Controller"
            dest_key = "xbox"
        else:
            dest_name = dest_vjoy_to_name.get(int(dest_id), f"vJoy {dest_id}")
            dest_key = f"vjoy:{int(dest_id)}"
        add(src_bound, guid, dest_name)
        add(dest_bound, dest_key, src_name)
    return src_bound, dest_bound


def _profile_wire_maps() -> list[tuple[str, str, int]]:
    """(source guid key, "vjoy" | "xbox", vJoy id or pad) per Map to vJoy /
    Map to Xbox in the open profile: one gremlin.usages walk."""
    try:
        from gremlin import shared_state, usages
        from gremlin.pairing import map_refs

        profile = getattr(shared_state, "current_profile", None)
        if profile is None:
            return []
        refs = map_refs(list(usages.iter_usages(profile)))
    except Exception:
        return []
    return [
        (guid_key(ref.usage.device_guid), ref.target[0], int(ref.target[1]))
        for ref in refs
    ]


def _raw(row: object) -> str:
    """The card's device name as its module file and vJoy number know it;
    the shown name may be the user's own (10 S7)."""
    return str(getattr(row, "raw_name", "") or getattr(row, "name", "") or "")


def _shown(key: str, raw: str) -> str:
    """The user's name for the device, else its own (10 S7): the one owner,
    gremlin.device_aliases, as the device list and editors use."""
    from gremlin import device_aliases

    return device_aliases.display_name(key, raw) if key else raw


def apply_bound_targets(rows: list) -> None:
    guid_to_name = {
        guid_key(getattr(row, "guid", "")): getattr(row, "name", "")
        for row in rows
        if getattr(row, "direction", "") == "source"
    }
    vjoy_to_name: dict[int, str] = {}
    xbox_name = ""
    for row in rows:
        if getattr(row, "direction", "") != "dest":
            continue
        name = str(getattr(row, "name", "") or "")
        raw = _raw(row)
        tab = str(getattr(row, "tab", "") or "")
        if tab == "xbox" or is_gremlin_xbox_name(raw):
            xbox_name = name
            continue
        vjoy_id = vjoy_id_from_name(raw)
        if vjoy_id:
            vjoy_to_name[vjoy_id] = name
    src_bound, dest_bound = collect_bound_names(
        guid_to_name, vjoy_to_name, xbox_name, _profile_wire_maps()
    )
    for row in rows:
        direction = getattr(row, "direction", "")
        raw = _raw(row)
        tab = str(getattr(row, "tab", "") or "")
        if direction == "source":
            names = src_bound.get(guid_key(getattr(row, "guid", "")), [])
        elif tab == "xbox" or is_gremlin_xbox_name(raw):
            names = dest_bound.get("xbox", [])
        else:
            vjoy_id = vjoy_id_from_name(raw)
            names = dest_bound.get(f"vjoy:{vjoy_id}", []) if vjoy_id else []
        # Spaces kept in a module file's name ("EVO OT L  ") don't show.
        row.target = ", ".join(" ".join(str(n).split()) for n in names)


def _order_slugs() -> list[str]:
    _ensure_display_options()
    raw = str(config.Configuration().value(_CFG_SECTION, _CFG_GROUP, _CFG_ORDER) or "")
    return [p.strip() for p in raw.split(",") if p.strip()]


def _set_order(slugs: list[str]) -> None:
    _ensure_display_options()
    _write_status(_CFG_ORDER, ",".join(slugs))


def _merged_order(saved: list[str], showing: list[str]) -> list[str]:
    """The card order to save: the showing cards in their given order, and
    each saved card that isn't showing (a stick unplugged) kept in its saved
    place, so it comes back there. Showing cards new to the order go last."""
    here = set(showing)
    queue = iter(showing)
    out: list[str] = []
    for slug in dict.fromkeys(saved):
        if slug not in here:
            out.append(slug)
            continue
        out.append(next(queue))
    out.extend(queue)
    return out


def _renamed_cards(order: list[str], rows: list, hidden: set[str]) -> dict[str, str]:
    """Each renamed stick's old card key -> its new one. A card is named
    after its device; a renamed stick's folder (found by its id, 03 S130)
    still records the name it was saved under, which is its old card's.
    Only the folder holding this stick's id counts, and only an old card
    that isn't showing or hidden and a new one the order doesn't hold yet."""
    showing = {row.slug for row in rows}
    out: dict[str, str] = {}
    for row in rows:
        if row.direction != "source" or row.tab != "physical" or row.slug in order:
            continue
        if not row.guid:
            continue
        try:
            found = store.dir_of_id(row.guid)
            if found is None:
                continue
            doc = read_doc(store.module_file_in(found)) or {}
            saved_as = str(doc.get("boundName") or doc.get("device") or "")
            old = store.card_key(saved_as) if saved_as.strip() else ""
        except Exception:
            continue
        if not old or old == row.slug or old not in order:
            continue
        if old in showing or old in hidden or old in out:
            continue
        out[old] = row.slug
    return out


def _renamed_into_order(order: list[str], renamed: dict[str, str]) -> list[str]:
    """The card order with each renamed stick in its old card's place.
    Without this the old card's place stayed in the order for good and the
    stick went last."""
    return [renamed.get(slug, slug) for slug in order]


def _carry_renamed_layout(renamed: dict[str, str]) -> None:
    """A renamed stick keeps its old card's size and stack, as it keeps its
    place (_renamed_into_order). Written only when something moved."""
    if not renamed:
        return
    sizes = _sizes()
    moved = {renamed.get(slug, slug): dim for slug, dim in sizes.items()}
    for old, new in renamed.items():
        if old in sizes and new in sizes:
            moved[new] = sizes[new]
    if moved != sizes:
        _set_sizes(moved)
    _ensure_display_options()
    raw = str(config.Configuration().value(_CFG_SECTION, _CFG_GROUP, _CFG_STACKS) or "")
    parts = (part.split("+") for part in raw.split("|"))
    groups = [g for g in ([s.strip() for s in p if s.strip()] for p in parts) if g]
    carried = [[renamed.get(s, s) for s in g] for g in groups]
    if carried != groups:
        _write_status(_CFG_STACKS, "|".join("+".join(g) for g in carried))


def _sizes() -> dict[str, tuple[int, int]]:
    _ensure_display_options()
    raw = str(config.Configuration().value(_CFG_SECTION, _CFG_GROUP, _CFG_SIZES) or "")
    out: dict[str, tuple[int, int]] = {}
    for part in raw.split(","):
        part = part.strip()
        if "=" not in part or "x" not in part:
            continue
        slug, dim = part.split("=", 1)
        try:
            w_s, h_s = dim.lower().split("x", 1)
            w, h = int(w_s), int(h_s)
        except ValueError:
            continue
        if slug.strip() and w > 0 and h > 0:
            out[slug.strip()] = (w, h)
    return out


def _set_sizes(sizes: dict[str, tuple[int, int]]) -> None:
    packed = ",".join(f"{slug}={w}x{h}" for slug, (w, h) in sizes.items())
    _write_status(_CFG_SIZES, packed)


# Pictures Import Image takes as they are; anything else is saved as .jpg.
_PHOTO_EXT = (".png", ".jpg", ".jpeg", ".webp", ".bmp")


def _local_file(source: str) -> Path | None:
    """A picked file (a file: URL or a plain path) as a local path."""
    text = str(source or "").strip()
    if not text:
        return None
    url = QtCore.QUrl(text)
    path = Path(url.toLocalFile()) if url.isLocalFile() else Path(text)
    return path if path.is_file() else None


# Module Setup's edit (HardwareProfile.beginEditFor(name, "setup")).
_SETUP_EDIT = "setup"


def import_photo(device_name: str, guid: str, source: str) -> str:
    """The Logical Device card's Add/Change Image (03 S88), outside any
    edit: copies the picture into the device's own folder as
    pictures/photo.<ext> (any other photo.* there goes) and returns its
    reference for the device's photo (store.set_device_photo), or "" when nothing was
    copied. A damaged module file is refused before any picture is
    touched (03 S64). (Module Setup's Import Image keeps its picture in
    the window's edit instead: HardwareProfile.keepPhoto.)"""
    name = " ".join(str(device_name or "").split())
    src = _local_file(source)
    if not name or src is None:
        return ""
    path = store.module_file(name, guid)
    reason = store.damage_of(path)
    if reason:
        trace("SAVE", "Configure Module", "importImage", path, "damaged")
        module_file.report_refused(module_file.ModuleFileDamaged(path, reason))
        return ""
    ext = src.suffix.lower()
    if ext not in _PHOTO_EXT:
        ext = ".jpg"
    as_name = f"photo{ext}"
    dest = store.pictures_dir(name, guid) / as_name
    try:
        if dest.is_file() and dest.resolve() == src.resolve():
            return store.picture_ref(as_name)
    except OSError:
        return ""
    try:
        ref = store.put_picture(name, guid, src, as_name)
    except OSError as exc:
        _plog("import image failed", name=name, error=exc)
        trace("SAVE", "Configure Module", "importImage", dest, "error")
        return ""
    pictures = store.pictures_dir(name, guid)
    others = [p for p in pictures.glob("photo.*") if p.is_file() and p.name != as_name]
    try:
        store.remove_picture_files(others)
    except OSError:
        pass
    trace("SAVE", "Configure Module", "importImage", dest, "ok")
    return ref


# Home's Undo / Redo (01 S143, D-FIXLIST-B1 10): about 50 steps of the card
# layout, kept until the program closes; another profile clears them.
_HOME_STEPS = 50
_HOME_LAYOUT_KEYS = (_CFG_ORDER, _CFG_STACKS, _CFG_SIZES, _CFG_COMPACT, _CFG_SPLIT)


def _logical_picture() -> dict:
    """The Logical Device card's picture as Undo keeps it: its photo files
    (name -> bytes, so Undo of Remove Image brings the file back) and the
    bottom background picture node with its place in the map."""
    from gremlin import logical_device_file

    files: dict[str, bytes] = {}
    for path in store.photo_files("Logical Device", LOGICAL_GUID):
        try:
            files[path.name] = path.read_bytes()
        except OSError:
            continue
    doc = store.read_path(logical_device_file.path())
    ref = store.device_photo_ref(doc)
    node, index = None, 0
    nodes = doc.get("nodes")
    if ref and isinstance(nodes, list):
        for at, item in enumerate(nodes):
            if (
                store.is_background(item)
                and store.normal_ref(str(item.get("src") or "")) == ref
            ):
                node, index = json.loads(json.dumps(item)), at
                break
    return {"files": files, "node": node, "index": index}


def _put_logical_picture(saved: dict) -> None:
    """Puts the Logical Device card's picture back as _logical_picture()
    kept it. Raises OSError."""
    from gremlin import logical_device_file

    keep: dict[str, bytes] = saved.get("files") or {}
    for name, data in keep.items():
        dest = store.pictures_dir("Logical Device", LOGICAL_GUID) / name
        try:
            if dest.is_file() and dest.read_bytes() == data:
                continue
        except OSError:
            pass
        store.put_picture("Logical Device", LOGICAL_GUID, data, name)
    path = logical_device_file.path()
    node = saved.get("node")

    def change(doc: dict) -> None:
        store.set_device_photo(doc, "", path.parent)
        if node is not None:
            nodes = doc.setdefault("nodes", [])
            at = max(0, min(int(saved.get("index") or 0), len(nodes)))
            nodes.insert(at, json.loads(json.dumps(node)))

    store.update_path(path, change, "Home")
    now = store.photo_files("Logical Device", LOGICAL_GUID)
    _remove_pictures_soon([p for p in now if p.name not in keep])


def _remove_pictures_soon(paths: list[Path]) -> None:
    """Deletes picture files, waiting up to a second for one still open: the
    card's picture is read on another thread just after an Undo shows it,
    and Windows refuses to delete a file being read. Raises OSError."""
    deadline = clock.monotonic() + 1.0
    while True:
        try:
            store.remove_picture_files(paths)
            return
        except PermissionError:
            if clock.monotonic() > deadline:
                raise
            clock.sleep(0.025)


def _takes_image(row: ModuleRow) -> bool:
    """Input module cards (stick, Keyboard, OSC) have Add / Change / Remove
    Image for the device image (03 S88, D-03-DEVICE-IMAGE). Output cards
    have none; the Logical Device card keeps its own picture items."""
    return row.direction == "source" and row.slug != "logical"


def _image_state(device_name: str, guid: str) -> dict:
    """A device's image as Home Undo keeps it: the module file's
    reference and the image file's bytes (so Undo of Remove Image brings
    the file back)."""
    path = store.module_file(device_name, guid)
    doc = (read_doc(path) or {}) if path.is_file() else {}
    ref = store.normal_ref(store.device_image_ref(doc))
    files: dict[str, bytes] = {}
    found = store.find_picture(path.parent, ref) if ref else None
    if found is not None:
        try:
            files[found.name] = found.read_bytes()
        except OSError:
            pass
    return {"name": device_name, "guid": guid, "ref": ref, "files": files}


def _put_image_state(saved: dict) -> None:
    """Puts a device's image back as _image_state() kept it: its file, the
    module file's key (one write through the store, so History has it),
    and drops the image file the state doesn't name. Raises OSError."""
    name, guid = str(saved.get("name") or ""), str(saved.get("guid") or "")
    ref = str(saved.get("ref") or "")
    pictures = store.pictures_dir(name, guid)
    for file_name, data in (saved.get("files") or {}).items():
        dest = pictures / file_name
        try:
            if dest.is_file() and dest.read_bytes() == data:
                continue
        except OSError:
            pass
        store.put_picture_at(dest, data)
    path = store.module_file(name, guid)
    old: list[str] = []

    def change(doc: dict) -> object:
        old.append(store.normal_ref(store.device_image_ref(doc)))
        if old[0] == ref:
            return False
        if ref:
            doc[store.DEVICE_IMAGE_KEY] = ref
        else:
            doc.pop(store.DEVICE_IMAGE_KEY, None)
        return None

    store.update_path(path, change, "Home")
    if old and old[0] and old[0] != ref:
        gone = store.find_picture(path.parent, old[0])
        doc = read_doc(path) or {}
        named = {store.normal_ref(r) for r in store.named_refs(doc)}
        if gone is not None and old[0] not in named:
            _remove_pictures_soon([gone])


def _plog(action: str, **parts: object) -> None:
    detail = " ".join(f"{key}={value!r}" for key, value in parts.items())
    persist_log(f"Persist {action} {detail}")


def _clamp_size(w: int, h: int) -> tuple[int, int]:
    return (
        max(220, min(1080, int(w))),
        max(140, min(780, int(h))),
    )


def _show_stubs() -> bool:
    _ensure_display_options()
    return bool(config.Configuration().value(_CFG_SECTION, _CFG_GROUP, _CFG_SHOW_STUBS))


def _osc_address(guid: str, kind: str, hid: int) -> str:
    """An OSC input's address ("/fire"), its name when the user gave none;
    "" for any other device."""
    if guid_key(guid) != guid_key(ids.OSC):
        return ""
    try:
        from gremlin.modules.claim import type_of
        from gremlin.osc_persist import osc_address

        return osc_address(type_of(kind), hid)
    except Exception:  # noqa: BLE001 - no OSC rows: the plain name
        return ""


def _load_module_doc(device_name: str, guid: str = "") -> dict:
    """The device's module file, from the store ({} when missing or
    damaged). Pass the device's id: twins share a name (decision F4)."""
    path = store.module_file(device_name, guid)
    if not path.is_file():
        _plog("load miss", name=device_name, guid=guid, path=str(path))
        return {}
    # One reader for every module file: a damaged one (not UTF-8 too) reads
    # as {} here; it used to stop Home, the Run lists and the card polling.
    data = read_doc(path)
    if data is None:
        _plog("load bad", name=device_name, guid=guid, path=str(path))
        return {}
    claim = data.get("claim") if isinstance(data.get("claim"), dict) else {}
    _plog(
        "load",
        name=device_name,
        guid=guid,
        path=str(path),
        buttons=len(claim.get("buttons") or []),
        axes=len(claim.get("axes") or []),
        hats=len(claim.get("hats") or []),
        nodes=len(data.get("nodes") or []) if isinstance(data.get("nodes"), list) else 0,
        view="view" in data,
    )
    return data


_DEFAULT_VIEW = {
    "layout": "pads_meters_grid",
    "padAX": 1,
    "padAY": 2,
    "padBX": 4,
    "padBY": 5,
    "showPads": True,
    "showHats": True,
    "showMeters": True,
    "meterStyle": "vertical",
    "meterWidth": 22,
    "meters": [],
    "buttonStyle": "tile",
    "buttonSize": "medium",
    "buttonColumns": 12,
    "buttonWidth": 64,
    # Colors: "" follows Dark mode; a value is the user's own choice.
    "colorLive": "",
    "colorMeter": "",
    "colorPress": "",
    "colorScreen": "#00000000",
    "screenImage": "",
}


def _module_damage(device_name: str, guid: str = "") -> str:
    """Why the device's module file can't be read ("" when it is fine)."""
    return store.damage(device_name, guid)


def _device_connected(guid: str, name: str = "") -> bool:
    """Whether the device is plugged in now: one rule for the whole program
    (hardware.plugged_in, 03 S90a), by its id, never by its name; the name
    only marks a vJoy or Xbox output, which is always there."""
    return hardware.plugged_in(guid, name)


def _unplugged_reason(device_name: str) -> str:
    """Why Module Setup's Save is refused while the device is unplugged,
    whether it was unplugged before or after the setup opened (03 S46)."""
    return (
        f"Plug in {device_name or 'the device'} to change its setup. "
        "Nothing was saved."
    )


def _typing_in_a_text_box() -> bool:
    """True while a text box of this program has the keyboard focus (a
    friendly name being typed): those keys are text, not presses for
    Keyboard Module Setup (03 Q16). The keyboard hook sees every key."""
    if not isinstance(QtCore.QCoreApplication.instance(), QtGui.QGuiApplication):
        return False
    focus = QtGui.QGuiApplication.focusObject()
    if focus is None:
        return False
    return bool(focus.inherits("QQuickTextInput") or focus.inherits("QQuickTextEdit"))


def module_exists(device_name: str, guid: str = "") -> bool:
    """The device has a module file (pass its id: twins share a name)."""
    return store.exists(device_name, guid)


class ModuleRow:
    __slots__ = (
        "slug",
        "name",
        "raw_name",
        "guid",
        "direction",
        "status",
        "bus",
        "buttons",
        "axes",
        "hats",
        "photo",
        "is_stub",
        "is_module",
        "tab",
        "target",
        "vid",
        "pid",
        "last_friendly",
        "last_hardware",
        "damaged",
        "name_key",
        "vjoy_id",
        "cant_send_count",
        "cant_send_tip",
        "has_image",
    )

    def __init__(self) -> None:
        self.slug = ""
        # The shown name: the user's name for the device, else raw_name
        # (10 S7, D-01-OWNER-NOTICES 2a). raw_name names its module file.
        self.name = ""
        self.raw_name = ""
        # The key its user-given name is kept under (device id, or
        # "keyboard", "osc", "xbox", "logical").
        self.name_key = ""
        self.guid = ""
        self.direction = "source"
        self.status = "Stub"
        # Why the device's module file can't be read ("" when it is fine).
        self.damaged = ""
        self.bus = "DirectInput"
        self.buttons = 0
        self.axes = 0
        self.hats = 0
        self.photo = ""
        self.is_stub = True
        self.is_module = False
        self.tab = "physical"
        self.target = ""
        self.vid = ""
        self.pid = ""
        self.last_friendly = ""
        self.last_hardware = ""
        # The vJoy number of a vJoy card (0: any other card).
        self.vjoy_id = 0
        # Its Map to vJoy bindings that can't be sent (D-05-CANT-SEND).
        self.cant_send_count = 0
        self.cant_send_tip = ""
        # An input card's device has a device image (D-03-DEVICE-IMAGE).
        self.has_image = False


_DAMAGED_STATUS = "Module file damaged – inputs blocked"

# A card's can't-be-sent tip lists this many bindings, then "… and n more".
_CANT_SEND_TIP_LIMIT = 10


def cant_send_line(count: int) -> str:
    """The card's red line (glossary): "" when every binding can be sent."""
    if count <= 0:
        return ""
    return f"⚠ {count} binding output{'' if count == 1 else 's'} not found"


def cant_send_tip(items: list[dict]) -> str:
    """The first ten as "<input> (<mode>) → <text>", then "… and n more"."""
    lines = [
        f"{item.get('input_label', '')} ({item.get('mode', '')})"
        f" → {item.get('text', '')}"
        for item in items[:_CANT_SEND_TIP_LIMIT]
    ]
    if len(items) > _CANT_SEND_TIP_LIMIT:
        lines.append(f"… and {len(items) - _CANT_SEND_TIP_LIMIT} more")
    return "\n".join(lines)


def apply_cant_send(rows: list) -> list[int]:
    """Sets each card's can't-be-sent count and tip from the profile's Map
    to vJoy bindings, by the binding's source device id (D-05-CANT-SEND).
    Returns the indexes of the cards that changed."""
    from gremlin.modules.output import cant_send_bindings

    groups: dict[str, list[dict]] = {}
    for item in cant_send_bindings():
        groups.setdefault(guid_key(item.get("device_guid")), []).append(item)
    changed: list[int] = []
    for idx, row in enumerate(rows):
        items = groups.get(guid_key(row.guid), []) if row.direction == "source" else []
        count, tip = len(items), cant_send_tip(items)
        if (count, tip) != (row.cant_send_count, row.cant_send_tip):
            row.cant_send_count, row.cant_send_tip = count, tip
            changed.append(idx)
    return changed


def _card_status(row: ModuleRow) -> str:
    """A card's status, one rule for a full reload and a refresh in place:
    damaged, a vJoy another program holds (03 S34), or what the card is."""
    if row.damaged:
        return _DAMAGED_STATUS
    if row.direction == "dest":
        if row.vjoy_id:
            from gremlin.modules.output import vjoy_in_use_elsewhere

            if vjoy_in_use_elsewhere(row.vjoy_id):
                return "In use by another program"
        return "Virtual"
    return "Connected" if row.is_module else "Stub"


def _set_claimed_counts(row: ModuleRow, doc: dict | None) -> None:
    """A card with a module file shows its claimed counts, 0 for a kind
    with nothing claimed (03 S78, Q8)."""
    claim = read_claim(doc or {})
    row.buttons = len(claim["buttons"])
    row.axes = len(claim["axes"])
    row.hats = len(claim["hats"])


def reset_all_card_sizes() -> None:
    """Back to the default size for every card. Home cards follow on configChanged."""
    _set_sizes({})
    signal.configChanged.emit()


# The keys the Device Mapping Editor writes as its map (its "ui" block is saved on its
# own and is not part of an edit).
# The device's photo is the bottom background layer in "nodes" (07 S127).
_MAP_KEYS = ("nodes",)


def map_parts(device_name: str, guid: str = "") -> str:
    """The map parts of the device's module file (map and photo) as one
    string: it changes when another window changes them (07 Q6). "" when
    the file is missing or damaged."""
    if not device_name:
        return ""
    doc = store.read(device_name, guid)
    if not doc:
        return ""
    return json.dumps({key: doc.get(key) for key in _MAP_KEYS}, sort_keys=True)
