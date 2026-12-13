# SPDX-License-Identifier: GPL-3.0-only
"""Expected results for the Rust module_store tests (RUST-H5-STORE).

Run with Poetry's Python from the repository root:

    poetry run python \
        native/crates/core/src/module_store/testdata/make_module_store.py \
        <repo root> native/crates/core/src/module_store/testdata

Replays `store.update_path` and `store.write_file` steps and writes expected.json:
for each
step what it returned or raised, the hooks it reached the app through (in order), the
History entries it made and every file in the modules folder afterwards. Paths under the
modules folder are written as `<MODULES>`. Runs under a temporary USERPROFILE: the real
Gremlin Platforms folder is never touched.
"""

import copy
import json
import os
import pathlib
import re
import shutil
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
TMP = pathlib.Path(tempfile.mkdtemp(prefix="modstore-gen-")).resolve()
os.environ["USERPROFILE"] = str(TMP / "home")
os.environ["HOME"] = str(TMP / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock, history  # noqa: E402
from gremlin.modules import module_file, registry, store  # noqa: E402

MOD = TMP / "modules"
MOD.mkdir()
store.folder = lambda: MOD

events = []
captured = []
history.write_now = lambda area, title, subject, before, after, kind="save": (
    captured.append(
        {
            "area": area,
            "title": title,
            "subject": copy.deepcopy(subject),
            "before": copy.deepcopy(before),
            "after": copy.deepcopy(after),
            "kind": kind,
        }
    )
)
history.later = lambda work: work()
clock.sleep = lambda seconds: None
refs_seen = []
real_named_refs = store.named_refs


def named_refs(doc: object) -> object:
    result = real_named_refs(doc)
    refs_seen.append({"doc": copy.deepcopy(doc), "refs": sorted(result)})
    return result


store.named_refs = named_refs
store._saved = lambda: events.append("saved")
store._dirs_changed = lambda: events.append("dirs_changed")
store._parts_of_text = lambda text: text
store._held_parts_of = lambda path: (
    {"layout-1": ("l", "c"), "layout-2": ("l", "c")} if HELD[0] else {}
)
store._drop_replaced = lambda held, after: events.append(
    ["drop_replaced", sorted(held), after]
)
registry.trace = lambda action, window, function, path, result: events.append(
    ["trace", action, window, function, str(path), result]
)
module_file.report_refused = lambda error: events.append(
    [
        "report_refused",
        str(error.path),
        error.reason,
        module_file.refused_message(error),
    ]
)
HELD = [False]


def listing() -> object:
    found = []
    for item in sorted(MOD.rglob("*")):
        rel = item.relative_to(MOD).as_posix()
        found.append(
            [
                rel + ("/" if item.is_dir() else ""),
                item.read_bytes().hex() if item.is_file() else "",
            ]
        )
    return found


def masked(value: object) -> object:
    if isinstance(value, str):
        doubled = str(MOD).replace(chr(92), chr(92) * 2)
        return value.replace(doubled, "<MODULES>").replace(str(MOD), "<MODULES>")
    if isinstance(value, list):
        return [masked(v) for v in value]
    if isinstance(value, dict):
        return {k: masked(v) for k, v in value.items()}
    return value


GUID = "{12345678-AAAA-BBBB-CCCC-1234567890AB}"
A = "Stick A/module.json"
steps = []


def step(**kw: object) -> object:
    steps.append(kw)


def doc_a(**changes: object) -> object:
    out = {"device": "Stick A", "boundGuidLocal": GUID, "claim": {"axes": [1]}}
    out.update(changes)
    return out


# update_path: (path, set, remove, return_false, who, report, held)
step(do="update", path=A, set=doc_a(), who="t1")
step(do="update", path=A, set={"claim": {"axes": [1, 2]}}, who="t2")
step(
    do="update",
    path=A,
    set={"boundGuidLocal": "{99999999-1111-2222-3333-ABCDEFABCDEF}"},
    who="t3",
)
step(do="update", path=A, set={"claim": {"axes": [9]}}, return_false=True, who="t4")
step(do="update", path=A, remove=["boundGuidLocal"], who="t5")
step(
    do="update",
    path=A,
    set={
        "calibration": {
            "x": 0.1,
            "y": 1e-7,
            "z": 1e22,
            "w": -0.0,
            "big": 12345678901234567890,
        }
    },
    who="t6",
)
step(do="remove_file", path="Stick A/device.json")
step(do="update", path=A, set={"view": {"a": 1}}, who="t7")
step(
    do="put",
    path="Stick A/device.json",
    text=json.dumps({"format": 1, "id": "name:stick_a", "name": "Stick A"}),
)
step(do="update", path=A, set={"boundGuidLocal": GUID.lower()}, who="t8")
step(do="update", path=A, set={"boundGuidLocal": GUID}, who="t9")
step(
    do="put",
    path="Stick A/device.json",
    text=json.dumps({"format": 1, "id": "name:Stick A", "name": "Named"}),
)
step(do="update", path=A, set={"claim": {"axes": [3]}, "boundGuidLocal": ""}, who="t10")
step(
    do="update",
    path=A,
    set={"device": "café ☃ \U0001f600", "claim": {"axes": [4]}},
    who="t11",
)
step(do="put", path="Stick E/device.json", text="{}")
step(
    do="update",
    path="Stick E/module.json",
    set={"device": "Stick E", "boundGuidLocal": 12345},
    who="t12",
)
step(
    do="update",
    path="Stick F/module.json",
    set={"device": ["a", "b"], "boundGuidLocal": GUID},
    who="t13",
)
# Held layout changes are dropped after the write.
step(do="held", value=True)
step(do="update", path=A, set={"claim": {"axes": [5]}}, who="t14")
step(do="held", value=False)
# A damaged file is refused: the change never runs; with report off nothing is said.
step(do="put", path="Stick B/module.json", text="{bad json")
step(do="update", path="Stick B/module.json", set={"device": "Stick B"}, who="t15")
step(
    do="update",
    path="Stick B/module.json",
    set={"device": "Stick B"},
    who="t16",
    report=False,
)
step(do="put", path="Stick B/module.json", text="[1]")
step(do="update", path="Stick B/module.json", set={"device": "Stick B"}, who="t17")
# A write that fails: the file is a folder, so the swap is refused.
step(do="mkdir", path="Stick G/module.json")
step(do="update", path="Stick G/module.json", set={"device": "Stick G"}, who="t18")
# write_file: a module file, with a byte-order mark and CRLF; not text; and other files.
step(
    do="write_file",
    path="Stick H/module.json",
    hex=(
        b"\xef\xbb\xbf"
        + json.dumps({"device": "Stick H", "claim": {}}, indent=2)
        .replace("\n", "\r\n")
        .encode()
    ).hex(),
)
step(do="write_file", path="Stick H/module.json", hex=b"\xff\xfe\x00 not utf-8".hex())
step(do="write_file", path="library/other.json", hex=b"{}".hex())
step(do="write_file", path="Stick H/pictures/p.png", hex=b"png".hex())
step(
    do="write_file",
    path="Stick I/module.json",
    hex=json.dumps({"device": "Stick I", "boundGuidLocal": "name:x"}).encode().hex(),
)

results = []
for s in steps:
    do = s["do"]
    events.clear()
    captured.clear()
    out = {}
    if do == "held":
        HELD[0] = s["value"]
    elif do == "put":
        p = MOD / s["path"]
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(s["text"], encoding="utf-8")
    elif do == "remove_file":
        (MOD / s["path"]).unlink()
    elif do == "mkdir":
        (MOD / s["path"]).mkdir(parents=True)
    elif do == "update":
        ran = []

        def change(doc: object, s: object = s, ran: object = ran) -> object:
            ran.append(True)
            doc.update(copy.deepcopy(s.get("set", {})))
            for key in s.get("remove", []):
                doc.pop(key, None)
            return False if s.get("return_false") else None

        try:
            out["result"] = store.update_path(
                MOD / s["path"], change, s["who"], report=s.get("report", True)
            )
        except OSError as e:
            out["error"] = re.sub(r"\.[0-9a-f]{8}\.tmp", ".deadbeef.tmp", str(e))
        out["ran"] = bool(ran)
    elif do == "write_file":
        store.write_file(MOD / s["path"], bytes.fromhex(s["hex"]))
    results.append(
        {
            "step": s,
            "out": masked(out),
            "events": masked(list(events)),
            "entries": masked(list(captured)),
            "files": masked(listing()),
        }
    )

text = json.dumps({"linesep": os.linesep, "steps": results, "refs": refs_seen})
text = text.replace(json.dumps(str(MOD))[1:-1], "<MODULES>")
(OUT / "expected.json").write_text(
    json.dumps(json.loads(text), indent=1, ensure_ascii=True) + "\n",
    encoding="utf-8",
    newline="\n",
)
shutil.rmtree(TMP, ignore_errors=True)
print("module_store expected.json written:", len(results), "steps")
