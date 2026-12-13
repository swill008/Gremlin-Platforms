# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/main_backend_expected.json: what the Python program's
main window backend does on top of its owners (`gremlin/ui/backend_host.py`
and the constructor's connected slots in `gremlin/ui/backend.py`), for the Rust
link over the Rust owners (native/crates/ui/src/backends/main_backend.rs,
MAIN-HOSTS) to match call by call:

- the pure steps: the Recent list's update, a chosen file's local path, the
  same-file check, a folder's file: address, a setting's JSON form;
- the slots Python owned, run on a stand-in Backend whose owners record what
  they are asked (Restore, the two Discards, the profile change handler, the
  unsaved and Recent properties, the unfinished actions' list).

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_main_backend_expected.py

Run with a temporary USERPROFILE (set here); it opens no window and never loads
real vJoy.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="main_backend_")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False

from gremlin import util  # noqa: E402
from gremlin.types import HatDirection  # noqa: E402
from gremlin.ui import backend, backend_host  # noqa: E402
from gremlin.ui import util as ui_util  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "main_backend_expected.json"
# Folders that never exist, so Path.resolve() keeps the text's case.
BASE = "C:\\GremlinGoldenMissing"


def pure() -> dict[str, Any]:
    recent_cases = [
        ([], BASE + "\\a.xml", 5),
        ([BASE + "\\b.xml", BASE + "\\a.xml"], BASE + "\\a.xml", 5),
        ([BASE + "\\B.XML", BASE + "/c.xml"], BASE + "\\b.xml", 5),
        ([BASE + f"\\{i}.xml" for i in range(6)], BASE + "\\new.xml", 5),
        ([BASE + "\\x\\..\\a.xml"], BASE + "\\a.xml", 5),
        ([BASE + "\\a.xml", BASE + "\\b.xml"], BASE + "\\.\\c.xml", 2),
        ([BASE + "\\a.xml"], BASE + "\\b.xml", 0),
    ]
    recent = [
        {
            "recent": r,
            "path": p,
            "limit": n,
            "out": ui_util.updated_recent_profiles(r, Path(p), n),
        }
        for r, p, n in recent_cases
    ]
    local_cases = [
        None,
        "",
        "   ",
        "C:/a/b.xml",
        "C:\\a\\b.xml",
        "file:///C:/My%20Profiles/p.xml",
        "file:///C:/a/b.xml",
        "file://server/share/p.xml",
        "  file:///C:/x.xml  ",
        "relative\\p.xml",
    ]
    local = [{"in": c, "out": str(ui_util.to_local_path(c))} for c in local_cases]
    same_cases = [
        (None, BASE + "\\a.xml"),
        ("", ""),
        (BASE + "\\a.xml", BASE + "\\A.XML"),
        (BASE + "\\a.xml", BASE + "/a.xml"),
        (BASE + "\\x\\..\\a.xml", BASE + "\\a.xml"),
        (BASE + "\\a.xml", BASE + "\\b.xml"),
    ]
    same = [{"a": a, "b": b, "out": util.same_path(a, b)} for a, b in same_cases]
    uri_cases = [
        "C:\\Users\\Me\\Joystick Gremlin\\profiles",
        "D:\\Gremlin Daten\\Skripte ä",
        "\\\\server\\share\\profiles",
    ]
    uri = [{"in": c, "out": Path(c).as_uri()} for c in uri_cases]
    values: list[Any] = [
        True,
        False,
        0,
        42,
        1.5,
        "text",
        Path("C:/a/b.xml"),
        HatDirection.North,
        ["C:\\a.xml", "C:\\b.xml"],
        {"kind": "x", "n": 1},
        None,
    ]
    config_json = [
        {
            "value_kind": type(v).__name__,
            "text": str(v),
            "json": json.loads(json.dumps(v, default=str)),
        }
        for v in values
    ]
    return {
        "resolve": resolve_cases(),
        "recent": recent,
        "local": local,
        "same": same,
        "uri": uri,
        "config_json": config_json,
    }


def make_fixture(root: Path) -> None:
    """The folder the resolve cases read: `Real Folder\\P.xml` and a junction `link` to
    `Real Folder` (the Rust test makes the same)."""
    real = root / "Real Folder"
    real.mkdir()
    (real / "P.xml").write_text("<profile/>", encoding="utf-8")
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    import proc_tree  # type: ignore[import-not-found]

    done = proc_tree.run(
        ["cmd", "/c", "mklink", "/J", str(root / "link"), str(real)], timeout=60
    )
    if done.returncode:
        raise subprocess.CalledProcessError(done.returncode, done.args)


def resolve_cases() -> dict[str, Any]:
    """`Path(p).resolve()`, `same_path` and the Recent list's update over real
    files: links and junctions followed, the stored case of what exists, the rest
    kept as written. "{T}" stands for the fixture's folder."""
    root = Path(os.path.realpath(tempfile.mkdtemp(prefix="main_backend_fs_")))
    make_fixture(root)
    t = str(root)

    def put(p: str) -> str:
        return p.replace("{T}", t)

    def take(p: str) -> str:
        return p.replace(t, "{T}")

    paths = [
        "{T}\\real folder\\p.xml",
        "{T}\\link\\P.xml",
        "{T}\\LINK\\missing\\x.xml",
        "{T}\\Real Folder\\..\\Real Folder\\P.xml",
        "{T}\\nope\\Q.XML",
        "{T}/real folder/P.xml",
    ]
    resolved = [{"in": p, "out": take(str(Path(put(p)).resolve()))} for p in paths]
    same = [
        {"a": a, "b": b, "out": util.same_path(put(a), put(b))}
        for a, b in [
            ("{T}\\link\\P.xml", "{T}\\Real Folder\\P.xml"),
            ("{T}\\link\\P.xml", "{T}\\Real Folder\\Q.xml"),
        ]
    ]
    recent_in = ["{T}\\Real Folder\\P.xml", "{T}\\other.xml"]
    recent = {
        "recent": recent_in,
        "path": "{T}\\link\\p.xml",
        "limit": 5,
        "out": [
            take(x)
            for x in ui_util.updated_recent_profiles(
                [put(x) for x in recent_in], Path(put("{T}\\link\\p.xml")), 5
            )
        ],
    }
    os.rmdir(root / "link")  # the junction itself, not its target
    shutil.rmtree(root)
    return {"resolved": resolved, "same": same, "recent": recent}


class Recorder:
    """Every call the stand-in owners get, in order."""

    def __init__(self) -> None:
        self.events: list[str] = []

    def add(self, text: str) -> None:
        self.events.append(text)


class _Own:
    def __init__(self, rec: Recorder, name: str) -> None:
        self._rec = rec
        self._name = name

    def emit(self, *args: object) -> None:
        # A script folder Restore put on sys.path shows before the signal it precedes.
        for folder in sys.path:
            if (
                "GremlinGolden" in folder
                and f"script_path_insert:{folder}" not in self._rec.events
            ):
                self._rec.add(f"script_path_insert:{folder}")
        self._rec.add("own:" + self._name + "".join(f":{a}" for a in args))


class _Global:
    def __init__(self, rec: Recorder, name: str) -> None:
        self._rec = rec
        self._name = name

    def emit(self, *args: object) -> None:
        if self._name == "showNotification":
            self._rec.add(f"notify:{args[0]}|{args[1]}")
        else:
            self._rec.add("hub:" + self._name)


class _Signal:
    def __init__(self, rec: Recorder) -> None:
        self._rec = rec

    def __getattr__(self, name: str) -> _Global:
        return _Global(self._rec, name)


class _Profile:
    def __init__(self, rec: Recorder, fpath: str | None, unsaved: bool) -> None:
        self._rec = rec
        self.fpath = Path(fpath) if fpath else None
        self._unsaved = unsaved

    def has_unsaved_changes(self) -> bool:
        return self._unsaved


class _Recovery:
    def __init__(self, rec: Recorder, readable: bool) -> None:
        self._rec = rec
        self._readable = readable

    def restore(self, path: object, profile: object) -> object:
        self._rec.add(f"recovery.restore:{path}")
        return (
            _Profile(self._rec, str(path) if path else None, True)
            if self._readable
            else None
        )


class _UiState:
    def __init__(self, rec: Recorder) -> None:
        self._rec = rec

    def setCurrentMode(self, name: str) -> None:  # noqa: N802
        self._rec.add(f"ui_mode:{name}")


class Stand:
    """A stand-in `Backend` for its unbound Python methods."""

    def __init__(
        self, rec: Recorder, fpath: str | None, unsaved: bool, readable: bool
    ) -> None:
        self.profile = _Profile(rec, fpath, unsaved)
        self._recovery = _Recovery(rec, readable)
        self.ui_state = _UiState(rec)
        self._rec = rec
        for name in backend._OWN_SIGNALS:
            setattr(self, name, _Own(rec, name))

    def __setattr__(self, name: str, value: object) -> None:
        # `self.profile = restored`: the open profile is swapped (after the init).
        if name == "profile" and "profile" in self.__dict__:
            self._rec.add("adopt_restored")
        object.__setattr__(self, name, value)

    def activate_gremlin(self, activate: bool) -> None:
        self._rec.add(f"activate:{activate}")

    def _notes(self, logical: list[str], osc: list[str]) -> list[tuple[str, str]]:
        # The Rust rules' own `_load_notes` (golden-tested with them).
        notes = []
        if logical:
            notes.append(("Logical Device", "\n".join(logical)))
        if osc:
            notes.append(("OSC", "\n".join(osc)))
        return notes


def flows() -> dict[str, Any]:
    out: dict[str, Any] = {}
    rec = Recorder()
    saved_path = list(sys.path)
    backend.signal = _Signal(rec)  # type: ignore[assignment]

    def run_restore(
        name: str, fpath: str, open_path: str | None, unsaved: bool, readable: bool
    ) -> None:
        rec.events.clear()
        stand = Stand(rec, open_path, unsaved, readable)
        sys.path[:] = [p for p in saved_path if "GremlinGolden" not in p]
        answer = backend.Backend.klass._restore_recovery(stand, fpath)  # type: ignore[attr-defined]
        out[name] = {
            "fpath": fpath,
            "open": open_path,
            "unsaved": unsaved,
            "readable": readable,
            "answer": answer,
            "events": list(rec.events),
        }

    p = BASE + "\\p.xml"
    run_restore("restore_refused_other", p, BASE + "\\other.xml", False, True)
    run_restore(
        "restore_refused_untitled_unsaved", "", BASE + "\\other.xml", True, True
    )
    run_restore("restore_unreadable", p, p, False, False)
    run_restore("restore_done", p, p, False, True)
    run_restore("restore_done_untitled", "", None, False, True)
    sys.path[:] = saved_path

    def run_discard(name: str, method: str, dirty: bool, warnings: list[str]) -> None:
        rec.events.clear()
        stand = Stand(rec, None, False, True)
        if method == "logical":
            backend._logical_unsaved = lambda: dirty  # type: ignore[assignment]
            backend._load_logical_device = lambda: (
                rec.add("reload_logical") or list(warnings)
            )  # type: ignore[assignment]
            backend.Backend.klass._discard_logical_device(stand)  # type: ignore[attr-defined]
        else:
            backend._osc_unsaved = lambda: dirty  # type: ignore[assignment]
            backend._load_osc_device = lambda: rec.add("reload_osc") or list(warnings)  # type: ignore[assignment]
            backend.Backend.klass._discard_osc_device(stand)  # type: ignore[attr-defined]
        out[name] = {"dirty": dirty, "warnings": warnings, "events": list(rec.events)}

    run_discard("discard_logical_clean", "logical", False, [])
    run_discard("discard_logical_dirty", "logical", True, [])
    run_discard(
        "discard_logical_warnings", "logical", True, ["Row 2: no type", "Row 5: bad id"]
    )
    run_discard("discard_osc_clean", "osc", False, [])
    run_discard("discard_osc_warnings", "osc", True, ["/a: no kind"])

    # The profile change handler (`_profile_change_handler`): the steps Rust keeps.
    rec.events.clear()
    stand = Stand(rec, None, False, True)

    class _Mm:
        def reset(self) -> str:
            rec.add("reset_modes")
            return "Start Mode"

    import gremlin.mode_manager as mode_manager
    import gremlin.shared_state as shared_state
    import gremlin.user_script as user_script
    from gremlin.ui import rust_install

    real = (
        mode_manager.ModeManager,
        user_script.forget_other_scripts,
        rust_install.scripts_changed,
    )
    mode_manager.ModeManager = lambda: _Mm()  # type: ignore[assignment,misc]
    user_script.forget_other_scripts = lambda scripts: rec.add("forget_other_scripts")  # type: ignore[assignment]
    rust_install.scripts_changed = lambda: rec.add("scripts_changed")  # type: ignore[assignment]

    class _Scripts:
        scripts: list[object] = []

    stand.profile.scripts = _Scripts()  # type: ignore[attr-defined]
    backend.Backend.klass._profile_change_handler(stand)  # type: ignore[attr-defined]
    assert shared_state.current_profile is stand.profile
    (
        mode_manager.ModeManager,
        user_script.forget_other_scripts,
        rust_install.scripts_changed,
    ) = real  # type: ignore[misc]
    out["profile_change_handler"] = {"events": ["current_profile", *rec.events]}

    # The properties Python's host owned.
    props = []
    for unsaved, looks, logical, osc in [
        (False, False, False, False),
        (True, False, False, False),
        (False, True, False, False),
        (False, False, True, False),
        (False, False, False, True),
    ]:

        class _B:
            pass

        b = _B()

        class _P:
            def has_unsaved_changes(self) -> bool:
                return unsaved

            def looks_unsaved(self) -> bool:
                return looks

        b.profile = _P()  # type: ignore[attr-defined]
        backend._logical_unsaved = lambda: logical  # type: ignore[assignment]
        backend._osc_unsaved = lambda: osc  # type: ignore[assignment]
        host = backend_host.BackendHost(b)
        props.append(
            {
                "unsaved": unsaved,
                "looks": looks,
                "logical": logical,
                "osc": osc,
                "contains": host.get_profile_contains_unsaved_changes(),
                "looks_unsaved": host.get_profile_looks_unsaved(),
            }
        )
    out["unsaved"] = props

    recent = []
    for value in [None, [], ["C:\\a.xml", "C:\\b.xml"]]:

        class _C:
            def value(self, section: str, group: str, name: str) -> object:
                return value

        b = _B()
        b.config = _C()  # type: ignore[attr-defined]
        recent.append(
            {"value": value, "out": backend_host.BackendHost(b).get_recent_profiles()}
        )
    out["recent_profiles"] = recent

    dark = []
    for value in [True, False, None, 1, 0]:

        class _D:
            def value(self, section: str, group: str, name: str) -> object:
                return value

        b = _B()
        b.config = _D()  # type: ignore[attr-defined]
        dark.append(
            {"value": value, "out": backend_host.BackendHost(b).get_use_dark_mode()}
        )
    out["dark_mode"] = dark

    unfinished = []
    for fails in [False, True]:

        class _L:
            def unfinished_actions(self) -> list[str]:
                if fails:
                    raise RuntimeError("no library")
                return ["Map to vJoy", "Macro"]

        class _P2:
            library = _L()

        b = _B()
        b.profile = _P2()  # type: ignore[attr-defined]
        unfinished.append(
            {"fails": fails, "out": backend_host.BackendHost(b).unfinished_actions()}
        )
    out["unfinished"] = unfinished
    return out


def main() -> None:
    data = {"pure": pure(), "flows": flows()}
    OUT.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    # The program's import starts threads that would keep the process alive.
    os._exit(0)
