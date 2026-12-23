# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""UI scale sweep: opens every window and page at every UI scale on an off-screen test
copy and reports cut-off text (to-do 210; spec 13, "UI scale sweep").

    python tools/ui_scale_sweep.py [--home FOLDER] [--out FOLDER] [--scales 70,100,...]
                                   [--exe PATH] [--no-shots]

The copy is started through `test_copy.start` (spec 13 S136, S137), so the user's real
data folder is fingerprinted before and after and `RealDataChanged` is raised on any
difference. For each scale the sweep stops the copy, writes `ui/general/ui-scale` into
the test
home's configuration.json and starts the copy again (the `option.set` call does not
rescale a running program), then opens each window by its id (`window.open`: the menu's
window commands and, from 13 S143, the open ids that
need no argument), reads it with `window.read` details, takes a `window.screenshot`,
and closes what it opened. A row is reported when it is shown and
  - it has text but no width or no height, or
  - it reaches past the window's left or right edge (row x is taken as relative to the
    window; unverified for drawers and scrolled views).
Ellipsis in the text is not a rule: `window.read` reports the full text, not what is
drawn,
and many labels end in an ellipsis on purpose.
After the sweep the window sizes at the lowest and highest scale are compared; if none
differ, the scale never took effect and the sweep fails (ScaleNotApplied).
Rows below the window's bottom are not reported: lists and pages scroll.
Exit code 0: nothing cut off; 1: cut-off text or a window that would not open.
Standard library only.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections.abc import Iterable
from pathlib import Path
from typing import Any, Callable

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import test_copy  # noqa: E402  (tools/test_copy.py)

UI_SCALE_KEY = "ui/general/ui-scale"
MIN_SCALE, MAX_SCALE = 70, 200  # the program clamps the setting to this range
DEFAULT_SCALES = (70, 100, 125, 150, 175, 200)
DEFAULT_HOME = Path("E:/RustBuild/scale-sweep/home")
DEFAULT_OUT = Path("E:/RustBuild/scale-sweep/pictures")
EDGE_SLACK = 2  # pixels a row may reach past the window edge (borders, rounding)

Call = Callable[..., Any]


def check_scales(scales: Iterable[int | str]) -> list[int]:
    """The scales as ints, each inside the program's range; anything else is refused."""
    out = [int(s) for s in scales]
    bad = [s for s in out if not MIN_SCALE <= s <= MAX_SCALE]
    if bad or not out:
        raise ValueError(
            f"UI scales must be {MIN_SCALE}-{MAX_SCALE}, got {bad or 'none'}"
        )
    return out


def open_targets(answer: object) -> tuple[list[str], list[str]]:
    """(ids to open, ids skipped because they need arguments) from a `commands` answer.

    Today `commands` is a list of rows {id, text, group, window}; with 13 S143 it also
    carries `open_ids` [{id, kind, args}]. Both shapes are read. Only rows that open a
    window count; an open id with arguments is skipped (the sweep has none to give)."""
    if isinstance(answer, dict):
        rows = answer.get("commands") or []
        open_ids = answer.get("open_ids") or []
    else:
        rows, open_ids = answer or [], []
    ids: list[str] = []
    skipped: list[str] = []
    for row in rows:
        if row.get("window") and row.get("id") and row["id"] not in ids:
            ids.append(row["id"])
    for row in open_ids:
        name = row.get("id")
        if not name or name in ids or name in skipped:
            continue
        (skipped if row.get("args") else ids).append(name)
    return ids, skipped


def find_cutoffs(read: dict) -> list[dict]:
    """Rows of a `window.read` details answer whose text is cut off (see module
    text)."""
    geo = read.get("geometry") or {}
    win_w = geo.get("width") or 0
    found: list[dict] = []
    for row in read.get("items") or []:
        text = str(row.get("text") or "").strip()
        if not text or row.get("visible") is False:
            continue
        x, w, h = row.get("x", 0), row.get("width", 0), row.get("height", 0)
        why = ""
        if w <= 0 or h <= 0:
            why = f"text with no room ({w} x {h})"
        elif win_w and (x < -EDGE_SLACK or x + w > win_w + EDGE_SLACK):
            why = f"reaches past the window's edge (x {x}, width {w}, window {win_w})"
        if why:
            found.append({"name": row.get("name", ""), "text": text, "why": why})
    return found


def _titles(call: Call) -> set[str]:
    return {
        w["title"]
        for w in call("window.list")
        if not w.get("popup") and w.get("visible")
    }


class ScaleNotApplied(RuntimeError):
    """No window changed size between the lowest and the highest scale."""


def sweep_scale(call: Call, ids: list[str], scale: int, out: Path | None) -> dict:
    """Opens each id on a program already running at `scale`. `call(name, **args)` is
    `TestCopy.call` with keyword arguments. Returns {"cutoffs", "problems", "windows",
    "sizes": {"id|title": (width, height)}}; a step that fails is a problem, it does not
    stop the sweep (a program that stops answering does: that error is raised)."""
    cutoffs: list[dict] = []
    problems: list[dict] = []
    sizes: dict[str, tuple] = {}
    windows = 0
    for wid in ids:
        before = _titles(call)
        try:
            call("window.open", id=wid, wait=True)
        except test_copy.ctl.StoppedAnswering:
            raise
        except Exception as exc:  # noqa: BLE001 - recorded, the sweep goes on
            problems.append(
                {"scale": scale, "id": wid, "problem": f"would not open: {exc}"}
            )
            continue
        for title in sorted(_titles(call) - before):
            windows += 1
            try:
                read = call("window.read", window=title, details=True)
                geo = read.get("geometry") or {}
                sizes[f"{wid}|{title}"] = (geo.get("width"), geo.get("height"))
                for item in find_cutoffs(read):
                    cutoffs.append({"scale": scale, "id": wid, "window": title, **item})
                if out is not None:
                    folder = out / str(scale)
                    folder.mkdir(parents=True, exist_ok=True)
                    safe = "".join(c if c.isalnum() else "_" for c in f"{wid}-{title}")
                    call(
                        "window.screenshot",
                        window=title,
                        path=str(folder / f"{safe}.png"),
                    )
            except test_copy.ctl.StoppedAnswering:
                raise
            except Exception as exc:  # noqa: BLE001
                problems.append(
                    {
                        "scale": scale,
                        "id": wid,
                        "window": title,
                        "problem": f"could not be read: {exc}",
                    }
                )
            finally:
                try:
                    call("window.close", window=title, wait=True)
                except Exception as exc:  # noqa: BLE001
                    problems.append(
                        {
                            "scale": scale,
                            "id": wid,
                            "window": title,
                            "problem": f"would not close: {exc}",
                        }
                    )
    return {
        "cutoffs": cutoffs,
        "problems": problems,
        "windows": windows,
        "sizes": sizes,
    }


def merge(parts: dict[int, dict]) -> dict:
    """One result from the per-scale results; raises ScaleNotApplied when the windows
    have the same size at the lowest and the highest scale (two or more scales only)."""
    result = {"cutoffs": [], "problems": [], "windows": 0}
    for scale in sorted(parts):
        for key in result:
            result[key] += parts[scale][key]
    if len(parts) > 1:
        low, high = parts[min(parts)]["sizes"], parts[max(parts)]["sizes"]
        shared = set(low) & set(high)
        if not shared or all(low[k] == high[k] for k in shared):
            raise ScaleNotApplied(
                f"no window changed size between scale {min(parts)} and {max(parts)}: "
                "the UI scale did not take effect, so the sweep proves nothing"
            )
    return result


def prepare_home(home: Path) -> None:
    """Makes `home` a marked test home when it is new or empty; refuses any other folder
    that is not already one (the same rule as `test_copy.start`)."""
    if (
        home.exists()
        and any(home.iterdir())
        and not (home / test_copy.MARKER).is_file()
    ):
        raise test_copy.Refused(f"{home} is not empty and is not a test home")
    home.mkdir(parents=True, exist_ok=True)
    (home / test_copy.MARKER).touch()


def write_scale(home: Path, scale: int) -> None:
    """Writes the scale into the test home's configuration.json (program not
    running)."""
    path = home / test_copy.DATA / "configuration.json"
    try:
        cfg = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        cfg = {}
    test_copy.set_cfg(cfg, UI_SCALE_KEY, scale, "int")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(cfg, indent=1), encoding="utf-8")


def format_report(result: dict, scales: list[int], skipped: list[str]) -> str:
    lines = [
        f"UI scale sweep: {result['windows']} window(s) read at scales "
        f"{', '.join(str(s) for s in scales)}; {len(result['cutoffs'])} cut-off "
        "row(s), "
        f"{len(result['problems'])} problem(s)."
    ]
    for c in result["cutoffs"]:
        lines.append(
            f"  CUT OFF  scale {c['scale']}  {c['id']}  [{c['window']}]  "
            f"{c['name'] or '(unnamed)'}: {c['text']!r} - {c['why']}"
        )
    for p in result["problems"]:
        lines.append(f"  PROBLEM  scale {p['scale']}  {p['id']}  {p['problem']}")
    if skipped:
        lines.append("  skipped (need arguments): " + ", ".join(skipped))
    lines.append("  " + test_copy.report())
    return "\n".join(lines)


def exit_code(result: dict) -> int:
    return 1 if result["cutoffs"] or result["problems"] else 0


def run(home: Path, out: Path | None, scales: list[int], exe: str | None = None) -> int:
    """For each scale: writes it into the test home, starts the copy, sweeps, stops it
    (which checks the real data folder)."""
    scales = check_scales(scales)
    home = test_copy.check_home(home)
    parts: dict[int, dict] = {}
    ids: list[str] = []
    skipped: list[str] = []
    for scale in scales:
        prepare_home(home)
        write_scale(home, scale)
        with test_copy.start(home, exe=exe) as copy:
            if not ids:
                ids, skipped = open_targets(copy.call("commands"))
            parts[scale] = sweep_scale(
                lambda name, **a: copy.call(name, a), ids, scale, out
            )
    result = merge(parts)
    print(format_report(result, scales, skipped))
    return exit_code(result)


def main(argv: object = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument(
        "--home", type=Path, default=DEFAULT_HOME, help="test home folder (not on C:)"
    )
    p.add_argument(
        "--out", type=Path, default=DEFAULT_OUT, help="folder for the pictures"
    )
    p.add_argument(
        "--no-shots", action="store_true", help="read only, take no pictures"
    )
    p.add_argument("--scales", default=",".join(str(s) for s in DEFAULT_SCALES))
    p.add_argument(
        "--exe", default=None, help="program to start (default: the deploy folder)"
    )
    a = p.parse_args(argv)
    try:
        scales = check_scales(a.scales.split(","))
    except ValueError as exc:
        print(exc, file=sys.stderr)
        return 2
    return run(a.home, None if a.no_shots else a.out, scales, a.exe)


if __name__ == "__main__":
    sys.exit(main())
