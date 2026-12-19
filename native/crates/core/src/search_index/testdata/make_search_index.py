# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401
"""Computes the expected Search index rows for the Rust search_index tests (Stage F).

    <Poetry venv python> make_search_index.py <repo root>

(it sets a temporary USERPROFILE itself). Reuses the usages generator's fixtures and
faked program state (../../usages/testdata/make_usages_expected.py): for each profile
fixture and scenario it writes gremlin.search_index.profile_rows; then one SearchIndex
over a profiles folder (with a subfolder, a damaged file and a non-profile file), an
open profile with an unsaved custom name, two registered sources (configurations'
wires made into profiles as search_index.library_rows does, and one that fails), a
file_saved re-read and the open profile closed. Writes expected.json next to this
file."""

import base64
import io
import json
import os
import pathlib
import shutil
import sys
import tempfile
import zipfile
from typing import Any
from xml.etree import ElementTree

ROOT = pathlib.Path(sys.argv[1]).resolve()
HERE = ROOT / "native/crates/core/src/search_index/testdata"
USAGES = ROOT / "native/crates/core/src/usages/testdata/make_usages_expected.py"

# The usages generator up to its main() call: fixtures, scenarios, install().
_source = USAGES.read_text(encoding="utf-8").split("\ntry:\n    main()")[0]
_ns: dict[str, Any] = {"__name__": "usages_gen"}
_saved_argv = sys.argv
exec(compile(_source, str(USAGES), "exec"), _ns)  # noqa: S102 - our own generator
sys.argv = _saved_argv

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import device_library, search_index, shared_state  # noqa: E402

SCENARIOS = _ns["SCENARIOS"]
PROFILES = _ns["PROFILES"]
install = _ns["install"]
id_json = _ns["id_json"]
target_json = _ns["target_json"]
key_names = _ns["key_names"]

INDEX_SCENARIO = "partly"
# Folder layout of the index run: name in the folder -> fixture.
FOLDER_FILES = {
    "extra.xml": "native/crates/core/src/usages/testdata/usages_extra.xml",
    "sub/actions_all.xml": "test/golden_files/profile/actions_all.xml",
    "macro_osc.xml": "native/crates/core/src/health/testdata/macro_osc.xml",
}
# Profile files that can't be read, each with ElementTree's own reason.
DAMAGED = {
    "broken.xml": b"<profile version=",
    "empty.xml": b"",
    "mismatch.xml": b"<profile version='16'><inputs></profile>",
    "accent.xml": "<profile>été</prof>".encode(),
    "bom_junk.xml": b"\xef\xbb\xbf<profile>\n  <a>&bad;</a>\n</profile>",
    "two_roots.xml": b"<profile/><profile/>",
    "too_new.xml": b"<profile version='99'/>",
}
SAVED_LATER = ("later.xml", "test/unit/xml/profile_hierarchy.xml")
SETUP_SOURCE = "test/golden_files/profile/devices_mixed.xml"


def row_json(row: Any) -> dict:
    return {
        "source": row.source,
        "source_name": row.source_name,
        "source_path": row.source_path,
        "device_guid": row.device_guid,
        "device_name": row.device_name,
        "mode": row.mode,
        "input_type": row.input_type,
        "input_id": id_json(row.input_id),
        "input_label": row.input_label,
        "custom_name": row.custom_name,
        "action_tag": row.action_tag,
        "action_name": row.action_name,
        "text": row.text,
        "targets": list(row.targets),
        "target_keys": [target_json(k) for k in row.target_keys],
        "role": row.role,
        "binding_index": row.binding_index,
        "path": list(row.path),
        "kinds": sorted(row.kinds),
        "notes": list(row.notes),
        "inherited_from": row.inherited_from,
        "references": [
            {
                "role": r.role,
                "target": target_json(r.target),
                "text": r.text,
                "not_found": r.not_found,
                "where": list(r.where),
                "why": r.why,
            }
            for r in row.references
        ],
    }


def load(path: pathlib.Path) -> Any:
    profile = gremlin.profile.Profile(bind=False)
    shared_state.current_profile = profile
    profile.from_xml(path)
    return profile


def setup_wires(rel: str, device: str) -> dict:
    """A configuration's wires as a Device Pack holds them: the inputs of one device and
    the profile's actions, as XML text."""
    root = ElementTree.parse(ROOT / rel).getroot()
    actions = [
        ElementTree.tostring(a, encoding="unicode") for a in root.find("library") or []
    ]
    by_mode: dict[str, list[str]] = {}
    for item in root.find("inputs") or []:
        if item.findtext("device-id", "").strip() != device:
            continue
        by_mode.setdefault(item.findtext("mode", ""), []).append(
            ElementTree.tostring(item, encoding="unicode")
        )
    modes = [{"name": m, "inputs": blocks} for m, blocks in by_mode.items()]
    return {"actions": actions, "modes": modes}


SETUPS = [
    # (device guid as the Library stores it, device name, setup name, pack, wires)
    (
        "{11111111-1111-4111-8111-111111111111}",
        "Left Stick",
        "Left Stick - Flying",
        "C:/Library/left.gmap",
        setup_wires(SETUP_SOURCE, "11111111-1111-4111-8111-111111111111"),
    ),
    (
        "",
        "Pedals",
        "",
        "",
        setup_wires(SETUP_SOURCE, "22222222-2222-4222-8222-222222222222"),
    ),
]


def setups_lister() -> Any:
    for guid, name, setup_name, pack, wires in SETUPS:
        uid = search_index._setup_uid(guid, name)
        made = search_index._setup_profile(wires, uid)
        yield from search_index.profile_rows(
            made, "library", str(setup_name or name), pack, device_name=name
        )


def failing_lister() -> Any:
    raise ValueError("the store is gone")


def snapshot(index: Any, folder: pathlib.Path) -> dict:
    status = index.status()
    shown = str(folder)
    escaped = json.dumps(shown)[1:-1]
    return {
        "rows": [
            json.loads(json.dumps(row_json(r)).replace(escaped, "<FOLDER>"))
            for r in index.rows()
        ],
        "state": status["state"],
        "done": status["done"],
        "total": status["total"],
        "unreadable": [
            [p.replace(shown, "<FOLDER>"), why.replace(shown, "<FOLDER>")]
            for p, why in status["unreadable"]
        ],
    }


def index_run() -> dict:
    install(SCENARIOS[INDEX_SCENARIO])
    folder = pathlib.Path(tempfile.mkdtemp(prefix="search-index-gen-")) / "Profiles"
    for name, rel in FOLDER_FILES.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / rel, folder / name)
    for name, data in DAMAGED.items():
        (folder / name).write_bytes(data)
    (folder / "notes.txt").write_text("not a profile", encoding="utf-8")
    opened = load(folder / "extra.xml")
    first = next(
        item
        for items in opened.inputs.values()
        for item in items
        if item.action_sequences
    )
    first.action_name = "My Fire"
    index = search_index.SearchIndex(folder=folder, library=False)
    index.register_source("Configurations", setups_lister)
    index.register_source("Broken", failing_lister)
    index.build(open_profile=opened)
    assert index.wait(60), "build did not end"
    built = snapshot(index, folder)
    shutil.copyfile(ROOT / SAVED_LATER[1], folder / SAVED_LATER[0])
    outside = index.file_saved(folder.parent / "elsewhere.xml")
    thread = index.file_saved(folder / SAVED_LATER[0])
    assert thread is not None
    thread.join(60)
    saved = snapshot(index, folder)
    index.rebuild_open(None)
    closed = snapshot(index, folder)
    return {
        "scenario": INDEX_SCENARIO,
        "files": FOLDER_FILES,
        "saved_later": list(SAVED_LATER),
        "custom_name": "My Fire",
        "setups": [list(s) for s in SETUPS],
        "outside_is_none": outside is None,
        "built": built,
        "saved": saved,
        "closed": closed,
    }


def zip_of(members: list, stored: bool = False) -> bytes:
    out = io.BytesIO()
    method = zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED
    with zipfile.ZipFile(out, "w", method) as zf:
        for name, data in members:
            zf.writestr(name, data)
    return out.getvalue()


def damaged_member(members: list, name: str) -> bytes:
    """A stored zip whose `name` member has one byte changed (its CRC is wrong)."""
    data = bytearray(zip_of(members, stored=True))
    marker = dict(members)[name]
    if isinstance(marker, str):
        marker = marker.encode()
    at = bytes(data).index(marker)
    data[at] ^= 0x01
    return bytes(data)


def bad_deflate(members: list, name: str) -> bytes:
    """A deflated zip whose `name` member's compressed stream is not valid deflate
    (its first byte is 0xFF, block type 3); Python raises zlib.error reading it."""
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
        for member, data in members:
            zf.writestr(member, data)
    data = bytearray(out.getvalue())
    with zipfile.ZipFile(io.BytesIO(bytes(data))) as zf:
        info = zf.getinfo(name)
    at = info.header_offset + 30 + len(info.filename.encode()) + len(info.extra)
    data[at] = 0xFF
    return bytes(data)


def truncated_deflate(name: str, text: str) -> bytes:
    """A zip whose `name` member is deflated but the stream is cut short (the sizes in
    the headers are those of the cut stream): Python reads it to a bad CRC, never
    EOFError (an overstated size is refused as overlapped entries)."""
    import zlib

    comp = zlib.compressobj(wbits=-15)
    stream = comp.compress(text.encode()) + comp.flush()
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as zf:
        zf.writestr(name, stream[: len(stream) // 2])
    data = bytearray(out.getvalue())
    data[8] = 8
    data[data.index(b"PK") + 10] = 8
    return bytes(data)


def pack_cases() -> dict:
    """device_library._read_pack over packs that can't be read (and two that can),
    and over a missing file: the reasons a configuration's rows are left out for."""
    head = json.dumps({"format": "gremlin-device", "version": 1, "device": "Stick"})
    wires = json.dumps({"modes": [{"name": "Default", "inputs": []}], "actions": []})
    good = [("gmap.json", head), ("bindings/wires.json", wires)]
    cases = {
        "not_a_zip": b"hello",
        "empty_zip": zip_of([]),
        "no_gmap": zip_of([("a.txt", "x")]),
        "gmap_not_json": zip_of([("gmap.json", "{")]),
        "gmap_not_utf8": zip_of([("gmap.json", b"\xff{}")]),
        "gmap_bom": zip_of([("gmap.json", b"\xef\xbb\xbf{}")]),
        "gmap_list": zip_of([("gmap.json", "[]")]),
        "module_list": zip_of([("gmap.json", head), ("module.json", "[]")]),
        "module_damaged_kept": zip_of(
            [("gmap.json", json.dumps({"damaged": "x"})), ("module.json", "[]")]
        ),
        "wires_list": zip_of([("gmap.json", head), ("bindings/wires.json", "[]")]),
        "wires_bad_block": zip_of(
            [
                ("gmap.json", head),
                ("bindings/wires.json", json.dumps({"actions": ["<a>"]})),
            ]
        ),
        "outputs_list": zip_of([*good, ("bindings/outputs/vjoy.json", "[1]")]),
        "outputs_not_json": zip_of([*good, ("bindings/outputs/vjoy.JSON", "{")]),
        "crc_unread_member": damaged_member(
            [*good, ("pictures/a.png", b"PNGDATA-123")], "pictures/a.png"
        ),
        "crc_gmap": damaged_member(good, "gmap.json"),
        "deflate_gmap": bad_deflate(
            [("gmap.json", head + " " * 200), good[1]], "gmap.json"
        ),
        "deflate_truncated": truncated_deflate("gmap.json", head + " x" * 1000),
        "deflate_unread_member": bad_deflate(
            [*good, ("notes.txt", "hello hello hello hello hello")], "notes.txt"
        ),
        "no_wires": zip_of([("gmap.json", head)]),
        "good": zip_of(good),
    }
    found = {}
    for name, data in cases.items():
        got = device_library._read_pack(data)
        found[name] = {
            "zip": base64.b64encode(data).decode("ascii"),
            "result": got if isinstance(got, str) else {"wires": got["wires"]},
        }
    gone = pathlib.Path(tempfile.mkdtemp(prefix="search-index-pack-")) / "gone.gmap"
    missing = device_library._read_pack(gone)
    return {
        "cases": found,
        "missing": str(missing).replace(repr(str(gone))[1:-1], "<PATH>"),
    }


def main() -> None:
    runs = []
    for rel, scenarios in PROFILES:
        for scenario in scenarios:
            install(SCENARIOS[scenario])
            try:
                profile = load(ROOT / rel)
            except Exception:  # noqa: BLE001 - skipped as the usages generator does
                break
            rows = search_index.profile_rows(
                profile, "profile", pathlib.Path(rel).stem, rel
            )
            runs.append(
                {
                    "profile": rel,
                    "scenario": scenario,
                    "rows": [row_json(r) for r in rows],
                }
            )
    result = {
        "scenarios": SCENARIOS,
        "key_names": key_names(),
        "runs": runs,
        "setup_uids": [
            [g, n, str(search_index._setup_uid(g, n))]
            for g, n in (
                ("{11111111-1111-4111-8111-111111111111}", "x"),
                ("urn:uuid:11111111-1111-4111-8111-111111111111", "x"),
                ("", "Pedals"),
                ("not a guid", "Rudder Pedals"),
                ("11111111111141118111111111111111", ""),
            )
        ],
        "index": index_run(),
        "packs": pack_cases(),
    }
    (HERE / "expected.json").write_text(
        json.dumps(result, ensure_ascii=False), encoding="utf-8"
    )
    print("done", [(r["profile"], r["scenario"], len(r["rows"])) for r in runs])
    print(
        "index",
        {k: len(result["index"][k]["rows"]) for k in ("built", "saved", "closed")},
        result["index"]["built"]["unreadable"],
    )


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)

sys.stdout.flush()
os._exit(0)
