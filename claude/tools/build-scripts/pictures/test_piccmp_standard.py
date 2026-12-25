# Offline checks of the picture standard tool (PICFIX2, 2026-12-24). No program is started; synthetic images only,
# in E:/RustBuild/tmp/picstd-unit-<pid> (never C:). Run: python -m pytest -v -p no:cacheprovider test_piccmp_standard.py
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import piccmp_standard as ps  # noqa: E402
from PySide6.QtGui import QColor, QImage, QPainter  # noqa: E402

ROOT = Path(f"E:/RustBuild/tmp/picstd-unit-{os.getpid()}")


def img(path, w=400, h=300, rect=None, color="#202020"):
    ps._qt()
    im = QImage(w, h, QImage.Format.Format_RGB32)
    im.fill(QColor(color))
    p = QPainter(im)
    p.fillRect(40, 40, 120, 30, QColor("#3070ff"))
    if rect:
        p.fillRect(*rect, QColor("#ff2020"))
    p.end()
    path.parent.mkdir(parents=True, exist_ok=True)
    assert im.save(str(path))
    (path.with_suffix(".json")).write_text(json.dumps({"title": "Binding Flow Editor - x.xml"}), encoding="utf-8")
    return path


@pytest.fixture
def case(request):
    d = ROOT / request.node.name
    d.mkdir(parents=True, exist_ok=True)
    return d


def masks(*rects, ids=("A",)):
    return {"tolerance": {"channel": 40, "pixels": 25}, "masks": [{"ids": list(ids), "rects": [list(r) for r in rects]}]}


def test_same_masked_and_diff(case):
    a = img(case / "std" / "A.png")
    assert ps.compare_pair(str(a), str(img(case / "n1" / "A.png")), "A", masks())["status"] == "same"
    b = img(case / "n2" / "A.png", rect=(300, 250, 40, 20))
    assert ps.compare_pair(str(a), str(b), "A", masks((290, 240, 60, 40)))["status"] == "masked-only"
    assert ps.compare_pair(str(a), str(b), "A", masks((-110, -60, 0, 0)))["status"] == "masked-only"   # from edges
    r = ps.compare_pair(str(a), str(b), "A", masks())
    assert r["status"] == "DIFF" and r["pixels"] == 800, r
    x0, y0, x1, y1, n = r["regions"][0]
    assert x0 <= 300 and y0 <= 250 and x1 >= 340 and y1 >= 270 and n == 800
    small = img(case / "n3" / "A.png", rect=(10, 10, 4, 4))                     # 16 px: inside the tolerance
    assert ps.compare_pair(str(a), str(small), "A", masks())["status"] == "same"
    other = img(case / "n4" / "A.png", w=401)
    assert ps.compare_pair(str(a), str(other), "A", masks())["status"] == "DIFF"


def _verdict(out, std, since, mode="m"):
    (out / "junit-mod.xml").write_text('<testsuite><testcase name="test_x"/></testsuite>', encoding="utf-8")
    pairs = out / "pairs.json"
    pairs.write_text(json.dumps([[None, "E:/x/A.png", "SO-A"]]), encoding="utf-8")
    return subprocess.run([sys.executable, str(HERE / "piccmp_verdict.py"), "--mode", mode, "--out", str(out),
                           "--since", str(since), "--modules", "mod=0,", "--pairs", str(pairs), "--standard", str(std),
                           "--build", "unit"], capture_output=True, text=True)


def test_new_standard_accept_pass_pause_reject(case):
    std = case / "std"
    since = time.time() - 5
    run1 = case / "run1"
    img(run1 / "A.png")
    img(run1 / "B.png")
    r = _verdict(run1, std, since)
    assert r.returncode == 4 and "PICCMP NEW-STANDARD: 2 shots taken" in r.stdout, r.stdout + r.stderr
    ps.accept(str(std), "m", ["all"], "unit words")
    data = json.loads((std / "standard.json").read_text(encoding="utf-8"))
    assert set(data["modes"]["m"]) == {"A", "B"} and data["modes"]["m"]["A"]["words"] == "unit words"
    assert data["modes"]["m"]["A"]["group"] == "Binding Flow Editor"
    run2 = case / "run2"
    img(run2 / "A.png")
    img(run2 / "B.png")
    r = _verdict(run2, std, since)
    assert r.returncode == 0 and ": PASS " in r.stdout, r.stdout + r.stderr
    run3 = case / "run3"
    img(run3 / "A.png", rect=(200, 100, 50, 50))
    img(run3 / "B.png")
    img(run3 / "C.png")
    r = _verdict(run3, std, since)
    assert r.returncode == 3 and "PICCMP PAUSE: 2 differences" in r.stdout, r.stdout + r.stderr
    assert (run3 / "diffs" / "A-diff.png").is_file()
    fix = case / "REJECTS.md"
    ps.reject(str(std), "m", ["A"], "the red box is wrong", fix_list=str(fix))
    assert "A-diff.png" in fix.read_text(encoding="utf-8")
    ps.accept(str(std), "m", ["C"], "C is fine")
    assert (std / "m" / "C.png").is_file()
    run4 = case / "run4"                                   # B missing -> FAIL
    img(run4 / "A.png")
    img(run4 / "C.png")
    r = _verdict(run4, std, since)
    assert r.returncode == 1 and "standard shot B: not written" in r.stdout, r.stdout + r.stderr
