# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""TEMP (TMP-60): removed at J3 (the switch); the model checks stay here, the
Module Setup window cases moved to test/parity_ui/test_device_image.py.

Module Setup's Device Image and the device's photo (D-03-DEVICE-IMAGE;
03 S52, 07 S127, 08 S107).

An input module's Add Image… / Change Image… / Remove Image in Module Setup
wait in the window's edit until Save and set or drop the module file's
deviceImage; the device map is not touched. The device's photo is the
device image first; an unnamed pictures/photo.* is never shown. The Device
Mapping Editor's Save never writes the device image key. Export's preview
shows the shown photo, not the bottom background picture.
"""

from __future__ import annotations

import json
import pathlib
import sys

import pytest
import rust_device_map  # pyright: ignore[reportMissingImports]  (test/)
from rust_device_pack import DevicePackModel  # pyright: ignore[reportMissingImports]

from gremlin.modules import module_file, store
from gremlin.ui import device_photo
from test.unit._device_folders import put_module

sys.path.append(str(pathlib.Path(__file__).parent.parent))

_ROOT = pathlib.Path(__file__).parents[2]
_PNG = b"\x89PNG\r\n\x1a\n" + b"\x03" * 24
_JPG = b"\xff\xd8\xff\xe0" + b"\x01" * 32 + b"\xff\xd9"
_BG = {
    "id": "bg",
    "kind": "draw",
    "shape": "image",
    "plane": "background",
    "src": "pictures/photo.jpg",
}


@pytest.fixture
def maps(monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path) -> pathlib.Path:
    modules = tmp_path / "modules"
    modules.mkdir()
    monkeypatch.setattr(store, "folder", lambda: modules)
    # Asking for the photo may ask for the background picture to be made.
    wanted: list = []
    monkeypatch.setattr(device_photo, "want", lambda *a, **k: wanted.append(a))
    return modules


def _stick(maps: pathlib.Path, doc: dict, pictures: dict[str, bytes]) -> pathlib.Path:
    path = put_module(
        maps, "Stick R", {"device": "Stick R", "direction": "source", **doc}
    )
    (path.parent / "pictures").mkdir(exist_ok=True)
    for name, data in pictures.items():
        (path.parent / "pictures" / name).write_bytes(data)
    return path


def _file(url: str) -> str:
    return url.split("?")[0].rsplit("/", 1)[-1]


def test_the_photo_is_the_device_image_and_without_it_the_background(
    maps: pathlib.Path,
) -> None:
    _stick(
        maps,
        {"nodes": [_BG], "deviceImage": "pictures/device-image.png"},
        {"photo.jpg": _JPG, "device-image.png": _PNG},
    )
    hw = rust_device_map.HardwareProfile()
    assert _file(hw.profilePhotoUrl("Stick R")) == "device-image.png"
    assert hw.hasDeviceImage("Stick R")
    # Remove Image's preview in Module Setup: the photo without the image.
    assert _file(hw.generatedPhotoUrl("Stick R")) == "photo.jpg"


def test_an_unnamed_old_photo_file_is_not_shown(maps: pathlib.Path) -> None:
    # Old: profilePhotoUrl fell back to any pictures/photo.* by glob.
    _stick(maps, {"nodes": []}, {"photo.jpg": _JPG})
    hw = rust_device_map.HardwareProfile()
    assert hw.profilePhotoUrl("Stick R") == ""
    assert not hw.hasDeviceImage("Stick R")


def test_a_named_image_whose_file_is_gone_is_not_an_image(maps: pathlib.Path) -> None:
    _stick(
        maps,
        {"nodes": [_BG], "deviceImage": "pictures/device-image.png"},
        {"photo.jpg": _JPG},
    )
    hw = rust_device_map.HardwareProfile()
    assert not hw.hasDeviceImage("Stick R")
    assert _file(hw.profilePhotoUrl("Stick R")) == "photo.jpg"


def test_keep_image_waits_in_the_edit_as_device_image(maps: pathlib.Path) -> None:
    path = _stick(maps, {"nodes": [_BG]}, {"photo.jpg": _JPG})
    pick = maps.parent / "pick" / "shot.png"
    pick.parent.mkdir()
    pick.write_bytes(_PNG)
    hw = rust_device_map.HardwareProfile()
    hw.beginEditFor("Stick R", "setup")
    ref = hw.keepImage("Stick R", pick.as_uri())
    assert ref == "pictures/device-image.png"
    # The device's folder is untouched until Save (07 S107).
    assert sorted(p.name for p in (path.parent / "pictures").iterdir()) == ["photo.jpg"]
    assert hw.imageUrl(ref).startswith("file:")
    hw.cancelEditFor("Stick R", "setup")
    assert not (path.parent / "pictures" / "device-image.png").exists()


def test_keep_image_refuses_a_damaged_module_file(
    maps: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    put_module(maps, "Stick R", "{ damaged")
    told: list = []
    monkeypatch.setattr(module_file, "report_refused", lambda d: told.append(d))
    pick = maps.parent / "shot.png"
    pick.write_bytes(_PNG)
    hw = rust_device_map.HardwareProfile()
    hw.beginEditFor("Stick R", "setup")
    assert hw.keepImage("Stick R", pick.as_uri()) == ""
    hw.cancelEditFor("Stick R", "setup")
    assert len(told) == 1


@pytest.mark.parametrize(
    ("on_disk", "in_editor", "kept"),
    [
        # Removed on Home while the editor was open: its Save doesn't bring
        # it back.
        (None, "pictures/device-image.png", None),
        # Changed on Home while the editor was open: the new one stays.
        ("pictures/device-image_1.png", "pictures/device-image.png",
         "pictures/device-image_1.png"),
        ("pictures/device-image.png", None, "pictures/device-image.png"),
    ],
)
def test_the_editors_save_never_writes_the_device_image(
    maps: pathlib.Path, on_disk: str | None, in_editor: str | None, kept: str | None
) -> None:
    doc: dict = {"nodes": [_BG]}
    if on_disk:
        doc["deviceImage"] = on_disk
    path = _stick(
        maps,
        doc,
        {"photo.jpg": _JPG, "device-image.png": _PNG, "device-image_1.png": _PNG},
    )
    payload: dict = {"kind": "control.hardware", "device": "Stick R", "nodes": [_BG]}
    if in_editor:
        payload["deviceImage"] = in_editor
    assert rust_device_map.HardwareProfile().save("Stick R", json.dumps(payload))
    saved = json.loads(path.read_text(encoding="utf-8"))
    assert saved.get("deviceImage") == kept


def test_export_preview_shows_the_device_image(maps: pathlib.Path) -> None:
    # Old: the bottom background picture (08 S107 gap).
    _stick(
        maps,
        {"nodes": [_BG], "deviceImage": "pictures/device-image.png"},
        {"photo.jpg": _JPG, "device-image.png": _PNG},
    )
    peek = json.loads(
        DevicePackModel().peekPackDeviceById("Stick R", "")
    )
    assert peek["ok"], peek
    assert _file(peek["photoUrl"]) == "device-image.png"


def test_module_setup_finishing_its_edit_sets_no_background_picture(
    maps: pathlib.Path,
) -> None:
    # Old: commitEditFor made an Import Image's picture the bottom
    # background picture; saveClaim is the one writer now.
    path = _stick(maps, {"nodes": []}, {})
    pick = maps.parent / "shot.png"
    pick.write_bytes(_PNG)
    hw = rust_device_map.HardwareProfile()
    hw.beginEditFor("Stick R", "setup")
    assert hw.copyImage(pick.as_uri(), "Stick R")
    assert hw.commitEditFor("Stick R", "setup") == ""
    saved = json.loads(path.read_text(encoding="utf-8"))
    assert saved["nodes"] == []
    assert store.device_photo_ref(saved) == ""
