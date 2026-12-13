# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""One source for each version the packaging depends on (packaging check items 11, 22,
34): the Python patch (package_native.PYTHON) that the workflows install, and the Qt
version (package_native.QT_VERSION) that the Qt fetch calls, both workflows, the Qt
cache key and the installer's quit-request window class name follow. pyproject.toml's
PySide6 pin is left out on purpose: it goes with the hybrid delete."""

from __future__ import annotations

import pathlib
import re
import sys

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "tools"))
try:
    import package_native as pn  # type: ignore[import-not-found]
finally:
    sys.path.remove(str(_ROOT / "tools"))

_WORKFLOWS = ("ci.yml", "release-exe.yml")


def _read(*parts: str) -> str:
    return _ROOT.joinpath(*parts).read_text(encoding="utf-8")


def _workflow(name: str) -> str:
    return _read(".github", "workflows", name)


def test_workflows_install_the_pinned_python_patch() -> None:
    for name in _WORKFLOWS:
        versions = re.findall(r'python-version:\s*"([^"]+)"', _workflow(name))
        assert versions, name
        assert set(versions) == {pn.PYTHON.version}, (name, versions)


def test_python_pin_is_one_consistent_release() -> None:
    version = pn.PYTHON.version
    assert re.fullmatch(r"\d+\.\d+\.\d+", version)
    assert version in pn.PYTHON.url
    major, minor, _ = version.split(".")
    assert pn.PY_TAG == f"python{major}{minor}"


def test_every_qt_version_pin_agrees() -> None:
    want = pn.QT_VERSION
    assert re.fullmatch(r"\d+\.\d+\.\d+", want)
    found: dict[str, list[str]] = {}
    for name in _WORKFLOWS:
        text = _workflow(name)
        found[name] = (
            re.findall(r"qt_fetch\.py --version (\S+)", text)
            + re.findall(r"C:/Qt/(\d+\.\d+\.\d+)", text)
            + re.findall(r"/c/Qt/(\d+\.\d+\.\d+)", text)
            + re.findall(r"key: qt-(\d+\.\d+\.\d+)-", text)
        )
        assert found[name], name  # the patterns still match something
        assert set(found[name]) == {want}, (name, found[name])
    fetch = _read("tools", "qt_fetch.py")
    assert re.findall(r'"--version", default="([^"]+)"', fetch) == [want]
    assert set(re.findall(r"qt_fetch\.py\s+--version (\S+)", fetch)) <= {want}
    assert str(pn.DEFAULT_QT_DIR) == rf"C:\Qt\{want}\msvc2022_64"


def test_cache_key_names_the_qt_version_and_the_compiler_folder() -> None:
    for name in _WORKFLOWS:
        keys = re.findall(r"key: (qt-\S+)", _workflow(name))
        for key in keys:
            assert key.startswith(f"qt-{pn.QT_VERSION}-msvc2022_64"), key
        assert pn.DEFAULT_QT_DIR.name == "msvc2022_64"


def test_quit_request_window_class_follows_the_qt_version() -> None:
    major, minor, patch = pn.QT_VERSION.split(".")
    prefix = f"Qt{major}{minor}{patch}"  # Qt 6.11.2 -> Qt6112
    iss = _read("installer", "gremlin_platforms.iss")
    # The comment names the real class of the pinned Qt; the code matches only the
    # version-free "Qt..." start and the QWindowIcon end, so a Qt bump needs no code
    # edit.
    assert f"{prefix}QWindowIcon" in iss
    assert not re.findall(
        r"Qt\d{4}QWindowIcon", iss.replace(f"{prefix}QWindowIcon", "")
    )
    start = iss.index("function IsQtMainClass(")
    body = iss[start : iss.index("\nend;", start)]
    assert "Copy(Name, 1, 2) = 'Qt'" in body
    assert "'QWindowIcon'" in body
    assert prefix not in body


def test_qt_fetch_gets_the_image_format_plugins_and_the_cache_key_changed() -> None:
    # D-J3-QT-IMAGEFORMATS: qwebp/qtiff/qwbmp/qicns/qtga come from qtimageformats; a
    # cache made before that add-on joined the fetch list is v2 and must not be reused.
    assert '"qtimageformats"' in _read("tools", "qt_fetch.py")
    for name in _WORKFLOWS:
        for key in re.findall(r"key: (qt-\S+)", _workflow(name)):
            assert key.endswith("-v3"), key
