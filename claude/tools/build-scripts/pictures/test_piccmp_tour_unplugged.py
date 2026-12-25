# Tour picture compare: Trace tab with an UNPLUGGED stick (trace-list-unplugged.png, T24). NOT RUN.
# Own module = own program. The unplugged device cannot be set through trace.set (unknown guid is not_found),
# so its saved ticks are written into the test home's configuration.json BEFORE the program starts.
# UNVERIFIED: the file layout is {"debug": {"trace": {"ticks": {"data_type": "string", "value": "<json text>",
# "properties": {}, "expose": false}}}} read from core/src/config/parse.rs; the file sits in
# <USERPROFILE>/Gremlin Platforms/configuration.json (test home). If the first run shows no unplugged row, read the
# real layout from a test copy that has set a tick (never from the real data folder).
import json
import os
import time
from pathlib import Path

import pytest
from behaviour.harness import AnotherCopyOpen, Program
from parity_ui import wtools
from parity_ui.harness import Ui

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
LOG = "Live Log Reader"
GHOST = "2e8681b0-a954-11f1-8001-444553540000"      # the user's unplugged device guid (tour list T24)


def _entry(text):
    return {"data_type": "string", "value": text, "properties": {}, "expose": False}


@pytest.fixture(scope="module")
def program(tmp_path_factory):
    started = Program(tmp_path_factory.mktemp("piccmp-unplugged"))
    folder = started.home / "Gremlin Platforms"
    folder.mkdir(parents=True, exist_ok=True)
    ticks = json.dumps({GHOST: {"axis": [], "button": [], "hat": [], "all": True}})
    cfg = {"debug": {"trace": {"ticks": _entry(ticks), "out-of-step": _entry(json.dumps([GHOST]))}}}
    (folder / "configuration.json").write_text(json.dumps(cfg), encoding="utf-8")
    try:
        try:
            started.start()      # Program.start copies its seed over the home but keeps this file (seed has no config)
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        started.stop()


def test_trace_list_unplugged(program):
    ui = Ui(program)
    try:
        ui.open("debug.liveLog", LOG)
        wtools.resize(ui, LOG, 2000, 1473)
        ui.act(LOG, "liveLog.tab", value="Trace")
        wtools.wait(ui, LOG, lambda i: bool(wtools.named_all(i, "traceUnpluggedChip")), "the not plugged in chip")
        OUT.mkdir(parents=True, exist_ok=True)
        ui.wait_for(LOG, stable=True)
        time.sleep(0.5)
        ui.screenshot(LOG, str(OUT / "TOUR-trace-list-unplugged.png"))   # tool tip (hover) is not in the shot
    finally:
        ui.close_all()
