# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of `gremlin.activity_log` for stage J1-F (logs.txt moves to the
Rust owner core::activity_log): one fixed run, recording the bytes of logs.txt
after each step (line ends included) and what each call returns or raises.

`activity_log_expected.json` was made by the Python `gremlin/activity_log.py` of
commit e7e82cd4 (before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_activity_log_expected.py --old

Without `--old` the run uses the current `gremlin.activity_log`;
test/unit/test_activity_log_facade.py compares it with the golden file.
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
from pathlib import Path
from types import ModuleType
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "activity_log_expected.json"
OLD_COMMIT = "e7e82cd4"


def load_old() -> ModuleType:
    """The activity log as it was before the facade."""
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/activity_log.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    folder = Path(tempfile.mkdtemp(prefix="old_activity_"))
    path = folder / "old_gremlin_activity_log.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_activity_log", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_activity_log"] = module
    spec.loader.exec_module(module)
    return module


def run(log: ModuleType, folder: Path) -> list:
    """The fixed run; the file's bytes and every call's outcome, in order."""
    from gremlin import deferred_write

    out: list[Any] = []
    here = str(folder)
    dest = folder / "logs" / "logs.txt"
    log.log_path = lambda: dest  # type: ignore[assignment]
    real_scheduler = deferred_write._scheduler
    deferred_write._scheduler = lambda: None  # type: ignore[assignment]
    deferred_write._pending.pop("activity-log", None)

    def clean(text: str) -> str:
        return text.replace(here, "<dir>")

    def bytes_now(label: str) -> None:
        # The bytes as text, line ends kept; the folder's name is
        # lower-cased in the lines (normcase), so both spellings are replaced.
        data = dest.read_bytes().decode("utf-8") if dest.is_file() else None
        if data is not None:
            data = data.replace(here.lower(), "<dir>").replace(here, "<dir>")
            data = data.replace(os.getcwd().lower(), "<cwd>")
        out.append(["file", label, data])

    def call(name: str, function: Any, *args: Any) -> None:  # noqa: ANN401
        try:
            result = function(*args)
        except Exception as e:  # noqa: BLE001
            out.append(["raised", name, type(e).__name__])
            return
        out.append(["result", name, repr(result)])

    try:
        log._buffer.clear()
        call("trace early", log.trace, "READ", "Settings", "load", folder / "a.json")
        call(
            "trace unicode",
            log.trace,
            "SAVE",
            "Pr\u00f6file \u65e5\u672c",
            "save",
            str(folder / "caf\u00e9.xml"),
            "failed",
        )
        call("trace none path", log.trace, "READ", "W", "f", None)
        call("trace default result", log.trace, "READ", "W", "f", folder / "b.json")
        call("start", log.start)
        log.flush()
        bytes_now("after start and flush")
        for number in range(5):
            log.trace("SAVE", "Test", "save", folder / f"f{number}.json")
        log.flush()
        bytes_now("five lines")
        log.flush()
        bytes_now("flush again")
        log.trace("READ", "Test", "late", folder / "late.json")
        call("empty", log.empty, dest)
        log.flush()
        bytes_now("emptied, waiting line gone")
        log.trace("READ", "Test", "after", folder / "after.json")
        log.flush()
        bytes_now("one after empty")
        # a place that is not a file
        blocker = folder / "blocked"
        blocker.mkdir()
        call("empty a folder", log.empty, blocker)
        log.trace("READ", "Test", "lost", folder / "lost.json")
        log.log_path = lambda: blocker  # type: ignore[assignment]
        log.flush()
        out.append(["lines lost after a failed write", len(log._buffer) == 0])
    finally:
        deferred_write._scheduler = real_scheduler
        deferred_write._pending.pop("activity-log", None)
    return [[clean(x) if isinstance(x, str) else x for x in entry] for entry in out]


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    if "--old" in sys.argv:
        module = load_old()
    else:
        from gremlin import activity_log as module
    with tempfile.TemporaryDirectory() as folder:
        # The run's own folder, with the paths the lines show inside it.
        record = run(module, Path(folder))
    text = json.dumps(record, indent=1, ensure_ascii=False)
    EXPECTED.write_text(text + "\n", encoding="utf-8")
    print(f"wrote {len(record)} records to {EXPECTED}")


if __name__ == "__main__":
    os.environ.setdefault("GREMLIN_OFFLINE", "1")
    main()
