# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Calibration window's Rust models (AxisCalibration and
CalibrationModuleModel, native/crates/ui) made the way DialogCalibration.qml
makes them, backed by the module files through
gremlin.ui.rust_install.install_calibration, and driven through QML
expressions (see rust_models.py). The rules themselves are tested in
native/crates/ui/src/calibration.rs."""

from __future__ import annotations

import json

import rust_models  # pyright: ignore[reportMissingImports]  (test/)

# UserRole + 1 ..: calibration.rs Role::ALL.
ROLES = {
    name: 0x100 + 1 + i
    for i, name in enumerate(
        (
            "identifier", "calibratedValue", "rawValue", "low", "centerLow",
            "centerHigh", "high", "withCenter", "unsavedChanges", "claimed",
        )
    )
}
MODULE_ROLES = {"name": 0x101, "slug": 0x102, "key": 0x103}


def install() -> None:
    """The real backend (the module files and the event handler)."""
    from gremlin.ui import rust_install

    rust_install.install_calibration()


class Axes:
    """One AxisCalibration made by QML."""

    def __init__(self, slug: str = "") -> None:
        install()
        self.made = rust_models.Made("AxisCalibration")
        self.m = self.made.m
        if slug:
            self.show(slug)

    def show(self, slug: str) -> None:
        self.m.setProperty("moduleSlug", slug)
        rust_models.settle(20)

    def rows(self) -> int:
        return int(self.made.run("m.rowCount()") or 0)

    def get(self, row: int, name: str) -> object:
        return self.made.run(f"m.data(m.index({row}, 0), {ROLES[name]})")

    def set(self, row: int, name: str, value: object) -> bool:
        return bool(
            self.made.run(
                f"m.setData(m.index({row}, 0), {json.dumps(value)}, {ROLES[name]})"
            )
        )

    def limits(self, row: int) -> tuple:
        return tuple(
            self.get(row, n)
            for n in ("low", "centerLow", "centerHigh", "high", "withCenter")
        )

    def call(self, code: str) -> object:
        return self.made.run(f"m.{code}")

    def axis_event(self, guid: object, axis: int, raw: int) -> None:
        from gremlin import rust_ui

        rust_ui.load().calibration_axis_event(str(guid), int(axis), int(raw))
        rust_models.settle(20)

    def prop(self, name: str) -> object:
        return self.m.property(name)


class Sticks:
    """One CalibrationModuleModel made by QML."""

    def __init__(self) -> None:
        install()
        self.made = rust_models.Made("CalibrationModuleModel")
        self.m = self.made.m

    def rows(self) -> int:
        return int(self.made.run("m.rowCount()") or 0)

    def get(self, row: int, name: str) -> object:
        return self.made.run(f"m.data(m.index({row}, 0), {MODULE_ROLES[name]})")

    def slugs(self) -> list[str]:
        return [str(self.get(i, "slug")) for i in range(self.rows())]

    def keys(self) -> dict[str, str]:
        return {
            str(self.get(i, "name")): str(self.get(i, "key"))
            for i in range(self.rows())
        }

    def reload(self) -> None:
        self.made.run("m.reload()")
        rust_models.settle(20)

    def count(self) -> int:
        return int(self.m.property("moduleCount"))

    def device_id_of(self, key: str) -> str:
        return str(self.made.run(f"m.deviceIdOf({json.dumps(key)})"))
