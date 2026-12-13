"""Computes expected results for the Rust core::device_zip::template tests.

(RUST-GTEMPLATE.)

Run with the Poetry venv Python and a temporary USERPROFILE:
    python test/golden_files/make_gtemplate_expected.py <repo root> <out dir>
Writes `<out>/inputs/<case>` (the .gtemplate / .json files the Rust test imports;
every case runs against the same start: a saved template "Desk" and
modules/old_stick/here.png)
and `<out>/gtemplate.json` = {"cases": {case: {"name": result, "files": {path under
modules/templates: text}}}, "local_path": {text: Python's store._local_path(text)}}.
Pictures are plain ASCII bytes so they can be stored as text.
"""

import io
import json
import os
import pathlib
import shutil
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
INPUTS = OUT / "inputs"
INPUTS.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="gtemplate-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import util  # noqa: E402
from gremlin.modules import device_zip, store  # noqa: E402

modules = tmp / "modules"
util.modules_dir = lambda: modules

DATE = (2026, 1, 2, 3, 4, 5)


def make_zip(members: list[tuple[str, bytes]]) -> bytes:
    blob = io.BytesIO()
    with zipfile.ZipFile(blob, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for name, data in members:
            info = zipfile.ZipInfo(name, DATE)
            info.compress_type = zipfile.ZIP_DEFLATED
            zf.writestr(info, data)
    return blob.getvalue()


def js(doc: object) -> bytes:
    return json.dumps(doc).encode("utf-8")


def tmpl(name: object = "Desk", nodes: object = None, **more: object) -> dict:
    doc: dict = {"kind": "device-map-template"}
    if name is not None:
        doc["name"] = name
    doc["nodes"] = (
        [{"shape": "image", "kind": "image", "src": "pictures/panel.png"}]
        if nodes is None
        else nodes
    )
    doc.update(more)
    return doc


PIC = [("pictures/panel.png", b"panel"), ("pictures/spare.png", b"spare")]

cases: dict[str, bytes] = {
    # --- zip files ---
    "good.gtemplate": make_zip(
        [
            (
                "template.json",
                js(tmpl(extra=[1.5, 1e-7, 10.0, True, None, "caf\u00e9 \u2603"])),
            ),
            *PIC,
            ("pictures/", b""),
            ("pictures/sub/deep.png", b"deep"),
            ("pictures/..", b"dots"),
            ("other.txt", b"other"),
            ("pictures/panel.png", b"panel again"),
        ]
    ),
    "unicode_name.gtemplate": make_zip(
        [("template.json", js(tmpl("Fl\u00fcgel \u2603 Deck"))), *PIC]
    ),
    "padded_name.gtemplate": make_zip(
        [("template.json", js(tmpl("  Padded  "))), *PIC]
    ),
    "number_name.gtemplate": make_zip([("template.json", js(tmpl(7))), *PIC]),
    "list_name.gtemplate": make_zip([("template.json", js(tmpl(["a", 1]))), *PIC]),
    "no_name.gtemplate": make_zip([("template.json", js(tmpl(None))), *PIC]),
    "blank_name.gtemplate": make_zip([("template.json", js(tmpl("   "))), *PIC]),
    "empty_name.gtemplate": make_zip([("template.json", js(tmpl(""))), *PIC]),
    "old_ref_in_zip.gtemplate": make_zip(
        [
            (
                "template.json",
                js(tmpl("Zipped", [{"shape": "image", "src": "old_stick/here.png"}])),
            ),
            ("pictures/here.png", b"in the zip"),
        ]
    ),
    "background.gtemplate": make_zip(
        [
            (
                "template.json",
                js(
                    tmpl(
                        "Backed",
                        [
                            {
                                "shape": "image",
                                "plane": "background",
                                "src": "bg/one.png",
                            },
                            {"shape": "image", "src": "pictures/panel.png"},
                        ],
                        deviceImage="front/dev.png",
                    )
                ),
            ),
            ("pictures/one.png", b"one"),
            ("pictures/dev.png", b"dev"),
            ("pictures/panel.png", b"panel"),
        ]
    ),
    "outside_ref.gtemplate": make_zip(
        [
            (
                "template.json",
                js(tmpl("Outside", [{"shape": "image", "src": "C:\\Pics\\x.png"}])),
            ),
        ]
    ),
    "no_json_member.gtemplate": make_zip(PIC),
    "bad_json.gtemplate": make_zip([("template.json", b"{not json")]),
    "bad_utf8.gtemplate": make_zip(
        [("template.json", b'{"nodes": [1], "name": "\xff"}')]
    ),
    "nodes_empty.gtemplate": make_zip([("template.json", js(tmpl(nodes=[])))]),
    "nodes_text.gtemplate": make_zip([("template.json", js({"nodes": "x"}))]),
    "no_nodes.gtemplate": make_zip([("template.json", js({"name": "x"}))]),
    "list_doc.gtemplate": make_zip([("template.json", js([1, 2]))]),
    "too_big.gtemplate": make_zip(
        [("template.json", js(tmpl())), ("pictures/big.png", bytes(65 * 1024 * 1024))]
    ),
    "empty_zip.gtemplate": make_zip([]),
    # --- plain files ---
    "old_ok.json": js(
        {
            "kind": "device-map-template",
            "name": "Old",
            "nodes": [
                {"shape": "image", "src": "old_stick/here.png"},
                {"shape": "image", "src": "old_stick/gone.png"},
            ],
        }
    ),
    "old_near.json": js(
        tmpl(
            "Near",
            [
                {"shape": "image", "src": "near.png"},
                {"shape": "image", "src": "sub/sub2.png"},
            ],
        )
    ),
    "old_same_file.json": js(
        tmpl(
            "Same",
            [
                {"shape": "image", "src": "old_stick/here.png"},
                {"shape": "image", "src": "old_stick\\here.png"},
            ],
        )
    ),
    "old_noname.json": js(
        tmpl(None, [{"shape": "image", "src": "old_stick/here.png"}])
    ),
    "old_dotted.name.json": js(
        tmpl(None, [{"kind": "image", "src": "pictures/panel.png"}])
    ),
    "old_taken.json": js(
        tmpl("Desk", [{"shape": "image", "src": "old_stick/here.png"}])
    ),
    "no_picture.json": js(tmpl("Bare", [{"shape": "rect"}])),
    "empty_object.json": b"{}",
    "list.json": b"[]",
    "garbage.json": b"not json at all",
    "empty_file.json": b"",
    "bad_utf8.json": b'{"nodes": [1], "name": "\xff"}',
    "nodes_empty.json": js(tmpl(nodes=[])),
    "bom.json": b"\xef\xbb\xbf" + js(tmpl("Bom")),
}
# A picture next to the plain files (the template's own folder, `near`).
(INPUTS / "near.png").write_bytes(b"near")
(INPUTS / "sub").mkdir(exist_ok=True)
(INPUTS / "sub" / "sub2.png").write_bytes(b"subnear")
for name, data in cases.items():
    (INPUTS / name).write_bytes(data)


def fresh() -> None:
    shutil.rmtree(modules, ignore_errors=True)
    (modules / "old_stick").mkdir(parents=True)
    (modules / "old_stick" / "here.png").write_bytes(b"here")
    base = store.template_dir("Desk")
    base.mkdir(parents=True)
    (base / "template.json").write_text(json.dumps(tmpl()), encoding="utf-8")


def snapshot() -> dict[str, str]:
    root = modules / "templates"
    files = {}
    for path in sorted(p for p in root.rglob("*") if p.is_file()):
        files[path.relative_to(root).as_posix()] = path.read_bytes().decode("latin-1")
    return files


expected: dict[str, dict] = {}
for case in [*cases, "missing.json"]:
    fresh()
    result = device_zip.import_gtemplate(INPUTS / case)
    expected[case] = {"name": result, "files": snapshot()}
# One case imported twice: the number goes up.
fresh()
first = device_zip.import_gtemplate(INPUTS / "good.gtemplate")
second = device_zip.import_gtemplate(INPUTS / "good.gtemplate")
expected["twice"] = {"name": f"{first}|{second}", "files": snapshot()}

local = {}
for text in [
    "file:///C:/Users/a%20b/x.png",
    "file:C:/x.png",
    "file:///C|/x.png",
    "file://server/share/x%20y.png",
    "file://localhost/C:/x.png",
    "FILE:///c:/Dir/y.png",
    "file:///",
    "file:",
    "file://",
    "plain\\path.png",
    "  file:///D:/x%C3%A9.png ",
    "file:///C:/a?x#y",
    "file:/x/y",
    "file:///C:/bad%zz",
    "file:///C:/short%2",
    "",
    "   ",
    "relative/pic.png",
]:
    local[text] = str(store._local_path(text))
(OUT / "gtemplate.json").write_text(
    json.dumps({"cases": expected, "local_path": local}, indent=1, ensure_ascii=True)
    + "\n",
    encoding="utf-8",
)
print(f"{len(expected)} cases, {len(local)} paths")
