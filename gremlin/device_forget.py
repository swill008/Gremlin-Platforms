# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-51): removed at J3 (the switch)

"""Remove from Library forgets the device's settings (10 S52,
D-10-REMOVE-ALL): its friendly name, its Home card settings and the
calibration kept in the program settings. Its module file (with the
calibration saved in it) goes with Delete Device. Not UI.

The rules are Rust (core::device_forget, through gremlin_ui.device_forget_run;
stage J1-D1): what is forgotten, the order of the steps and the one History
entry. This module keeps the public name and the seams the program and the
tests replace (Configuration, device_aliases, store, history)."""

from __future__ import annotations

import json
from typing import Any

from gremlin import device_aliases, history
from gremlin.config import Configuration
from gremlin.modules import store


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui), loaded once: it holds the owner."""
    from gremlin import rust_ui

    return rust_ui.load()


class _Hooks:
    """What the owner calls back. Each looks this module's current name up on
    every call, so a test's replacement takes effect at once."""

    def card_key(self, name: str) -> str:
        return store.card_key(name)

    def exists(self, section: str, group: str, name: str) -> bool:
        return Configuration().exists(section, group, name)

    def value(self, section: str, group: str, name: str) -> str:
        return json.dumps(Configuration().value(section, group, name), default=str)

    def entries(self, section: str, group: str) -> list[str]:
        return list(Configuration().entries(section, group, only_exposed=False))

    def set(self, section: str, group: str, name: str, value: str) -> None:
        Configuration().set(section, group, name, json.loads(value))

    def alias_rows(self) -> str:
        device_aliases._ensure()  # noqa: SLF001
        key = (device_aliases.SECTION, device_aliases.GROUP, device_aliases.NAME)
        rows = Configuration().value(*key) or []
        return json.dumps(
            [list(r) if isinstance(r, list) else r for r in rows], default=str
        )

    def alias_forget(self, device_id: str) -> bool:
        return device_aliases.forget(lambda uid: uid == device_id)

    def history_title(self, keys: list[str]) -> str:
        from gremlin.config import settings_history_title

        return settings_history_title(keys)

    def history_record(
        self, title: str, keys: list[str], before: str, after: str
    ) -> None:
        # These settings aren't shown in Options, so a save leaves them out of
        # History (config._view_entry): recorded here.
        history.record(
            "settings", title, {"keys": keys}, json.loads(before), json.loads(after)
        )

    def config_changed(self) -> None:
        from gremlin.signal import signal

        signal.configChanged.emit()


def forget_device(name: str, guid: str) -> None:
    """Forgets name/guid's friendly name, Home card settings (size, place,
    hidden, stack, kept card) and stored calibration; other devices' stay.
    Recorded as one settings entry in Tools > History (inside Remove's
    group it joins that entry), whose Restore puts them back."""
    _rust().device_forget_run(_Hooks(), str(name or ""), str(guid or ""))
