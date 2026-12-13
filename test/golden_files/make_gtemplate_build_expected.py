"""Computes expected results for the Rust core::device_zip::template build tests.

(RUST-GTEMPLATE-BUILD.)

Run with the Poetry venv Python and a temporary USERPROFILE:
    python test/golden_files/make_gtemplate_build_expected.py <repo root> <out dir>
Writes `<out>/gtemplate_build.json` = {case: {"name": template name, "files":
{path under the template's folder: text}, "result": {"members": [[name, method,
text]], "doc": ...} or {"error": text}}}. Bytes are stored as latin-1 text.
Python stamps each zip member with the current time, so the Rust test compares member
names, order, contents and compression method (not timestamps); the pictures' order
comes from a set in Python, so they are compared as a sorted list after template.json.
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
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="gtemplate-build-gen-"))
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


def img(src: str, **more: object) -> dict:
    return {"shape": "image", "kind": "image", "src": src, **more}


def tmpl(name: object, nodes: list, **more: object) -> dict:
    doc: dict = {"kind": "device-map-template", "name": name, "nodes": nodes}
    doc.update(more)
    return doc


def js(doc: object, **kw: object) -> str:
    return json.dumps(doc, **kw)


PANEL = {"pictures/panel.png": "panel", "pictures/spare.png": "spare"}

# case -> (template name, template.json text or None for no folder, pictures)
cases: dict[str, tuple[str, str | None, dict[str, str]]] = {
    "basic": ("Desk", js(tmpl("Desk", [img("pictures/panel.png")])), PANEL),
    "no_pictures": ("Bare", js(tmpl("Bare", [{"shape": "rect", "x": 1}])), {}),
    "named_but_missing": ("Gone", js(tmpl("Gone", [img("pictures/nope.png")])), {}),
    "two_pictures": (
        "Two",
        js(
            tmpl(
                "Two",
                [img("pictures/b.png"), img("pictures/a.png"), img("pictures/b.png")],
            )
        ),
        {"pictures/a.png": "aaa", "pictures/b.png": "bbb", "pictures/c.png": "ccc"},
    ),
    "old_refs": (
        "Old refs",
        js(
            tmpl(
                "Old refs",
                [
                    img("old_stick/here.png"),
                    img("old_stick\\here.png"),
                    img("qml/maps/other.png"),
                ],
            )
        ),
        {"pictures/here.png": "here", "pictures/other.png": "other"},
    ),
    "outside_refs": (
        "Outside",
        js(
            tmpl(
                "Outside",
                [
                    img("C:\\Pics\\x.png"),
                    img("file:///C:/Pics/y.png"),
                    img("pictures/in.png"),
                ],
            )
        ),
        {"pictures/in.png": "in", "pictures/x.png": "not named"},
    ),
    "background": (
        "Backed",
        js(
            tmpl(
                "Backed",
                [
                    img("bg/one.png", plane="background"),
                    img("pictures/panel.png"),
                ],
                deviceImage="front/dev.png",
            )
        ),
        {
            "pictures/one.png": "one",
            "pictures/dev.png": "dev",
            "pictures/panel.png": "panel",
            "pictures/device-photo.png": "photo",
        },
    ),
    "group": (
        "Grouped",
        js(
            tmpl(
                "Grouped",
                [{"shape": "group", "nodes": [img("pictures/g.png")]}],
            )
        ),
        {"pictures/g.png": "g"},
    ),
    "empty_and_big_picture": (
        "Sizes",
        js(tmpl("Sizes", [img("pictures/e.png"), img("pictures/big.png")])),
        {"pictures/e.png": "", "pictures/big.png": "0123456789" * 5000},
    ),
    "unicode_name": (
        "Fl\u00fcgel \u2603 Deck",
        js(
            tmpl("Fl\u00fcgel \u2603 Deck", [img("pictures/p.png")]), ensure_ascii=False
        ),
        {"pictures/p.png": "p"},
    ),
    "odd_folder_name": (
        'Odd: name?*<>|"',
        js(tmpl('Odd: name?*<>|"', [img("pictures/p.png")])),
        {"pictures/p.png": "p"},
    ),
    "trailing_dots": (
        "Dots...",
        js(tmpl("Dots...", [img("pictures/p.png")])),
        {"pictures/p.png": "p"},
    ),
    "values": (
        "Values",
        js(
            tmpl(
                "Values",
                [img("pictures/p.png", w=1.5, h=1e-7, big=10.0, ok=True, none=None)],
                extra=[1, 2.5, "caf\u00e9 \u2603", {"k": [], "e": {}}],
            )
        ),
        {"pictures/p.png": "p"},
    ),
    "name_not_in_doc": (
        "Other",
        js(tmpl("Different", [img("pictures/p.png")])),
        {"pictures/p.png": "p"},
    ),
    "no_name_in_doc": (
        "NoName",
        js({"kind": "device-map-template", "nodes": [img("pictures/p.png")]}),
        {"pictures/p.png": "p"},
    ),
    "picture_is_a_folder": (
        "Folder pic",
        js(tmpl("Folder pic", [img("pictures/dir.png")])),
        {"pictures/dir.png/inner.txt": "inner"},
    ),
    # --- refusals ---
    "no_template_folder": ("Missing", None, {}),
    "nodes_empty": ("Empty", js(tmpl("Empty", [])), {}),
    "nodes_text": ("Text", js({"nodes": "x"}), {}),
    "no_nodes": ("NoNodes", js({"name": "x"}), {}),
    "list_doc": ("List", "[1, 2]", {}),
    "bad_json": ("Bad", "{not json", {}),
    "empty_file": ("Blank", "", {}),
    "bom_file": (
        "Bom",
        "\ufeff" + js(tmpl("Bom", [img("pictures/p.png")])),
        {"pictures/p.png": "p"},
    ),
}

# Raw bytes for the cases that are not UTF-8 text.
raw: dict[str, bytes] = {"bad_utf8": b'{"nodes": [1], "name": "\xff"}'}


def fresh() -> None:
    shutil.rmtree(modules, ignore_errors=True)
    modules.mkdir(parents=True)


def snapshot(base: pathlib.Path) -> dict[str, str]:
    files = {}
    if base.is_dir():
        for path in sorted(p for p in base.rglob("*") if p.is_file()):
            files[path.relative_to(base).as_posix()] = path.read_bytes().decode(
                "latin-1"
            )
    return files


def lay(name: str, text: bytes | None, pictures: dict[str, str]) -> None:
    base = store.template_dir(name)
    if text is not None:
        base.mkdir(parents=True)
        (base / "template.json").write_bytes(text)
    for rel, data in pictures.items():
        target = base / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data.encode("latin-1"))


def result(name: str) -> dict:
    try:
        data = device_zip.build_gtemplate(name)
    except OSError as exc:
        return {"error": str(exc).replace(str(store.template_dir(name)), "<dir>")}
    zf = zipfile.ZipFile(io.BytesIO(data))
    members = [
        [i.filename, i.compress_type, zf.read(i).decode("latin-1")]
        for i in zf.infolist()
    ]
    return {"members": members}


expected: dict[str, dict] = {}
all_cases = {
    k: (n, None if t is None else t.encode("utf-8"), p)
    for k, (n, t, p) in cases.items()
}
for key, data in raw.items():
    all_cases[key] = ("Raw", data, {})
for key, (name, text, pictures) in all_cases.items():
    fresh()
    lay(name, text, pictures)
    expected[key] = {
        "name": name,
        "files": snapshot(store.template_dir(name)),
        "result": result(name),
    }

(OUT / "gtemplate_build.json").write_text(
    json.dumps(expected, indent=1, ensure_ascii=True) + "\n", encoding="utf-8"
)
print(f"{len(expected)} cases")
