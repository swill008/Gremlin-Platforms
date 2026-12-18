# ruff: noqa: E501
# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""FROZEN copy (2026-12-12) of the Device Pack slots and helpers that lived in
gremlin/ui/hardware_profile.py before the Export / Import Device window moved to
Rust (native/crates/ui/src/device_pack_model.rs). Nothing in the program uses it:
gen_golden.py drives it over fakes to make golden.json, the record of what the
Python slots did, which the Rust tests compare against. Verbatim apart from the
class (a subclass that adds the removed slots) and the imports.
"""

from __future__ import annotations

# The base class is the Python HardwareProfile, moved to Rust (H23): its frozen copy.
import importlib.util as _util  # noqa: E402
import json
import logging
import sys as _sys  # noqa: E402
from collections.abc import Callable
from pathlib import Path

from PySide6 import QtCore, QtGui

from gremlin.modules import store

_base = Path(__file__).resolve().parents[2] / "device_map" / "testdata" / "frozen_hardware_profile.py"
hp = _sys.modules.get("frozen_hardware_profile")
if hp is None:
    _spec = _util.spec_from_file_location("frozen_hardware_profile", _base)
    hp = _util.module_from_spec(_spec)
    _sys.modules["frozen_hardware_profile"] = hp
    _spec.loader.exec_module(hp)
from gremlin.ui.util import to_local_path  # noqa: E402

_match_pack_device = store.match_known_device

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
            error = hp.export_failure(dest, fallback="the file couldn't be written there")
        except Exception:
            error = f"The export failed. The program couldn't write {Path(dest).name}. Choose another folder and try again."
        result = {"ok": False, "error": error}
    try:
        done(json.dumps(result))
    except RuntimeError:
        # The Device Pack window closed while it ran: nobody to tell.
        pass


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
    return hp._autosave(
        name, guid, "pack", f"Autosave: before Import Device {gmap_path.stem}",
        hp._open_profile_paths(),
    )


class HardwareProfile(hp.HardwareProfile):
    """HardwareProfile as it was with the Device Pack slots."""

    packExportingChanged = QtCore.Signal()
    packExported = QtCore.Signal(str)
    _packDone = QtCore.Signal(str)

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        super().__init__(parent)
        self._pack_exporting = False
        self._packDone.connect(
            self._pack_done, QtCore.Qt.ConnectionType.QueuedConnection
        )

    @QtCore.Slot(result=str)
    def packDevices(self) -> str:
        """Device Pack's list: each row says whether it can be exported and
        is marked "(file damaged)" when its module file can't be read
        (08 S106)."""
        from gremlin.device_pack import pack_devices

        return json.dumps({"ok": True, "devices": pack_devices()})

    @QtCore.Slot(str, str, result=str)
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
        resolve = self._resolver_for(name, guid)
        # None yet, or damaged (08 S51, Q19).
        refused = export_refusal(path)
        doc = {} if refused else store.read_path(path)
        if not doc:
            return json.dumps({
                "ok": False,
                "error": refused or "This device has no module file yet, so there's nothing to export.",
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

    @QtCore.Slot(str, result=str)
    def peekPackZip(self, zip_url: str) -> str:
        from gremlin.device_pack import describe_zip

        try:
            src = to_local_path(zip_url)
        except Exception:
            return json.dumps({"ok": False, "error": "Cannot read that file."})
        if not src or not src.is_file():
            return json.dumps({"ok": False, "error": "The program couldn't find that file. Check the file name and try again."})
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
            return "The program can't save to that location. Choose another folder."
        if not dest or not str(dest).strip() or dest.name in ("", GMAP_EXT):
            return "The program can't save to that location. Choose another folder."
        if dest.suffix.lower() != GMAP_EXT:
            dest = dest.with_suffix(GMAP_EXT)
        if not hp._outside_maps(dest):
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

    @QtCore.Slot(str, str, str, result=str)
    def exportPack(self, device_name: str, dest_url: str, options: str) -> str:
        """Export on the calling thread (scripts and tests); the window uses
        exportPackAsync. options: {"modes": [...] (or absent: all),
        "author", "note", "guid"}: with a guid, that device by its id
        (twins, 08 S106a); without, by name (refused for twins)."""
        from gremlin.device_pack import assemble, save_pack

        modes, notes, guid = self._pack_options(options)
        built = assemble(
            device_name, self._resolver_for(device_name, guid), modes, notes, guid=guid
        )
        if isinstance(built, str):
            return json.dumps({"ok": False, "error": built})
        data, info = built
        dest = self._pack_dest(dest_url)
        if isinstance(dest, str):
            return json.dumps({"ok": False, "error": dest})
        return json.dumps(save_pack(data, info, dest))

    @QtCore.Slot(str, str, str, result=str)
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
                "error": "An export is still being written. Wait for it to finish, then try again.",
            })
        modes, notes, guid = self._pack_options(options)
        plan = plan_pack(
            device_name, self._resolver_for(device_name, guid), modes, notes, guid=guid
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
                self._packDone.emit,
            )
        except Exception:
            logging.getLogger("system").exception("Could not start the export")
            self._pack_exporting = False
            return json.dumps({
                "ok": False,
                "error": "The export couldn't start. Try again.",
            })
        self.packExportingChanged.emit()
        return json.dumps({"ok": True, "started": True})

    @QtCore.Slot(str)
    def _pack_done(self, result: str) -> None:
        """The pack worker's result, on the main thread (queued)."""
        self._pack_exporting = False
        self.packExportingChanged.emit()
        self.packExported.emit(result)

    @QtCore.Property(bool, notify=packExportingChanged)
    def packExporting(self) -> bool:
        """A Device Pack export started by exportPackAsync has not announced
        its result."""
        return self._pack_exporting

    @QtCore.Slot(str, str, str, result=str)
    def importPack(self, zip_url: str, target_name: str, selection: str) -> str:
        try:
            src = to_local_path(zip_url)
        except Exception:
            return json.dumps({"ok": False, "error": "Cannot read that file."})
        if not src or not src.is_file():
            return json.dumps({"ok": False, "error": "The program couldn't find that file. Check the file name and try again."})
        # Nothing unexpected reaches QML: a pack that breaks the reader or
        # the import is an error the window shows, and the log has why.
        try:
            return self._import_pack(Path(src), target_name, selection)
        except Exception as exc:
            hp.syslog.exception(f"Export / Import Device: import of {src} failed")
            error = f"The program can't read this file ({exc}). Check that it's a device file (.gmap)."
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
                return json.dumps({"ok": False, "error": "The program couldn't read your selection. Choose it again and try again."})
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

    @QtCore.Slot(str, str, str, result=str)
    def previewPackImport(self, zip_url: str, target_name: str, selection: str) -> str:
        """What Import would replace, for the warning before it.
        selection["target"]: "new" | "existing" (absent: "existing")."""
        from gremlin.device_pack import preview_import, preview_new

        try:
            src = to_local_path(zip_url)
            chosen = json.loads(selection) if str(selection or "").strip() else {}
        except Exception:
            error = "The program couldn't read the file or your selection. Choose them again and try again."
            return json.dumps({"ok": False, "error": error})
        if not src or not src.is_file():
            return json.dumps({"ok": False, "error": "The program couldn't find that file. Check the file name and try again."})
        chosen = chosen if isinstance(chosen, dict) else {}
        if chosen.get("target") == "new":
            return json.dumps(preview_new(Path(src), target_name, chosen))
        target_guid = str(chosen.get("targetGuid") or "").strip()
        return json.dumps(
            preview_import(Path(src), target_name, chosen, target_guid=target_guid)
        )

    @QtCore.Slot(result=str)
    @QtCore.Slot(bool, result=str)
    def undoPackImport(self, force: bool = False) -> str:
        """Restore Import. A file saved again since the import makes it ask
        first ({"ask": True, "changed": [...]}); force: the user said yes."""
        from gremlin.device_pack import undo_import

        return json.dumps(undo_import(bool(force)))

    @QtCore.Slot()
    def keepPackImport(self) -> None:
        """The last import stays: Restore Import is no longer offered."""
        from gremlin.device_pack import drop_import_undo

        drop_import_undo()

    @QtCore.Slot()
    def dropPackPreview(self) -> None:
        """The Device Pack window closed: its preview pictures go."""
        from gremlin.device_pack import drop_preview

        drop_preview()

    @QtCore.Slot(result=bool)
    def canUndoPackImport(self) -> bool:
        from gremlin.device_pack import can_undo_import

        return can_undo_import()

    @QtCore.Slot(str)
    def showFolder(self, folder_url: str) -> None:
        """Opens a folder in Explorer (Show Folder after Export)."""
        QtGui.QDesktopServices.openUrl(QtCore.QUrl(folder_url))
