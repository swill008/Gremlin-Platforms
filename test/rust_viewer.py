# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the vJoy Viewer's Rust models (ModulePairDeviceModel,
ModulePairAxisModel,
ModulePairButtonModel and PairLiveThrottle, Gremlin.Backend, native/crates/ui source
input_viewer_model.rs) made the way the viewer's QML makes them, over the real Python
side (gremlin.ui.rust_install._ViewerBackend over gremlin.ui.module_pairing and
gremlin.pairing). Nothing else real is touched.

The classes read like the old Python models: `rowCount`, `index`, `data`, `roleNames`,
`modelReset` and the other item-model signals (through `__getattr__`), `_rows` (a list
of
dicts by role name), `count`, the properties through `.guid` and `.deviceName`, the live
values `axisValue(id)`, `buttonValue(id)`, `hatValue(id)`, `vjoyAxisValue(guid, id)`,
`vjoyButtonValue(guid, id)`, the stamps, and the slots `reload`, `_reload`,
`_reloadSoon`,
`_refreshVjoyIds`, `_pollVjoy`, `_flush` and `_onEvent` through QML expressions (see
rust_models.py). An object is deleted when its wrapper is garbage collected, as a Python
model was; `ALIVE` holds the wrappers still referenced."""

from __future__ import annotations

import json
import weakref
from typing import Any

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

DEVICE_ROLES = ("guid", "name", "pairLabel", "mapped", "deviceName", "destEmpty")
MAPPED_ROLES = (
    "identifier",
    "label",
    "vjoyId",
    "vjoyInput",
    "vjoyLabel",
    "vjoyGuid",
    "destClaimed",
)

# The wrappers still referenced (a card left alive answers later tests' notices).
ALIVE: weakref.WeakSet[Any] = weakref.WeakSet()


def install(backend: object | None = None) -> None:
    from gremlin.ui import rust_install

    rust_install.install_viewer(backend)


class _Made:
    _type = ""

    def __init__(self, backend: object | None = None) -> None:
        install(backend)
        made = rust_models.Made(self._type)
        self._made = made
        self.m: QtCore.QObject = made.m
        ALIVE.add(self)

    def __del__(self) -> None:
        m = self.__dict__.get("m")
        # A wrapper made by `of` does not own the model.
        owns = self.__dict__.get("_made") is not None
        if owns and m is not None and shiboken6.isValid(m):
            shiboken6.delete(m)

    def deleteLater(self) -> None:  # noqa: N802
        if shiboken6.isValid(self.m):
            self.m.deleteLater()
        ALIVE.discard(self)

    def delete(self) -> None:
        """Deletes the object at once (a test's end)."""
        if shiboken6.isValid(self.m):
            shiboken6.delete(self.m)
        ALIVE.discard(self)

    def isValid(self) -> bool:  # noqa: N802
        return bool(shiboken6.isValid(self.m))

    @classmethod
    def of(cls, model: QtCore.QObject | None) -> Any:  # noqa: ANN401
        """A Rust model some QML page made (a window's), as this wrapper (None for
        None)."""
        if model is None:
            return None
        self = object.__new__(cls)
        self.__dict__["m"] = model
        self.__dict__["_made"] = None
        return self

    def _call(self, code: str) -> object:
        """`code` as a QML expression with the model as its scope."""
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(self.m), self.m, code
        ).evaluate()
        return value

    def _slot(self, code: str) -> None:
        """A slot call, then the event loop turns (queued work arrives)."""
        self._call(code)
        rust_models.settle()

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("__") or name in {"m", "_made", "_item"}:
            raise AttributeError(name)
        return getattr(self._item, name)

    @property
    def _item(self) -> QtCore.QAbstractListModel:
        return shiboken6.wrapInstance(  # type: ignore[no-any-return]
            shiboken6.getCppPointer(self.m)[0], QtCore.QAbstractListModel
        )

    def prop(self, name: str) -> object:
        return self.m.property(name)


class _List(_Made):
    _roles: tuple[str, ...] = ()

    @property
    def count(self) -> int:
        return int(self.m.property("count"))  # type: ignore[call-overload]

    @property
    def _rows(self) -> list[dict]:
        item = self._item
        out = []
        for row in range(item.rowCount()):
            index = item.index(row, 0)
            out.append(
                {
                    role: item.data(index, QtCore.Qt.ItemDataRole.UserRole + 1 + i)
                    for i, role in enumerate(self._roles)
                }
            )
        return out

    def reload(self) -> None:
        self._slot("reload()")


class ModulePairDeviceModel(_List):
    _type = "ModulePairDeviceModel"
    _roles = DEVICE_ROLES


class _Mapped(_List):
    _roles = MAPPED_ROLES

    @property
    def guid(self) -> str:
        return str(self.m.property("guid"))

    @guid.setter
    def guid(self, value: str) -> None:
        self.m.setProperty("guid", value)

    @property
    def deviceName(self) -> str:  # noqa: N802
        return str(self.m.property("deviceName"))

    @deviceName.setter
    def deviceName(self, value: str) -> None:  # noqa: N802
        self.m.setProperty("deviceName", value)

    def _reload(self) -> None:
        self._slot("_reload()")

    def _reload_soon(self) -> None:
        self._slot("_reloadSoon()")


class ModulePairAxisModel(_Mapped):
    _type = "ModulePairAxisModel"


class ModulePairButtonModel(_Mapped):
    _type = "ModulePairButtonModel"


class _Signal:
    def __init__(self, model: QtCore.QObject, signature: str) -> None:
        self._model = model
        self._signature = signature

    def connect(self, slot: Any) -> None:  # noqa: ANN401
        QtCore.QObject.connect(self._model, QtCore.SIGNAL(self._signature), slot)


class PairLiveThrottle(_Made):
    _type = "PairLiveThrottle"

    def __init__(self, backend: object | None = None) -> None:
        super().__init__(backend)
        self.stampChanged = _Signal(self.m, "stampChanged()")  # noqa: N815
        self.axisStampChanged = _Signal(self.m, "axisStampChanged()")  # noqa: N815
        self.buttonStampChanged = _Signal(self.m, "buttonStampChanged()")  # noqa: N815
        self.hatStampChanged = _Signal(self.m, "hatStampChanged()")  # noqa: N815

    @property
    def guid(self) -> str:
        return str(self.m.property("guid"))

    @guid.setter
    def guid(self, value: str) -> None:
        self.m.setProperty("guid", value)

    stamp = property(lambda self: int(self.m.property("stamp")))  # type: ignore[call-overload]
    axisStamp = property(lambda self: int(self.m.property("axisStamp")))  # type: ignore[call-overload]  # noqa: N815
    buttonStamp = property(lambda self: int(self.m.property("buttonStamp")))  # type: ignore[call-overload]  # noqa: N815
    hatStamp = property(lambda self: int(self.m.property("hatStamp")))  # type: ignore[call-overload]  # noqa: N815

    def axisValue(self, identifier: int) -> float:  # noqa: N802
        return float(self._call(f"axisValue({int(identifier)})"))  # type: ignore[arg-type]

    def buttonValue(self, identifier: int) -> float:  # noqa: N802
        return float(self._call(f"buttonValue({int(identifier)})"))  # type: ignore[arg-type]

    def hatValue(self, identifier: int) -> float:  # noqa: N802
        return float(self._call(f"hatValue({int(identifier)})"))  # type: ignore[arg-type]

    def vjoyAxisValue(self, guid: str, identifier: int) -> float:  # noqa: N802
        code = f"vjoyAxisValue({json.dumps(guid)}, {int(identifier)})"
        return float(self._call(code))  # type: ignore[arg-type]

    def vjoyButtonValue(self, guid: str, identifier: int) -> float:  # noqa: N802
        code = f"vjoyButtonValue({json.dumps(guid)}, {int(identifier)})"
        return float(self._call(code))  # type: ignore[arg-type]

    def _refresh_vjoy_ids(self) -> None:
        self._slot("_refreshVjoyIds()")

    def _poll_vjoy(self) -> None:
        self._slot("_pollVjoy()")

    def _flush(self) -> None:
        self._slot("_flush()")


class ViewerDeviceModel(_List):
    """The Device Mapping Editor's device list."""

    _type = "ViewerDeviceModel"
    _roles = ("guid", "name", "pairLabel", "mapped")

    def available(self, guid: str, name: str) -> bool:
        return bool(self._call(f"available({json.dumps(guid)}, {json.dumps(name)})"))

    def listRows(self) -> list:  # noqa: N802
        return list(self._call("listRows()"))  # type: ignore[call-overload]


class ModuleClaimedInputModel(_Mapped):
    """The controls an input module passes (Device Bindings, Output View)."""

    _type = "ModuleClaimedInputModel"
    _roles = ()

    @property
    def _rows(self) -> list[dict]:
        return [
            {
                "kind": self.kindAt(i),
                "hwId": self.hwIdAt(i),
                "deviceIndex": self.deviceIndexAt(i),
                "name": self.nameAt(i),
            }
            for i in range(self.rowCount())
        ]

    def setMode(self, mode: str) -> None:  # noqa: N802
        self._slot(f"setMode({json.dumps(mode)})")

    def deviceIndexAt(self, row: int) -> int:  # noqa: N802
        return int(self._call(f"deviceIndexAt({int(row)})"))  # type: ignore[call-overload]

    def kindAt(self, row: int) -> str:  # noqa: N802
        return str(self._call(f"kindAt({int(row)})"))

    def hwIdAt(self, row: int) -> int:  # noqa: N802
        return int(self._call(f"hwIdAt({int(row)})"))  # type: ignore[call-overload]

    def nameAt(self, row: int) -> str:  # noqa: N802
        return str(self._call(f"nameAt({int(row)})"))

    def description(self, row: int) -> object:
        item = self._item
        return item.data(item.index(row, 0), QtCore.Qt.ItemDataRole.UserRole + 5)

    def _device_list_changed(self) -> None:
        self._slot("_deviceListChanged()")

    def _refresh_one(self, index: int = 0) -> None:
        self._slot(f"_refreshOne({int(index)})")

    @property
    def _device(self) -> object | None:
        """Python's `_device`: something when the device was read, else None."""
        return True if self._call("_hasDevice()") else None


class DeviceLiveState(_Made):
    """The live values of one device."""

    _type = "DeviceLiveState"

    def __init__(
        self, backend: object | None = None, liveWhileActive: bool = False  # noqa: N803
    ) -> None:
        super().__init__(backend)
        if liveWhileActive:
            self.m.setProperty("liveWhileActive", True)
        for name in (
            "guid",
            "deviceName",
            "liveWhileActive",
            "stamp",
            "locked",
            "driven",
        ):
            setattr(self, f"{name}Changed", _Signal(self.m, f"{name}Changed()"))

    def _set(self, name: str, value: object) -> None:
        self.m.setProperty(name, value)

    def __setattr__(self, name: str, value: object) -> None:
        if name in {"guid", "deviceName", "liveWhileActive", "locked"}:
            self.m.setProperty(name, value)
        else:
            object.__setattr__(self, name, value)

    guid = property(lambda self: str(self.m.property("guid")))
    deviceName = property(lambda self: str(self.m.property("deviceName")))  # noqa: N815
    liveWhileActive = property(lambda self: bool(self.m.property("liveWhileActive")))  # noqa: N815
    locked = property(lambda self: bool(self.m.property("locked")))
    driven = property(lambda self: bool(self.m.property("driven")))
    stamp = property(lambda self: int(self.m.property("stamp")))  # type: ignore[call-overload]

    def kindAt(self, index: int) -> str:  # noqa: N802
        return str(self._call(f"kindAt({int(index)})"))

    def valueAt(self, index: int) -> float:  # noqa: N802
        return float(self._call(f"valueAt({int(index)})"))  # type: ignore[arg-type]

    def hatXAt(self, index: int) -> int:  # noqa: N802
        return int(self._call(f"hatXAt({int(index)})"))  # type: ignore[call-overload]

    def hatYAt(self, index: int) -> int:  # noqa: N802
        return int(self._call(f"hatYAt({int(index)})"))  # type: ignore[call-overload]

    def _flush_axes(self) -> None:
        self._slot("_flushAxes()")

    def _poll_output(self) -> None:
        self._slot("_pollOutput()")

    def _device_list_changed(self) -> None:
        self._slot("_deviceListChanged()")

    def _notify_locked(self) -> None:
        self._slot("_notifyLocked()")
