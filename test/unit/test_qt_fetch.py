# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/qt_fetch.py argument handling and package selection, with `get` and
`extract` mocked (no network, no extraction)."""

from __future__ import annotations

import hashlib
import pathlib
import sys

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "tools"))
try:
    import qt_fetch  # type: ignore[import-not-found]
finally:
    sys.path.remove(str(_ROOT / "tools"))

_PAYLOAD = b"archive"
_UPDATES = b"""<Updates>
<PackageUpdate><Name>qt.qt6.6112.win64_msvc2022_64</Name><Version>1-0</Version>
<DownloadableArchives>base.7z</DownloadableArchives></PackageUpdate>
<PackageUpdate><Name>qt.qt6.6112.addons.qtimageformats.win64_msvc2022_64</Name>
<Version>1-0</Version><DownloadableArchives>img.7z</DownloadableArchives></PackageUpdate>
</Updates>"""


def _run(monkeypatch, tmp_path, *extra, with_qmake):
    urls: list[str] = []
    extracted: list[str] = []

    def fake_get(url: str) -> bytes:
        urls.append(url)
        if url.endswith("Updates.xml"):
            return _UPDATES
        if url.endswith(".sha1"):
            return hashlib.sha1(_PAYLOAD).hexdigest().encode()
        return _PAYLOAD

    monkeypatch.setattr(qt_fetch, "get", fake_get)
    monkeypatch.setattr(qt_fetch, "extract", lambda a, o: extracted.append(a.name))
    qt = tmp_path / "6.11.2" / "msvc2022_64"
    if with_qmake:
        (qt / "bin").mkdir(parents=True)
        (qt / "bin" / "qmake.exe").write_bytes(b"")
    monkeypatch.setattr(sys, "argv", ["qt_fetch", "--out", str(tmp_path), *extra])
    return qt_fetch.main(), urls, extracted


def test_addons_only_skips_the_base_and_the_early_return(monkeypatch, tmp_path):
    code, urls, extracted = _run(monkeypatch, tmp_path, "--addons-only",
                                 "--addons", "qtimageformats", with_qmake=True)
    assert code == 0
    assert extracted == ["1-0img.7z"]
    assert not any("base.7z" in u for u in urls)


def test_addons_only_needs_the_base_installed(monkeypatch, tmp_path, capsys):
    code, urls, _ = _run(monkeypatch, tmp_path, "--addons-only", "--addons",
                         "qtimageformats", with_qmake=False)
    assert code == 1
    assert urls == []
    assert "base Qt installed first" in capsys.readouterr().err


def test_without_the_option_an_installed_qt_returns_early(monkeypatch, tmp_path):
    code, urls, extracted = _run(monkeypatch, tmp_path, with_qmake=True)
    assert code == 0
    assert urls == [] and extracted == []


def test_default_fetch_still_takes_the_base(monkeypatch, tmp_path):
    code, urls, extracted = _run(monkeypatch, tmp_path, "--addons", "qtimageformats",
                                 with_qmake=False)
    # The fake archive writes no qmake, so the run ends in the missing-qmake error;
    # the point is the base package was fetched before the add-on.
    assert code == 1
    assert extracted == ["1-0base.7z", "1-0img.7z"]
