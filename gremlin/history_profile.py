# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-38): removed at J3 (the switch)

"""History of profile saves: what each save changed, input by input.

Each save is compared with the last load or save of the profile. Every
input whose wires changed (added, changed or removed) gets an entry, as
does every other part of the profile that changed (Profile Settings, the
modes, the scripts). Inputs are compared by what their actions are, not by
the actions' ids (an editor's OK gives them new ids). An entry keeps the
input and its actions as they were and as they became, so it can be put
back. Each save also keeps the whole profile before and after (compressed),
so a whole profile can be put back; only the newest saves of each profile
keep it (gremlin.history.prune).

The comparison runs on the history's writer thread, not while saving: in
Rust (core::history_profile, J1-F2), on History's owner.
"""

from __future__ import annotations

import base64
import zlib
from pathlib import Path

from gremlin import history


def pack_text(text: str | None) -> str | None:
    if text is None:
        return None
    return base64.b64encode(zlib.compress(text.encode("utf-8"), 9)).decode("ascii")


def unpack_text(packed: str | None) -> str | None:
    if not packed:
        return None
    return zlib.decompress(base64.b64decode(packed)).decode("utf-8")


def record_save(path: Path, before_text: str | None, after_text: str) -> None:
    """Queues the comparison of a save; the writer thread does it."""
    history.profile_saved(Path(path), before_text, after_text)
