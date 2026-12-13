# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN001, ANN202, S324

"""Golden record of the open profile's owner for stage J1-D2 (`app/src/profile_host.rs`):
the Python `gremlin.profile.Profile` load, new, save (with the files its Save also writes)
and unsaved answers, and `gremlin.profile_recovery.ProfileRecovery` with the Backend's
restore rule (`Backend.restoreRecovery`), driven through fixed scenarios over a faked world
(the connected devices' names, the Logical Device / OSC / Device Bindings layout saves, the
clock). Recorded per step: the answer, the events the owner sends outside itself, in order
(`activity_log.trace`, `search_index.note_saved`, `history_profile.record_save`, the other
files' saves), the profile file's bytes after a save and the recovery folder's copies.

`native/crates/app/src/profile_host/testdata/expected.json` is made by the program's Python:
commit 4cb9187a (the last commit before the port) plus the J1-D2 fix of
J1D2-RECOVERY-UNFINISHED (a recovery copy and the Run's copy keep the unfinished actions so
they read back; the user's rule: a Python bug the port finds is fixed in both programs).
With `--old <copy of 4cb9187a>` the steps that read a copy of a profile with an unfinished
action inside another give "unreadable" / a ProfileError instead (the bug).

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_profile_host_expected.py

The Rust test (`profile_host/tests.rs`) replays the same scenarios and compares. Paths are
written with `{ROOT}` for the run's temporary folder. Never run with the real data folder.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
ROOT_DIR = HERE.parents[1]
OUT = ROOT_DIR / "native/crates/app/src/profile_host/testdata/expected.json"
OPS_IN = ROOT_DIR / "native/crates/core/src/profile_model/testdata/ops_in.xml"

STICK = "11111111-1111-4111-8111-111111111111"
# 2026-12-11 10:30:00 UTC.
T0 = 1_796_985_000.0

SETTINGS = (
    "<settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05"
    "</macro-default-delay><macro-delay-source>options</macro-delay-source></settings>"
)
BROKEN = "<profile version='16'><inputs></profile>"
OLD_VERSION = '<?xml version="1.0" ?><profile version="13"><inputs/></profile>'


def profile_text(
    settings: str = "", library: str = "", inputs: str = "", version: str = "16"
) -> str:
    """A small profile file (the fixture settings unless others are given)."""
    return (
        f'<?xml version="1.0" ?><profile version="{version}"><inputs>{inputs}</inputs>'
        f"{settings or SETTINGS}<library>{library}</library>"
        "<modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    )


DANGLING_INPUT = (
    "<input><device-id>11111111-1111-4111-8111-111111111111</device-id>"
    "<input-type>button</input-type><mode>Default</mode><input-id>2</input-id>"
    "<action-configuration><root-action>bbbbbbbb-0000-4000-8000-000000000002</root-action>"
    "<behavior>button</behavior></action-configuration></input>"
)
ROOT_ACTION = (
    '<action id="{id}" type="root"><actions/>'
    '<property type="string"><name>action-label</name><value></value></property>'
    '<property type="activation-mode"><name>activation-mode</name><value>disallowed</value>'
    "</property></action>"
)
UNREADABLE = {
    "bad_delay.xml": profile_text(
        "<settings><startup-mode>Last Active</startup-mode>"
        "<macro-default-delay>x</macro-default-delay></settings>"
    ),
    "empty_delay.xml": profile_text(
        "<settings><startup-mode>Last Active</startup-mode><macro-default-delay/></settings>"
    ),
    "bad_version.xml": profile_text(version="x"),
    "bad_vjoy_input.xml": profile_text(
        "<settings><startup-mode>Last Active</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay><vjoy-input-id>x</vjoy-input-id>"
        "</settings>"
    ),
    "bad_initial.xml": profile_text(
        "<settings><startup-mode>Last Active</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay><vjoy-initial-value><vjoy-id>1"
        "</vjoy-id><axis-id>2</axis-id><value>y</value></vjoy-initial-value></settings>"
    ),
    "no_axis_id.xml": profile_text(
        "<settings><startup-mode>Last Active</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay><vjoy-initial-value><vjoy-id>1"
        "</vjoy-id><value>0.5</value></vjoy-initial-value></settings>"
    ),
    "no_type_and_dangling.xml": profile_text(
        library='<action id="aaaaaaaa-0000-4000-8000-000000000001"/>',
        inputs=DANGLING_INPUT,
    ),
    "duplicate_and_dangling.xml": profile_text(
        library=ROOT_ACTION.format(id="AAAAAAAA-0000-4000-8000-000000000001")
        + ROOT_ACTION.format(id="aaaaaaaa-0000-4000-8000-000000000001"),
        inputs=DANGLING_INPUT,
    ),
    "settings_and_dangling.xml": profile_text(
        "<settings><startup-mode>Last Active</startup-mode></settings>",
        inputs=DANGLING_INPUT,
    ),
}


def dangling(kind: str, number: int) -> str:
    """A binding whose root action the library doesn't have (what a recovery copy of a
    profile with an unfinished action inside another holds)."""
    return (
        '<?xml version="1.0" ?><profile version="16"><inputs><input>'
        "<device-id>{11111111-1111-4111-8111-111111111111}</device-id>"
        f"<input-type>{kind}</input-type><mode>Default</mode><input-id>{number}</input-id>"
        "<action-configuration><root-action>AAAAAAAA-0000-4000-8000-000000000001</root-action>"
        "<behavior>button</behavior></action-configuration></input></inputs>"
        f"{SETTINGS}<library/>"
        "<modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    )


WARNED = (
    f'<?xml version="1.0" ?><profile version="16"><inputs/>{SETTINGS}'
    '<library><action id="aaaaaaaa-0000-4000-8000-0000000000ff" type="no-such-action">'
    '<property type="string"><name>action-label</name><value></value></property>'
    '<property type="activation-mode"><name>activation-mode</name><value>disallowed</value>'
    "</property></action></library>"
    "<modes><mode>Default</mode><mode>Default</mode><mode>  </mode></modes>"
    "<scripts/><devices/></profile>"
)


def scenarios(ops_text: str) -> list[dict]:
    return [
        {
            "name": "new_edit_save_load",
            "files": {"ops.xml": ops_text},
            "ops": [
                ["new"],
                ["unsaved"],
                ["tick"],
                ["edit_macro_delay", 0.25],
                ["unsaved"],
                ["tick"],
                ["advance", 70],
                ["edit_startup", "Default"],
                ["tick"],
                ["tick"],
                ["save", "one.xml"],
                ["recovery_saved", "one.xml"],
                ["unsaved"],
                ["load", "ops.xml"],
                ["unsaved"],
                ["profile_names"],
                ["mode_names"],
                ["unfinished"],
                ["edit_macro_delay", 0.5],
                ["tick"],
                ["other_unsaved", True],
                ["unsaved"],
                ["other_unsaved", False],
                ["forget_session"],
                ["save", "ops.xml"],
                ["recovery_saved", "ops.xml"],
                ["unsaved"],
                ["load", "ops.xml"],
                ["unsaved"],
            ],
        },
        {
            "name": "crash_copy_offer_restore",
            "files": {"ops.xml": ops_text},
            "ops": [
                ["load", "ops.xml"],
                ["snapshot"],
                ["crash_copy", "ops.xml", "macro_delay", 0.75, "2026-12-01T09:00:00"],
                ["offer", "ops.xml"],
                ["offer", ""],
                ["restore", "two.xml"],
                ["restore", "ops.xml"],
                ["unsaved"],
                ["offer", "ops.xml"],
                ["tick"],
                ["discard", "ops.xml"],
                ["tick"],
                ["save", "ops.xml"],
                ["recovery_saved", "ops.xml"],
                ["unsaved"],
                ["crash_copy", "ops.xml", "macro_delay", 0.9, "2026-12-01T10:00:00"],
                ["offer", "ops.xml"],
                ["restore", "ops.xml"],
                ["unsaved"],
                ["tick"],
                ["edit_macro_delay", 0.05],
                ["unsaved"],
                ["tick"],
                ["new"],
                ["crash_copy", "", "macro_delay", 0.3, "2026-12-02T08:00:00"],
                ["offer", ""],
                ["restore", ""],
                ["unsaved"],
                ["damaged_copy", "two.xml"],
                ["offer", "two.xml"],
                ["edit_macro_delay", 0.4],
                ["restore", "two.xml"],
                ["restore", ""],
            ],
        },
        {
            "name": "save_incomplete_and_failures",
            "files": {
                "ops.xml": ops_text,
                "broken.xml": BROKEN,
                "old.xml": OLD_VERSION,
                "warned.xml": WARNED,
                "dangling_button.xml": dangling("button", 3),
                "dangling_key.xml": dangling("key", 286),
                **UNREADABLE,
                "no_settings.xml": '<?xml version="1.0" ?><profile version="16"><inputs/><settings/><library/><modes><mode>Default</mode></modes><scripts/><devices/></profile>',
            },
            "ops": [
                ["load", "ops.xml"],
                ["edit_macro_delay", 0.125],
                [
                    "fail_other",
                    {
                        "logical": {
                            "filename": "logical.json",
                            "strerror": "Access is denied",
                            "text": "[WinError 5] Access is denied: 'logical.json'",
                        },
                        "layouts": {"filename": None, "strerror": None, "text": "boom"},
                    },
                ],
                ["save", "three.xml"],
                ["unsaved"],
                [
                    "fail_other",
                    {"osc": {"filename": None, "strerror": None, "text": ""}},
                ],
                ["save", "three.xml"],
                ["fail_other", {}],
                ["save", "three.xml"],
                ["load", "broken.xml"],
                ["load", "old.xml"],
                ["load", "warned.xml"],
                ["load", "dangling_button.xml"],
                ["load", "dangling_key.xml"],
                ["load", "no_settings.xml"],
                *[["load", name] for name in UNREADABLE],
                ["unsaved"],
                ["mode_names"],
                ["save", "warned_out.xml"],
            ],
        },
    ]


KEEP: dict = {}


def sha(data: bytes) -> str:
    return hashlib.sha1(data).hexdigest()


class World:
    """The fakes and what the owner sent outside itself."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.events: list = []
        self.other_unsaved = False
        self.fail: dict = {}
        self.now = T0

    def shown(self, path) -> str:
        text = str(path or "")
        text = text.replace(str(self.root), "{ROOT}")
        return text.replace(os.path.normcase(str(self.root)), "{ROOT}")


def run(old: Path | None) -> dict:
    if old is not None:
        sys.path.insert(0, str(old))
    else:
        sys.path.insert(0, str(ROOT_DIR))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    from gremlin import (
        activity_log,
        device_initialization,
        history_profile,
        logical_device_file,
        osc_device_file,
        plugin_manager,
        profile,
        profile_recovery,
        search_index,
    )
    from gremlin.modules import store as module_store

    ops_text = OPS_IN.read_text(encoding="utf-8")
    global KEEP
    import inspect

    KEEP = (
        {"keep_unfinished": True}
        if "keep_unfinished" in inspect.signature(profile.Profile._xml_text).parameters
        else {}
    )
    out: dict = {
        "options_macro_delay": profile.options_macro_delay(),
        # savedAt is local time (datetime.fromtimestamp): the zone this record was made in.
        "utc_offset_seconds": int(__import__("time").localtime(T0).tm_gmtoff),
        "known_action_types": sorted(plugin_manager.PluginManager().tag_map),
        "scenarios": [],
    }
    for scenario in scenarios(ops_text):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            world = World(root)
            for name, text in scenario["files"].items():
                (root / name).write_text(text, encoding="utf-8")

            activity_log.trace = lambda a, w, f, p, r="ok": world.events.append(
                [
                    "trace",
                    a,
                    w,
                    f,
                    world.shown(os.path.normcase(os.path.abspath(str(p or "")))),
                    r,
                ]
            )
            search_index.note_saved = lambda p: world.events.append(
                ["note_saved", world.shown(p)]
            )
            history_profile.record_save = lambda p, b, a: world.events.append(
                [
                    "record_save",
                    world.shown(p),
                    None if b is None else sha(b.encode()),
                    sha(a.encode()),
                ]
            )

            def device_for_uuid(uid):
                if str(uid) == STICK:
                    return SimpleNamespace(name="Test Stick")
                raise KeyError(uid)

            device_initialization.device_for_uuid = device_for_uuid
            profile.Profile._logical_unsaved = lambda self: (
                self._bind and world.other_unsaved
            )

            def saver(label):
                def save():
                    world.events.append(["save_other", label])
                    spec = world.fail.get(label)
                    if spec is None:
                        return
                    if spec["filename"] is not None or spec["strerror"] is not None:
                        error = OSError(spec["text"])
                        error.filename = spec["filename"]
                        error.strerror = spec["strerror"]
                        raise error
                    raise RuntimeError(spec["text"])

                return save

            logical_device_file.save_if_dirty = saver("logical")
            logical_device_file.path = lambda: (
                root / "modules" / "Logical Device" / "module.json"
            )
            osc_device_file.save_if_dirty = saver("osc")
            osc_device_file.path = lambda: root / "modules" / "OSC" / "module.json"
            module_store.save_pending = saver("layouts")
            profile_recovery.clock = SimpleNamespace(now=lambda: world.now)
            keeper = profile_recovery.ProfileRecovery(lambda: root / "recovery")
            state = SimpleNamespace(profile=profile.Profile())
            state.profile.mark_clean()

            def full(name: str) -> Path | None:
                return root / name if name else None

            steps = []
            for op in scenario["ops"]:
                world.events.clear()
                kind = op[0]
                answer: object = None
                if kind == "new":
                    state.profile = profile.Profile()
                    state.profile.mark_clean()
                elif kind == "unsaved":
                    answer = [
                        state.profile.looks_unsaved(),
                        state.profile.has_unsaved_changes(),
                    ]
                elif kind == "tick":
                    keeper.tick(state.profile)
                elif kind == "advance":
                    world.now += op[1]
                elif kind == "edit_macro_delay":
                    state.profile.settings.macro_default_delay = op[1]
                elif kind == "edit_startup":
                    state.profile.settings.startup_mode = op[1]
                elif kind == "other_unsaved":
                    world.other_unsaved = op[1]
                elif kind == "fail_other":
                    world.fail = op[1]
                elif kind == "save":
                    path = root / op[1]
                    try:
                        state.profile.to_xml(path)
                        answer = {"ok": True}
                    except profile.SaveIncomplete as e:
                        answer = {"incomplete": str(e), "failed": e.failed}
                    data = path.read_bytes()
                    answer["file"] = {"sha1": sha(data), "length": len(data)}
                    state.profile.fpath = path
                elif kind == "load":
                    new = profile.Profile()
                    try:
                        new.from_xml(root / op[1])
                        state.profile = new
                        answer = {"ok": True, "warnings": list(new.load_warnings)}
                    except Exception as e:  # noqa: BLE001
                        answer = {"class": type(e).__name__, "text": str(e)}
                elif kind == "profile_names":
                    answer = {
                        str(info.device_uuid).upper(): str(info.name or "")
                        for info in state.profile.device_database.devices.values()
                    }
                elif kind == "mode_names":
                    answer = state.profile.modes.mode_names()
                elif kind == "snapshot":
                    from gremlin import code_runner

                    try:
                        text = code_runner.profile_snapshot(state.profile)._xml_text()
                        answer = {"sha1": sha(text.encode())}
                    except Exception as e:  # noqa: BLE001
                        answer = {"class": type(e).__name__, "text": str(e)}
                elif kind == "unfinished":
                    answer = state.profile.library.unfinished_actions()
                elif kind == "recovery_saved":
                    keeper.saved(full(op[1]))
                elif kind == "forget_session":
                    keeper.forget_session()
                elif kind == "discard":
                    keeper.discard(full(op[1]))
                elif kind == "offer":
                    offer = keeper.offer_for(full(op[1]))
                    if offer is not None:
                        offer = {k: world.shown(v) for k, v in offer.items()}
                    answer = offer
                elif kind == "crash_copy":
                    # A copy kept by an earlier session that ended in a crash: the open
                    # profile's text with one edit, as that session would have kept it.
                    scratch = profile.Profile()
                    if op[1]:
                        scratch.from_xml(root / op[1])
                    else:
                        scratch.mark_clean()
                    scratch.settings.macro_default_delay = op[3]
                    xml = scratch._xml_text(**KEEP)
                    doc = {
                        "path": str(full(op[1]) or "") if op[1] else "",
                        "savedAt": op[4],
                        "xml": xml,
                    }
                    target = keeper.file_for(full(op[1]))
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_text(json.dumps(doc), encoding="utf-8")
                    answer = {"xml_sha1": sha(xml.encode())}
                elif kind == "damaged_copy":
                    target = keeper.file_for(full(op[1]))
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_text("{not json", encoding="utf-8")
                elif kind == "restore":
                    # Backend.restoreRecovery: only the open profile's copy; an Untitled
                    # one replaces a profile with no edits.
                    path = full(op[1])
                    key = profile_recovery.profile_key
                    current = state.profile.fpath
                    if key(current) != key(path) and (
                        path is not None or state.profile.has_unsaved_changes()
                    ):
                        answer = "refused"
                    else:
                        restored = keeper.restore(path, state.profile)
                        if restored is None:
                            answer = "unreadable"
                        else:
                            state.profile = restored
                            answer = "restored"
                else:
                    raise ValueError(kind)
                copies = []
                folder = root / "recovery"
                if folder.is_dir():
                    for item in sorted(folder.iterdir()):
                        text = item.read_text(encoding="utf-8")
                        try:
                            doc = json.loads(text)
                        except ValueError:
                            copies.append({"damaged": True})
                            continue
                        copies.append(
                            {
                                "name_is_key": item.name
                                == f"{profile_recovery.profile_key(doc['path'] or None)}.json",
                                "path": world.shown(doc["path"]),
                                "savedAt": doc["savedAt"],
                                "xml_sha1": sha(doc["xml"].encode()),
                            }
                        )
                    copies.sort(key=lambda c: json.dumps(c, sort_keys=True))
                steps.append(
                    {
                        "op": op,
                        "answer": answer,
                        "events": list(world.events),
                        "copies": copies,
                    }
                )
            out["scenarios"].append(
                {"name": scenario["name"], "files": scenario["files"], "steps": steps}
            )
    return out


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--old", type=Path, help="a copy of commit 4cb9187a's Python")
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args()
    result = run(args.old)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(
        json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {args.out}")


if __name__ == "__main__":
    main()
