# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of `gremlin.history_profile` for stage J1-F2 (a profile
save's History entries move to core::history_profile): for each pair of
profile texts, what `changes()` finds and the entries `_record()` writes
(area, title, subject, before, after, kind, in order), and `pack_text()` of
both sides.

Writes native/crates/core/src/history_profile/testdata/expected.json, read
by `rs:core::history_profile::tests`. Profiles named by "file" are read from
the repository (paths from its root, bytes kept); the rest are inline here.

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_history_profile_expected.py

The comparison is the Python one of commit 4cb9187a (loaded with git show):
the module itself now hands it to Rust.

Never run with the real data folder.
"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "native/crates/core/src/history_profile/testdata/expected.json"
DATA = "native/crates/core/src/profile_model/testdata"

KEYBOARD = "6f1d2b61-d5a0-11cf-bfc7-444553540000"


def _wrap(inputs: str, library: str = "", extra: str = "") -> str:
    return (
        '<?xml version="1.0" ?>\n<profile version="16">\n'
        f"    <inputs>{inputs}</inputs>\n"
        f"    <library>{library}</library>\n{extra}</profile>\n"
    )


def _input(dev: str, kind: str, num: str, mode: str | None, root: str) -> str:
    mode_xml = f"<mode>{mode}</mode>" if mode is not None else ""
    return (
        f"\n        <input><device-id>{dev}</device-id>"
        f"<input-type>{kind}</input-type>{mode_xml}<input-id>{num}</input-id>"
        f"<action-configuration><root-action>{root}</root-action>"
        "</action-configuration></input>"
    )


def _action(aid: str, body: str, tag: str = "action", kind: str = "root") -> str:
    return f'\n        <{tag} id="{aid}" type="{kind}">{body}</{tag}>'


A1 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa"
A2 = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"
A3 = "cccccccc-cccc-4ccc-8ccc-cccccccccccc"
B1 = "dddddddd-dddd-4ddd-8ddd-dddddddddddd"
B2 = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee"
B3 = "ffffffff-ffff-4fff-8fff-ffffffffffff"
DEV = "11111111-1111-4111-8111-111111111111"

BASE = _wrap(
    _input(DEV, "button", "1", "Default", A1)
    + _input(DEV, "axis", "2", None, A2)
    + "\n    ",
    _action(A1, f"<actions><action-id>{A3}</action-id></actions>")
    + _action(A3, "<property>x</property>", kind="description")
    + _action(A2, "<property>y</property>", kind="map")
    + "\n    ",
    "    <devices><device><device-id>11111111-1111-4111-8111-111111111111</device-id>"
    "<device-name>  My   Stick </device-name></device></devices>\n"
    "    <settings><startup-mode>x</startup-mode></settings>\n",
)
# The same actions under new ids: no input changed.
RENUMBERED = BASE.replace(A1, B1.upper()).replace(A2, B2).replace(A3, B3)
CHANGED = BASE.replace("<property>x</property>", "<property>z</property>")
SELF_LOOP = _wrap(
    _input(DEV, "button", "1", "Default", A1),
    _action(A1, f"<actions><action-id>{A1}</action-id></actions>"),
)
SELF_LOOP_2 = SELF_LOOP.replace("<actions>", "<actions><x/>")


def cases() -> list[dict[str, Any]]:
    files = [
        ("bindings", f"{DATA}/bindings_1.xml", f"{DATA}/bindings_2.xml"),
        ("drafts commit", f"{DATA}/drafts_blank.xml", f"{DATA}/drafts_commit.xml"),
        ("drafts new", f"{DATA}/drafts_commit.xml", f"{DATA}/drafts_new_input.xml"),
        ("drafts behavior", f"{DATA}/drafts_blank.xml", f"{DATA}/drafts_behavior.xml"),
        ("drafts outdated", f"{DATA}/drafts_whole.xml", f"{DATA}/drafts_outdated.xml"),
        ("drafts dup", f"{DATA}/drafts_duplicate.xml", f"{DATA}/drafts_whole.xml"),
        ("modes", f"{DATA}/modes_1.xml", f"{DATA}/modes_2.xml"),
        ("modes 3", f"{DATA}/modes_2.xml", f"{DATA}/modes_3.xml"),
        ("scripts", f"{DATA}/scripts_1.xml", f"{DATA}/scripts_2.xml"),
        ("swap", f"{DATA}/swap_1.xml", f"{DATA}/bindings_1.xml"),
        ("ops", f"{DATA}/ops_in.xml", f"{DATA}/ops_pruned.xml"),
        ("orphan", f"{DATA}/orphan_in.xml", f"{DATA}/orphan_pruned.xml"),
        (
            "bom actions",
            "test/golden_files/profile/actions_all.xml",
            "test/golden_files/profile/devices_mixed.xml",
        ),
        (
            "empty raw",
            "test/golden_files/profile/empty.xml",
            "test/golden_files/profile/raw_xml.xml",
        ),
        (
            "sections ns",
            "test/golden_files/profile_sections/sections_in.xml",
            "test/golden_files/profile_sections/sections_out.xml",
        ),
    ]
    out: list[dict[str, Any]] = [
        {"name": n, "before": {"file": b}, "after": {"file": a}} for n, b, a in files
    ]
    out.append(
        {
            "name": "first save",
            "before": None,
            "after": {"file": f"{DATA}/drafts_whole.xml"},
        }
    )
    inline = [
        ("renumbered", BASE, RENUMBERED),
        ("changed nested", BASE, CHANGED),
        ("removed all", BASE, _wrap("")),
        ("added all", _wrap(""), BASE),
        ("empty before", "", BASE),
        ("broken after", BASE, BASE[:-20]),
        ("broken before", "<profile><inputs>", BASE),
        ("bom twice", "\ufeff\ufeff" + BASE, CHANGED),
        ("bom once", "\ufeff" + BASE, "\ufeff" + CHANGED),
        ("empty after", BASE, ""),
        ("self loop", SELF_LOOP, SELF_LOOP_2),
        (
            "keyboard and unknown",
            _wrap(
                _input(KEYBOARD, "key", "30", "Default", A1)
                + _input("99999999-9999-4999-8999-999999999999", "slider", "7", "", A2),
                _action(A1, "x") + _action(A2, "y"),
            ),
            _wrap(
                _input(KEYBOARD.upper(), "key", "30", "Default", A2)
                + _input("99999999-9999-4999-8999-999999999999", "slider", "7", "", A1),
                _action(A1, "x") + _action(A2, "y2"),
            ),
        ),
        (
            "tails and comments",
            BASE.replace("<inputs>", "<inputs><!-- c -->text&amp;more"),
            BASE.replace("</input>", "</input><!-- c --> tail é "),
        ),
        (
            "cdata and entities",
            BASE.replace(
                "<property>x</property>", "<property><![CDATA[<x>]]></property>"
            ),
            BASE.replace("<property>x</property>", "<property>&lt;x&gt;</property>"),
        ),
        (
            "attributes",
            BASE.replace('type="root"', 'type="root" b="1&#10;2"'),
            BASE.replace('type="root"', 'b="1&#10;2" type="root"'),
        ),
        (
            "settings modes scripts",
            BASE,
            BASE.replace(
                "<settings>", "<modes><mode>A</mode></modes><scripts/><settings>"
            ).replace("<startup-mode>x", "<startup-mode>y"),
        ),
        (
            "whitespace ids",
            BASE.replace(f"<root-action>{A1}", f"<root-action>\n  {A1.upper()}  "),
            BASE,
        ),
        (
            "duplicate inputs",
            _wrap(
                _input(DEV, "button", "1", "Default", A1) * 2,
                _action(A1, "x") + _action(A1, "x2"),
            ),
            _wrap(_input(DEV, "button", "1", " Default ", A1), _action(A1, "x2")),
        ),
        (
            "name spaces",
            BASE.replace("  My   Stick ", "Stick\u2003One\x1c"),
            CHANGED.replace("  My   Stick ", ""),
        ),
        (
            "name spaces 2",
            BASE.replace("  My   Stick ", "Stick One "),
            CHANGED.replace("  My   Stick ", "Stick One "),
        ),
        (
            "non ascii",
            BASE.replace("<property>y", "<property>ÿ日本"),
            BASE.replace("<property>y", "<property>ÿ日本!"),
        ),
    ]
    for name, before, after in inline:
        out.append({"name": name, "before": {"text": before}, "after": {"text": after}})
    return out


def _text(side: dict | None) -> str | None:
    if side is None:
        return None
    if "text" in side:
        return side["text"]
    with open(ROOT / side["file"], encoding="utf-8", newline="") as f:
        return f.read()


OLD_COMMIT = "4cb9187a"


def load_old() -> Any:  # noqa: ANN401
    """gremlin/history_profile.py as it was before the comparison moved to
    Rust (commit 4cb9187a), loaded beside the current modules."""
    import importlib.util
    import tempfile

    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/history_profile.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    path = Path(tempfile.mkdtemp(prefix="old_history_profile_")) / "old_hp.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_history_profile", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_history_profile"] = module
    spec.loader.exec_module(module)
    return module


def main() -> None:
    home = os.environ.get("USERPROFILE", "")
    if "temp" not in home.lower() and "tmp" not in home.lower():
        raise SystemExit(f"Run with a temporary USERPROFILE (now {home}).")
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    from gremlin import history

    history_profile = load_old()
    from gremlin.modules.device_class import INTERNAL_INPUTS

    written: list[dict] = []

    def write_now(area, title, subject, before, after, kind="save"):  # noqa: ANN001, ANN202
        written.append(
            {
                "area": area,
                "title": title,
                "subject": subject,
                "before": before,
                "after": after,
                "kind": kind,
            }
        )
        return ""

    history.write_now = write_now  # type: ignore[assignment]
    results = []
    for case in cases():
        before, after = _text(case["before"]), _text(case["after"])
        written.clear()
        history_profile._record(Path("C:/Profiles/My Game.xml"), before, after)
        results.append(
            {
                **case,
                "changes": history_profile.changes(before, after),
                "written": list(written),
                "packed": [
                    history_profile.pack_text(before),
                    history_profile.pack_text(after),
                ],
            }
        )
    doc = {
        "path": str(Path("C:/Profiles/My Game.xml")),
        "fileName": "My Game.xml",
        "internal": {str(g).lower(): name for g, (name, _s) in INTERNAL_INPUTS.items()},
        "cases": results,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(doc, indent=1, ensure_ascii=True) + "\n"
    # Line ends stay "\n" whatever git does with the file.
    OUT.write_bytes(text.encode("ascii"))
    print(f"wrote {OUT} ({len(results)} cases)")


if __name__ == "__main__":
    main()
