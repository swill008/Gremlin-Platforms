# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden samples of everything saved that is NOT the profile XML.

Why: the Rust port keeps the MEANING of every saved file and the EXACT
fingerprint recipes (claude/plans/rust-port.md, decision 3a). The files in
this folder were written by TODAY's Python code: the real writers, on a fixed
clock, fixed ids and a temporary data folder. test/unit/test_golden_stores.py
reads them with today's readers and pins the recipes; the Rust program must
read the same files and reproduce the same fingerprints.

Run from the repository root with a temp USERPROFILE (never the real data
folder, never the real vJoy driver):

    set USERPROFILE=%TEMP%\\gs && python test/golden_files/stores/make_samples.py

It rewrites the samples in this folder. generate(out) is also what the test
calls (on a fresh folder) to prove today's writers still make these bytes.
"""

from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import zipfile
from datetime import datetime
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

# --- the fixed inputs ----------------------------------------------------------

GUID = "{6C3D1E20-1111-2222-3333-444455556666}"
STICK = "Stick Größe 日本"  # non-ASCII on purpose (ensure_ascii, UTF-8)
EPOCH = 1_780_000_000.0
MOMENT = datetime(2026, 12, 11, 10, 30, 0)
PROFILE_PATH = "C:/Users/Test/Profiles/My Profile.xml"
SNAPSHOT_XML = '<profile version="16">\n    <name>Größe 日本</name>\n</profile>\n'
# A real 1x1 PNG (67 bytes), so the History picture is a valid file.
PNG_1X1 = bytes.fromhex(
    "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489"
    "0000000d49444154789c6360f8cfc0f01f0005000201a5f645400000000049454e44ae426082"
)


class _Keys:
    """library._new_key stand-in: the same sequence on every run."""

    def __init__(self) -> None:
        self.n = 0

    def __call__(self, prefix: str) -> str:
        self.n += 1
        return f"{prefix}-{self.n:08x}"


class _Clock:
    def __init__(self) -> None:
        self.at = EPOCH

    def __call__(self) -> float:
        self.at += 1.0
        return self.at


class _FixedDatetime(datetime):
    @classmethod
    def now(cls, tz=None):  # noqa: ANN001, ANN206
        return cls(2026, 12, 11, 10, 30, 0)

    @classmethod
    def fromtimestamp(cls, ts, tz=None):  # noqa: ANN001, ANN206
        return cls(2026, 12, 11, 10, 30, 0)


def bootstrap() -> None:
    """The guards test/conftest.py puts in: no real vJoy, no real dill.dll."""
    sys.path.insert(0, str(ROOT))
    sys.path.insert(0, str(ROOT / "test"))
    import vjoy_guard  # pyright: ignore[reportMissingImports]

    vjoy_guard.install()
    import dill

    def refuse(path: str) -> None:
        raise RuntimeError(f"the real dill.dll was about to load ({path})")

    dill._load_dll = refuse  # type: ignore[assignment]


def _put(out: Path, rel: str, source: Path) -> None:
    target = out / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, target)


def _members(gmap: Path) -> dict:
    """A zip's member names and contents (text decoded; others as hex)."""
    result: dict = {}
    with zipfile.ZipFile(gmap) as zf:
        for name in zf.namelist():
            raw = zf.read(name)
            try:
                result[name] = raw.decode("utf-8")
            except UnicodeDecodeError:
                result[name] = {"hex": raw.hex()}
    return result


def generate(out: Path) -> None:
    """Writes every sample into out (made if missing), on a scratch data
    folder of its own."""
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="gremlin-golden-"))
    try:
        _generate(out, scratch)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


def _generate(out: Path, scratch: Path) -> None:
    from gremlin import (
        clock,
        config,
        drivers,
        history,
        history_profile,
        profile_recovery,
        util,
    )
    from gremlin import device_library as library
    from gremlin.common import SingletonMetaclass
    from gremlin.modules import device_zip, store
    from gremlin.types import HatDirection, PropertyType

    modules = scratch / "modules"
    modules.mkdir()
    lib_folder = scratch / "device library"
    hist = scratch / "history"
    patches = [
        mock.patch.object(util, "modules_dir", lambda: modules),
        mock.patch.object(util, "userprofile_path", lambda: str(scratch)),
        mock.patch.object(store, "folder", lambda: modules),
        mock.patch.object(history, "folder", lambda: hist),
        mock.patch.object(history, "_pruned", True),
        mock.patch.object(library, "folder", lambda: lib_folder),
        mock.patch.object(library, "_connected", lambda: []),
        mock.patch.object(library, "_alias", lambda guid, default: default),
        mock.patch.object(library, "_set_alias", lambda guid, name: name),
        mock.patch.object(library, "_now", lambda: MOMENT),
        mock.patch.object(library, "_new_key", _Keys()),
        mock.patch.object(library.clock, "now", _Clock()),
        mock.patch.object(clock, "now", lambda: EPOCH),
        mock.patch.object(device_zip, "datetime", _FixedDatetime),
        mock.patch.object(util, "get_code_version", lambda: "0.0.0-golden"),
        mock.patch.object(profile_recovery, "datetime", _FixedDatetime),
        mock.patch("os.getpid", lambda: 4242),
    ]
    for p in patches:
        p.start()
    try:
        # --- configuration.json (settings, Python str() value forms) ----------
        cfg_path = scratch / "configuration.json"
        held_config = SingletonMetaclass._instances.pop(config.Configuration, None)
        with mock.patch.object(config, "_config_file_path", str(cfg_path)):
            cfg = config.Configuration()
            reg = cfg.register
            reg(
                "global",
                "general",
                "count",
                PropertyType.Int,
                42,
                "",
                {"min": 1, "max": 99},
            )
            reg(
                "global",
                "general",
                "ratio",
                PropertyType.Float,
                0.00001,
                "",
                {"min": 0.0, "max": 1.0},
            )
            reg(
                "global",
                "general",
                "big",
                PropertyType.Float,
                1e16,
                "",
                {"min": 0.0, "max": 1e17},
            )
            reg(
                "global",
                "general",
                "whole",
                PropertyType.Float,
                1.0,
                "",
                {"min": 0.0, "max": 2.0},
            )
            reg("global", "general", "on", PropertyType.Bool, True, "", {})
            reg(
                "global",
                "general",
                "off",
                PropertyType.Bool,
                False,
                "",
                {},
                expose=True,
            )
            reg(
                "global",
                "general",
                "title",
                PropertyType.String,
                'Größe 日本 "q"',
                "",
                {},
            )
            reg(
                "global",
                "general",
                "pick",
                PropertyType.Selection,
                "b",
                "",
                {"valid_options": ["a", "b"]},
            )
            reg(
                "global",
                "general",
                "hat",
                PropertyType.HatDirection,
                HatDirection.NorthEast,
                "",
                {},
            )
            reg(
                "global",
                "paths",
                "folder",
                PropertyType.Path,
                "C:\\Users\\Test\\Gremlin Platforms",
                "",
                {"is_folder": True},
            )
            # A setting whose value is JSON text inside a JSON string
            # (ui/window_placement.py: json.dumps(sort_keys=True)).
            reg(
                "display",
                "window",
                "placement",
                PropertyType.String,
                json.dumps({"x": 10, "y": 20, "screen": "DISPLAY1"}, sort_keys=True),
                "",
                {},
            )
            cfg.save_now(str(cfg_path))
        SingletonMetaclass._instances.pop(config.Configuration, None)
        if held_config is not None:
            SingletonMetaclass._instances[config.Configuration] = held_config
        _put(out, "configuration.json", cfg_path)

        # --- module files (the real writer: store.update_path) ---------------
        def stick(doc: dict) -> None:
            doc.update(
                {
                    "kind": "control.hardware",
                    "device": STICK,
                    "direction": "source",
                    "boundGuidLocal": GUID,
                    "boundName": STICK,
                    "claim": {
                        "buttons": [1, 2],
                        "axes": [1],
                        "hats": [],
                        "keys": [],
                        "friendly": {"btn:1": "Fire", "btn:2": "Größe"},
                    },
                    "calibration": {"1": [0, 100.5, 1e-05, 1e16]},
                    "flags": {"on": True, "off": False, "none": None},
                    "nodes": [
                        {
                            "kind": "draw",
                            "shape": "image",
                            "plane": "background",
                            "src": "pictures/photo.png",
                        },
                        {"kind": "btn", "hwId": 1, "x": 0.1, "y": 0.5},
                    ],
                }
            )

        dev = store.ensure_device_dir(STICK, GUID)
        store.update_path(dev / "module.json", stick, "golden")
        folder_name = dev.name
        _put(out, "modules/stick/module.json", dev / "module.json")
        _put(out, "modules/stick/device.json", dev / "device.json")
        pic = dev / "pictures" / "photo.png"
        pic.parent.mkdir(exist_ok=True)
        pic.write_bytes(PNG_1X1)

        # --- OSC device file ---------------------------------------------------
        from gremlin import osc_device_file

        osc_device_file.write_server(
            {"port": 9001, "host": "127.0.0.1", "allow_senders": ["10.0.0.0/8"]},
            "golden",
        )
        osc_device_file.write_targets(
            [{"id": "t1", "name": "Default", "host": "127.0.0.1", "port": 8000}],
            "golden",
        )
        osc = osc_device_file.path()
        _put(out, "modules/osc/module.json", osc)
        _put(out, "modules/osc/device.json", osc.parent / "device.json")

        # --- Device Library (library.json + .gmap packs) ----------------------
        store.update_path(dev / "module.json", lambda d: None, "golden")
        first = library.save_setup(STICK, GUID, [], own=True, reason="Saved")
        auto = library.autosave(STICK, GUID, "copy", "Before Copy", [])
        assert first["ok"], first
        assert auto["ok"], auto
        _put(out, "library/library.json", lib_folder / "library.json")
        gmaps = sorted(lib_folder.rglob("*.gmap"))
        index = {}
        for i, g in enumerate(gmaps, 1):
            label = f"setup{i}.gmap.members.json"
            members = _members(g)
            index[label] = g.relative_to(lib_folder).as_posix()
            (out / "library").mkdir(exist_ok=True)
            (out / "library" / label).write_text(
                json.dumps(members, indent=2, ensure_ascii=False) + "\n",
                encoding="utf-8",
            )
            # The zip itself, kept for the Rust reader to open (not byte-pinned).
            _put(out, f"library/setup{i}.gmap", g)
        (out / "library" / "index.json").write_text(
            json.dumps(index, indent=2) + "\n", encoding="utf-8"
        )

        # --- recovery copy -----------------------------------------------------
        rec = profile_recovery.ProfileRecovery(lambda: scratch / "recovery")
        target = rec.file_for(PROFILE_PATH)
        assert rec._write(target, PROFILE_PATH, SNAPSHOT_XML)
        _put(out, f"recovery/{target.name}", target)

        # --- control API endpoint ---------------------------------------------
        from gremlin import control_api

        control_api._write_endpoint("\\\\.\\pipe\\gremlin-golden", bytes(range(16)))
        _put(out, "api/endpoint.json", control_api.endpoint_path())

        # --- driver job files --------------------------------------------------
        dev1 = drivers.VJoyDevice(1, ("X", "Y", "Z"), 32, 1)
        jobs = scratch / "jobs.json"
        drivers.write_jobs(
            jobs,
            [
                drivers.Job(
                    "vjoy_setup",
                    "vjoy",
                    [{"path": "C:/x/vJoySetup.exe", "kind": "bundled"}],
                    [dev1],
                ),
                drivers.Job(
                    "install",
                    "hidhide",
                    [{"path": "C:/x/HidHide.exe", "kind": "download"}],
                    [],
                ),
            ],
        )
        _put(out, "drivers/jobs.json", jobs)
        results = scratch / "jobs-results.json"
        drivers.write_results(
            results,
            [
                drivers.JobResult("done", "ok", True, "bundled", [dev1], [1]),
                drivers.JobResult("failed", "Größe", False, "", [], []),
            ],
            True,
        )
        _put(out, "drivers/jobs-results.json", results)
        lost = scratch / "vjoy_lost.json"
        drivers.write_lost([dev1], lost)
        _put(out, "drivers/vjoy_lost.json", lost)
        pending_app = scratch / "app"
        drivers.write_pending(pending_app, {"driver": "hidhide", "step": 2})
        _put(out, "drivers/pending.json", drivers.pending_path(pending_app))

        # --- device disable journal -------------------------------------------
        from gremlin import device_disable

        journal = device_disable.Journal(str(scratch / "devices.json"))
        journal.entries = {
            "HID\\VID_1234&PID_5678\\7&1": {
                "name": "Stick Größe",
                "state": "disabled",
                "time": "2026-12-11T10:30:00",
                "result": "ok",
            }
        }
        journal.save()
        _put(out, "devices.json", scratch / "devices.json")

        # --- History lines (JSON Lines, non-ASCII not escaped) + picture -----
        # The program's own module writes above recorded entries with this
        # run's temp paths: dropped, so the sample holds only these.
        history.flush()
        shutil.rmtree(hist, ignore_errors=True)
        name = history.keep_file(pic)
        history._append(
            {
                "id": "00000000000000000000000000000001",
                "at": EPOCH + 1,
                "area": "modules",
                "kind": "save",
                "title": "Saved Stick Größe 日本",
                "subject": {"device": STICK},
                "before": None,
                "after": {"file": name, "text": "Größe"},
            }
        )
        history._append(
            {
                "id": "00000000000000000000000000000002",
                "at": EPOCH + 2.5,
                "area": "profile",
                "kind": "save",
                "title": "Saved profile",
                "subject": {"profile": "My Profile.xml"},
                "before": history_profile.pack_text(SNAPSHOT_XML),
                "after": history_profile.pack_text(SNAPSHOT_XML + "\n"),
            }
        )
        history._append(
            {
                "id": "00000000000000000000000000000003",
                "at": EPOCH + 3,
                "area": "settings",
                "kind": "save",
                "title": "Changed an option",
                "subject": {"keys": ["global/general/count"]},
                "before": {"global/general/count": 1},
                "after": {"global/general/count": 2},
            }
        )
        for area in ("modules", "profile", "settings"):
            _put(out, f"history/{area}.jsonl", hist / f"{area}.jsonl")
        _put(out, f"history/files/{name}", hist / "files" / name)

        # --- the fingerprint values the Rust program must reproduce -----------
        fingerprints = {
            "library_key_by_guid": library._derived_key(STICK, GUID),
            "library_key_by_name": library._derived_key("  Some   Stick ", ""),
            "history_picture_name": name,
            "recovery_name": target.name,
            "background_key": store.background_key(
                {
                    "nodes": [
                        {
                            "kind": "draw",
                            "shape": "image",
                            "plane": "background",
                            "src": "pictures/photo.png",
                        }
                    ],
                    "kind": "control.hardware",
                    "device": STICK,
                },
                dev,
            ),
            "device_folder": folder_name,
        }
        (out / "fingerprints.json").write_text(
            json.dumps(fingerprints, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
    finally:
        for p in reversed(patches):
            p.stop()


def main() -> None:
    profile = os.environ.get("USERPROFILE", "")
    if (
        not profile
        or "gremlin platforms" in profile.lower()
        or profile.lower().endswith("stacie")
    ):
        raise SystemExit(
            "Set USERPROFILE to a temporary folder first (never the real one)."
        )
    bootstrap()
    generate(HERE / "samples")
    print(f"samples written to {HERE / 'samples'}")


if __name__ == "__main__":
    main()
