# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: an inert Python side for the Rust DriversModel (Gremlin.Backend).
The Home page (StatusPage.qml) makes a DriversModel for its HidHide line, so a
harness that loads it needs Gremlin.Backend registered and a backend that reads
nothing real: no registry, no vJoyConfig, no files."""

from __future__ import annotations

import tempfile


class InertDrivers:
    @staticmethod
    def installed_versions() -> list[tuple[str, str]]:
        return []

    @staticmethod
    def app_dir() -> str | None:
        return None

    @staticmethod
    def temp_dir() -> str:
        return tempfile.gettempdir()

    @staticmethod
    def lost_path() -> str:
        return str(tempfile.gettempdir()) + "/inert-lost.json"

    @staticmethod
    def vjoy_devices() -> list[tuple[int, list[str], int, int]]:
        return []

    @staticmethod
    def busy_ids() -> list[int]:
        return []

    @staticmethod
    def launch(file: str, params: str) -> object:
        raise RuntimeError("inert drivers backend: nothing is launched")


def install() -> None:
    from gremlin.ui import rust_install

    rust_install.install_drivers(InertDrivers())
