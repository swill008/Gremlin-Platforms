# SPDX-License-Identifier: GPL-3.0-only
"""Expected History entries for the Rust history_modules tests (RUST-H5-STORE).

Run with Poetry's Python from the repository root:

    poetry run python \
        native/crates/core/src/history_modules/testdata/make_history_modules.py \
        <repo root> native/crates/core/src/history_modules/testdata

Replays a list of module file edits through `gremlin/history_modules.py` and writes
expected.json: each action and the History entries Python made for it (what it passed to
`history.write_now`), plus the answers of `store.named_refs` for the documents it
saw. Paths
under the modules folder are written as `<MODULES>`. Runs under a temporary
USERPROFILE: the
real Gremlin Platforms folder is never touched.
"""

import copy
import json
import os
import pathlib
import shutil
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
TMP = pathlib.Path(tempfile.mkdtemp(prefix="histmod-gen-")).resolve()
os.environ["USERPROFILE"] = str(TMP / "home")
os.environ["HOME"] = str(TMP / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import history, history_modules  # noqa: E402
from gremlin.modules import store  # noqa: E402

MOD = TMP / "modules"
MOD.mkdir()
store.folder = lambda: MOD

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

refs_seen = []
real_named_refs = store.named_refs


def named_refs(doc: object) -> object:
    result = real_named_refs(doc)
    refs_seen.append({"doc": copy.deepcopy(doc), "refs": sorted(result)})
    return result


store.named_refs = named_refs


def masked(value: object) -> object:
    """The same value with the modules folder as <MODULES> in every string."""
    if isinstance(value, str):
        return value.replace(str(MOD), "<MODULES>")
    if isinstance(value, list):
        return [masked(v) for v in value]
    if isinstance(value, dict):
        return {k: masked(v) for k, v in value.items()}
    return value


def dumps(doc: object) -> object:
    return json.dumps(doc, indent=2) + "\n"


PNG_A = b"\x89PNG-photo-A"
PNG_A2 = b"\x89PNG-photo-A-replaced"
PNG_B = b"\x89PNG-b"
JPG = b"\xff\xd8jpg"

BASE = {
    "device": "Stick A",
    "kind": "hardware",
    "nodes": [{"shape": "rect", "x": 1}],
    "claim": {"axes": [1, 2]},
    "layout": {"rows": 2},
    "calibration": {"axes": {}},
    "ui": {"zoom": 1.0},
}


def doc(**changes: object) -> object:
    out = copy.deepcopy(BASE)
    out.update(changes)
    return out


def image_nodes(*srcs: object) -> object:
    return [{"shape": "image", "src": s} for s in srcs]


actions = []


def put(path: object, data: object) -> object:
    actions.append({"do": "put", "path": path, "hex": data.hex()})


def write(path: object, text: object, before_change: object = True) -> object:
    actions.append(
        {"do": "write", "path": path, "text": text, "before_change": before_change}
    )


def act(do: object, path: object, **kw: object) -> object:
    actions.append({"do": do, "path": path, **kw})


A = "Stick A/module.json"
B = "Stick B/module.json"
C = "Stick C/module.json"
D = "Stick D/module.json"

# Which files are module files.
for path, _ in [
    (A, True),
    ("library/module.json", False),
    ("LIBRARY/module.json", False),
    ("Stick A/other.json", False),
    ("Stick A/sub/module.json", False),
    ("module.json", False),
]:
    act("is_module_file", path)
act("is_module_file_outside", "..\\elsewhere\\Stick A\\module.json")
act("is_module_file_cased", "Stick A/module.json")

# A new device: its id file, then the first save creates the file.
put(
    "Stick A/device.json",
    dumps({"format": 1, "id": "AAAA1111", "name": "Stick A"}).encode(),
)
write(A, dumps(doc(ui=None, nodes=[{"shape": "rect"}])))
# Claim and layout change.
write(A, dumps(doc(claim={"axes": [1, 2, 3]}, layout={"rows": 3})))
# Pictures: one that exists, one that doesn't, a file: URL and an absolute path.
put("Stick A/pictures/a.png", PNG_A)
absolute_picture = "C:" + chr(92) + "no" + chr(92) + "such" + chr(92) + "outside.png"
write(
    A,
    dumps(
        doc(
            nodes=image_nodes(
                "pictures/a.png",
                "pictures/missing.png",
                "file:///C:/x.png",
                "old/dir/a.png",
                absolute_picture,
            ),
        )
    ),
)
# A picture replaced under the same name, then a calibration change.
put("Stick A/pictures/a.png", PNG_A2)
write(
    A, dumps(doc(nodes=image_nodes("pictures/a.png"), calibration={"axes": {"1": 2}}))
)
# The Device Mapping Editor's view only: no entry. Same text: no entry.
write(
    A,
    dumps(
        doc(
            nodes=image_nodes("pictures/a.png"),
            calibration={"axes": {"1": 2}},
            ui={"zoom": 2.5},
        )
    ),
)
write(
    A,
    dumps(
        doc(
            nodes=image_nodes("pictures/a.png"),
            calibration={"axes": {"1": 2}},
            ui={"zoom": 2.5},
        )
    ),
)
# Words in order, and a name with extra spaces.
write(
    A,
    dumps(
        doc(
            device="  EVO   OT\tL  ",
            nodes=image_nodes("pictures/a.png"),
            view={"scale": 2},
            calibration={"axes": {}},
            claim={"axes": []},
            layout={"rows": 9},
            ui={"zoom": 9},
        )
    ),
)
# Python equality: 1 == 1.0 == True, key order ignored.
text_ints = '{\n "device": "Stick A", "pageW": 1, "pageH": 2, "kind": "hardware", "flag": 1\n}\n'  # noqa: E501
text_floats = '{\n "flag": true, "kind": "hardware", "pageH": 2.0, "pageW": 1.0, "device": "Stick A"\n}\n'  # noqa: E501
write(A, text_ints)
write(A, text_floats)
write(A, '{"device": "Stick A", "pageW": 5}\n')
# Only map keys: the Device Mapping Editor's area; another key: Module files.
write(
    A,
    '{"device": "Stick A", "pageW": 5, "photoWell": {"x": 1}, "space": "s", "page": 1, "pageH": 3}\n',  # noqa: E501
)
write(A, '{"device": "Stick A", "pageW": 5, "photoWell": {"x": 1}, "other": 1}\n')
# New text that is not JSON, then JSON again.
write(A, "{this is not json")
write(A, dumps(doc()))
# Not an object.
write(A, "[1, 2]\n")
write(A, dumps(doc(device=None)))
# A device name that is not text, empty, or missing.
write(A, dumps(doc(device=5)))
write(A, dumps(doc(device=2.5, claim={})))
write(A, dumps(doc(device="", claim={"a": 1})))
write(A, dumps(doc(device=True, claim={"a": 2})))
write(A, json.dumps({"claim": {"a": 3}}) + "\n")
# A reserved folder and a file outside the modules: no entry.
put("library/module.json", b"{}")
write("library/module.json", dumps(doc()))
# First save of a session, picture replaced after before_change.
put(
    "Stick C/device.json",
    dumps({"format": 1, "id": " cc22 ", "name": "Stick C"}).encode(),
)
put("Stick C/pictures/p.jpg", JPG)
put(C, dumps(doc(device="Stick C", nodes=image_nodes("pictures/p.jpg"))).encode())
act("before_change", C)
put("Stick C/pictures/p.jpg", JPG + b"-new")
write(
    C,
    dumps(doc(device="Stick C", nodes=image_nodes("pictures/p.jpg"), claim={"x": 1})),
    before_change=False,
)
act("before_change", C)  # once per file: no change
# A device with no id file, and one whose id file is not JSON.
write(B, dumps(doc(device="Stick B")))
put("Stick D/device.json", b"not json")
write(D, dumps(doc(device="Stick D")))
# Deletes: a delete that fails (the file stays), a delete, a move aside, a missing file.
act("delete", C, how="keep")
act("delete", C, how="unlink")
act("delete", C, how="unlink")
put(C, dumps(doc(device="Stick C", nodes=image_nodes("pictures/p.jpg"))).encode())
write(
    C, dumps(doc(device="Stick C", nodes=image_nodes("pictures/p.jpg"), view={"v": 1}))
)
act("delete", C, how="move", moved_to="Stick C/module.json.bad-2026-12-11")
act("delete", "library/module.json", how="unlink")
# A new save after a delete starts from nothing again.
write(C, dumps(doc(device="Stick C")))
# note_delete without delete_before (the old way) and an unreadable file.
act("note_delete_old_way", C)
put(A, b"\xff\xfe not utf-8")
act("delete", A, how="unlink")

# ---- run ----------------------------------------------------------------------------
hm = history_modules
results = []
for a in actions:
    captured.clear()
    do = a["do"]
    if True:
        p = (
            MOD / a["path"].replace("\\", "/")
            if do != "is_module_file_cased"
            else MOD / a["path"]
        )
        out = {}
        if do == "put":
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(bytes.fromhex(a["hex"]))
        elif do == "is_module_file":
            out["value"] = hm.is_module_file(p)
        elif do == "is_module_file_outside":
            out["value"] = hm.is_module_file(
                TMP / "elsewhere" / "Stick A" / "module.json"
            )
        elif do == "is_module_file_cased":
            out["value"] = hm.is_module_file(pathlib.Path(str(MOD).upper()) / a["path"])
        elif do == "before_change":
            hm.before_change(p)
        elif do == "write":
            old = hm.text_before(p)
            out["old"] = old
            if a["before_change"]:
                hm.before_change(p)
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(a["text"].encode("utf-8"))
            hm.note_write(p, a["text"], old)
        elif do == "delete":
            how = a["how"]
            moved_to = MOD / a["moved_to"] if a.get("moved_to") else None
            with hm.deleting(p, moved_to):
                if how == "unlink" and p.exists():
                    p.unlink()
                elif how == "move":
                    p.rename(moved_to)
        elif do == "note_delete_old_way":
            hm.note_delete(p)
    results.append({"action": a, "out": out, "entries": masked(list(captured))})

text = json.dumps({"linesep": os.linesep, "actions": results, "refs": refs_seen})
text = text.replace(json.dumps(str(MOD))[1:-1], "<MODULES>")
(OUT / "expected.json").write_text(
    json.dumps(json.loads(text), indent=1, ensure_ascii=True) + "\n",
    encoding="utf-8",
    newline="\n",
)
shutil.rmtree(TMP, ignore_errors=True)
entries = sum(len(r["entries"]) for r in results)
print(
    "history_modules expected.json written:",
    len(results),
    "actions,",
    entries,
    "entries",
)
