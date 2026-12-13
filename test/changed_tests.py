# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Which tests touch the files changed since the last commit
(run_tests.py --changed).

A quick check while working; the full run before a commit stays. A test is
chosen when it:

- is itself a changed test file;
- imports a changed module, or imports a module that imports it (two
  steps: further out nearly every test would be chosen; the full run
  catches the rest). conftest.py imports nearly
  everything, so the search does not go through them;
- names a changed QML or JavaScript file ("X.qml", or uses it as "X {"),
  or a QML file that uses one (VkbRigEditor uses rig_menu.js, the Button
  Map window uses VkbRigEditor). A bare word is not enough: Button and
  Switch are plain words too. Tests that start the whole program count as
  naming Main.qml;
- runs a helper script (device_mapping_editor_window_smoke.py) chosen the same way,
  or one that imports a chosen helper (device_mapping_editor_fixes_smoke.py imports
  rig_editor_harness.py);
- names another changed file (the installer script) by its file name.

A changed conftest.py runs its whole folder.
"""

from __future__ import annotations

import pathlib
import re
import subprocess

_ROOT = pathlib.Path(__file__).parents[1]
# Where the Python lives: the frozen copy of the removed Python program
# (reference/python/, import names without that prefix) and the tests.
_FROZEN = "reference/python/"
_CODE = [_FROZEN + n for n in ("gremlin", "action_plugins", "vjoy", "vigem", "dill")]
_CODE.append("test")
_QML = ["qml", "theme"]
_TESTS = [
    "test/unit", "test/behaviour", "test/parity_ui", "test/qml",
]
# The Qt Quick Test runner of the stand-alone QML piece tests (test/qml): any QML
# or theme file, the tests themselves and the C++ they build in re-run it.
_QML_PIECES = "test/qml/test_qml_pieces.py"
_QML_PIECES_FILES = (
    "native/crates/ui/src/leave_text.cpp",
    "native/crates/ui/include/gremlin_ui_leave_text.h",
)
# Imported by nearly everything: not searched through.
_HUBS = {"test.unit.conftest", "test.conftest"}
# Steps from a changed module to the tests that use it.
_DEPTH = 2
_IMPORT = re.compile(
    r"(?:^|[\s;'\"(])(?:from\s+([\w.]+)\s+import\s+([\w\s,()*]+)|import\s+([\w.]+))"
)
_SPLIT = re.compile(r"[\s,()]+")
_WHOLE_APP = re.compile(r"JoystickGremlinApp\(|qml/Main\.qml|\"Main\.qml\"")


def rust_crate_of(rel: str) -> str | None:
    """The cargo package a changed file under native/ belongs to (from the
    nearest Cargo.toml below native/), "" for a workspace-wide file
    (native/Cargo.toml, Cargo.lock, toolchain and tool configs), None for a
    file that cargo tests don't depend on."""
    if not rel.startswith("native/"):
        return None
    path = _ROOT / rel
    if path.suffix == ".rs" or path.name == "Cargo.toml" or path.name == "build.rs":
        for folder in [path.parent, *path.parents]:
            if folder == _ROOT / "native":
                break
            manifest = folder / "Cargo.toml"
            if manifest.is_file():
                m = re.search(r'^name\s*=\s*"([^"]+)"', manifest.read_text(
                    encoding="utf-8", errors="replace"), re.M)
                if m:
                    return m.group(1)
        return ""
    if path.name in ("Cargo.lock", "rust-toolchain.toml", "clippy.toml"):
        return ""
    return None


def changed_files() -> list[str]:
    """Files changed since the last commit, untracked ones included."""
    def git(*args: str) -> list[str]:
        out = subprocess.run(
            ["git", *args], cwd=_ROOT, capture_output=True, text=True, check=False
        ).stdout
        return [line.strip() for line in out.splitlines() if line.strip()]

    files = git("diff", "--name-only", "HEAD") + git(
        "ls-files", "--others", "--exclude-standard"
    )
    return sorted({f.replace("\\", "/") for f in files})


def _module_of(rel: str) -> str:
    return rel.removeprefix(_FROZEN)[:-3].replace("/", ".").removesuffix(".__init__")


def _read(rel: str) -> str:
    return (_ROOT / rel).read_text(encoding="utf-8", errors="replace")


def _python_files() -> dict[str, str]:
    """Module name: path, for the program's and the tests' Python."""
    found: dict[str, str] = {}
    for folder in _CODE:
        for path in (_ROOT / folder).rglob("*.py"):
            rel = path.relative_to(_ROOT).as_posix()
            if "/.venv/" not in rel and "__pycache__" not in rel:
                found[_module_of(rel)] = rel
    return found


_SHORT: dict[int, dict[str, str]] = {}


def _short_names(modules: dict[str, str]) -> dict[str, str]:
    """Test scripts by their own name (test.unit.x as x)."""
    if id(modules) not in _SHORT:
        _SHORT[id(modules)] = {
            m.split(".")[-1]: m for m in modules if m.startswith("test.")
        }
    return _SHORT[id(modules)]


def _imports(text: str, modules: dict[str, str]) -> set[str]:
    """The known modules a file imports (also inside code strings that a
    test runs in another process)."""
    out: set[str] = set()
    for m in _IMPORT.finditer(text):
        base, names, plain = m.group(1), m.group(2), m.group(3)
        if plain:
            parts = plain.split(".")
            for i in range(len(parts), 0, -1):
                name = ".".join(parts[:i])
                if name in modules:
                    out.add(name)
                    break
            else:
                # A test script beside another (import rig_editor_harness).
                if plain in _short_names(modules):
                    out.add(_short_names(modules)[plain])
            continue
        # from gremlin import util: gremlin.util, not the whole package.
        subs = [f"{base}.{n}" for n in _SPLIT.split(names or "")
                if n and f"{base}.{n}" in modules]
        out.update(subs)
        if base in modules and not subs:
            out.add(base)
    return out


def _word(name: str) -> re.Pattern[str]:
    return re.compile(rf"\b{re.escape(name)}\b")


def _names_qml(name: str) -> re.Pattern[str]:
    """Naming a QML or JS file: X.qml / X.js, or X { (used as a type)."""
    return re.compile(rf"\b{re.escape(name)}(?:\.qml|\.js|\s*\{{)")


def choose(changed: list[str]) -> tuple[list[str], list[str]]:
    """(targets for run_tests, reasons to show)."""
    modules = _python_files()
    texts = {rel: _read(rel) for rel in modules.values()}
    tests = sorted(
        p.relative_to(_ROOT).as_posix()
        for folder in _TESTS for p in (_ROOT / folder).rglob("test_*.py")
    )
    test_texts = {t: texts.get(t) or _read(t) for t in tests}
    helpers = {m: r for m, r in modules.items()
               if r.startswith("test/") and not r.split("/")[-1].startswith("test_")
               and not r.endswith("conftest.py")}
    importers: dict[str, set[str]] = {}
    for module, rel in modules.items():
        for used in _imports(texts[rel], modules):
            importers.setdefault(used, set()).add(module)
    qml_files = {
        p.stem: p.relative_to(_ROOT).as_posix()
        for folder in _QML for p in (_ROOT / folder).rglob("*")
        if p.suffix in (".qml", ".js")
    }
    qml_texts = {stem: _read(rel) for stem, rel in qml_files.items()}

    targets: set[str] = set()
    reasons: list[str] = []
    chosen_helpers: dict[str, str] = {}  # helper module: why

    def pick(test: str, why: str) -> None:
        if test not in targets:
            targets.add(test)
            reasons.append(f"{test}  ({why})")

    for rel in changed:
        name = rel.split("/")[-1]
        crate = rust_crate_of(rel)
        if rel.startswith(("qml/", "theme/", "test/qml/")) or rel in _QML_PIECES_FILES:
            pick(_QML_PIECES, f"{rel} changed")
        if crate is not None:
            # A Rust change: run_tests.py runs cargo test for that crate
            # ("native:<package>"), or the whole workspace ("native").
            pick(f"native:{crate}" if crate else "native", f"{rel} changed")
        elif rel in tests:
            pick(rel, "changed")
        elif name == "conftest.py":
            folder = rel.rsplit("/", 1)[0]
            for t in tests:
                if t.startswith(folder + "/"):
                    pick(t, f"{rel} changed")
        elif rel.endswith(".py") and _module_of(rel) in modules:
            start = _module_of(rel)
            seen, front = {start}, {start}
            for _ in range(_DEPTH):
                nxt: set[str] = set()
                for cur in front:
                    for user in importers.get(cur, ()):
                        if user not in seen:
                            seen.add(user)
                            if user not in _HUBS:
                                nxt.add(user)
                front = nxt
            for module in seen:
                if modules[module] in tests:
                    pick(modules[module], f"imports {start}")
                elif module in helpers:
                    chosen_helpers.setdefault(module, f"uses {start}")
        elif name.rsplit(".", 1)[0] in qml_files:
            stem = name.rsplit(".", 1)[0]
            seen, todo = {stem}, [stem]
            while todo:
                word = _word(todo.pop())
                for other, text in qml_texts.items():
                    if other not in seen and word.search(text):
                        seen.add(other)
                        todo.append(other)
            words = [_names_qml(q) for q in seen]
            for t, text in test_texts.items():
                for qml, word in zip(seen, words, strict=True):
                    if word.search(text) or (qml == "Main" and _WHOLE_APP.search(text)):
                        via = "" if qml == stem else f", which uses {name}"
                        pick(t, f"uses {qml}{via}")
                        break
            for helper, path in helpers.items():
                if any(word.search(texts[path]) for word in words):
                    chosen_helpers.setdefault(helper, f"uses {name}")
        else:
            # Anything else a test names by file name (the installer script).
            for t, text in test_texts.items():
                if name in text:
                    pick(t, f"names {name}")

    # Helpers that import a chosen helper, then the tests that run them.
    todo = list(chosen_helpers)
    while todo:
        cur = todo.pop()
        for user in importers.get(cur, ()):
            if user in helpers and user not in chosen_helpers:
                chosen_helpers[user] = chosen_helpers[cur]
                todo.append(user)
    for helper, why in chosen_helpers.items():
        script = modules[helper].split("/")[-1]
        word = _word(helper.split(".")[-1])
        for t, text in test_texts.items():
            if script in text or word.search(text):
                pick(t, f"runs {script}, which {why}")
    return sorted(targets), reasons
