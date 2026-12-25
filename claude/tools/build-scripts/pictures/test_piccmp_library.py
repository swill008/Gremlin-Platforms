# Device Library configuration shots L1-L9 (pictures: claude/plans/2026-12-19-library-configurations/1..9-*.png)
# and Copy preview. NOT RUN. One simulated PC (own program) per test, recipes copied from
# test_library_configurations.py (save_two, with_autosave, start_library, open_import) and test_share_devices.
import os
from pathlib import Path

from parity_ui import library_helpers as lh
from parity_ui import pack_helpers as ph
from parity_ui import wtools
from parity_ui.conftest import program, ui  # noqa: F401
from parity_ui.harness import idle
from parity_ui.library_helpers import LIBRARY
from parity_ui.test_library_configurations import (  # noqa: F401
    NAME, open_import, rec_of, save_two, start_library, with_autosave,
)
from parity_ui.test_share_devices import PC, Sent, make_pc, sender_module, sent  # noqa: F401

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
W, H = int(os.environ.get("PICCMP_W", "2000")), int(os.environ.get("PICCMP_H", "1200"))


def shot(pc, name):
    OUT.mkdir(parents=True, exist_ok=True)
    wtools.resize(pc.ui, LIBRARY, W, H)
    pc.ui.wait_for(LIBRARY, stable=True)
    pc.ui.screenshot(LIBRARY, str(OUT / name))


def test_l1_library_overview_l6_device_pane(make_pc):       # L1 library, L6 device pane
    pc, dev = start_library(make_pc, "p1")
    one, two = with_autosave(pc, dev)                        # 2 configs + an autosave, the fold closed
    pc.ui.act(LIBRARY, "library.select", row=dev)            # the DEVICE row selected: its pane (Remove from Library...)
    lh.wait_has(pc.ui, "libraryButton_save", "the pane buttons")   # (Remove from Library... only shows for a stick that is not connected; ours is)
    shot(pc, "LIB-L6-device-pane.png")
    lh.select_setup(pc.ui, dev, one)
    shot(pc, "LIB-L1-library-overview.png")


def test_l2_save_page(make_pc):                              # L2 (2-save.png)
    pc, dev = start_library(make_pc, "p2")
    lh.press_button(pc.ui, "save")
    lh.wait_page(pc.ui, "save")
    shot(pc, "LIB-L2-save.png")
    lh.press_button(pc.ui, "cancel")


def test_l3_import_page(make_pc, sent):                      # L3 (3-import.png)
    pc = make_pc("p3")
    lh.open_library(pc.ui)
    open_import(pc, sent.window_file)
    shot(pc, "LIB-L3-import.png")


def test_l4_make_active_page(make_pc):                       # L4 (4-make-active.png)
    pc, dev = start_library(make_pc, "p4")
    one, two = save_two(pc, dev)
    lh.select_setup(pc.ui, dev, one)
    lh.press_button(pc.ui, "active")
    lh.wait_page(pc.ui, "active")
    lh.wait_not_shown(pc.ui, "Checking\u2026", "the page's checks")
    shot(pc, "LIB-L4-make-active.png")
    lh.press_button(pc.ui, "cancel")


def test_l5_autosaved_fold(make_pc):                         # L5 (5-autosaved.png)
    pc, dev = start_library(make_pc, "p5")
    with_autosave(pc, dev)
    lh.open_fold(pc.ui, dev)
    auto = lh.autosaves(rec_of(pc))
    lh.select_setup(pc.ui, dev, auto[0]["key"])              # an autosaved configuration's detail page
    shot(pc, "LIB-L5-autosaved.png")


def test_l7_bindings_tab(make_pc):                           # L7 (7-bindings.png)
    pc, dev = start_library(make_pc, "p7")
    lh.save_configuration(pc.ui, "Bound")
    lh.select_setup(pc.ui, dev, lh.key_named(rec_of(pc), "Bound"))
    pc.ui.act(LIBRARY, "library.tab.bindings")
    lh.wait_has(pc.ui, "libraryBindingsFind")
    shot(pc, "LIB-L7-bindings.png")


def test_l8_device_map_tab(make_pc):                         # L8 (8-device-map.png), steps of test c15
    pc = make_pc("p8", sender=True)
    ph.write_device(pc.p, NAME, NAME, pc.gid, [1], module="")
    (pc.folder / "pictures").mkdir(exist_ok=True)
    (pc.folder / "pictures" / "photo.png").write_bytes(ph.png(40, 30))
    (pc.folder / "module.json").write_text(sender_module("photo.png"), "utf-8")
    idle(pc.p)
    lh.open_library(pc.ui)
    dev = lh.select_device(pc.ui, NAME)
    lh.save_configuration(pc.ui, "Mapped")
    lh.select_setup(pc.ui, dev, lh.key_named(rec_of(pc), "Mapped"))
    pc.ui.act(LIBRARY, "library.tab.map")
    wtools.wait(pc.ui, LIBRARY, lambda r: any(str(i["name"]).startswith("libraryMap") for i in r), "the map tab")
    shot(pc, "LIB-L8-device-map.png")


def test_l9_compare_tab(make_pc):                            # L9 (9-compare.png)
    pc, dev = start_library(make_pc, "p9")
    one, two = save_two(pc, dev)
    lh.select_setup(pc.ui, dev, one)
    pc.ui.act(LIBRARY, "library.tab.compare")
    lh.wait_has(pc.ui, "libraryCompareWith")
    shot(pc, "LIB-L9-compare.png")


def test_g37_copy_preview(program, ui):                      # gui batch picture 37_copy_preview.png; recipe test_library_copy_undo_names
    from parity_ui.test_library_copy_undo_names import _open_copy, _open_profile
    if not [d for d in program.call("devices") if d["name"] == "Copy Stick"]:
        program.call("test.plug", name="Copy Stick", axes=6, buttons=64, hats=2)   # Copy needs a second stick to copy to
    _open_profile(program, "copyshot", ph.MODES)             # the modes to copy exist only in an open profile
    _open_copy(ui)
    OUT.mkdir(parents=True, exist_ok=True)
    wtools.resize(ui, LIBRARY, W, H)
    ui.wait_for(LIBRARY, stable=True)
    ui.screenshot(LIBRARY, str(OUT / "WIN-library-copy-preview.png"))


def test_g115_library_search_tag_off(make_pc):               # approved 115_library_tag_off.png (search typed, Tag unchecked)
    pc = make_pc("p115")
    lh.open_library(pc.ui)
    pc.ui.type(LIBRARY, "searchField", "Test")
    shot(pc, "WIN-library-search-tag-off.png")
