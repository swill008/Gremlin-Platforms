# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""The HidHide window (Tools > Device Setup > HidHide).

The driver client and the device list are in gremlin.hidhide_driver; the saved
setup is in gremlin.hidhide_setup."""

from __future__ import annotations

import datetime
import logging
import os
from pathlib import Path

from PySide6 import QtCore, QtGui

import gremlin.ui.type_aliases as ta
from gremlin import config, event_handler, hidhide_driver, hidhide_setup, process_paths
from gremlin.hidhide_driver import (
    _display_name,
    _hh_log,
    _vid_pid,
    driver_present,
    driver_version,
    get_active,
    get_blacklist,
    list_hid_devices,
    set_active,
    set_blacklist,
    set_inverse,
)
from gremlin.ui import device_reset_model  # noqa: F401 - registers ResetDevicesModel

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1


_DOWNLOAD = "https://github.com/nefarius/HidHide/releases"


def _module_label(dev) -> str:
    if getattr(dev, "is_virtual", False):
        return f"vJoy {int(getattr(dev, 'vjoy_id', 0) or 0)}"
    return str(getattr(dev, "name", "") or "")


def _collection_index(instance: str) -> int | None:
    import re
    text = (instance or "").upper()
    match = re.search(r"&([0-9A-F]{4})$", text)
    if match:
        return int(match.group(1), 16)
    match = re.search(r"COL(\d+)", text)
    if match:
        return max(0, int(match.group(1)) - 1)
    return None


def _module_photo(hw, name: str) -> str:
    if hw is None or not name:
        return ""
    try:
        url = hw.profilePhotoUrl(name) or ""
    except Exception:
        url = ""
    if url:
        return url
    if name.lower().startswith("vjoy"):
        try:
            return hw.profilePhotoUrl("vJoy") or ""
        except Exception:
            return ""
    return ""




def _dill_matches() -> list:
    try:
        from gremlin.device_initialization import joystick_devices
        return list(joystick_devices())
    except Exception:
        return []




def _enrich_devices(rows: list[dict]) -> list[dict]:
    photos = hidhide_setup.load_photos()
    links = hidhide_setup.load_links()
    dill_devs = _dill_matches()
    hw = None
    try:
        from gremlin.ui.hardware_profile import HardwareProfile
        hw = HardwareProfile()
    except Exception:
        hw = None
    physical = [dev for dev in dill_devs if not getattr(dev, "is_virtual", False)]
    virtual = [dev for dev in dill_devs if getattr(dev, "is_virtual", False)]
    by_vjoy = {}
    for dev in virtual:
        try:
            by_vjoy[int(dev.vjoy_id)] = dev
        except (TypeError, ValueError, AttributeError):
            continue
    known = {_module_label(dev) for dev in dill_devs if _module_label(dev)}
    present = {str(row.get("instanceId") or "").upper() for row in rows}
    used = {
        name for key, name in links.items()
        if str(key).upper() in present and name in known
    }
    changed = False
    for row in rows:
        instance = row["instanceId"]
        vid, pid = _vid_pid(instance)
        match = None
        if vid is not None and pid is not None:
            hits = []
            for dev in physical:
                try:
                    if int(dev.vendor_id) == vid and int(dev.product_id) == pid:
                        hits.append(dev)
                except Exception:
                    continue
            if len(hits) == 1:
                match = hits[0]
        if match and match.name:
            row["name"] = _display_name("", "", row.get("name") or "", match.name)
        else:
            row["name"] = _display_name("", "", row.get("name") or "", "")
        module = links.get(instance) or links.get(instance.upper(), "")
        if module not in known:
            module = ""
            if match is not None:
                module = _module_label(match)
            elif _looks_vjoy(row):
                index = _collection_index(instance)
                dev = by_vjoy.get((index + 1) if index is not None else -1)
                if dev is not None and _module_label(dev) not in used:
                    module = _module_label(dev)
                else:
                    for candidate in sorted(by_vjoy):
                        label = _module_label(by_vjoy[candidate])
                        if label and label not in used:
                            module = label
                            break
            if module:
                links[instance] = module
                used.add(module)
                changed = True
                _hh_log(f"module link {instance} -> {module}")
        elif instance not in links:
            links[instance] = module
            changed = True
        shown = hidhide_setup.card_photo(photos.get(instance) or photos.get(instance.upper(), ""))
        if shown is None:
            row["photo"] = _module_photo(hw, module)
            row["photoSource"] = "module" if row["photo"] else ""
        else:
            row["photo"] = shown
            row["photoSource"] = "override" if shown else "missing"
    if changed:
        hidhide_setup.save_links(links)
    return rows


def _sorted_devices(rows: list[dict]) -> list[dict]:
    """By name like HidHide's device list.

    The instance id keeps equal names in a fixed order.
    """
    def key(row: dict) -> tuple[str, str]:
        name = str(row.get("name") or "").lower()
        return name, str(row.get("instanceId") or "").upper()

    return sorted(rows, key=key)




def _tester_path() -> str:
    link = hidhide_setup.tester_link()
    if link is None:
        return ""
    try:
        path = link.tester_path()
    except Exception:
        logging.getLogger("system").exception("Input Tester path failed")
        return ""
    return str(path) if path else ""


STALE_RESULT = " (before the last HidHide change: run the Input Tester again)"


def _result_line(
    result: dict | None, changed_at: datetime.datetime | None = None
) -> tuple[str, bool]:
    """'Last Status' text and whether it is a Fail; a result written before
    the last HidHide change (changed_at) says so (02 S112)."""
    if not result:
        return "never run", False
    verdict = str(result.get("verdict") or "")
    written = str(result.get("written") or "")
    clock_text = ""
    stale = False
    try:
        when = datetime.datetime.fromisoformat(written)
        clock_text = when.strftime("%H:%M")
        stale = changed_at is not None and when < changed_at
    except (ValueError, TypeError):
        pass
    head = {"pass": "✓ Pass", "fail": "✗ Problem"}.get(
        verdict, "Nothing to compare"
    )
    if clock_text:
        head += f", {clock_text}"
    summary = str(result.get("summary") or "").strip()
    text = f"{head} · {summary}" if summary else head
    return text + (STALE_RESULT if stale else ""), verdict == "fail"


def _reset_available(rows: list[dict]) -> bool:
    """rows: this window's list_hid_devices rows, so opening it walks the
    device list once."""
    try:
        from gremlin import device_reset

        return bool(device_reset.list_devices([], hid_groups=rows))
    except Exception:
        logging.getLogger("system").exception("Reset Devices: device list failed")
        return False


def _same_path(a: str, b: str) -> bool:
    return os.path.normcase(os.path.normpath(a)) == os.path.normcase(os.path.normpath(b))


def _looks_vjoy(row: dict) -> bool:
    name = str(row.get("name") or "").lower()
    instance = str(row.get("instanceId") or "").upper()
    return "vjoy" in name or "HIDCLASS" in instance

@ta.QmlElement
class HidHideModel(QtCore.QObject):
    """System-wide HidHide panel. Persistent cloak, devices, and game list."""

    changed = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._present = False
        self._in_use = False
        self._active = False
        self._driver_active = False
        self._devices: list[dict] = []
        self._games: list[dict] = []
        self._gaming_only = hidhide_setup.saved_gaming_only()
        self._generation = 0
        self._last_error = ""
        # A new window starts clean; a failed setting write shows until then.
        hidhide_setup.clear_settings_error()
        self._inverse = False
        self._version = ""
        self._reset_available = False
        hidhide_setup.ensure_options()
        self.reload()
        # A stick plugged in or out shows (or leaves) the list while open.
        event_handler.EventListener().device_change_event.connect(self.reload)
        # Input Tester (02 D-02-INPUT-TESTER): last result, path checks.
        self._tester_message = ""
        self._game_problems: list[str] = []
        self._tester_problem = ""
        # Listed programs started before the last HidHide change.
        self._stale_games: list[str] = []
        self._stale_tester = ""
        self._result_text, self._result_failed = _result_line(None)
        self._path_timer = QtCore.QTimer(self)
        self._path_timer.setInterval(5000)
        self._path_timer.timeout.connect(self._check_paths)
        self._read_result()
        link = hidhide_setup.tester_link()
        if link is not None:
            try:
                from gremlin.ui import input_tester_model

                input_tester_model.watcher().resultChanged.connect(self._read_result)
            except Exception:
                logging.getLogger("system").exception("Input Tester watcher not connected")

    @QtCore.Slot()
    def reload(self) -> None:
        self._present = driver_present()
        # 02 S67 (D-02-HIDHIDE-BUSY): access denied is HidHide's window open.
        self._in_use = (
            not self._present
            and hidhide_driver.last_open_error() == hidhide_driver.ERROR_ACCESS_DENIED
        )
        self._driver_active = get_active() if self._present else False
        saved_cloak = hidhide_setup.saved_cloak()
        self._active = bool(saved_cloak) if saved_cloak is not None else False
        saved_block = hidhide_setup.saved_block_list()
        self._inverse = bool(saved_block) if saved_block is not None else False
        self._version = driver_version() if self._present else ""
        saved_ids = {i.upper() for i in (hidhide_setup.saved_hidden() or [])}
        driver_ids = {i.upper() for i in get_blacklist()} if self._present else set()
        self._devices = []
        try:
            rows = list_hid_devices(self._gaming_only)
        except Exception:
            logging.getLogger("system").exception("HidHide device list failed")
            rows = []
        # Before _enrich_devices changes names: Reset Devices reads them raw.
        self._reset_available = _reset_available(rows)
        # Only from the full list: Gaming only leaves plugged-in devices out.
        if rows and not self._gaming_only:
            hidhide_setup.forget_unlisted_photos(rows)
        built = []
        for row in _enrich_devices(rows):
            item = dict(row)
            ids = [str(x).upper() for x in (item.get("instanceIds") or [item.get("instanceId")]) if x]
            item["session"] = any(i in saved_ids for i in ids)
            item["clientBlocked"] = any(i in driver_ids for i in ids)
            item["hidden"] = item["clientBlocked"]
            item["confirmed"] = bool(self._driver_active and item["clientBlocked"])
            built.append(item)
        self._devices = _sorted_devices(built)
        self._games = hidhide_setup.load_games()
        self._generation += 1
        _hh_log(
            f"reload present={self._present} in_use={self._in_use} "
            f"version={self._version} cloak={self._active} "
            f"driver={self._driver_active} inverse={self._inverse} "
            f"client={len(driver_ids)} rows={len(self._devices)}"
        )
        self.changed.emit()

    @QtCore.Property(bool, notify=changed)
    def installed(self) -> bool:
        return self._present

    @QtCore.Property(bool, notify=changed)
    def inUse(self) -> bool:
        """HidHide is there but another program (its own window) holds it."""
        return self._in_use

    @QtCore.Property(str, notify=changed)
    def driverVersion(self) -> str:
        return self._version

    @QtCore.Property(int, constant=True)
    def windowWidth(self) -> int:
        hidhide_setup.ensure_options()
        try:
            return max(480, int(config.Configuration().value(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_W)))
        except (TypeError, ValueError):
            return 720

    @QtCore.Property(int, constant=True)
    def windowHeight(self) -> int:
        hidhide_setup.ensure_options()
        try:
            return max(360, int(config.Configuration().value(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_H)))
        except (TypeError, ValueError):
            return 640

    @QtCore.Slot(int, int)
    def saveWindowSize(self, width: int, height: int) -> None:
        hidhide_setup.ensure_options()
        cfg = config.Configuration()
        cfg.set(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_W, max(480, min(8000, int(width))))
        cfg.set(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_H, max(360, min(8000, int(height))))

    @QtCore.Property(int, constant=True)
    def splitRatio(self) -> int:
        """The device list's share of the divider, in thousandths. Kept with
        the other window layout (window_placement); a value saved the old way
        here is the starting point."""
        from gremlin.ui import window_placement

        old = 600
        hidhide_setup.ensure_options()
        try:
            old = int(config.Configuration().value(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_SPLIT))
        except (TypeError, ValueError):
            pass
        share = window_placement.split_ratio("hardwareHide", old / 1000)
        return max(150, min(850, int(round(share * 1000))))

    @QtCore.Slot(int)
    def saveSplitRatio(self, ratio: int) -> None:
        from gremlin.ui import window_placement

        window_placement.save_split("hardwareHide", max(150, min(850, int(ratio))) / 1000)

    @QtCore.Property(bool, notify=changed)
    def cloakOn(self) -> bool:
        return self._active

    @QtCore.Property(bool, notify=changed)
    def inverseOn(self) -> bool:
        return self._inverse

    @QtCore.Slot(bool, result=bool)
    def setInverse(self, on: bool) -> bool:
        if not self._present or not hidhide_setup.hidhide_managed():
            return False
        if not set_inverse(bool(on)):
            self._last_error = hidhide_driver.last_error() or "HidHide driver call failed."
            self.reload()
            return False
        hidhide_setup.save_list_mode(bool(on))
        self._inverse = bool(on)
        self._last_error = ""
        self._sync_whitelist()
        self.reload()
        hidhide_setup.tell_link_hidhide_changed("mode")
        return True

    @QtCore.Property(bool, notify=changed)
    def gamingOnly(self) -> bool:
        return self._gaming_only

    @QtCore.Slot(bool)
    def setGamingOnly(self, on: bool) -> None:
        self._gaming_only = bool(on)
        hidhide_setup.save_gaming_only(self._gaming_only)
        self.reload()

    @QtCore.Property(int, notify=changed)
    def generation(self) -> int:
        return self._generation

    @QtCore.Property(str, notify=changed)
    def lastError(self) -> str:
        return self._last_error or hidhide_setup.settings_error()

    @QtCore.Property(int, notify=changed)
    def deviceCount(self) -> int:
        return len(self._devices)

    
    @QtCore.Property(int, notify=changed)
    def gameCount(self) -> int:
        return len(self._games)

    @QtCore.Slot(int, result="QVariant")
    def deviceAt(self, index: int):
        if 0 <= index < len(self._devices):
            return self._devices[index]
        return {}

    @QtCore.Slot(int, result="QVariant")
    def gameAt(self, index: int):
        if 0 <= index < len(self._games):
            return self._games[index]
        return {}

    @QtCore.Property(bool, notify=changed)
    def gremlinControl(self) -> bool:
        return hidhide_setup.hidhide_managed()

    @QtCore.Slot(bool, result=bool)
    def setGremlinControl(self, on: bool) -> bool:
        if not self._present:
            return False
        if on:
            hidhide_setup.mark_managed()
            hidhide_setup.apply_saved_list()
        else:
            hidhide_setup.clear_managed()
        self.reload()
        hidhide_setup.tell_link_hidhide_changed("settings")
        return True

    @QtCore.Property(bool, notify=changed)
    def startOn(self) -> bool:
        return hidhide_setup.start_enabled()

    @QtCore.Slot(bool, result=bool)
    def setStartOn(self, on: bool) -> bool:
        hidhide_setup.save_start(bool(on))
        self.changed.emit()
        return True

    @QtCore.Slot(bool, result=bool)
    def setCloak(self, on: bool) -> bool:
        if not self._present or not hidhide_setup.hidhide_managed():
            return False
        if not set_active(bool(on)):
            # Same as the per-device switches: say why and show the real state.
            self._last_error = hidhide_driver.last_error() or "HidHide driver call failed."
            _hh_log(f"set active failed: {self._last_error}", logging.WARNING)
            self.reload()
            return False
        self._last_error = ""
        hidhide_setup.save_cloak(bool(on))
        self.reload()
        hidhide_setup.tell_link_hidhide_changed("cloak")
        return True

    @QtCore.Slot(str, bool, result=bool)
    def setDeviceHidden(self, instance_id: str, hidden: bool) -> bool:
        if not self._present or not instance_id or not hidhide_setup.hidhide_managed():
            return False
        group_ids = [instance_id]
        for row in self._devices:
            ids = row.get("instanceIds") or [row.get("instanceId")]
            if instance_id.upper() in {str(x).upper() for x in ids}:
                group_ids = [str(x) for x in ids if x]
                break
        drop = {x.upper() for x in group_ids}
        base = hidhide_setup.saved_hidden()
        if base is None:
            base = []
        kept = [i for i in base if i.upper() not in drop]
        if hidden:
            have = {i.upper() for i in kept}
            for group_id in group_ids:
                if group_id.upper() not in have:
                    kept.append(group_id)
                    have.add(group_id.upper())
        _hh_log(f"set hidden={bool(hidden)} id={instance_id} group={group_ids} blacklist={kept}")
        # Saved only after the driver accepts it (02 Q14), as HidHide
        # Enabled: a refused tick left the saved list and the driver apart.
        if not set_blacklist(kept):
            self._last_error = hidhide_driver.last_error() or "HidHide driver call failed."
            _hh_log(f"set blacklist failed: {self._last_error}", logging.WARNING)
            self.reload()
            return False
        hidhide_setup.save_hidden(kept)
        self._last_error = ""
        self.reload()
        hidhide_setup.tell_link_hidhide_changed("hidden devices")
        return True

    @QtCore.Slot(str, str, result=bool)
    def addGame(self, name: str, path: str) -> bool:
        path = str(Path(path).resolve()) if path else ""
        if not path:
            return False
        label = (name or "").strip() or Path(path).stem
        rows = [r for r in self._games if Path(r["path"]).resolve().as_posix().lower() != Path(path).as_posix().lower()]
        rows.append({"name": label, "path": path})
        rows.sort(key=lambda r: r["name"].lower())
        hidhide_setup.save_games(rows)
        self._games = rows
        self._sync_whitelist()
        self.changed.emit()
        hidhide_setup.tell_link_hidhide_changed("program list")
        return True

    @QtCore.Slot(str, result=bool)
    def removeGame(self, path: str) -> bool:
        rows = [r for r in self._games if r["path"] != path]
        hidhide_setup.save_games(rows)
        self._games = rows
        self._sync_whitelist()
        self.changed.emit()
        hidhide_setup.tell_link_hidhide_changed("program list")
        return True

    @QtCore.Slot(str, str, result=bool)
    def setDevicePhoto(self, instance_id: str, path: str) -> bool:
        if not instance_id or not path:
            return False
        src = Path(path)
        if not src.is_file():
            # QML file url
            text = path
            if text.startswith("file:///"):
                text = text[8:]
            src = Path(text)
        if not src.is_file():
            return False
        # The picture is used where it is (the folder it was picked from):
        # nothing is copied or deleted. If it is moved or deleted later, the
        # card shows no picture until another is picked.
        photos = hidhide_setup.load_photos()
        photos[instance_id] = str(src.resolve())
        hidhide_setup.save_photos(photos)
        self.reload()
        return True

    @QtCore.Slot()
    def refresh(self) -> None:
        self.reload()

    @QtCore.Slot()
    def openDownload(self) -> None:
        QtGui.QDesktopServices.openUrl(QtCore.QUrl(_DOWNLOAD))

    @QtCore.Slot()
    def openGameControllers(self) -> None:
        if os.name != "nt":
            return
        import subprocess
        try:
            subprocess.Popen(
                ["rundll32.exe", "shell32.dll,Control_RunDLL", "joy.cpl"],
                close_fds=True,
            )
        except OSError as exc:
            _hh_log(f"joy.cpl failed: {exc}", logging.WARNING)

    def _sync_whitelist(self) -> None:
        if not self._present:
            return
        hidhide_setup.apply_saved_list()

    # Input Tester ---------------------------------------------------------

    @QtCore.Slot()
    def _read_result(self) -> None:
        link = hidhide_setup.tester_link()
        result = None
        change = None
        if link is not None:
            try:
                result = link.last_result()
                change = link.last_hidhide_change()
            except Exception:
                logging.getLogger("system").exception("Input Tester result not read")
        line = _result_line(result, change[0] if change else None)
        if line != (self._result_text, self._result_failed):
            self._result_text, self._result_failed = line
            self.changed.emit()

    @QtCore.Slot()
    def _check_paths(self) -> None:
        """Wrong game copies running, old tester entry; and the result again
        in case its watch was missed."""
        try:
            images = process_paths.running_images()
        except Exception:
            logging.getLogger("system").exception("Process list failed")
            images = []
        games = process_paths.game_path_problems(self._games, images)
        tester = process_paths.tester_path_problem(
            [r["path"] for r in self._games], _tester_path()
        )
        stale_games, stale_tester = self._stale_programs()
        if (
            games != self._game_problems or tester != self._tester_problem
            or stale_games != self._stale_games or stale_tester != self._stale_tester
        ):
            for line in games:
                if line not in self._game_problems:
                    _hh_log(f"game path: {line}", logging.WARNING)
            for line in [*stale_games, stale_tester]:
                if line and line not in [*self._stale_games, self._stale_tester]:
                    _hh_log(f"started before change: {line}", logging.WARNING)
            self._game_problems = games
            self._tester_problem = tester
            self._stale_games = stale_games
            self._stale_tester = stale_tester
            self.changed.emit()
        self._read_result()

    def _stale_programs(self) -> tuple[list[str], str]:
        """Warnings for programs on the list (games, the Input Tester)
        running since before Gremlin's last HidHide change; none when no
        change is known."""
        link = hidhide_setup.tester_link()
        change = None
        if link is not None:
            try:
                change = link.last_hidhide_change()
            except Exception:
                logging.getLogger("system").exception("HidHide change not read")
        if change is None:
            return [], ""
        tester = _tester_path()
        listed = [str(r["path"]) for r in self._games if r.get("path")]
        if not listed:
            return [], ""
        try:
            programs = process_paths.running_programs(listed)
        except Exception:
            logging.getLogger("system").exception("Process list failed")
            programs = []
        games: list[str] = []
        tester_text = ""
        for path, start in process_paths.started_before(programs, listed, change[0]):
            text = process_paths.stale_text(path, start, change[0])
            if tester and _same_path(path, tester):
                tester_text = tester_text or text
            else:
                games.append(text)
        return games, tester_text

    @QtCore.Slot(bool)
    def setPageOpen(self, open_: bool) -> None:
        """The page checks paths when shown and every 5 s while shown."""
        if open_:
            self._check_paths()
            self._path_timer.start()
        else:
            self._path_timer.stop()

    @QtCore.Property(str, notify=changed)
    def lastTesterResult(self) -> str:
        return self._result_text

    @QtCore.Property(bool, notify=changed)
    def lastTesterFailed(self) -> bool:
        return self._result_failed

    @QtCore.Property(list, notify=changed)
    def gamePathProblems(self) -> list:
        return list(self._game_problems)

    @QtCore.Property(str, notify=changed)
    def testerPathProblem(self) -> str:
        return self._tester_problem

    @QtCore.Property(list, notify=changed)
    def staleGameWarnings(self) -> list:  # noqa: N802 - QML name
        return list(self._stale_games)

    @QtCore.Property(str, notify=changed)
    def staleTesterWarning(self) -> str:  # noqa: N802 - QML name
        return self._stale_tester

    # Reset Devices (D-02-RESET-DEVICES) -------------------------------------

    @QtCore.Property(bool, notify=changed)
    def resetAvailable(self) -> bool:  # noqa: N802 - QML name
        """A physical USB game controller is plugged in."""
        return self._reset_available

    @QtCore.Slot(result="QVariant")
    def resetContext(self) -> dict:  # noqa: N802 - QML name
        """What the Reset Devices window needs from HidHide: the hidden
        ids, the program list and Gremlin names (devices that aren't
        plugged in are never listed, 02 S144)."""
        hidden = [str(i) for i in get_blacklist()] if self._present else []
        saved = hidhide_setup.saved_hidden() or []
        links = hidhide_setup.load_links()
        return {
            # HidHide's hidden list; without the driver, the saved one.
            "hiddenIds": hidden if self._present else saved,
            "games": [g["path"] for g in self._games],
            "names": {k: v for k, v in links.items() if v},
        }

    @QtCore.Slot(result=str)
    def restartInputTester(self) -> str:  # noqa: N802 - QML name
        """Starts a fresh Input Tester; the old one is never closed from
        here (its own banner and the warning say to close it). (S118)"""
        return self._launch_tester(fresh=True)

    @QtCore.Property(str, notify=changed)
    def testerPath(self) -> str:
        return _tester_path()

    @QtCore.Property(bool, notify=changed)
    def testerOnList(self) -> bool:
        current = _tester_path()
        return bool(current) and any(_same_path(r["path"], current) for r in self._games)

    @QtCore.Property(str, notify=changed)
    def testerMessage(self) -> str:
        return self._tester_message

    @QtCore.Slot(result=str)
    def openInputTester(self) -> str:
        """Starts the tester, or brings the open one to the front (S110)."""
        return self._launch_tester(fresh=False)

    def _launch_tester(self, fresh: bool) -> str:
        link = hidhide_setup.tester_link()
        if link is None:
            message = (
                "The Input Tester isn't built. From the program folder run: "
                "python tools/build_input_tester.py"
            )
        else:
            try:
                started = link.launch(fresh=True) if fresh else link.launch()
                message = started or ""
            except Exception as exc:
                logging.getLogger("system").exception("Input Tester launch failed")
                message = f"The Input Tester didn't start: {exc}"
        self._tester_message = message
        self.changed.emit()
        return message

    @QtCore.Slot(result=bool)
    def addInputTesterToList(self) -> bool:
        current = _tester_path()
        if not self._present or not hidhide_setup.hidhide_managed() or not current:
            return False
        if not self.addGame("Gremlin Input Tester", current):
            return False
        self._check_paths()
        return True

    @QtCore.Slot(result=bool)
    def updateTesterPath(self) -> bool:
        current = _tester_path()
        if not self._present or not hidhide_setup.hidhide_managed() or not current:
            return False
        old = process_paths.old_tester_entry([r["path"] for r in self._games], current)
        if not old:
            return False
        name = next((r["name"] for r in self._games if r["path"] == old), "")
        self._games = [r for r in self._games if r["path"] != old]
        if not self.addGame(name or "Gremlin Input Tester", current):
            return False
        _hh_log(f"tester path updated {old} -> {current}", logging.INFO)
        self._check_paths()
        return True
