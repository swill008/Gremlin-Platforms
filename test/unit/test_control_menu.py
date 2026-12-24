# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""qml/control_menu.js, the right-click menu the four list pages share
(to-do 91, Method B, PB1/PB2): fed each page's options, standardMenu gives
exactly the menu that page built itself before the change (rows, order,
labels, danger, enabled), except the Device Bindings page's Row section, which
gains Clear Name (PB2). actionMenu gives the action row's Open / Delete.

control_menu_harness.qml is a stand-in page; control_menu_pages.js holds each
page's options. The expected menus (control_menu_expected.json, ten cases per
page) were captured from the pages' own _layoutMenuModel at commit f4ee3994
run on the same stand-in page
(`python test/unit/test_control_menu.py --smoke --capture` prints both);
they matched in every case but PB2's Clear Name. Since then a single row
also gets Find uses… after History (Search, D-01-SEARCH).

BINDING-FLOW stage 1 (16 S132, S133, S149; 13 S163): Add Action is gone from
every row menu; a row menu holds, in this order, Undo, Redo; Edit in Flow
Editor, Insert; Rename, Clear Name, History, Find uses…; Module Setup…
(Device Bindings), Appearance…; and the row's delete (red, the last of these
items), with the Group, Groups and Order sections below. The exact text of
the group and empty-list menus is still pinned by control_menu_expected.json
(they did not change); a row menu is pinned by its order and ids below
(test_row_menu_follows_the_new_order), so the menu's kind of control for
Insert (a submenu or a list) is the page's and not this file's.

QML needs a QGuiApplication, so the checks run in a child process (this file
run as a script) printing "RESULT <json>".
"""

from __future__ import annotations

import json
import os
import pathlib
import re
import subprocess
import sys

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_HERE = pathlib.Path(__file__).resolve().parent

_FILES = {
    "logical": "qml/LogicalPage.qml",
    "device-bindings": "qml/ConfigurationPage.qml",  # its old menu at f4ee3994
    "keyboard": "qml/KeyboardPage.qml",
    "osc": "qml/OscPage.qml",
}

_ONE = ["dev:button:1"]
_THREE = ["dev:button:1", "dev:button:2", "dev:axis:3"]

# name: property settings on the stand-in page (picked sets both pickers).
_SCENARIOS: dict[str, dict] = {
    "empty": {},
    "empty-locked": {"editorLocked": True},
    "row": {"_menuOnRow": True, "picked": _ONE},
    "row-no-name": {"_menuOnRow": True, "_menuUser": "", "picked": _ONE},
    "row-many": {"_menuOnRow": True, "picked": _THREE},
    "row-no-delete": {"_menuOnRow": True, "canDel": False, "picked": _ONE},
    "row-axis": {
        "_menuOnRow": True,
        "_menuKey": "dev:axis:3",
        "picked": ["dev:axis:3"],
    },
    "row-locked": {"_menuOnRow": True, "editorLocked": True, "picked": _ONE},
    "group": {"_menuOnGroup": True},
}


def _builders() -> dict[str, str]:
    text = (_HERE / "control_menu_pages.js").read_text(encoding="utf-8")
    return dict(
        re.findall(r"^// == ([\w-]+) ==\n(.*?)(?=^// == |\Z)", text, re.S | re.M)
    )


def _old_body(page: str) -> str:
    text = subprocess.run(
        ["git", "show", "f4ee3994:" + _FILES[page]],
        cwd=_ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=True,
    ).stdout
    start = text.index("    function _layoutMenuModel() {\n")
    start = text.index("\n", start) + 1
    return text[start : text.index("\n    }\n", start)]


def _smoke(capture: bool) -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    sys.stdout.reconfigure(encoding="utf-8")
    from PySide6 import QtCore, QtGui, QtQml

    app = QtGui.QGuiApplication(sys.argv[:1])  # noqa: F841
    engine = QtQml.QQmlEngine()
    engine.addImportPath(str(_ROOT / "theme"))
    template = (_HERE / "control_menu_harness.qml").read_text(encoding="utf-8")
    here = QtCore.QUrl.fromLocalFile(str(_ROOT / "qml" / "ControlMenuHarness.qml"))
    out: dict = {}
    for page, builder in _builders().items():
        old = _old_body(page) if capture else "        return null"
        # The page's rows run its declared actions: the harness declares them.
        builder = builder.replace("ControlMenu.standardMenu(_root, {", "stdMenu({")
        src = template.replace("%NEW%", builder).replace("%OLD%", old)
        comp = QtQml.QQmlComponent(engine)
        comp.setData(src.encode("utf-8"), here)
        obj = comp.create()
        if obj is None:
            out[page] = {"error": [e.toString() for e in comp.errors()]}
            continue

        def ev(code: str, obj: QtCore.QObject = obj) -> object:
            expr = QtQml.QQmlExpression(QtQml.qmlContext(obj), obj, code)
            value = expr.evaluate()
            if expr.hasError():
                return json.dumps({"error": expr.error().toString()})
            return value[0] if isinstance(value, tuple) else value

        res: dict = {}
        for name, props in _SCENARIOS.items():
            ev("reset()")
            for prop, value in props.items():
                if prop == "picked":
                    ev(f"setPicked({json.dumps(value)})")
                elif prop == "canDel":
                    ev(f"_layout.canDel = {json.dumps(value)}")
                else:
                    obj.setProperty(prop, value)
            entry = {"new": json.loads(ev("dump(newMenu())"))}
            entry["ids"] = json.loads(ev("idsOf(newMenu())"))
            entry["hints"] = json.loads(ev("hintsOf(newMenu())"))
            if capture:
                entry["old"] = json.loads(ev("dump(oldMenu())"))
            res[name] = entry
        res["runs"] = json.loads(ev("runRows()"))
        out[page] = res
    print("RESULT " + json.dumps(out), flush=True)


def _run(tmp_path: pathlib.Path) -> dict:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
    import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

    result = proc_tree.run(
        [sys.executable, str(pathlib.Path(__file__).resolve()), "--smoke"],
        cwd=str(_ROOT),
        text=True,
        encoding="utf-8",
        timeout=120,
        env={
            **os.environ,
            "QT_QPA_PLATFORM": "offscreen",
            "PYTHONIOENCODING": "utf-8",
            "USERPROFILE": str(tmp_path),
        },
    )
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    return json.loads(lines[-1][len("RESULT ") :])


def test_standard_menu_matches_each_page(tmp_path: pathlib.Path) -> None:
    # The empty list and a group did not change (16 S132 touches a row's menu
    # only), so they stay pinned in full.
    out = _run(tmp_path)
    path = _HERE / "control_menu_expected.json"
    expected = json.loads(path.read_text(encoding="utf-8"))
    for page in _FILES:
        assert "error" not in out[page], out[page]
        assert set(expected[page]) == {"empty", "empty-locked", "group"}
        for name in expected[page]:
            assert out[page][name]["new"] == expected[page][name], (page, name)


def _flat(menu: dict) -> tuple[list[str], list[str]]:
    """(the shown rows in order: header, quick, then each section's items;
    the section keys in order) of a dumped menu."""
    rows = [h.split("|")[0] for h in menu["header"]]
    rows += [r.split("|")[1] for r in menu["quick"]]
    keys = []
    for section in menu["sections"]:
        keys.append(section[0].split("|")[0])
        rows += [r.split("|")[1] for r in section[1:]]
    return rows, keys


_S132 = [
    "Undo",
    "Redo",
    "Edit in Flow Editor",
    "Insert",
    "Rename",
    "Clear Name",
    "History",
    "Find uses…",
    "Appearance…",
]


def test_row_menu_follows_the_new_order(tmp_path: pathlib.Path) -> None:
    """16 S132 on all four pages: no Add Action; the shared rows in S132's
    order; the row's delete after Appearance… and before the Group section.
    Fails today: Add Action is the first row, there is no Edit in Flow Editor or
    Insert, and Clear Name sits in the Row section after Appearance…."""
    out = _run(tmp_path)
    for page in _FILES:
        for name in ("row", "row-no-name", "row-axis"):
            rows, keys = _flat(out[page][name]["new"])
            assert "Add Action" not in rows, (page, name, rows)
            at = [rows.index(t) for t in _S132]  # also fails on a missing row
            assert at == sorted(at), (page, name, rows)
            doomed = [
                r
                for r, line in zip(rows, _danger(out[page][name]["new"]))
                if line and r != "Delete Group"
            ]
            assert doomed, (page, name, "the row's delete is red")
            assert rows.index(doomed[0]) > rows.index("Appearance…"), (page, name)
            # Group, Groups and Order stay below the listed items.
            assert rows.index(doomed[0]) < rows.index("Group as"), (page, name)
            assert [k for k in keys if k in ("group", "groups", "order")][-3:] == [
                "group",
                "groups",
                "order",
            ], (page, name, keys)


def _danger(menu: dict) -> list[bool]:
    """Whether each shown row (as _flat lists them) is red."""
    flags = [False] * len(menu["header"])
    flags += [r.endswith("|danger") for r in menu["quick"]]
    for section in menu["sections"]:
        flags += [r.endswith("|danger") for r in section[1:]]
    return flags


def test_device_bindings_row_menu_in_full(tmp_path: pathlib.Path) -> None:
    # Module Setup… is where it is today (between Find uses… and Appearance…);
    # Delete actions… is red and the last of the listed items; the Group,
    # Groups and Order sections follow it (16 S132).
    menus = _run(tmp_path)["device-bindings"]
    rows, keys = _flat(menus["row"]["new"])
    assert rows[: rows.index("Delete actions…") + 1] == [
        *_S132[:8],
        "Module Setup…",
        "Appearance…",
        "Delete actions…",
    ]
    assert keys[-3:] == ["group", "groups", "order"]


def test_rows_run_declared_ids(tmp_path: pathlib.Path) -> None:
    # 13 S163: Edit in Flow Editor runs <page>.row.editInFlow; the old
    # <page>.row.addAction is not declared. Each Insert row runs
    # <page>.row.insertItem (control_menu_insert.js sets that actionId).
    out = _run(tmp_path)
    for page in _FILES:
        ids = out[page]["row"]["ids"]
        assert ids.get("Edit in Flow Editor", "").endswith(".row.editInFlow"), (
            page,
            ids,
        )
        assert not any(v.endswith(".row.addAction") for v in ids.values()), page
        for kind in ("Tempo", "Wait"):
            got = ids.get(f"Insert > {kind}", "")
            assert got.endswith(".row.insertItem"), (page, kind, ids)


def test_insert_submenu_holds_the_offered_kinds(tmp_path: pathlib.Path) -> None:
    """16 S134, S135: the Insert row is a submenu of the stand-in's OfferedKinds:
    the quick kind (Tempo), then one section per group (Other: Wait). Fails if
    the submenu is empty, flat, or built from the wrong object."""
    out = _run(tmp_path)
    for page in _FILES:
        for name in ("row", "row-axis"):
            rows = _flat(out[page][name]["new"])[0]
            assert "Insert" in rows, (page, name)
            lines = [
                r for section in out[page][name]["new"]["sections"] for r in section[1:]
            ] + out[page][name]["new"]["quick"]
            insert = next(r for r in lines if r.startswith("submenu|Insert|"))
            assert insert.endswith("|sub:Tempo/Other:Wait"), (page, name, insert)


def test_edit_in_flow_shows_ctrl_e(tmp_path: pathlib.Path) -> None:
    # 16 S115: the key is shown beside the menu item.
    out = _run(tmp_path)
    for page in _FILES:
        hints = out[page]["row"]["hints"]
        assert hints.get("Edit in Flow Editor") == "Ctrl+E", (page, hints)


def test_a_running_profile_leaves_a_row_menu_read_only(tmp_path: pathlib.Path) -> None:
    # 13 Q5: while the profile runs, a row's menu has no Insert, Rename, Clear
    # Name, History, Find uses… or Group rows; Edit in Flow Editor stays.
    out = _run(tmp_path)
    for page in _FILES:
        rows, keys = _flat(out[page]["row-locked"]["new"])
        assert "Edit in Flow Editor" in rows, (page, rows)
        for gone in ("Insert", "Rename", "Clear Name", "History", "Find uses…"):
            assert gone not in rows, (page, gone, rows)
        assert "group" not in keys, (page, keys)


def test_rows_run_the_page_handlers(tmp_path: pathlib.Path) -> None:
    out = _run(tmp_path)
    for page in _FILES:
        runs = out[page]["runs"]
        assert runs["displayOpen"] is True, page
        calls = runs["calls"]
        for call in ("deleteGroup Weapons", "up Weapons", "sortName", "undo"):
            assert call in calls, (page, calls)
        assert "groupAs Guns" in calls, (page, calls)
        if page == "keyboard":
            assert runs["groupDialog"] is True
            assert "setUserName dev:button:1=" in calls
        else:
            assert "renameGroup" in calls
            assert "clearName dev:button:1 Button 1 Fire" in calls


if __name__ == "__main__":
    if "--smoke" in sys.argv:
        _smoke("--capture" in sys.argv)
