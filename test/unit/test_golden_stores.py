# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden files for everything saved that is not the profile XML (Rust port,
decision 3a, claude/plans/rust-port.md).

The samples in test/golden_files/stores/samples were written by today's
Python code (test/golden_files/stores/make_samples.py). Three kinds of test:

1. MEANING: today's reader reads each sample, today's writer writes it again,
   and the two mean the same (same JSON value). The Rust program must read
   these files and write files that mean the same.
2. FINGERPRINTS: the exact strings the Rust program must reproduce (Device
   Library keys, History picture names, recovery copy names, the module
   background key). A different string means a duplicated device, a damaged
   History picture or an orphaned recovery copy.
3. BYTES: today's writers still make exactly the sample bytes. These pin
   TODAY'S LAYOUT ONLY (key order, indent, ensure_ascii, CRLF); the Rust
   program may lay files out differently as long as 1 and 2 hold.
"""

from __future__ import annotations

import hashlib
import json
import os
import zipfile
from collections.abc import Iterator
from pathlib import Path
from unittest import mock

import pytest

from gremlin import (
    config,
    device_disable,
    drivers,
    history,
    history_profile,
    profile_recovery,
)
from gremlin import (
    device_library as library,
)
from gremlin.common import SingletonMetaclass
from gremlin.modules import store
from gremlin.types import HatDirection

try:  # B3-PROFILE's comparison helpers, when they exist
    from test.golden_files.compare import same_json  # type: ignore[import-not-found]
except ImportError:  # local equivalent until then

    def same_json(a: object, b: object, path: str = "$") -> list[str]:  # type: ignore[misc]
        """Differences between two JSON values (dict key order ignored)."""
        if isinstance(a, dict) and isinstance(b, dict):
            out: list[str] = []
            for key in sorted(set(a) | set(b)):
                if key not in a:
                    out.append(f"{path}.{key}: only in second")
                elif key not in b:
                    out.append(f"{path}.{key}: only in first")
                else:
                    out += same_json(a[key], b[key], f"{path}.{key}")
            return out
        if isinstance(a, list) and isinstance(b, list):
            if len(a) != len(b):
                return [f"{path}: length {len(a)} != {len(b)}"]
            out = []
            for i, (x, y) in enumerate(zip(a, b, strict=True)):
                out += same_json(x, y, f"{path}[{i}]")
            return out
        if type(a) is not type(b) or a != b:
            return [f"{path}: {a!r} != {b!r}"]
        return []


import sys  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from test.golden_files.stores import make_samples  # noqa: E402

SAMPLES = Path(make_samples.__file__).resolve().parent / "samples"
GUID = make_samples.GUID
STICK = make_samples.STICK

windows_only = pytest.mark.skipif(os.name != "nt", reason="Windows path rules")


def _json(rel: str) -> object:
    return json.loads((SAMPLES / rel).read_text(encoding="utf-8"))


def _text(rel: str) -> str:
    return (SAMPLES / rel).read_bytes().decode("utf-8")


@pytest.fixture
def fresh(tmp_path: Path) -> Iterator[Path]:
    """Today's writers on the fixed inputs, into a new folder."""
    out = tmp_path / "fresh"
    make_samples.generate(out)
    yield out


# --- 1. MEANING: read with today's reader, write again, same meaning -------------


def test_settings_read_and_written_again_mean_the_same(tmp_path: Path) -> None:
    path = tmp_path / "configuration.json"
    path.write_bytes((SAMPLES / "configuration.json").read_bytes())
    held = SingletonMetaclass._instances.pop(config.Configuration, None)
    try:
        with mock.patch.object(config, "_config_file_path", str(path)):
            cfg = config.Configuration()
            assert cfg.value("global", "general", "count") == 42
            assert cfg.value("global", "general", "ratio") == 1e-05
            assert cfg.value("global", "general", "big") == 1e16
            assert cfg.value("global", "general", "whole") == 1.0
            assert cfg.value("global", "general", "on") is True
            assert cfg.value("global", "general", "off") is False
            assert cfg.value("global", "general", "title") == 'Größe 日本 "q"'
            assert cfg.value("global", "general", "hat") == HatDirection.NorthEast
            # JSON text inside a JSON string stays text (a setting, not a tree).
            placed = cfg.value("display", "window", "placement")
            assert json.loads(placed) == {"screen": "DISPLAY1", "x": 10, "y": 20}
            again = tmp_path / "again.json"
            cfg.save_now(str(again))
    finally:
        SingletonMetaclass._instances.pop(config.Configuration, None)
        if held is not None:
            SingletonMetaclass._instances[config.Configuration] = held
    assert (
        same_json(_json("configuration.json"), json.loads(again.read_text("utf-8")))
        == []
    )


def test_settings_value_forms_are_python_str_forms() -> None:
    """The saved value of a typed setting is a string in Python's str() form."""
    doc = _json("configuration.json")["global"]["general"]  # type: ignore[index]
    assert doc["count"]["value"] == "42"
    assert doc["ratio"]["value"] == "1e-05"
    assert doc["big"]["value"] == "1e+16"
    assert doc["whole"]["value"] == "1.0"
    assert doc["on"]["value"] == "True"
    assert doc["off"]["value"] == "False"
    assert doc["hat"]["value"] == "north-east"
    # The properties of a float keep JSON numbers (1e+17, 0.0).
    assert doc["big"]["properties"] == {"max": 1e17, "min": 0.0}
    assert doc["off"]["expose"] is True


@pytest.mark.parametrize(
    "rel", ["modules/stick/module.json", "modules/osc/module.json"]
)
def test_module_file_read_and_written_again_means_the_same(rel: str) -> None:
    doc = store.read_path(SAMPLES / rel)
    data, _text_back = store._doc_bytes(doc)
    again = json.loads(data.decode("utf-8"))
    assert same_json(_json(rel), again) == []
    # Insertion order is kept (not sorted).
    assert list(again) == list(_json(rel))  # type: ignore[call-overload]


def test_module_file_values() -> None:
    doc = store.read_path(SAMPLES / "modules/stick/module.json")
    assert doc["device"] == STICK
    assert doc["calibration"] == {"1": [0, 100.5, 1e-05, 1e16]}
    assert doc["flags"] == {"on": True, "off": False, "none": None}
    assert doc["claim"]["friendly"]["btn:2"] == "Größe"
    ident = _json("modules/stick/device.json")
    assert ident == {
        "format": 1,
        "id": "6C3D1E20111122223333444455556666",
        "name": STICK,
    }
    server = store.read_path(SAMPLES / "modules/osc/module.json")["server"]
    from gremlin import osc_device_file

    assert osc_device_file.clean_server(server) == server
    assert server["port"] == 9001 and server["allow_senders"] == ["10.0.0.0/8"]


def test_history_lines_read_and_written_again_mean_the_same(tmp_path: Path) -> None:
    for area in ("modules", "profile", "settings"):
        text = _text(f"history/{area}.jsonl")
        read = history._parse(text)
        assert read, area
        again = tmp_path / f"{area}.jsonl"
        with mock.patch.object(history, "folder", lambda: tmp_path):
            for entry in read:
                history._append(entry)
        assert (
            same_json(
                [json.loads(line) for line in text.splitlines()],
                [json.loads(line) for line in again.read_text("utf-8").splitlines()],
            )
            == []
        )


def test_history_text_is_unescaped_utf8_json_lines() -> None:
    raw = (SAMPLES / "history/modules.jsonl").read_bytes()
    assert "Größe 日本".encode() in raw
    assert b"\\u00f6" not in raw
    assert raw.endswith(b"\n") and raw.count(b"\n") == 1
    first = json.loads(raw.decode("utf-8"))
    assert first["id"] == "00000000000000000000000000000001"
    assert first["after"]["text"] == "Größe"


def test_history_profile_snapshot_inflates_to_the_xml() -> None:
    """Snapshots are base64(zlib): reading needs only an inflate."""
    entry = json.loads(_text("history/profile.jsonl").splitlines()[0])
    assert history_profile.unpack_text(entry["before"]) == make_samples.SNAPSHOT_XML
    assert (
        history_profile.unpack_text(entry["after"]) == make_samples.SNAPSHOT_XML + "\n"
    )


def test_history_picture_is_whole(tmp_path: Path) -> None:
    pic = next((SAMPLES / "history/files").iterdir())
    with mock.patch.object(history, "folder", lambda: SAMPLES / "history"):
        assert history._whole(pic)
        assert history.kept_file(pic.name) == pic
    # A copy that is not the content its name says is never restored.
    bad = tmp_path / pic.name
    bad.write_bytes(pic.read_bytes() + b"x")
    assert not history._whole(bad)


def test_device_library_list_read_and_written_again(tmp_path: Path) -> None:
    folder = tmp_path / "device library"
    folder.mkdir()
    (folder / "library.json").write_bytes(
        (SAMPLES / "library/library.json").read_bytes()
    )
    with (
        mock.patch.object(library, "folder", lambda: folder),
        mock.patch.object(library, "_connected", lambda: []),
        mock.patch.object(library, "_alias", lambda guid, default: default),
    ):
        doc = library._load()
        assert doc["format"] == 1
        assert [d["key"] for d in doc["devices"]] == ["dev-6d30b8b5"]
        assert {s["origin"] for s in doc["devices"][0]["setups"]} == {
            "user",
            "autosave",
        }
        with mock.patch.object(library, "_note_list", lambda: None):
            library._save(doc)
    again = json.loads((folder / "library.json").read_text("utf-8"))
    assert same_json(_json("library/library.json"), again) == []


@pytest.mark.parametrize("n", [1, 2])
def test_device_pack_members_are_listed_and_read(n: int) -> None:
    """A Device Pack (.gmap zip): member names and contents, not zip bytes."""
    gmap = SAMPLES / f"library/setup{n}.gmap"
    listed = _json(f"library/setup{n}.gmap.members.json")
    with zipfile.ZipFile(gmap) as zf:
        assert sorted(zf.namelist()) == sorted(listed)  # type: ignore[arg-type]
        assert zf.testzip() is None
    pack = library._read_pack(gmap)
    assert not isinstance(pack, str), pack
    head = json.loads(listed["gmap.json"])  # type: ignore[index]
    assert head["format"] == "gremlin-device" and head["version"] == 1
    assert head["id"] == "6C3D1E20111122223333444455556666"
    assert json.loads(listed["module.json"])["device"] == STICK  # type: ignore[index]
    # Pictures are raw bytes under pictures/.
    assert bytes.fromhex(listed["pictures/photo.png"]["hex"]) == make_samples.PNG_1X1  # type: ignore[index]
    exact = {"exact/module.json", "exact/device.json", "exact/pictures/photo.png"}
    # setup1 is the autosave (it also keeps the folder exactly, by its path
    # in it); setup2 the saved setup.
    assert (exact <= set(listed)) is (n == 1)  # type: ignore[arg-type]


def test_recovery_copy_has_path_time_and_xml() -> None:
    (sample,) = (SAMPLES / "recovery").iterdir()
    doc = json.loads(sample.read_text("utf-8"))
    assert list(doc) == ["path", "savedAt", "xml"]
    assert doc["xml"] == make_samples.SNAPSHOT_XML
    assert doc["savedAt"] == "2026-12-11T10:30:00"  # local time, no zone


def test_endpoint_json_fields_for_outside_readers() -> None:
    doc = _json("api/endpoint.json")
    assert list(doc) == ["address", "key", "version", "pid"]  # type: ignore[arg-type]
    assert doc["version"] == 2 and isinstance(doc["pid"], int)  # type: ignore[index]
    assert bytes.fromhex(doc["key"]) == bytes(range(16))  # type: ignore[index]


def test_driver_job_files_are_read_by_today_s_reader() -> None:
    jobs = drivers.read_jobs(SAMPLES / "drivers/jobs.json")
    assert [j.op for j in jobs] == ["vjoy_setup", "install"]
    assert jobs[0].devices[0].id == 1 and jobs[0].files[0]["kind"] == "bundled"
    results, finished = drivers.read_results(SAMPLES / "drivers/jobs-results.json")
    assert finished is True
    assert [r.state for r in results] == ["done", "failed"]
    assert results[0].restart is True and results[0].added == [1]
    assert results[1].message == "Größe"
    lost = drivers.read_lost(SAMPLES / "drivers/vjoy_lost.json")
    assert [d.id for d in lost] == [1]
    app = SAMPLES / "drivers"  # pending_path(app) is <app>/drivers/pending.json
    assert drivers.read_pending(SAMPLES) == {"driver": "hidhide", "step": 2}
    assert app.is_dir()
    for rel in (
        "drivers/jobs.json",
        "drivers/jobs-results.json",
        "drivers/vjoy_lost.json",
    ):
        assert _json(rel)["version"] == 1  # type: ignore[index]


def test_device_journal_read_and_written_again(tmp_path: Path) -> None:
    path = tmp_path / "devices.json"
    path.write_bytes((SAMPLES / "devices.json").read_bytes())
    journal = device_disable.Journal(str(path)).load()
    assert journal.state("HID\\VID_1234&PID_5678\\7&1") == "disabled"
    journal.save()
    assert same_json(_json("devices.json"), json.loads(path.read_text("utf-8"))) == []
    assert "Größe" in path.read_text("utf-8")  # ensure_ascii=False


# --- 2. FINGERPRINTS: the exact strings the Rust program must reproduce ---------


def test_library_device_key_recipe() -> None:
    """dev-<first 8 hex of SHA-1 of the basis>; basis = the GUID upper-cased
    without braces and dashes, else "name:" + the name lower-cased with
    whitespace collapsed."""
    assert library._derived_key(STICK, GUID) == "dev-6d30b8b5"
    assert library._derived_key("anything", GUID) == "dev-6d30b8b5"  # the GUID wins
    for form in (
        GUID.lower(),
        GUID.strip("{}"),
        "6c3d1e20111122223333444455556666",
        "{6c3d1e20-1111-2222-3333-444455556666}",
    ):
        assert library._derived_key("x", form) == "dev-6d30b8b5"
    assert (
        hashlib.sha1(b"6C3D1E20111122223333444455556666").hexdigest()[:8] == "6d30b8b5"
    )
    # No GUID: the name, lower-cased, whitespace collapsed, "name:" in front.
    assert library._derived_key("  Some   Stick ", "") == "dev-bfa5912d"
    assert library._derived_key("SOME STICK", "") == "dev-bfa5912d"
    assert hashlib.sha1(b"name:some stick").hexdigest()[:8] == "bfa5912d"
    # Non-ASCII names hash as UTF-8 (casefold is lower(), not casefold()).
    assert library._derived_key("Größe 日本", "") == (
        "dev-" + hashlib.sha1("name:größe 日本".encode()).hexdigest()[:8]
    )


def test_history_picture_name_is_sha1_of_the_content(tmp_path: Path) -> None:
    """<40 hex of SHA-1 over the raw bytes> + the extension lower-cased."""
    assert hashlib.sha1(make_samples.PNG_1X1).hexdigest() == (
        "3d997c972a5fcae042040e9ef710ee9361659d88"
    )
    src = tmp_path / "Photo.PNG"
    src.write_bytes(make_samples.PNG_1X1)
    folder = tmp_path / "history"
    with mock.patch.object(history, "folder", lambda: folder):
        assert history.keep_file(src) == "3d997c972a5fcae042040e9ef710ee9361659d88.png"
        assert (
            folder / "files" / "3d997c972a5fcae042040e9ef710ee9361659d88.png"
        ).is_file()
        noext = tmp_path / "blob"
        noext.write_bytes(b"")
        assert history.keep_file(noext) == "da39a3ee5e6b4b0d3255bfef95601890afd80709"
    assert _json("fingerprints.json")["history_picture_name"] == (  # type: ignore[index]
        "3d997c972a5fcae042040e9ef710ee9361659d88.png"
    )


@windows_only
def test_recovery_copy_name_recipe() -> None:
    """profile-<stem, other characters as _, 40 at most>-<SHA-1 of
    normcase(abspath(path)) as UTF-8, first 16 hex>; normcase lower-cases and
    uses backslashes on Windows."""
    key = profile_recovery.profile_key(make_samples.PROFILE_PATH)
    assert key == "profile-my_profile-b7082928bd7ebe14"
    basis = "c:\\users\\test\\profiles\\my profile.xml"
    assert hashlib.sha1(basis.encode()).hexdigest()[:16] == "b7082928bd7ebe14"
    # Slashes and case do not change the name.
    for same in (
        "C:\\Users\\Test\\Profiles\\My Profile.xml",
        "c:/users/test/profiles/MY PROFILE.XML",
    ):
        assert profile_recovery.profile_key(same) == key
    assert profile_recovery.profile_key("") == "profile-untitled"
    assert profile_recovery.profile_key(None) == "profile-untitled"
    assert profile_recovery.profile_key(".") == "profile-untitled"
    long_key = profile_recovery.profile_key("C:/p/" + "a" * 60 + ".xml")
    assert long_key.startswith("profile-" + "a" * 40 + "-")
    # The file name the copy is kept under.
    assert (
        profile_recovery.ProfileRecovery(lambda: Path("R")).file_for(
            make_samples.PROFILE_PATH
        )
        == Path("R") / f"{key}.json"
    )
    assert [p.name for p in (SAMPLES / "recovery").iterdir()] == [f"{key}.json"]


def test_module_background_key_recipe() -> None:
    """First 20 hex of SHA-1 over
    "<RENDER_VERSION>|<json.dumps(visible background nodes, sort_keys)>|
    <json.dumps({picture ref: byte size or -1}, sort_keys)>" (Python default
    separators ", " and ": "). A different key makes every device background
    picture look stale and render once."""
    assert store.RENDER_VERSION == 1
    nodes = [
        {
            "kind": "draw",
            "shape": "image",
            "plane": "background",
            "src": "pictures/photo.png",
        }
    ]
    text = "|".join(
        (
            "1",
            json.dumps(nodes, sort_keys=True),
            json.dumps(
                {"pictures/photo.png": len(make_samples.PNG_1X1)}, sort_keys=True
            ),
        )
    )
    assert text == (
        '1|[{"kind": "draw", "plane": "background", "shape": "image", '
        '"src": "pictures/photo.png"}]|{"pictures/photo.png": 71}'
    )
    assert hashlib.sha1(text.encode()).hexdigest()[:20] == "e0006994534f994018d5"
    assert _json("fingerprints.json")["background_key"] == "e0006994534f994018d5"  # type: ignore[index]


def test_device_id_and_folder_name_recipes() -> None:
    """The id a module's device.json holds: the GUID upper-case without
    braces or dashes; the device's folder is named after the device."""
    assert store.id_key(STICK, GUID) == "6C3D1E20111122223333444455556666"
    assert _json("fingerprints.json")["device_folder"] == STICK  # type: ignore[index]
    assert (SAMPLES / "modules/stick/device.json").is_file()


def test_fingerprints_file_matches_today(fresh: Path) -> None:
    assert (fresh / "fingerprints.json").read_bytes() == (
        SAMPLES / "fingerprints.json"
    ).read_bytes()


# --- 3. BYTES: today's writers make exactly the samples (TODAY'S LAYOUT ONLY) ----


def _sample_files() -> list[str]:
    return sorted(
        p.relative_to(SAMPLES).as_posix() for p in SAMPLES.rglob("*") if p.is_file()
    )


@windows_only
def test_today_s_writers_still_make_every_sample_byte_for_byte(fresh: Path) -> None:
    """PINS TODAY'S LAYOUT ONLY: key order, indent, ensure_ascii, CRLF in
    module files, JSON Lines. The Rust program need not match these bytes;
    it must match the meaning (tests above) and the fingerprints."""
    assert (
        sorted(p.relative_to(fresh).as_posix() for p in fresh.rglob("*") if p.is_file())
        == _sample_files()
    )
    differ = []
    for rel in _sample_files():
        if rel.endswith(".gmap"):
            continue  # zip bytes are not pinned: members are (below)
        if (fresh / rel).read_bytes() != (SAMPLES / rel).read_bytes():
            differ.append(rel)
    assert differ == []


@windows_only
@pytest.mark.parametrize("n", [1, 2])
def test_today_s_pack_members_are_the_same(fresh: Path, n: int) -> None:
    with zipfile.ZipFile(fresh / f"library/setup{n}.gmap") as zf:
        assert zf.namelist() == list(_json(f"library/setup{n}.gmap.members.json"))  # type: ignore[call-overload]
        for info in zf.infolist():
            assert info.compress_type == zipfile.ZIP_DEFLATED or info.is_dir()


def test_layout_details_of_today_s_writers() -> None:
    """PINS TODAY'S LAYOUT ONLY (one assertion per writer habit)."""
    config_text = _text("configuration.json")
    # Written through the text writer: line ends are os.linesep (CRLF here).
    eol = "\r\n" if os.name == "nt" else "\n"
    assert config_text.startswith("{" + eol + '    "display": {')  # indent 4, sorted
    assert not config_text.endswith("\n")  # JSONEncoder: no trailing newline
    assert (
        b"\xef\xbb\xbf" not in (SAMPLES / "configuration.json").read_bytes()
    )  # no BOM
    module = (SAMPLES / "modules/stick/module.json").read_bytes()
    assert b"Gr\\u00f6\\u00dfe" in module  # module files: ensure_ascii
    assert module.endswith(b"}\r\n") if os.name == "nt" else module.endswith(b"}\n")
    # device.json is written with plain LF (module_file.write_bytes).
    assert b"\r" not in (SAMPLES / "modules/stick/device.json").read_bytes()
    assert (SAMPLES / "modules/stick/device.json").read_bytes().endswith(b"}\n")
    endpoint = _text("api/endpoint.json")
    assert endpoint.startswith('{"address": ') and "\n" not in endpoint
    recovery = next((SAMPLES / "recovery").iterdir()).read_bytes()
    assert recovery.startswith(b'{"path": ') and b"\\u00f6" in recovery  # ensure_ascii
    assert (
        (SAMPLES / "drivers/jobs.json")
        .read_text("utf-8")
        .startswith('{\n  "version": 1,')
    )
    # json.dump with ensure_ascii=False in the device journal.
    assert "Größe" in _text("devices.json")
    # Library list: indent 2, ensure_ascii, trailing newline.
    lib = _text("library/library.json")
    assert lib.endswith("}\n") and "\\u00f6" in lib
