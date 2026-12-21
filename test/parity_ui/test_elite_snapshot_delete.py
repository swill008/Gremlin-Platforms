# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, Snapshots list (15 S33): Delete, and the row texts.

Two snapshots are made by hand in the plugin's own data folder inside the test's temporary
home (nothing outside it is touched). Each row shows "N files" (the old window printed
"[object V4ReferenceObject]", the list of files as text) and the local date and time (the old
window printed the UTC "2026-12-21T02:20:56Z"). Delete asks the usual question; Esc closes it
and keeps the snapshot; confirming removes that snapshot's folder and only that one. Run it
with GREMLIN_BEHAVIOUR_PROGRAM and GREMLIN_RESOURCE_DIR naming one built program, like
test_plugins_window.py. Fails on the old build: no Delete button, wrong row texts."""

from __future__ import annotations

import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path

from . import wtools
from .harness import Item, named
from .test_plugins_window import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    Rig,
    elite_ready,
    rig,
    wait_until,
)

FIRST = "2026-12-21_02-20-56"  # two files
SECOND = "2026-12-21_03-05-00"  # one file


def local_text(stamp: str) -> str:
    when = datetime.strptime(stamp, "%Y-%m-%d_%H-%M-%S").replace(tzinfo=timezone.utc)
    when = when.astimezone()
    return f"{when.day} {when:%b %Y, %H:%M}"


def make_snapshot(root: Path, stamp: str, files: dict[str, bytes], n: int) -> None:
    folder = root / stamp
    folder.mkdir(parents=True)
    listed = []
    for name, data in files.items():
        (folder / name).write_bytes(data)
        listed.append({"name": name, "hash": hashlib.sha256(data).hexdigest(), "size": len(data)})
    meta = {"when": stamp, "reason": "changed outside Gremlin", "n": n, "firstOf": [], "files": listed}
    (folder / "snapshot.json").write_text(json.dumps(meta), encoding="utf-8")


def snap_root(rig: Rig) -> Path:
    found = sorted(rig.base.glob("home/**/elite-dangerous/data"))
    assert found, "the plugin's data folder"
    return found[0] / "snapshots"


def row_texts(rig: Rig) -> dict[int, tuple[str, str]]:
    items = rig.read(ELITE_WINDOW)
    out: dict[int, tuple[str, str]] = {}
    for i in range(10):
        when = named(items, f"eliteSnapshotWhen_{i}")
        files = named(items, f"eliteSnapshotFiles_{i}")
        if when is not None and files is not None:
            out[i] = (str(when.get("text")), str(files.get("text")))
    return out


def rows_with(rig: Rig, count: int) -> list[Item]:
    return rig.wait(ELITE_WINDOW, lambda i: len(row_texts_of(i)) == count, f"{count} snapshot rows")


def row_texts_of(items: list[Item]) -> list[str]:
    return [str(i.get("text")) for i in items if str(i.get("name", "")).startswith("eliteSnapshotWhen_")]


def test_snapshot_rows_show_local_time_and_file_count_and_delete_asks(rig: Rig) -> None:
    elite_ready(rig)  # turns the plugin on and opens its window
    root = snap_root(rig)
    root.mkdir(exist_ok=True)
    existing = {p.name for p in root.iterdir()}
    make_snapshot(root, FIRST, {"A.4.0.binds": b"<Root/>", "StartPreset.4.start": b"A\nA\nA\nA\n"}, 900)
    make_snapshot(root, SECOND, {"A.4.0.binds": b"<Root/>"}, 901)
    # The window reads the list when it opens: close it and open it again.
    wtools_close = rig.ui.call("window.close", window=ELITE_WINDOW)
    assert wtools_close is not None
    wait_until("the window closed", lambda: ELITE_WINDOW not in rig.ui.titles())
    elite_ready(rig)
    rig.wait(ELITE_WINDOW, lambda i: any(local_text(SECOND) == t for t in row_texts_of(i)), "the snapshot rows")

    shown = row_texts(rig)
    by_when = {w: f for w, f in shown.values()}
    assert by_when[local_text(FIRST)] == "2 files", shown
    assert by_when[local_text(SECOND)] == "1 file", shown
    for when, files in shown.values():
        assert "[object" not in when + files and "T" not in when.replace("Dec", ""), shown
        assert not when.endswith("Z"), when

    index = next(i for i, (w, _) in shown.items() if w == local_text(FIRST))
    button = f"eliteSnapshotDelete_{index}"
    assert named(rig.read(ELITE_WINDOW), button) is not None, "a Delete button on each row"

    # Delete asks; Esc closes the question and keeps the snapshot.
    rig.ui.press(ELITE_WINDOW, button)
    rig.wait(ELITE_WINDOW, lambda i: named(i, "confirmTitle") is not None, "the Delete question")
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    rig.wait(ELITE_WINDOW, lambda i: named(i, "confirmTitle") is None, "the question closed")
    assert (root / FIRST).is_dir()
    assert local_text(FIRST) in row_texts_of(rig.read(ELITE_WINDOW))

    # Confirming removes that snapshot, and only that one.
    before = {p.name for p in root.iterdir()}
    rig.ui.press(ELITE_WINDOW, button)
    rig.wait(ELITE_WINDOW, lambda i: named(i, "confirmTitle") is not None, "the Delete question")
    rig.ui.act(ELITE_WINDOW, "message.yes")
    wait_until("the snapshot folder removed", lambda: not (root / FIRST).exists())
    rig.wait(ELITE_WINDOW, lambda i: local_text(FIRST) not in row_texts_of(i), "the row gone")
    assert {p.name for p in root.iterdir()} == before - {FIRST}
    assert (root / SECOND).is_dir()
    assert local_text(SECOND) in row_texts_of(rig.read(ELITE_WINDOW))
    assert existing <= {p.name for p in root.iterdir()} | {FIRST}


def test_snapshot_delete_action_asks_and_confirm_removes_it(rig: Rig) -> None:
    """The same through `action.run` (S33): without confirm the usual question is asked and the
    snapshot stays; with confirm: true that snapshot's folder is removed and the row goes."""
    elite_ready(rig)
    root = snap_root(rig)
    root.mkdir(exist_ok=True)
    stamp = "2026-12-22_04-00-00"
    make_snapshot(root, stamp, {"A.4.0.binds": b"<Root/>"}, 902)
    rig.ui.call("window.close", window=ELITE_WINDOW)
    wait_until("the window closed", lambda: ELITE_WINDOW not in rig.ui.titles())
    elite_ready(rig)
    rig.wait(ELITE_WINDOW, lambda i: local_text(stamp) in row_texts_of(i), "the new row")
    act = "plugin.eliteDangerous.snapshot.delete"
    answer = rig.ui.act(ELITE_WINDOW, act, row="2026-12-22T04:00:00Z")
    assert answer.get("ran") is True and answer.get("asked"), answer
    rig.ui.act(ELITE_WINDOW, "message.cancel")
    rig.ui.wait_for(ELITE_WINDOW, stable=True)
    assert (root / stamp).is_dir()
    rig.ui.act(ELITE_WINDOW, act, row="2026-12-22T04:00:00Z", confirm=True)
    wait_until("the snapshot folder removed", lambda: not (root / stamp).exists())
    rig.wait(ELITE_WINDOW, lambda i: local_text(stamp) not in row_texts_of(i), "the row gone")
