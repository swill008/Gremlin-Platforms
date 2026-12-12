# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Stage 1 safety net: History, Device Pack and the Auto Mapping Tool (page 08).

Covers gap-list section 1 items GL-022 (History: entries read while the
writer runs, the first save's pictures, Save As, restore into a deleted
mode, a setting that no longer exists, Show, Search and the editors'
filters: 08 S7, S23, S29, S31, S42, S44), GL-023 (Device Pack: exportPack's
checks, import onto a damaged file, a wire import failing partway, Undo
Import after a later save or with another profile open, vJoy sizes, a bad
wires.json or output file, an empty selection: 08 S57, S78, S79, S83, Q5,
Q18), GL-024 (Delete Device's "Save a copy" pack: written, read back,
refused, imported back: 08 S86, S89) and GL-025 (Auto Mapping Tool: Combine with
more inputs than outputs, Overwrite with nested actions, twin sticks, Also
claim with an output file that can't be written: 08 S91, S93, S95, Q7, Q9).

Tests that pass lock in today's behaviour where it matches the spec. Known
gaps are strict xfails named by their gap-list id, so each flips when it is
fixed: GL-031, GL-072, GL-082, GL-099, GL-143, GL-187, GL-188, GL-189,
GL-191, GL-194.
"""

from __future__ import annotations

import json
import re
import uuid
import zipfile
from collections.abc import Iterator
from pathlib import Path

import pytest
import rust_history as history_model  # pyright: ignore[reportMissingImports]  (test/)
import rust_modules  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore
from rust_device_pack import DevicePackModel  # pyright: ignore[reportMissingImports]

from gremlin import (
    config,
    device_initialization,
    device_pack,
    history,
    history_restore,
    plugin_manager,
    shared_state,
)
from gremlin import device_library as library
from gremlin.auto_mapping_tool import AutoMappingTool, AutoMappingToolOptions
from gremlin.modules import module_file, store
from gremlin.profile import DeviceInfo, Profile
from gremlin.types import InputType, PropertyType
from gremlin.ui import hardware_profile
from test.unit import test_stage1_modules, test_twin_devices
from test.unit._device_folders import (
    ensure_dir,
    module_path,
    picture_file,
    put_picture,
)
from test.unit._gmap_files import write_gmap
from test.unit.test_stage1_modules import (
    _OTHER,
    map_button,
    mapped,
    settle_history,
    stick_doc,
    stick_guid,
    stick_uid,
    vjoy_doc,
    write_module,
)
from test.unit.test_twin_devices import _first_guid, _twin_guid

# The shared fixtures: Qt's application, the modules folder, twin sticks.
_app = test_stage1_modules._app
folder = test_stage1_modules.folder
twins = test_twin_devices.twins

_ROOT = Path(__file__).resolve().parents[2]


def _url(path: Path) -> str:
    return QtCore.QUrl.fromLocalFile(str(path)).toString()


def new_profile(monkeypatch: pytest.MonkeyPatch, path: Path | None = None) -> Profile:
    """A new profile, open as the current one (put back afterwards)."""
    profile = Profile()
    profile.device_database.devices[stick_uid()] = DeviceInfo(stick_uid(), "pJoy Pro")
    profile.device_database.devices[_OTHER] = DeviceInfo(_OTHER, "Gone Stick")
    if path is not None:
        profile.fpath = path
    monkeypatch.setattr(shared_state, "current_profile", profile)
    return profile


def nested_map(profile: Profile, uid: uuid.UUID, button: int, out: int) -> None:
    """Button -> Tempo -> Map to vJoy (vJoy 1, button out)."""
    manager = plugin_manager.PluginManager()
    action = manager.create_instance("Map to vJoy", InputType.JoystickButton)
    action.vjoy_device_id = 1
    action.vjoy_input_id = out
    action.vjoy_input_type = InputType.JoystickButton
    tempo = manager.create_instance("Tempo", InputType.JoystickButton)
    tempo.insert_action(action, "short")
    item = profile.get_input_item(
        uid, InputType.JoystickButton, button, "Default", create_if_missing=True
    )
    assert item is not None
    root = item.add_item_binding().root_action
    assert root is not None
    root.insert_action(tempo, "children")


def vjoy_targets(profile: Profile) -> list[tuple[int, int]]:
    """(vJoy, button) of every Map to vJoy in the profile, nested ones too."""
    found = []
    for action in profile.library._actions.values():
        if getattr(action, "tag", "") == "map-to-vjoy":
            found.append(
                (getattr(action, "vjoy_device_id"), getattr(action, "vjoy_input_id"))
            )
    return sorted(found)


# --- GL-022: History -------------------------------------------------------------


def test_reading_history_while_the_writer_works_keeps_its_work_on_the_writer(
    folder: Path,
) -> None:
    """S23: comparing a save runs on the History writer; the History window
    opening (UI thread) waits for it and reads what it wrote."""
    _busy_profile_save(folder)
    history.record("settings", "Changed an option", {}, 1, 2)
    found = history.entries()  # the History window opening (UI thread)
    titles = [e["title"] for e in found]
    assert "Changed an option" in titles
    assert any(t.startswith("Saved busy.xml (120 inputs") for t in titles)
    settle_history()


def _busy_profile_save(folder: Path) -> None:
    """Queues a profile save with many inputs: the writer is busy comparing it
    for a while (what an earlier save does)."""
    from gremlin import history_profile

    inputs = "".join(
        f"<input><device-id>{{00000000-0000-0000-0000-{i:012d}}}</device-id>"
        f"<input-type>button</input-type><input-id>{i}</input-id>"
        "<mode>Default</mode></input>"
        for i in range(120)
    )
    history_profile.record_save(
        folder / "busy.xml",
        "<profile><inputs/></profile>",
        f"<profile><inputs>{inputs}</inputs></profile>",
    )


def _photo_node(ref: str) -> dict:
    """The device photo: the bottom background picture layer (07 S127)."""
    return {"shape": "image", "plane": "background", "src": ref}


def test_a_saves_before_picture_is_the_picture_it_had(folder: Path) -> None:
    put_picture(folder, "pJoy Pro", "photo.png", b"old photo", stick_guid())
    photo = picture_file(folder, "pJoy Pro", "photo.png", stick_guid())
    path = write_module(
        folder, "pjoy_pro", stick_doc(nodes=[_photo_node("pictures/photo.png")])
    )
    _busy_profile_save(folder)  # the writer is busy with an earlier save
    doc = stick_doc(
        nodes=[_photo_node("pictures/photo.png")],
        calibration={"1": [0, 1, 2, 3, True]},
    )
    module_file.write_json(path, doc)
    photo.write_bytes(b"new photo")  # the next save's picture
    settle_history()
    entry = history.entries("modules")[0]
    assert entry["title"] == "Saved pJoy Pro: calibration"
    # S8: the file before the save, with the pictures it had.
    # (the device's background picture, 07 S157, is named too: pick by ref)
    named = {p["ref"]: p["keptFile"] for p in entry["before"]["pictures"]}
    kept = history.kept_file(named["pictures/photo.png"])
    assert kept is not None and kept.read_bytes() == b"old photo"


def test_save_as_is_recorded_under_the_new_file(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    profile = new_profile(monkeypatch)
    first, second = tmp_path / "first.xml", tmp_path / "second.xml"
    map_button(profile, stick_uid(), 1, 1)
    profile.to_xml(first)
    first_text = profile._saved_snapshot
    map_button(profile, stick_uid(), 2, 2)
    profile.to_xml(second)  # File > Save As
    settle_history()
    save = next(
        e
        for e in history.entries("profile")
        if e["kind"] == "profile" and e["subject"]["profile"] == str(second)
    )
    # S7: under the new file, with the old file's text as "before".
    from gremlin import history_profile

    assert save["title"].startswith("Saved second.xml")
    assert history_profile.unpack_text(save["before"]["packed"]) == first_text


def test_an_input_restore_into_a_deleted_mode_is_refused(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    path = tmp_path / "p.xml"
    profile = new_profile(monkeypatch, path)
    profile.modes.add_mode("Combat")
    map_button(profile, stick_uid(), 1, 1, "Combat")
    profile.to_xml(path)
    map_button(profile, stick_uid(), 2, 2)
    profile.to_xml(path)
    settle_history()
    entry = next(
        e
        for e in history.entries("profile")
        if e["kind"] == "input" and e["subject"]["mode"] == "Combat"
    )
    profile.modes.delete_mode("Combat")
    before = profile._xml_text()
    result = history_restore.restore(entry["id"], "after")
    # S42: refused with its reason, nothing changed.
    assert not result["ok"]
    assert "Combat" in result["message"]
    assert profile._xml_text() == before


def test_a_setting_that_no_longer_exists_is_skipped(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.setattr(config, "_config_file_path", str(tmp_path / "c.json"))
    cfg = config.Configuration()
    # The settings are one shared object: put its entries back afterwards
    # (a registration here has no description).
    monkeypatch.setattr(cfg, "_data", {k: dict(v) for k, v in cfg._data.items()})
    cfg.register(
        "global",
        "history",
        "keep-days",
        PropertyType.Int,
        90,
        "",
        {"min": 1, "max": 3650},
        True,
    )
    cfg.set("global", "history", "keep-days", 30)
    entry_id = history.record(
        "settings",
        "Changed Keep days",
        {"keys": ["global/history/keep-days", "global/gone/old-option"]},
        {"global/history/keep-days": "90", "global/gone/old-option": "1"},
        {"global/history/keep-days": "30", "global/gone/old-option": "2"},
    )
    settle_history()
    result = history_restore.restore(entry_id, "before")
    # S44: put back at once; a setting the program no longer has is skipped.
    assert result["ok"], result
    assert cfg.value("global", "history", "keep-days") == 90
    assert not cfg.exists("global", "gone", "old-option")


def _subject(**parts: object) -> dict:
    return dict(parts)


@pytest.fixture
def entries(folder: Path, tmp_path: Path) -> dict[str, str]:
    """One entry of each kind the editors filter on."""
    stick = stick_guid().strip("{}").lower()
    twin = "99999999-2222-3333-4444-555555555555"
    made = {
        "input": history.record(
            "profile",
            "Changed the actions of pJoy Pro Button 3 in Default",
            _subject(
                profile=str(tmp_path / "a.xml"),
                profileName="a.xml",
                deviceId=stick,
                device="pJoy Pro",
                inputType="button",
                inputId="3",
                mode="Default",
            ),
            None,
            None,
            kind="input",
        ),
        "other profile": history.record(
            "profile",
            "Changed the actions of pJoy Pro Button 3 in Default",
            _subject(
                profile=str(tmp_path / "b.xml"),
                profileName="b.xml",
                deviceId=stick,
                device="pJoy Pro",
                inputType="button",
                inputId="3",
                mode="Default",
            ),
            None,
            None,
            kind="input",
        ),
        "logical": history.record(
            "profile",
            "Changed the actions of Logical Device Button 3 in Default",
            _subject(
                profile=str(tmp_path / "a.xml"),
                device="Logical Device",
                inputType="button",
                inputId="3",
                mode="Default",
            ),
            None,
            None,
            kind="input",
        ),
        "checks": history.record(
            "modules",
            "Saved pJoy Pro: checked controls and names",
            _subject(
                device="pJoy Pro",
                deviceId=stick,
                folder="pJoy Pro",
                fileName="pJoy Pro/module.json",
            ),
            None,
            None,
        ),
        "map": history.record(
            "device-mapping-editor",
            "Saved pJoy Pro: Device Map",
            _subject(
                device="pJoy Pro",
                deviceId=stick,
                folder="pJoy Pro",
                fileName="pJoy Pro/module.json",
            ),
            None,
            None,
        ),
        # An entry from before device folders: no id, the old file name.
        "old map": history.record(
            "device-mapping-editor",
            "Saved pJoy Pro: Device Map",
            _subject(device="pJoy Pro", fileName="pjoy_pro.json"),
            None,
            None,
        ),
        "twin": history.record(
            "device-mapping-editor",
            "Saved pJoy Pro (2): Device Map",
            _subject(
                device="pJoy Pro (2)",
                deviceId=twin,
                folder="pJoy Pro (2)",
                fileName="pJoy Pro (2)/module.json",
            ),
            None,
            None,
        ),
        "settings": history.record(
            "settings",
            "Changed Days to keep changes",
            _subject(keys=[]),
            None,
            None,
        ),
    }
    settle_history()
    return {value: key for key, value in made.items()}


def _shown(model: history_model.HistoryModel, names: dict[str, str]) -> set[str]:
    # Every entry the list holds, folded ones too: repeated saves of one
    # file fold into one row that opens to show each (S28), whatever area.
    ids = [str(e.get("id", "")) for e in model._shown]
    # Only this test's entries (a settings change can add one of its own).
    return {names[entry_id] for entry_id in ids if entry_id in names}


def test_show_and_search(entries: dict[str, str]) -> None:
    model = history_model.HistoryModel()
    model.reload()
    assert _shown(model, entries) == set(entries.values())
    # S29: Show narrows by area.
    model.setFilter(json.dumps({"area": "device-mapping-editor"}))
    assert _shown(model, entries) == {"map", "old map", "twin"}
    model.setFilter(json.dumps({"area": "settings"}))  # Options' History
    assert _shown(model, entries) == {"settings"}
    model.setFilter("")
    # Search finds words in the title and in what it is about.
    model.setSearch("pJoy Pro (2)")
    assert _shown(model, entries) == {"twin"}
    model.setSearch("logical button 3")
    assert _shown(model, entries) == {"logical"}
    model.setSearch("b.xml")
    assert _shown(model, entries) == {"other profile"}


def test_the_editors_filters(entries: dict[str, str]) -> None:
    model = history_model.HistoryModel()
    model.reload()
    # Module Setup and Calibration: the device's own folder by its id, every
    # area (S31, 08 S43); an entry from before device folders by its name.
    model.setFilter(json.dumps({"deviceId": stick_guid(), "deviceName": "pJoy Pro"}))
    shown = _shown(model, entries)
    assert {"checks", "map", "old map"} <= shown
    assert not shown & {"twin", "logical", "settings"}
    # A Logical Device control.
    model.setFilter(
        json.dumps(
            {
                "device": "Logical Device",
                "inputType": "button",
                "inputId": "3",
                "mode": "Default",
            }
        )
    )
    assert _shown(model, entries) == {"logical"}
    # A Device Bindings row (by device id, however written: S32).
    model.setFilter(
        json.dumps(
            {
                "deviceId": "{" + stick_guid().upper() + "}",
                "inputType": "button",
                "inputId": "3",
                "mode": "Default",
            }
        )
    )
    assert "input" in _shown(model, entries)


def _qml_history_filter(file_name: str) -> str:
    """The filter an editor's History opens with (its JSON.stringify({...}))."""
    text = (_ROOT / "qml" / file_name).read_text(encoding="utf-8")
    start = text.index('"DialogHistory.qml"')
    found = re.search(r"JSON\.stringify\((\{.*?\})\)", text[start:], re.DOTALL)
    assert found, file_name
    return found.group(1)


@pytest.fixture(scope="module")
def opened_history(tmp_path_factory: pytest.TempPathFactory) -> dict:
    """The filters History opens with from the Device Mapping Editor's File menu and a
    Device Bindings row, in the running program off-screen (its own process)."""
    from test.unit.test_stage1_device_mapping_editor import (  # pyright: ignore[reportMissingImports]
        _run,
    )

    return _run("history", tmp_path_factory.mktemp("history_filters"))


def test_tools_history_opens_on_every_change() -> None:
    # S34.
    text = (_ROOT / "qml" / "main_commands.js").read_text(encoding="utf-8")
    assert 'openToolWith("DialogHistory.qml", { filter: "" })' in text
    assert "deviceId" in _qml_history_filter("DialogConfigureModule.qml")
    assert "deviceId" in _qml_history_filter("DialogCalibration.qml")


def test_device_mapping_editor_history_is_by_its_own_file_in_every_area(
    opened_history: dict,
) -> None:
    # Q15: by the device's id (its folder, 08 S43), all areas.
    from gremlin.modules.ids import stored_guid_key

    found = opened_history["device-mapping-editor-filter"]
    assert stored_guid_key(found.get("deviceId")) == stored_guid_key(
        opened_history["map-guid"]
    )
    assert found.get("deviceName") == "pJoy Pro"
    assert not found.get("area")


def test_device_bindings_row_history_is_for_the_open_profile(
    opened_history: dict,
) -> None:
    # Q16: the open profile is part of the filter (the entries' "profile",
    # its path; a "profileName" alone would mix two profiles of one name).
    found = opened_history["row-filter"]
    assert "profile" in found
    assert (
        Path(found["profile"]).resolve()
        == Path(opened_history["open-profile"]).resolve()
    )


# --- GL-023: Device Pack -----------------------------------------------------------


def test_export_pack_checks_the_place_and_the_name(
    folder: Path, tmp_path: Path
) -> None:
    write_module(folder, "pjoy_pro", stick_doc())
    hw = DevicePackModel()
    # S57: never inside the modules folder.
    inside = json.loads(hw.exportPack("pJoy Pro", _url(folder / "pack.gmap"), "{}"))
    assert inside == {"ok": False, "error": "Save the file outside the module folder."}
    assert not (folder / "pack.gmap").exists()
    # A name without .gmap gets .gmap (D-FIXLIST-B2: the only format).
    done = json.loads(hw.exportPack("pJoy Pro", _url(tmp_path / "my pack"), "{}"))
    assert done["ok"], done
    assert done["path"] == str(tmp_path / "my pack.gmap")
    with zipfile.ZipFile(tmp_path / "my pack.gmap") as zf:
        doc = json.loads(zf.read(store.MODULE_FILE))
    # S56: not this machine's binding.
    assert "boundGuidLocal" not in doc and "boundName" not in doc
    # S51: a device without a module file can't be exported.
    none = json.loads(hw.exportPack("Gone Stick", _url(tmp_path / "x.gmap"), "{}"))
    assert none == {"ok": False, "error": "This device has no module file yet."}


def _write_zip(path: Path, files: dict[str, object]) -> Path:
    """The old pack members ("map.json", "wires.json", "outputs/...") as a
    .gmap (D-FIXLIST-B2)."""
    return write_gmap(path, files)


def _pack_map(**extra: object) -> dict:
    return {
        "kind": "control.hardware",
        "device": "pJoy Pro",
        "direction": "source",
        "claim": {"buttons": [5], "axes": [], "hats": [], "keys": [], "friendly": {}},
        "layout": {"groups": ["G44"]},
        "pack": {"exportedName": "pJoy Pro", "format": 2},
        **extra,
    }


@pytest.mark.parametrize("bad", ["wires.json", "outputs/vjoy_2.json"])
def test_a_pack_with_a_bad_part_changes_nothing(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path, bad: str
) -> None:
    path = write_module(folder, "pjoy_pro", stick_doc())
    before = path.read_bytes()
    profile = new_profile(monkeypatch)
    map_button(profile, stick_uid(), 1, 1)
    pack = _write_zip(tmp_path / "bad.gmap", {"map.json": _pack_map(), bad: "{ half"})
    result = device_pack.apply_zip(pack, "pJoy Pro", {"items": ["in.checks"]})
    assert not result["ok"]
    assert path.read_bytes() == before
    assert mapped(profile, stick_uid()) == {("Default", 1)}
    assert not device_pack.can_undo_import()


def test_an_import_with_nothing_ticked_is_refused(folder: Path, tmp_path: Path) -> None:
    path = write_module(folder, "pjoy_pro", stick_doc())
    before = path.read_bytes()
    pack = _write_zip(tmp_path / "p.gmap", {"map.json": _pack_map()})
    hw = DevicePackModel()
    result = json.loads(
        hw.importPack(_url(pack), "pJoy Pro", json.dumps({"items": []}))
    )
    assert result == {"ok": False, "error": "Choose at least one piece to import."}
    assert path.read_bytes() == before


def test_a_pack_import_onto_a_damaged_module_file_is_refused(
    folder: Path, tmp_path: Path
) -> None:
    path = ensure_dir(folder, "pJoy Pro", stick_guid()) / "module.json"
    path.write_text('{"kind": "control.hardware", "dev', encoding="utf-8")
    before = path.read_bytes()
    pack = _write_zip(tmp_path / "p.gmap", {"map.json": _pack_map()})
    result = device_pack.apply_zip(pack, "pJoy Pro", {"items": ["in.checks"]})
    # Q2 / F1: refused, pointing to Start Fresh; the file stays as it is.
    assert not result["ok"]
    assert "Start Fresh" in result["error"]
    assert path.read_bytes() == before


def _pack_with_wires(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    """pJoy Pro's pack from another PC: button 1 in Default, button 2 in
    Combat (a mode this profile lacks) and button 5 to Logical Device
    button 7 (an input this Logical Device lacks)."""
    source = new_profile(monkeypatch)
    source.modes.add_mode("Combat")
    map_button(source, stick_uid(), 1, 1)
    map_button(source, stick_uid(), 2, 2, "Combat")
    logical = plugin_manager.PluginManager().create_instance(
        "Map to Logical Device", InputType.JoystickButton
    )
    logical.logical_input_id = 7
    logical.logical_input_type = InputType.JoystickButton
    item = source.get_input_item(
        stick_uid(), InputType.JoystickButton, 5, "Default", create_if_missing=True
    )
    assert item is not None
    root = item.add_item_binding().root_action
    assert root is not None
    root.insert_action(logical, "children")
    built = device_pack.assemble("pJoy Pro", lambda stored: None)
    assert not isinstance(built, str), built
    pack = tmp_path / "wires.gmap"
    pack.write_bytes(built[0])
    return pack


@pytest.fixture
def logical_seven() -> Iterator[object]:
    """Logical Device button 7, removed again if a test made it."""
    from gremlin.logical_device import LogicalDevice

    ident = LogicalDevice.Input.Identifier(InputType.JoystickButton, 7)
    assert not LogicalDevice().exists(ident)
    yield ident
    if LogicalDevice().exists(ident):
        LogicalDevice().delete(ident)


def test_a_wire_import_that_fails_partway_puts_everything_back(
    folder: Path,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    logical_seven: object,
) -> None:
    from gremlin.logical_device import LogicalDevice

    write_module(folder, "pjoy_pro", stick_doc())
    pack = _pack_with_wires(monkeypatch, tmp_path)
    target = new_profile(monkeypatch)
    map_button(target, stick_uid(), 3, 3)

    def fails(*_args: object, **_kwargs: object) -> list:
        raise RuntimeError("disk full")

    monkeypatch.setattr(target, "add_inputs", fails)
    device_pack.apply_zip(
        pack,
        "pJoy Pro",
        {"items": ["wire:Default", "wire:Combat"], "createLogical": True},
    )
    # S79 / Q20: undo everything it did.
    assert mapped(target, stick_uid()) == {("Default", 3)}
    assert not target.modes.mode_exists("Combat")
    assert not LogicalDevice().exists(logical_seven)


def test_undo_import_keeps_a_later_save(folder: Path, tmp_path: Path) -> None:
    path = write_module(folder, "pjoy_pro", stick_doc())
    pack = _write_zip(tmp_path / "p.gmap", {"map.json": _pack_map()})
    assert device_pack.apply_zip(pack, "pJoy Pro", {"items": ["in.groups"]})["ok"]
    later = json.loads(path.read_text(encoding="utf-8"))
    later["calibration"] = {"1": [-30000, -50, 50, 30000, True]}
    module_file.write_json(path, later)  # a later Module Setup or Calibration save
    device_pack.undo_import()
    # Q5: a file changed since the import is not put back without asking.
    assert json.loads(path.read_text(encoding="utf-8")).get("calibration")


def test_undo_import_with_another_profile_open_puts_back_only_the_files(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    path = write_module(folder, "pjoy_pro", stick_doc())
    pack = _pack_with_wires(monkeypatch, tmp_path)
    path.write_bytes(json.dumps(stick_doc()).encode("utf-8"))
    before = path.read_bytes()
    target = new_profile(monkeypatch)
    map_button(target, stick_uid(), 3, 3)
    result = device_pack.apply_zip(
        pack, "pJoy Pro", {"items": ["in.groups", "wire:Default"]}
    )
    assert result["ok"], result
    imported = mapped(target, stick_uid())
    new_profile(monkeypatch)  # File > Load Profile of another profile
    undone = device_pack.undo_import()
    # S83: the files go back, the wires don't, and it says so.
    assert undone["ok"]
    assert (
        "Another profile is open now, so the wires were not put back."
        in undone["report"]
    )
    assert path.read_bytes() == before
    assert mapped(target, stick_uid()) == imported


def test_a_pack_output_module_keeps_to_the_vjoys_size(
    folder: Path, tmp_path: Path
) -> None:
    write_module(folder, "vjoy_1", vjoy_doc())
    output_doc = vjoy_doc(
        device="vJoy 9",
        claim={"buttons": [2, 99], "axes": [], "hats": []},
        pack={"exportedName": "vJoy 9", "slug": "vjoy_9"},
    )
    pack = _write_zip(
        tmp_path / "p.gmap",
        {"map.json": _pack_map(), "outputs/vjoy_9.json": output_doc},
    )
    result = device_pack.apply_zip(
        pack,
        "pJoy Pro",
        {"items": ["out:vjoy_9.checks"], "outputs": {"vjoy_9": "vJoy 1"}},
    )
    assert result["ok"], result
    claim = json.loads(module_path(folder, "vJoy 1").read_text(encoding="utf-8"))[
        "claim"
    ]
    # Q18: vJoy 1 has 64 buttons; button 99 is left out and listed.
    assert 2 in claim["buttons"] and 99 not in claim["buttons"]
    assert "Button 99" in result["report"]


# --- GL-024: Delete Device's "stick deleted" autosave (10 S21) ----------------------


def _stick_to_delete(
    folder: Path, monkeypatch: pytest.MonkeyPatch, path: Path | None = None
) -> Profile:
    write_module(
        folder, "pjoy_pro", stick_doc(nodes=[_photo_node("pictures/photo.jpg")])
    )
    put_picture(
        folder, "pJoy Pro", "photo.jpg", b"\xff\xd8 a photo \xff\xd9", stick_guid()
    )
    profile = new_profile(monkeypatch, path)
    profile.modes.add_mode("Combat")
    map_button(profile, stick_uid(), 1, 1)
    map_button(profile, stick_uid(), 2, 2, "Combat")
    if path is not None:
        profile.to_xml(path)
    return profile


def test_delete_device_keeps_an_autosave_that_can_be_imported_back(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    profile = _stick_to_delete(folder, monkeypatch, tmp_path / "open.xml")
    model = rust_modules.ModuleListModel()
    result = json.loads(model.deleteDevice("pJoy Pro", stick_guid()))
    assert result["ok"], result
    assert result["autosaved"] is True
    # S86: kept in the Device Library (10 S16-S21), not a deleted devices
    # folder (D-10-NO-DELETED-FOLDER).
    found = library.find_device("pJoy Pro", stick_guid())
    # Still plugged in here, so it shows as Connected (10 S6).
    assert found is not None
    setup = found["setups"][0]
    assert setup["name"] == "Autosave: stick deleted" and setup["origin"] == "autosave"
    pack = library.pack_path(setup["key"])
    # A .gmap (10 S60, 08 S111): module.json, pictures/, bindings/.
    with zipfile.ZipFile(pack) as zf:
        names = zf.namelist()
        doc = json.loads(zf.read("module.json"))
    assert "bindings/wires.json" in names and "pictures/photo.jpg" in names
    assert doc["claim"]["buttons"] == [1, 2]
    assert not (tmp_path / "deleted devices").exists()
    assert not (folder / "pJoy Pro" / "module.json").exists()
    assert mapped(profile, stick_uid()) == set()

    # S89: Device Pack > Import puts it back (the pieces ticked by default).
    hw = DevicePackModel()
    back = json.loads(hw.importPack(_url(pack), "pJoy Pro", ""))
    assert back["ok"], back
    own = store.module_file("pJoy Pro", stick_guid())
    restored = json.loads(own.read_text(encoding="utf-8"))
    assert restored["claim"]["buttons"] == [1, 2]
    assert (
        own.parent / "pictures" / "photo.jpg"
    ).read_bytes() == b"\xff\xd8 a photo \xff\xd9"
    assert mapped(profile, stick_uid()) == {("Default", 1), ("Combat", 2)}


def test_delete_device_is_refused_when_the_autosave_cant_be_read_back(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    profile = _stick_to_delete(folder, monkeypatch)
    own = store.module_file("pJoy Pro", stick_guid())
    before = own.read_bytes()
    # The autosave is a .gmap (10 S60), built by device_zip.
    from gremlin.modules import device_zip

    monkeypatch.setattr(device_zip, "build_gmap", lambda *_a, **_k: b"not a zip")
    result = json.loads(hardware_profile.delete_device("pJoy Pro", stick_guid()))
    # S86, 10 S20: if it can't be read back, nothing is deleted.
    assert not result["ok"]
    assert result["error"].startswith(
        "The device was not deleted. The autosave could not be kept"
    ), result
    assert own.read_bytes() == before
    assert mapped(profile, stick_uid()) == {("Default", 1), ("Combat", 2)}


def test_delete_device_is_refused_when_the_autosave_cant_be_written(
    folder: Path, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    profile = _stick_to_delete(folder, monkeypatch)
    blocked = tmp_path / "a file where the library would go"
    blocked.write_text("x", encoding="utf-8")
    monkeypatch.setattr(library, "folder", lambda: blocked)
    result = json.loads(hardware_profile.delete_device("pJoy Pro", stick_guid()))
    assert not result["ok"]
    assert "The autosave could not be kept" in result["error"], result
    assert store.module_file("pJoy Pro", stick_guid()).is_file()
    assert mapped(profile, stick_uid()) == {("Default", 1), ("Combat", 2)}


# --- GL-025: Auto Mapping Tool ---------------------------------------------------


def _auto_mapping_tool_setup(
    folder: Path, buttons: list[int], outputs: list[int]
) -> None:
    write_module(
        folder,
        "pjoy_pro",
        stick_doc(claim={"buttons": buttons, "axes": [], "hats": [], "keys": []}),
    )
    write_module(
        folder, "vjoy_1", vjoy_doc(claim={"buttons": outputs, "axes": [], "hats": []})
    )


def test_combine_with_more_inputs_than_outputs_uses_each_output_once(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _auto_mapping_tool_setup(folder, [1, 2, 3], [1, 2, 3, 4, 5])
    write_module(
        folder,
        "gone_stick",
        {
            "kind": "control.hardware",
            "device": "Gone Stick",
            "direction": "source",
            "boundGuidLocal": str(_OTHER),
            "claim": {"buttons": [1, 2, 3], "axes": [], "hats": []},
        },
    )
    profile = new_profile(monkeypatch)
    report = AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro", "Gone Stick"],
        ["vJoy 1"],
        AutoMappingToolOptions(repeat_vjoy_inputs=True),
    )
    # S91: both input modules go onto the one output, in turn; S94: an
    # output another input already uses in that mode is not used again.
    assert "No output module left" not in report
    assert vjoy_targets(profile) == [(1, 1), (1, 2), (1, 3)]
    assert len(mapped(profile, stick_uid()) | mapped(profile, _OTHER)) == 3


def test_without_combine_the_extra_input_module_is_named(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _auto_mapping_tool_setup(folder, [1], [1])
    write_module(
        folder,
        "gone_stick",
        {
            "kind": "control.hardware",
            "device": "Gone Stick",
            "direction": "source",
            "boundGuidLocal": str(_OTHER),
            "claim": {"buttons": [1], "axes": [], "hats": []},
        },
    )
    profile = new_profile(monkeypatch)
    report = AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro", "Gone Stick"], ["vJoy 1"], AutoMappingToolOptions()
    )
    assert "No output module left for pJoy Pro" in report
    assert mapped(profile, stick_uid()) == set()
    assert mapped(profile, _OTHER) == {("Default", 1)}


def test_overwrite_removes_nested_actions_and_leaves_nothing_behind(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _auto_mapping_tool_setup(folder, [1], [1])
    profile = new_profile(monkeypatch)
    nested_map(profile, stick_uid(), 1, 7)
    AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro"], ["vJoy 1"], AutoMappingToolOptions(overwrite_used_inputs=True)
    )
    # S95: every action on the input goes, nested ones too, none left behind.
    assert vjoy_targets(profile) == [(1, 1)]
    assert not [a for a in profile.library._actions.values() if a.tag == "tempo"]
    assert set(profile.library._actions) == profile.actions_in_use()


def test_an_output_a_nested_action_uses_is_not_used_again(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _auto_mapping_tool_setup(folder, [1], [1])
    profile = new_profile(monkeypatch)
    nested_map(profile, stick_uid(), 9, 1)  # button 9 -> Tempo -> vJoy 1 button 1
    AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro"], ["vJoy 1"], AutoMappingToolOptions()
    )
    # Q7: nested actions count; vJoy 1 button 1 isn't sent to twice.
    assert vjoy_targets(profile) == [(1, 1)]


def test_an_output_an_unplugged_stick_uses_is_not_used_again(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _auto_mapping_tool_setup(folder, [2], [2])
    profile = new_profile(monkeypatch)
    map_button(profile, _OTHER, 5, 2)  # the unplugged stick -> vJoy 1 button 2
    AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro"], ["vJoy 1"], AutoMappingToolOptions()
    )
    # Q7 (S98 replaced): every input in the profile counts.
    assert vjoy_targets(profile) == [(1, 2)]


def test_each_twin_stick_is_mapped_on_its_own_device(
    folder: Path,
    monkeypatch: pytest.MonkeyPatch,
    twins: list,
) -> None:
    import dill

    twin_uid = dill.GUID.from_str(_twin_guid()).uuid
    first_uid = dill.GUID.from_str(_first_guid()).uuid
    write_module(
        folder,
        "pjoy_pro",
        {
            "kind": "control.hardware",
            "device": "pJoy Pro",
            "direction": "source",
            "boundGuidLocal": _first_guid(),
            "claim": {"buttons": [1], "axes": [], "hats": []},
        },
    )
    write_module(
        folder,
        "pjoy_pro_2",
        {
            "kind": "control.hardware",
            "device": "pJoy Pro (2)",
            "direction": "source",
            "boundGuidLocal": _twin_guid(),
            "claim": {"buttons": [2], "axes": [], "hats": []},
        },
    )
    write_module(
        folder, "vjoy_1", vjoy_doc(claim={"buttons": [1, 2], "axes": [], "hats": []})
    )
    device_initialization.joystick_devices_initialization()
    names = {
        d.device_guid.uuid: d.name for d in device_initialization.physical_devices()
    }
    assert names[first_uid] == "pJoy Pro"
    assert names[twin_uid] == "pJoy Pro (2)"
    profile = new_profile(monkeypatch)
    AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro", "pJoy Pro (2)"],
        ["vJoy 1"],
        AutoMappingToolOptions(repeat_vjoy_inputs=True),
    )
    # Each twin's module maps its own device (S6, S119).
    assert mapped(profile, first_uid) == {("Default", 1)}
    assert mapped(profile, twin_uid) == {("Default", 2)}


def test_also_claim_with_an_output_file_that_cant_be_written(
    folder: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _auto_mapping_tool_setup(folder, [1, 2], [])
    profile = new_profile(monkeypatch)
    real_write = module_file.write_bytes

    # The store writes every module file through write_bytes.
    def refuse(path: Path, data: bytes) -> None:
        if Path(path).parent.name == "vJoy 1":
            raise OSError("access denied")
        real_write(path, data)

    monkeypatch.setattr(module_file, "write_bytes", refuse)
    report = AutoMappingTool(profile).generate_module_mappings(
        ["pJoy Pro"], ["vJoy 1"], AutoMappingToolOptions(claim_outputs=True)
    )
    # S93 / Q9: no actions to outputs it couldn't claim; listed "not claimed".
    assert vjoy_targets(profile) == []
    assert "not claimed" in report
