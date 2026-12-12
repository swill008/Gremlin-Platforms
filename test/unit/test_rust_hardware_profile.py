# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust HardwareProfile (H23 slice a: the edit, file and labels slots,
hardware_profile_model.rs over the real module store through
rust_install._HardwareBackend) against the Python HardwareProfile it
replaces: the same steps on a fresh modules folder each, and the same
results, files, module files and signals. Plus the store's callback: Python
calls the Rust change under the store's own lock, and the change takes no
Rust lock a Qt-thread slot could hold (another model's slots run from inside
it), and a save while a picture is staging."""

from __future__ import annotations

import json
import pathlib
import re
from collections.abc import Callable

import pytest
import rust_device_map as rdm  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtGui

from gremlin.modules import store
from gremlin.ui import device_map_options, hardware_profile

DEVICE = "Stick R"
OTHER = "Stick L"


def _png(path: pathlib.Path, colour: str = "#336699") -> pathlib.Path:
    image = QtGui.QImage(8, 8, QtGui.QImage.Format.Format_RGB32)
    image.fill(QtGui.QColor(colour))
    path.parent.mkdir(parents=True, exist_ok=True)
    assert image.save(str(path))
    return path


def _payload(image: str = "", nodes: list | None = None) -> str:
    background = (
        [
            {
                "id": "bg",
                "kind": "draw",
                "shape": "image",
                "src": image,
                "plane": "background",
            }
        ]
        if image
        else []
    )
    return json.dumps(
        {
            "kind": "control.hardware",
            "device": DEVICE,
            "ui": {},
            "nodes": background + (nodes or []),
        }
    )


def _node(ref: str, node_id: str = "p1") -> dict:
    return {"id": node_id, "kind": "draw", "shape": "image", "src": ref}


def _files(root: pathlib.Path) -> dict[str, str]:
    out = {}
    for p in sorted(root.rglob("*")):
        if p.is_file():
            rel = str(p.relative_to(root)).replace("\\", "/")
            # A look's cache name hashes the picture's own path (it differs per run).
            rel = re.sub(r"photo-[0-9a-f]{16}", "photo-<key>", rel)
            if p.suffix == ".json":
                text = p.read_bytes().decode("utf-8", "replace")
                # Times differ between the two runs.
                try:
                    doc = json.loads(text)
                    if isinstance(doc, dict):
                        doc.pop("savedAt", None)
                    text = json.dumps(doc, sort_keys=True)
                except ValueError:
                    pass
                out[rel] = text
            else:
                out[rel] = f"{p.stat().st_size} bytes"
    return out


def _run(
    monkeypatch: pytest.MonkeyPatch,
    root: pathlib.Path,
    make: Callable[[], object],
    steps: Callable[[object, pathlib.Path, pathlib.Path], list],
) -> tuple[list, dict[str, str]]:
    modules = root / "modules"
    modules.mkdir(parents=True)
    pictures = root / "pics"
    monkeypatch.setattr(store, "folder", lambda: modules)
    store._dirs_changed()
    hp = make()
    got = steps(hp, modules, pictures)
    text = json.dumps(got, default=str).replace(str(root).replace("\\", "/"), "<R>")
    text = text.replace(str(root).replace("\\", "\\\\"), "<R>")
    text = text.replace(pathlib.Path(root).as_uri(), "<URI>")
    return json.loads(text), _files(modules)


def _same(monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path, steps) -> list:  # noqa: ANN001
    device_map_options.register()
    python = _run(monkeypatch, tmp_path / "py", hardware_profile.HardwareProfile, steps)
    rust = _run(monkeypatch, tmp_path / "rs", rdm.HardwareProfile, steps)
    assert rust[0] == python[0]
    assert rust[1] == python[1]
    return rust[0]


def test_load_copy_and_save_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        source = _png(pics / "my photo.png")
        other = _png(pics / "deck.jpg", "#aa0000")
        out = [hp.load(DEVICE), hp.path.replace("\\", "/"), hp.text]
        photo = hp.copyImage(source.as_uri(), DEVICE)
        picture = hp.copyOverlay(other.as_uri(), DEVICE)
        again = hp.copyOverlay(other.as_uri(), DEVICE)
        out += [photo, picture, again, hp.imageUrl(picture) != ""]
        out.append(
            hp.save(DEVICE, _payload(photo, [_node(picture), _node(again, "p2")]))
        )
        out += [hp.load(DEVICE), hp.hasDeviceImage(DEVICE), hp.imageAspect(photo)]
        out.append(hp.saveUi(DEVICE, json.dumps({"ui": {"zoom": 2}})))
        out.append(hp.saveUi("Nobody", json.dumps({"ui": {}})))
        out.append(hp.save(DEVICE, "not json"))
        out.append(hp.text)
        return out

    _same(monkeypatch, tmp_path, steps)


def test_layouts_templates_and_recovery_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        art = _png(pics / "art.png")
        out = [hp.load(OTHER)]
        ref = hp.copyOverlay(art.as_uri(), OTHER)
        out.append(hp.save(OTHER, _payload("", [_node(ref)])))
        out.append(hp.load(DEVICE))
        rows = hp.savedLayouts(DEVICE)
        out.append(rows)
        out.append(hp.layoutNodes(rows[0]["slug"], DEVICE))
        out.append(hp.layoutNodes("..", DEVICE))
        nodes = json.dumps([_node(ref)])
        out += [
            hp.saveTemplate("Flight Deck", nodes, OTHER),
            hp.templateExists("Flight Deck"),
            [{k: v for k, v in r.items() if k != "savedAt"} for r in hp.templates()],
            hp.templateNodes("Flight Deck", DEVICE),
            hp.renameTemplate("Nope", "X"),
            hp.templateError(),
            hp.renameTemplate("Flight Deck", "Deck"),
            hp.templateError(),
            hp.deleteTemplate("Deck"),
            hp.deleteTemplate("Deck"),
        ]
        out += [
            hp.saveRecovery(DEVICE, json.dumps({"nodes": []})),
            json.loads(hp.loadRecovery(DEVICE) or "{}").get("device"),
            hp.saveRecovery(DEVICE, "[]"),
        ]
        hp.clearRecovery(DEVICE)
        out.append(hp.loadRecovery(DEVICE))
        out.append(hp.cancelEdit(DEVICE))
        return out

    _same(monkeypatch, tmp_path, steps)


def test_the_edit_slots_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        new = _png(pics / "new.png")
        out = [
            hp.load(DEVICE),
            hp.save(DEVICE, _payload("", [_node("pictures/gone.png")])),
        ]
        hp.beginEditFor(DEVICE, "")
        out += [
            hp.editActiveFor(DEVICE, ""),
            hp.editActiveFor(DEVICE, "setup"),
            hp.imageUrl("pictures/gone.png"),
            hp.choosePictureFor("pictures/gone.png", new.as_uri()),
            hp.choosePictureFor("x", (pics / "none.png").as_uri()),
            hp.recoverEditFor(DEVICE, ""),
            hp.commitEditFor(DEVICE, ""),
            hp.cancelEditFor(DEVICE, ""),
        ]
        hp.beginEditFor(DEVICE, "setup")
        out += [hp.keepImage(DEVICE, new.as_uri()), hp.commitEditFor(DEVICE, "setup")]
        return out

    _same(monkeypatch, tmp_path, steps)


def test_signals_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        seen: list[str] = []
        for name in ("pathChanged", "documentChanged", "recentColoursChanged"):
            getattr(hp, name).connect(lambda n=name: seen.append(n))
        hp.load(DEVICE)
        hp.save(DEVICE, _payload())
        hp.copyImage(_png(pics / "p.png").as_uri(), DEVICE)
        hp.noteColour("#ff0000")
        hp.noteColour("nope")
        return seen + [hp.recentColours[:1]]

    _same(monkeypatch, tmp_path, steps)


def test_the_store_callback_takes_no_lock_a_slot_holds(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """store.update_path calls the Rust change under its own lock; from inside
    it another HardwareProfile's slot and the options model run (they take
    the models' shared state): a lock held across the call would hang here."""
    modules = tmp_path / "modules"
    modules.mkdir()
    monkeypatch.setattr(store, "folder", lambda: modules)
    store._dirs_changed()
    device_map_options.register()
    hp, other = rdm.HardwareProfile(), rdm.HardwareProfile()
    opts = rdm.Options()
    pics = tmp_path / "pics"
    staged: list[str] = []
    real = store.update_path

    def update_path(path, change, who, **kw):  # noqa: ANN001, ANN003, ANN202
        def wrapped(doc: dict) -> object:
            # A picture staged and a setting read while this save runs.
            staged.append(other.copyOverlay(_png(pics / "mid.png").as_uri(), OTHER))
            staged.append(str(opts.paneGroup))
            return change(doc)

        return real(path, wrapped, who, **kw)

    monkeypatch.setattr(store, "update_path", update_path)
    hp.load(DEVICE)
    assert hp.save(DEVICE, _payload("", [_node("pictures/a.png")]))
    assert staged[0] == "pictures/mid.png" and staged[1]
    doc = json.loads((store.module_file(DEVICE)).read_text(encoding="utf-8"))
    assert doc["nodes"][0]["src"] == "pictures/a.png"
    # The staged picture waits in the other device's edit, its file there.
    assert other.imageUrl("pictures/mid.png")
    other.cancelEdit(OTHER)


def test_action_labels_and_modes_match_python(monkeypatch: pytest.MonkeyPatch) -> None:
    import uuid
    from types import SimpleNamespace

    from gremlin import shared_state
    from gremlin.tree import TreeNode
    from gremlin.types import InputType

    guid = uuid.UUID("12345678-1234-1234-1234-123456789abc")

    def action(tag: str, children: list | None = None, **fields: object) -> object:
        a = SimpleNamespace(tag=tag, **fields)
        if children is not None:
            a.get_actions = lambda: ([*children],)
        return a

    def item(mode: str, kind: InputType, input_id: object, *actions: object) -> object:
        return SimpleNamespace(
            mode=mode,
            input_type=kind,
            input_id=input_id,
            action_sequences=[
                SimpleNamespace(root_action=action("root", list(actions)))
            ],
        )

    class Modes:
        def __init__(self) -> None:
            self.top = TreeNode("")
            self.default = TreeNode("Default")
            self.top.add_child(self.default)
            self.combat = TreeNode("Combat")
            self.default.add_child(self.combat)

        def mode_list(self) -> list:
            return [self.default, self.combat]

        def find_mode(self, name: str) -> object:
            return {"Default": self.default, "Combat": self.combat}[name]

    btn, axis = InputType.JoystickButton, InputType.JoystickAxis
    keys = action("map-to-keyboard", keys=[SimpleNamespace(name="F5")])
    profile = SimpleNamespace(
        modes=Modes(),
        inputs={
            guid: [
                item(
                    "Default",
                    btn,
                    1,
                    keys,
                    action("macro"),
                    action("description", description="Lights"),
                ),
                item("Default", btn, 2, action("description", description="Flaps")),
                item("Combat", btn, 2, action("description", description="Fire")),
                item("Combat", btn, 1),
                item(
                    "Default",
                    axis,
                    3,
                    action(
                        "change-mode",
                        change_type=SimpleNamespace(name="Cycle"),
                        target_modes=["A", "B"],
                    ),
                ),
                item("Default", btn, "x", action("macro")),
                item("Default", InputType.Keyboard, 4, action("macro")),
                item("Combat", btn, 9, action("text-to-speech", text=" hi ")),
            ]
        },
    )
    monkeypatch.setattr(shared_state, "current_profile", profile)
    python, rust = hardware_profile.HardwareProfile(), rdm.HardwareProfile()
    for g in (str(guid), "{" + str(guid).upper() + "}", "junk", str(uuid.uuid4())):
        for mode in ("Default", "Combat", "Nowhere"):
            for prefer in (True, False):
                for join in (True, False):
                    want = python.actionLabels(g, mode, prefer, join)
                    got = rust.actionLabels(g, mode, prefer, join)
                    assert got == want, (g, mode, prefer, join)
    assert rust.profileModes() == python.profileModes() == ["Default", "Combat"]
    monkeypatch.setattr(shared_state, "current_profile", None)
    assert rust.actionLabels(str(guid), "Default", True, False) == {}
    assert rust.profileModes() == []


def test_the_labels_timer_restarts_and_fires_once_after_the_edits(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """signal.bindingsChanged restarts the 100 ms labels timer (QTimer.start);
    an edit while it runs doesn't stop it; it fires once after the last notice,
    and not at all for a model deleted before it fires."""
    import time

    import rust_models  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin.signal import signal

    modules = tmp_path / "modules"
    modules.mkdir()
    monkeypatch.setattr(store, "folder", lambda: modules)
    store._dirs_changed()
    hp, gone = rdm.HardwareProfile(), rdm.HardwareProfile()
    fired: list[float] = []
    hp.profileLabelsChanged.connect(lambda: fired.append(time.monotonic()))
    signal.bindingsChanged.emit()
    rust_models.settle(40)
    # Mid-edit: a save and another notice while the timer runs.
    assert hp.save(DEVICE, _payload())
    last = time.monotonic()
    signal.bindingsChanged.emit()
    gone.deleteLater()
    rust_models.settle(60)
    assert fired == []
    rust_models.settle(300)
    assert len(fired) == 1
    assert fired[0] - last >= 0.09


def test_photo_pictures_and_template_files_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    from gremlin.ui import device_photo

    wanted: list = []
    monkeypatch.setattr(
        device_photo, "want", lambda name, guid: wanted.append((name, guid))
    )
    opened: list = []
    monkeypatch.setattr(
        QtGui.QDesktopServices, "openUrl", lambda url: opened.append(url.toString())
    )
    monkeypatch.setattr("gremlin.util.export_dir", lambda: tmp_path / "exports")

    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        wanted.clear()
        opened.clear()
        photo = _png(pics / "photo.png")
        jpg = _png(pics / "b.jpg", "#00aa00")
        out = [hp.load(DEVICE)]
        ref = hp.copyImage(photo.as_uri(), DEVICE)
        out.append(hp.save(DEVICE, _payload(ref, [_node(ref, "p9")])))
        url = hp.profilePhotoUrl(DEVICE)
        out += [
            url.split("?")[0],
            "?t=" in url,
            hp.generatedPhotoUrl(DEVICE).split("?")[0],
        ]
        out.append(hp.profilePhotoUrl(OTHER, "11111111-2222-3333-4444-555555555555"))
        out += [
            hp.pictureSize(photo.as_uri()),
            hp.pictureSize(""),
            hp.pictureSize((pics / "none.png").as_uri()),
            hp.pictureSize("qrc:/nothing.png"),
        ]
        urls = [
            jpg.as_uri(),
            "https://example.invalid/x.png",
            (pics / "z.txt").as_uri(),
        ]
        out += [
            hp.hasPictureFiles(urls),
            hp.hasPictureFiles([]),
            hp.importPictureFiles(urls, DEVICE),
        ]
        out.append(hp.exportFolderUrl())
        hp.showFolder("file:///C:/somewhere")
        out.append(list(opened))
        nodes = json.dumps([_node(ref)])
        out.append(hp.saveTemplate("Deck", nodes, DEVICE))
        shared = pics.parent / "shared"
        shared.mkdir()
        out += [
            hp.exportTemplate("Deck", (shared / "deck").as_uri()),
            hp.templateError(),
            hp.exportTemplate("Nope", (shared / "x").as_uri()),
            hp.templateError(),
            hp.exportTemplate("Deck", (pics.parent / "no-folder" / "d").as_uri()),
            hp.templateError(),
            hp.deleteTemplate("Deck"),
            hp.importTemplate((shared / "deck.gtemplate").as_uri()),
            hp.importTemplate((pics / "b.jpg").as_uri()),
        ]
        out.append(sorted(set(wanted)))
        hp.cancelEdit(DEVICE)
        return out

    _same(monkeypatch, tmp_path, steps)


def test_the_device_pack_slots_forward_to_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path, qtbot: object
) -> None:
    """The Device Pack slots (Python's PackSlots until H23B) answer as the
    Python object did, and the background export announces its result."""
    monkeypatch.setattr("gremlin.util.export_dir", lambda: tmp_path / "exports")

    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        out = [hp.load(DEVICE), hp.save(DEVICE, _payload())]
        hp.setDeviceGuid("")
        dest = (pics.parent / "out" / "stick").as_uri()
        (pics.parent / "out").mkdir()
        out += [
            hp.defaultExportUrl(DEVICE),
            hp.defaultExportUrl(""),
            json.loads(hp.peekPackDeviceById(DEVICE, "")).get("ok"),
            json.loads(hp.peekPackDeviceById("", "")),
            json.loads(hp.exportPack(DEVICE, dest, "{}")).get("ok"),
            json.loads(
                hp.peekPackZip((pics.parent / "out" / "stick.gmap").as_uri())
            ).get("ok"),
            json.loads(hp.peekPackZip((pics.parent / "none.gmap").as_uri())),
            json.loads(hp.exportPack(DEVICE, (modules / "x.gmap").as_uri(), "{}")),
            hp.canUndoPackImport(),
            hp.packExporting,
        ]
        hp.keepPackImport()
        hp.dropPackPreview()
        return out

    _same(monkeypatch, tmp_path, steps)
    hp = rdm.HardwareProfile()
    seen: list = []
    hp.packExportingChanged.connect(lambda: seen.append(hp.packExporting))
    dest = tmp_path / "async.gmap"
    with qtbot.waitSignal(hp.packExported, timeout=10000) as blocker:  # type: ignore[attr-defined]
        started = json.loads(hp.exportPackAsync(DEVICE, dest.as_uri(), "{}"))
        assert started == {"ok": True, "started": True}
        busy = json.loads(hp.exportPackAsync(DEVICE, dest.as_uri(), "{}"))
        assert busy["busy"] is True
    assert json.loads(blocker.args[0])["ok"]
    assert seen == [True, False]
    assert json.loads(hp.undoPackImport()) == json.loads(
        hardware_profile.HardwareProfile().undoPackImport()
    )


def test_signals_go_out_where_python_sent_them_and_handlers_may_call_back(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """pathChanged goes out in load before the file is read (the handler sees
    the new path and the old text), documentChanged after; a handler calling
    back into the same object from inside the slot works as in Python."""

    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        seen: list = []
        hp.pathChanged.connect(
            lambda: seen.append(("path", hp.path.replace("\\", "/"), hp.text))
        )
        hp.documentChanged.connect(
            lambda: seen.append(("doc", hp.text, hp.imageUrl("")))
        )
        hp.load(DEVICE)
        hp.save(DEVICE, _payload())
        hp.load(DEVICE)
        return seen

    got = _same(monkeypatch, tmp_path, steps)
    assert got[0][0] == "path"


def test_the_refused_save_dialog_calling_back_in_works_as_in_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """A damaged module file refuses Save with the error dialog (signal
    showError, emitted from inside the slot); the dialog's handler calls back
    into the same object (load, then reads path and text)."""
    from gremlin.signal import signal

    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        hp.load(DEVICE)
        hp.save(DEVICE, _payload())
        store.module_file(DEVICE).write_bytes(b"\xff\xfe not json")
        seen: list = []

        def dialog(message: str, details: str) -> None:
            seen.append(
                ("shown", message.replace("\\", "/"), details.replace("\\", "/"))
            )
            if len(seen) > 1:
                return  # the copy below is refused too: its dialog only records
            seen.append(("reloaded", hp.load(DEVICE), hp.path.replace("\\", "/")))
            seen.append(("image", hp.copyImage(_png(pics / "d.png").as_uri(), DEVICE)))

        signal.showError.connect(dialog)
        try:
            seen.append(("saved", hp.save(DEVICE, _payload())))
            seen.append(("after", hp.text, hp.path.replace("\\", "/")))
        finally:
            signal.showError.disconnect(dialog)
        return seen

    got = _same(monkeypatch, tmp_path, steps)
    assert got[0][0] == "shown" and ("saved", False) in [tuple(x) for x in got]


def test_pasted_pictures_clipboard_and_look_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """savePastedImage, pasteClipboardPictures over a fake clipboard (picture
    data, then copied files), clipboardHasImage and adjustedPhotoUrl give what
    the Python object gave."""
    from PySide6 import QtCore

    class Clip(QtCore.QObject):
        dataChanged = QtCore.Signal()  # noqa: N815

        def __init__(self) -> None:
            super().__init__()
            self.data: QtCore.QMimeData | None = None
            self.picture = QtGui.QImage()

        def mimeData(self) -> QtCore.QMimeData | None:  # noqa: N802
            return self.data

        def image(self) -> QtGui.QImage:
            return self.picture

    clip = Clip()
    monkeypatch.setattr(hardware_profile, "_clipboard", lambda: clip)

    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        image = QtGui.QImage(6, 4, QtGui.QImage.Format.Format_ARGB32)
        image.fill(QtGui.QColor("#80336699"))
        out = [hp.load(DEVICE)]
        out += [
            hp.savePastedImage(image, DEVICE),
            hp.savePastedImage(image, DEVICE),
            hp.savePastedImage(QtGui.QImage(), DEVICE),
        ]
        clip.data = None
        out += [hp.clipboardHasImage, hp.pasteClipboardPictures(DEVICE)]
        clip.data = QtCore.QMimeData()
        clip.data.setImageData(image)
        clip.picture = image
        out += [hp.clipboardHasImage, hp.pasteClipboardPictures(DEVICE)]
        files = QtCore.QMimeData()
        files.setUrls([QtCore.QUrl.fromLocalFile(str(_png(pics / "c.png")))])
        clip.data = files
        out += [hp.clipboardHasImage, hp.pasteClipboardPictures(DEVICE)]
        photo = _png(pics / "look.png", "#808080")
        url = photo.as_uri()
        import hashlib

        look = hp.adjustedPhotoUrl(url, {"bright": 0.25, "contrast": -0.5, "grey": 1})
        # The cache name hashes the picture's own path, which differs between the runs.
        stamp = str(photo.stat().st_mtime_ns)
        key = hashlib.sha1(f"{photo}|{stamp}|0.250|-0.500|1.000".encode()).hexdigest()[
            :16
        ]
        out.append(look.endswith(f"photo-{key}.png"))
        out.append(re.sub(r"photo-[0-9a-f]{16}", "photo-<key>", look))
        out += [
            hp.adjustedPhotoUrl(url, {}),
            hp.adjustedPhotoUrl((pics / "none.png").as_uri(), {"bright": 0.5}),
        ]
        hp.cancelEdit(DEVICE)
        return out

    _same(monkeypatch, tmp_path, steps)


def test_the_area_export_and_print_match_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path, qtbot: object
) -> None:
    """saveAreaAsync writes the same file in the background and announces
    areaSaved; one at a time; a failed write names the file; Print hands the
    printing the same picture (no printer is touched here: print_area is a
    recorder)."""
    printed: list = []

    def print_area(image, width, height, title, setup):  # noqa: ANN001, ANN202
        printed.append(
            (
                image.width(),
                image.height(),
                image.format(),
                image.pixelColor(3, 2).name(QtGui.QColor.NameFormat.HexArgb),
                bytes(image.constBits()) == bytes(image_bits),
                width,
                height,
                title,
                setup,
            )
        )
        return True

    monkeypatch.setattr(hardware_profile, "print_area", print_area)
    image = QtGui.QImage(40, 30, QtGui.QImage.Format.Format_ARGB32_Premultiplied)
    image.fill(QtGui.QColor("#cc2244"))
    image_bits = bytes(image.constBits())
    results = {}
    for name, make in (
        ("py", hardware_profile.HardwareProfile),
        ("rs", rdm.HardwareProfile),
    ):
        hp = make()
        seen: list = []
        hp.exportingChanged.connect(lambda hp=hp, seen=seen: seen.append(hp.exporting))
        out = tmp_path / name / "area.png"
        out.parent.mkdir()
        with qtbot.waitSignal(hp.areaSaved, timeout=10000) as blocker:  # type: ignore[attr-defined]
            assert hp.saveAreaAsync(image, 80, 60, out.as_uri(), "png", "{}") is True
            assert hp.saveAreaAsync(image, 80, 60, out.as_uri(), "png", "{}") is False
        bad = tmp_path / name / "missing" / "x.png"
        with qtbot.waitSignal(hp.areaSaved, timeout=10000) as failed:  # type: ignore[attr-defined]
            assert hp.saveAreaAsync(image, 80, 60, bad.as_uri(), "png", "{}") is True
        results[name] = (
            blocker.args,
            out.read_bytes(),
            [failed.args[0], failed.args[1].replace(str(tmp_path / name), "<D>")],
            hp.exportError().replace(str(tmp_path / name), "<D>"),
            seen,
            hp.printImage(image, 80, 60, "Map", "{}"),
            printed.pop(),
        )
    assert results["rs"] == results["py"]


def test_a_call_back_in_mid_slot_changes_fields_as_in_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """While Save writes the module file, a call back into the same object
    (here from the store's write) loads another device: it assigns the
    device, the path and the text. Save then assigns the path and the text
    again after the write; the device stays the one the call back set. The
    last assignment wins, as in the Python object."""
    real = store.update_path
    calls: list = []

    def steps(hp, modules, pics):  # noqa: ANN001, ANN202
        # This object's device is OTHER; Save(DEVICE) assigns DEVICE first, then the
        # call back assigns OTHER again before Save ends.
        out = [hp.load(OTHER), hp.save(OTHER, _payload())]

        def update_path(path, change, who, **kw):  # noqa: ANN001, ANN003, ANN202
            if not calls:
                calls.append(1)
                out.append(("inside", hp.load(OTHER), hp.path.replace("\\\\", "/")))
            return real(path, change, who, **kw)

        monkeypatch.setattr(store, "update_path", update_path)
        out.append(hp.save(DEVICE, _payload()))
        monkeypatch.setattr(store, "update_path", real)
        calls.clear()
        out.append(("after", hp.path.replace("\\\\", "/"), hp.text))
        # "" is this object's device now: the one the call back loaded.
        out.append(("device now", hp.load(""), hp.path.replace("\\\\", "/")))
        return out

    got = _same(monkeypatch, tmp_path, steps)
    assert any(isinstance(x, list) and x and x[0] == "inside" for x in got)
