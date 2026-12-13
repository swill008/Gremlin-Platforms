# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-36): removed at J3 (the switch)

"""What the Rust file owners (OSC's file, the Logical Device's file) call back to
reach the module store while it is still Python's (stage J1-E, D-RUST-J-HANDOVER).
Each method looks `store` up on every call, so a test's replacement of
store.read_path or store.update_path takes effect at once. Goes when the module
store itself is a Rust owner (the owners then hold it directly)."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from gremlin.modules import store


class StoreBridge:
    """`store.read_path` and `store.update_path` as the Rust owners call them:
    a document crosses as JSON text."""

    def read_path(self, where: str) -> str:
        return json.dumps(store.read_path(Path(where)))

    def update_path(
        self,
        where: str,
        change: Any,  # noqa: ANN401
        who: str,
        report: bool,  # noqa: FBT001
    ) -> bool:
        """`change(text)` is the owner's edit: it gives (keep, new text)."""

        def edit(doc: dict) -> bool | None:
            keep, text = change(json.dumps(doc))
            if not keep:
                return False
            doc.clear()
            doc.update(json.loads(text))
            return None

        if report:
            return store.update_path(Path(where), edit, who)
        return store.update_path(Path(where), edit, who, report=False)
