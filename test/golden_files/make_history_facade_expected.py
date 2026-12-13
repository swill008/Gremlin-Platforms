# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of `gremlin.history` for stage J1-F2 (History's rules move to
core::history, D-RUST-J-HANDOVER): one fixed run of what moved, recording what a
caller can see: the entries read from damaged and odd lines, the area files'
bytes and the kept files left after the clean-up and after Clear History, the
clear result, the group entries and the restore titles.

`history_facade_expected.json` was made by the Python `gremlin/history.py` of
commit 4cb9187a (before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_history_facade_expected.py --old

`--old` loads that commit's file with `git show`. Without it the run uses the
current `gremlin.history`; test/unit/test_history_facade.py compares that run
with the golden file. Never run with the real data folder.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
import sys
import tempfile
import time
import types
from pathlib import Path
from types import ModuleType
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "history_facade_expected.json"
OLD_COMMIT = "4cb9187a"
NOW = 1_765_000_000.25
DAY = 86400.0
PNG = b"\x89PNG\r\n\x1a\n kept picture"


def load_old() -> ModuleType:
    """The History module as it was before the facade."""
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/history.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    folder = Path(tempfile.mkdtemp(prefix="old_history_"))
    path = folder / "old_gremlin_history.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_history", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_history"] = module
    spec.loader.exec_module(module)
    return module


# Lines a History file may hold: sound, damaged, odd numbers and texts.
LINES = [
    '{"id": "a", "at": 1.5, "area": "settings", "title": "Plain"}',
    '{"id": "b", "at": 2, "area": "profile", "subject": null}',
    '{"id": "c", "at": true}',
    '{"id": "d", "at": "12"}',
    '{"id": "e", "at": NaN}',
    '{"id": "f", "at": Infinity}',
    '{"id": "g", "at": 1e11}',
    '{"id": "h", "at": -99999999999.5}',
    '{"id": "i", "at": 1e400}',
    '{"id": "j"}',
    '{"id": 5, "at": 1}',
    "[1, 2, 3]",
    '"text"',
    '{"id": "k", "subject": []}',
    '{"id": "l", "subject": {"devices": [{"id": "X"}]}, "big": 123456789012345678901234567890}',  # noqa: E501
    '{"id": "m", "kind": "group", "before": [{"subject": {}}, {"subject": null}], "after": null}',  # noqa: E501
    '{"id": "n", "kind": "group", "before": [1]}',
    '{"id": "o", "kind": "group", "before": {"subject": {}}}',
    '{"id": "p", "kind": "group", "after": [{"subject": "no"}]}',
    '{"id": "q", "title": "line\\u2028para\\u2029end", "x": -0.0, "y": 1e-05, "z": 1e16}',  # noqa: E501
    '{"id": "r", "title": "lone \\ud800 surrogate"}',
    '{"id": "s", "nan": NaN, "inf": -Infinity, "deep": '
    + "[" * 60
    + "1"
    + "]" * 60
    + "}",
    '{"id": "t", "deep": ' + "[" * 70 + "1" + "]" * 70 + "}",
    '{"id": "u", "id": "u2", "at": 3}',
    '{"id": "v", "title": "café ☃ \U0001f600"}',
    '{"id": "w", "at": 4} trailing',
    "   ",
    '{"id": "x", "at": 5}\r',
    '{"id": "y", "keptFile": "abc.png", "n": [{"keptFile": ""}, {"keptFile": 3}]}',
]


def _entry(eid: str, at: float, **fields: Any) -> dict:  # noqa: ANN401
    entry = {"id": eid, "at": at, "area": "settings", "kind": "save", "title": eid}
    entry.update(fields)
    return entry


def _dumps(entries: list[dict]) -> str:
    return "".join(json.dumps(e, ensure_ascii=False) + "\n" for e in entries)


def _snapshot(folder: Path) -> dict:
    """Every file under folder: its bytes as text (names sorted)."""
    found: dict[str, str] = {}
    if folder.is_dir():
        for path in sorted(folder.rglob("*")):
            if path.is_file():
                data = path.read_bytes()
                if len(data) > 4096:
                    # A big file by its hash and size: the golden file stays small.
                    text = (
                        f"sha256:{hashlib.sha256(data).hexdigest()} bytes:{len(data)}"
                    )
                else:
                    text = data.decode("utf-8", errors="replace")
                found[path.relative_to(folder).as_posix()] = text
    return found


def _use(history: ModuleType, folder: Path, now: float = NOW) -> None:
    history.folder = lambda: folder
    history.clock = types.SimpleNamespace(now=lambda: now)
    history._pruned = True
    if hasattr(history, "_read"):  # the old module's own state
        history._kept_now = set()
        history._read.clear()


def _prune_case(
    history: ModuleType,
    base: Path,
    name: str,
    areas: dict[str, list[dict] | str],
    limits: tuple[int, int],
    kept: list[str],
    kept_now: list[bytes],
) -> dict:
    folder = base / name
    folder.mkdir(parents=True)
    _use(history, folder)
    for area, content in areas.items():
        text = content if isinstance(content, str) else _dumps(content)
        (folder / f"{area}.jsonl").write_bytes(text.encode("utf-8", "surrogatepass"))
    (folder / "files").mkdir()
    for kept_name in kept:
        (folder / "files" / kept_name).write_bytes(PNG)
    # Kept this session: pictures an entry waiting to be written may need.
    for index, data in enumerate(kept_now):
        source = base / f"{name}-source-{index}.jpg"
        source.write_bytes(data)
        history.keep_file(source)
    history._limits = lambda: limits
    try:
        history.prune()
        error = ""
    except Exception as exc:  # noqa: BLE001 - recorded
        error = f"{type(exc).__name__}: {exc}"
    return {"error": error, "files": _snapshot(folder)}


def _old_entries(n: int, start: float, pad: int) -> list[dict]:
    return [_entry(f"e{i}", start + i, before="x" * pad) for i in range(n)]


def _writer_running(history: ModuleType) -> bool:
    if hasattr(history, "writer_running"):
        return bool(history.writer_running())
    return history._writer is not None


def _idle(history: ModuleType) -> None:
    deadline = time.monotonic() + 10
    while _writer_running(history) and time.monotonic() < deadline:
        time.sleep(0.02)


_ID = re.compile(r"[0-9a-f]{32}")


def _numbered(texts: dict[str, str]) -> dict[str, str]:
    """Ids and tokens (random) as <id 1>, <id 2>... in order of appearance."""
    seen: dict[str, str] = {}

    def name(match: re.Match[str]) -> str:
        return seen.setdefault(match.group(0), f"<id {len(seen) + 1}>")

    return {key: _ID.sub(name, text) for key, text in sorted(texts.items())}


def _writer_case(history: ModuleType, base: Path) -> dict:
    """The writer: queued entries, made_by, a Restore's group (its parts'
    devices once each, as Python compares them), write_now, the order."""
    folder = base / "writer"
    _use(history, folder)
    history._closing = False
    history.record("settings", "Changed A", {"k": 1}, 1, 2)
    with history.made_by("api"):
        history.record(
            "profile", "Saved P", {"profile": "p.xml"}, None, {"x": [1, 2.5]}
        )
    token = history.begin_group(
        "Restored: Removed Stick", "modules", {"of": "orig", "restore": "before"}
    )
    history.record("modules", "Part one", {"devices": [{"id": 1}]}, {"t": 1}, None)
    history.record(
        "modules", "Part two", {"devices": [{"id": 1.0}, {"id": True}]}, None, {"t": 2}
    )
    history.end_group(token)
    history.flush()
    _idle(history)
    history.write_now("history", "Written now", {}, None, None, "save")
    history.record("settings", "Changed B", {"k": 2}, None, None, kind="reset")
    history.flush()
    _idle(history)
    found = [e["title"] for e in history.entries()]
    return {"files": _numbered(_snapshot(folder)), "titles": found}


def run(history: ModuleType, base: Path) -> dict:
    out: dict[str, Any] = {}
    out["parse"] = history._parse("\n".join(LINES) + "\n")
    out["parse_crlf"] = history._parse("\r\n".join(LINES[:3]))
    out["parse_empty"] = history._parse("")

    # --- the clean-up (prune) ---------------------------------------------
    prune: dict[str, Any] = {}
    prune["age"] = _prune_case(
        history,
        base,
        "age",
        {
            "settings": [
                _entry("old", NOW - 100 * DAY),
                _entry("cleared-old", NOW - 400 * DAY, kind="cleared", area="history"),
                _entry("new", NOW - 1 * DAY, after={"keptFile": "a" * 40 + ".png"}),
                {**_entry("none", 0), "at": None},
            ],
            "modules": [_entry("m-old", NOW - 91 * DAY, after={"keptFile": "b" * 40})],
        },
        (90, 20),
        ["a" * 40 + ".png", "b" * 40, "c" * 40 + ".jpg", "notes.txt"],
        [b"kept this session"],
    )
    prune["size"] = _prune_case(
        history,
        base,
        "size",
        {
            "settings": _old_entries(12, NOW - 50, 200_000)
            + [_entry("keep-cleared", NOW - 60, kind="cleared", before="y" * 300_000)],
        },
        (365, 1),
        [],
        [],
    )
    prune["unchanged"] = _prune_case(
        history,
        base,
        "unchanged",
        {"profile": [_entry("p1", NOW - 5, area="profile")]},
        (90, 20),
        [],
        [],
    )
    snapshots = [
        _entry(
            f"s{i}",
            NOW - 1000 + i,
            area="profile",
            kind="profile",
            subject={"profile": "A.xml" if i % 3 else "B.xml"},
            before={"text": f"b{i}"},
            after={"text": f"a{i}"},
        )
        for i in range(50)
    ]
    snapshots.append(
        _entry(
            "noname",
            NOW - 1,
            area="profile",
            kind="profile",
            subject=None,
            before=1,
            after=2,
        )
    )
    prune["snapshots"] = _prune_case(
        history, base, "snapshots", {"profile": snapshots}, (90, 20), [], []
    )
    prune["damaged"] = _prune_case(
        history,
        base,
        "damaged",
        {
            "device-mapping-editor": "\n".join(LINES)
            + "\n"
            + json.dumps(_entry("tail", NOW), ensure_ascii=False)
        },
        (90, 20),
        [],
        [],
    )
    prune["unicode"] = _prune_case(
        history,
        base,
        "unicode",
        {
            "settings": [
                _entry("u", NOW - 1, title="café ☃", x=1e16, y=-0.0, z=1e-7),
                _entry(
                    "v", NOW - 2, big=123456789012345678901234567890, n=float("nan")
                ),
            ]
        },
        (1, 1),
        [],
        [],
    )
    prune["surrogate"] = _prune_case(
        history,
        base,
        "surrogate",
        {"settings": '{"id": "r", "at": %r, "title": "lone \\ud800"}\n' % (NOW - 1)},
        (1, 1),
        [],
        [],
    )
    out["prune"] = prune

    # --- Clear History ------------------------------------------------------
    clear: dict[str, Any] = {}
    for name, running in (("ok", False), ("refused", True)):
        folder = base / f"clear-{name}"
        folder.mkdir(parents=True)
        _use(history, folder)
        (folder / "settings.jsonl").write_text(
            _dumps(
                [
                    _entry("s1", NOW - 3),
                    _entry("c1", NOW - 2, kind="cleared", area="history"),
                    _entry("s2", NOW - 1),
                ]
            ),
            encoding="utf-8",
        )
        (folder / "profile.jsonl").write_text(
            _dumps([_entry("p1", NOW - 4, area="profile")]) + "damaged line\n",
            encoding="utf-8",
        )
        (folder / "files").mkdir()
        (folder / "files" / ("d" * 40 + ".png")).write_bytes(PNG)
        (folder / "files" / ("e" * 40)).write_bytes(PNG)
        (folder / "files" / "own notes.txt").write_bytes(b"not History's")
        (folder / "files" / ("f" * 40 + ".toolongextension")).write_bytes(b"x")
        history._profile_running = lambda running=running: running
        told: list[str] = []
        history._cleared_listeners[:] = [lambda: told.append("cleared")]
        result = history.clear_all()
        files = _snapshot(folder)
        history._cleared_listeners[:] = []
        # The "History cleared" entry's id and time are the run's own.
        for key, text in list(files.items()):
            lines = []
            for line in text.splitlines(keepends=True):
                item = json.loads(line) if line.strip().startswith("{") else None
                if (
                    item
                    and item.get("title") == "History cleared"
                    and item["id"] != "c1"
                ):
                    item["id"] = "<id>"
                    line = json.dumps(item, ensure_ascii=False) + "\n"
                lines.append(line)
            files[key] = "".join(lines)
        clear[name] = {"result": result, "files": files, "told": told}
    out["clear"] = clear

    # --- group entries, restore titles, kept copies ---------------------------
    parts = [
        _entry(
            "p1", 1.0, area="modules", subject={"devices": [{"id": "A"}, {"id": "B"}]}
        ),
        _entry(
            "p2",
            2.0,
            area="profile",
            title=None,
            subject={"devices": [{"id": "A"}, "x"]},
        ),
        _entry("p3", 3.0, subject=None, before=[1, 2], after={"k": "v"}),
        {"id": "p4", "title": 7, "subject": {"devices": "notalist"}},
    ]
    _use(history, base / "groups")
    groups = []
    for chosen in (parts, parts[:1], []):
        entry = history.group_entry("modules", "Removed", chosen)
        groups.append({k: v for k, v in entry.items() if k not in ("id",)})
    out["group_entry"] = groups

    titled = [
        {"title": "Saved A"},
        {"title": "Restored: Saved A"},
        {"title": "Reapplied: Restored: Reapplied: Saved A"},
        {"title": "Saved A (by API)", "by": "api"},
        {"title": "Restored: Saved A (by API)", "by": "api"},
        {"title": "Saved A (by API)"},
        {"title": "Saved A (by tool)", "by": "tool"},
        {"title": None},
        {"title": 12},
        {},
    ]
    out["titles"] = [
        [
            history.original_title(e),
            history.restore_title(e, "before"),
            history.restore_title(e, "after"),
            history.restore_title(e, "other"),
        ]
        for e in titled
    ]
    out["restore_word"] = [
        history.restore_word(w) for w in ("before", "after", "", "x")
    ]
    out["is_restore"] = [
        history.is_restore(e)
        for e in ({"of": "x"}, {"of": ""}, {}, {"of": 0}, {"of": [1]})
    ]

    folder = base / "kept"
    (folder / "files").mkdir(parents=True)
    _use(history, folder)
    good = hashlib.sha1(PNG).hexdigest()
    cases = {
        good + ".png": PNG,
        "f" * 40 + ".png": PNG,
        "plain.png": b"any",
        good: PNG,
        good.upper() + ".png": PNG,
        good + ".tar.gz": PNG,
    }
    whole = {}
    for kept_name, data in cases.items():
        (folder / "files" / kept_name).write_bytes(data)
        whole[kept_name] = [
            history._whole(folder / "files" / kept_name),
            history.kept_file(kept_name) is not None,
        ]
    whole["missing.png"] = [history._whole(folder / "files" / "missing.png"), False]
    out["whole"] = whole
    out["writer"] = _writer_case(history, base)
    return out


def main() -> None:
    import os

    home = os.environ.get("USERPROFILE", "")
    real = Path.home()
    if "Temp" not in home and "tmp" not in home.lower():
        raise SystemExit(f"Run with a temporary USERPROFILE (now {home}, home {real}).")
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    if "--old" in sys.argv:
        history = load_old()
    else:
        from gremlin import history  # type: ignore[no-redef]
    base = Path(tempfile.mkdtemp(prefix="history_facade_"))
    result = run(history, base)
    text = json.dumps(result, indent=1, ensure_ascii=True, allow_nan=True) + "\n"
    if "--old" in sys.argv:
        EXPECTED.write_text(text, encoding="utf-8")
        print(f"wrote {EXPECTED}")
    else:
        print(text)


if __name__ == "__main__":
    main()
