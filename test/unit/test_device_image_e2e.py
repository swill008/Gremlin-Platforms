# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""TEMP (TMP-71): removed at J3 (the switch); what is left of the old Device Image
window tests: the Device Mapping Editor's Save keeping the image and the
Logical Device card's own picture (the rest moved to
test/parity_ui/test_device_image.py, family C).

The Device Image on the real path (D-03-DEVICE-IMAGE; 03 S52, S88, S136,
01 S143, 07 S127), checked in the running program off-screen
(device_image_e2e_smoke.py, its own process and user folder): the main
window's Home card menu and picker, Home Undo / Redo, the Module Setup
window's Add Image… / Remove Image / Save / Discard, and the Device Mapping
Editor's Save slot, over the stand-in stick "pJoy Pro" whose map has a
background (so it has a generated picture, device-photo.png).

- Home: Add Image… names pictures/device-image.<ext> in the module file and
  the card shows it; Change Image… replaces it (the old file goes); Remove
  Image drops the key and the file and the card shows the generated
  picture. Each is one Home Undo step and Redo puts it back. None of them
  makes the generated picture again (3a).
- Module Setup: Add Image… waits in the window until Save; Save names it
  and the card shows it; Remove Image -> Save drops it; Add Image… then
  Discard leaves the device folder exactly as it was.
- The Device Mapping Editor's Save keeps the image, even when its own
  document names another one.
- Output cards offer no image and refuse one; the Logical Device card keeps
  its own Add Image… (the bottom background picture, no Device Image key).
"""

from __future__ import annotations

import json
import os
import pathlib
import subprocess
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = pathlib.Path(__file__).parents[2]
_SMOKE = _ROOT / "test" / "unit" / "device_image_e2e_smoke.py"


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    home = tmp_path_factory.mktemp("home-devimg")
    (home / "Gremlin Platforms").mkdir(parents=True)
    env = dict(
        os.environ, USERPROFILE=str(home), QT_QPA_PLATFORM="offscreen",
        HTTPS_PROXY="http://127.0.0.1:9",
    )  # fmt: skip
    fonts = os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts")
    env.setdefault("QT_QPA_FONTDIR", fonts)
    with (home / "stdout.txt").open("w") as out, (home / "stderr.txt").open("w") as err:
        tree = proc_tree.popen(
            [sys.executable, str(_SMOKE)],
            cwd=_ROOT / "test" / "unit", env=env, stdout=out, stderr=err,
        )  # fmt: skip
    try:
        tree.process.wait(timeout=170)
    except subprocess.TimeoutExpired:
        tree.kill()
        tree.process.wait()
        raise
    stdout = (home / "stdout.txt").read_text(errors="replace")
    stderr = (home / "stderr.txt").read_text(errors="replace")
    lines = [ln for ln in stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, stdout[-1500:] + stderr[-1500:]
    return json.loads(lines[0][len("RESULT ") :])


def _ok(run: dict, *steps: str) -> None:
    for name in steps:
        assert name not in run["errors"], run["errors"][name]


def _shows(state: dict, file: str) -> bool:
    return f"/pictures/{file}" in state.get("photo", "")


IMAGE = "device-image.png"
CHANGED = "device-image_1.png"


def test_the_device_mapping_editors_save_keeps_the_image(run: dict) -> None:
    _ok(run, "editor")
    assert run["editor-set"] is True
    ref = run["editor-ref-before"]
    assert ref.startswith("pictures/device-image"), ref
    assert run["editor-save-1"] is True
    assert run["editor-after-1"] == {"ref": ref, "red": True}
    assert run["editor-save-2"] is True
    after = run["editor-after-2"]
    assert after["ref"] == ref and after["red"] is True, after
    assert run["editor-card"]["hasImage"] is True


def test_the_logical_device_card_keeps_its_own_picture(run: dict) -> None:
    _ok(run, "others")
    if "logical-rows" in run:
        assert "  Add Image…" in run["logical-rows"], run["logical-rows"]
    assert run["logical-set"] is True
    ld = run["logical-doc"]
    # Its photo is still the bottom background picture; no Device Image.
    assert ld["key"] is None and ld["image-files"] == [], ld
    assert ld["photo"].startswith("pictures/photo"), ld
    assert run["logical-remove"] is True
    assert run["logical-after-remove"] == ""
