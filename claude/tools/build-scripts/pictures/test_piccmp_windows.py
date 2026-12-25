# Other windows that need a state. NOT RUN. Fixtures `program` / `ui` are test/parity_ui/conftest.py's (default rig:
# Test Stick, vJoy 1, no real devices). Recipes copied from the tests named beside each test.
import os
import time
from pathlib import Path

import pytest
from parity_ui import card_helpers as ch
from parity_ui import pack_helpers as ph
from parity_ui import wtools
from parity_ui.conftest import program, ui  # noqa: F401
from parity_ui.harness import POLL_S, WAIT_S
from parity_ui.test_actions_219_more import OPTIONS, _wait_enabled  # noqa: F401  (Options > Profiles, new auto-load entry)
from parity_ui.test_edit_unplugged import base  # noqa: F401  (fixture: Home window made tall so every card is on screen)
from parity_ui.test_device_map_actions import open_editor
from parity_ui.test_plugins_window import wait_until

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
W, H = int(os.environ.get("PICCMP_W", "2000")), int(os.environ.get("PICCMP_H", "1200"))
SETUP = "Input Module Setup"
BEHAVIOUR_PROFILES = Path("E:/RustBuild/wt/act-stage2/test/behaviour/profiles")


def shot(ui, title, name, resize=True):
    OUT.mkdir(parents=True, exist_ok=True)
    if resize:
        try:
            wtools.resize(ui, title, W, H)
        except Exception:
            pass
    time.sleep(1.0)
    ui.screenshot(title, str(OUT / name))


def _png(path, w=900, h=600):                 # a plain generated gradient picture (no Pillow in the venv)
    import struct, zlib
    rows = b"".join(b"\x00" + b"".join(bytes((50 + x * 80 // w, 60 + y * 80 // h, 110)) for x in range(w)) for y in range(h))

    def part(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                          + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))


def test_mapping_editor(program, ui, base):    # G71 (message), G65 (Properties bar): EDIT mode, connected Test Stick, Chips panel, background, 3 chips
    from parity_ui.test_device_map_actions import listed, run
    pic = Path(os.environ.get("TMP", "E:/RustBuild/tmp")) / "piccmp-bg.png"
    _png(pic)
    ph.load_profile(program, [(1, "Default", "vjoy", 1), (2, "Default", "vjoy", 2)])
    program.call("command.run", id="view.home")
    ch.wait_card(ui, program, "Test Stick")
    ch.open_menu(ui, program, "Test Stick")
    ch.choose(ui, program, "Device Mapping Editor")
    title = "Device Mapping Editor \u2014 Test Stick"
    wait_until("the Device Mapping Editor", lambda: title in ui.titles())
    run(ui, title, "deviceMap.mapping.edit")
    wait_until("editing", lambda: listed(ui, title)["deviceMap.draw.rect"]["enabled"])
    ui.call("action.run", window=title, action="deviceMap.panel.chips", args={"on": True})
    program.call("test.answer_dialog", path=str(pic))
    run(ui, title, "deviceMap.background.edit")
    time.sleep(1)
    run(ui, title, "deviceMap.background.addImage")
    time.sleep(2)
    run(ui, title, "deviceMap.background.done")
    time.sleep(1)
    wtools.resize(ui, title, W, H)
    run(ui, title, "deviceMap.view.zoomPage")
    for row, x, y in (("Button 1", 0.3, 0.3), ("Axis 1", 0.5, 0.5), ("Hat 1", 0.7, 0.3)):
        ui.call("action.run", window=title, action="deviceMap.chip.add", args={"row": row, "x": x, "y": y})
    time.sleep(1)
    shot(ui, title, "WIN-mapping-editor.png", resize=False)


def test_module_setup_test_stick(program, ui, base):  # G80 Tick All / Clear All; recipe test_device_image.py line 281
    ch.open_menu(ui, program, "Test Stick")
    ch.choose(ui, program, "Module Setup\u2026", "Module")
    wtools.wait(ui, SETUP, lambda r: len(r) > 3, "Module Setup")
    shot(ui, SETUP, "WIN-module-setup.png")


def test_module_setup_osc(program, ui, base):         # G64 OSC Module Setup (title "Input Module Setup")
    ch.open_menu(ui, program, "OSC")
    ch.choose(ui, program, "Module Setup\u2026", "Module")
    wtools.wait(ui, "OSC Module Setup", lambda r: len(r) > 3, "OSC Module Setup")   # DialogConfigureModule title for OSC
    shot(ui, "OSC Module Setup", "WIN-module-setup-osc.png")


def test_auto_load_entry(program, ui):          # G78: test_actions_219_more._picker_open makes Options > Profiles with a new entry
    ui.open("tools.options", OPTIONS)
    ui.act(OPTIONS, "options.showSection", section="Profiles")
    _wait_enabled(ui, OPTIONS, "options.autoLoad.new", True)
    ui.act(OPTIONS, "options.autoLoad.new")
    ui.wait_for(OPTIONS, stable=True)
    shot(ui, OPTIONS, "WIN-options-auto-load.png")


def test_scripts_with_profile_scripts(program, ui):  # G79: a profile that has scripts (behaviour/profiles/script_callbacks.xml; unverified)
    program.call("profile.load", path=str(BEHAVIOUR_PROFILES / "script_callbacks.xml"))
    program.call("command.run", id="tools.options.scripts")
    ui.wait_for("Options", stable=True)
    shot(ui, "Options", "WIN-options-scripts-with-script.png")


def test_paused_status_bar(program, ui):        # G109: yellow Paused tag; run.pause (test_control_api.py line 412)
    program.call("profile.load", path=str(BEHAVIOUR_PROFILES / "remap_basic.xml"))
    program.call("run.start")
    program.call("run.pause")
    main = ch.main_title(program)
    ui.wait_for(main, text="Paused")
    shot(ui, main, "WIN-main-paused.png")
    program.call("run.resume")


def _open_stick_bindings(program, ui, name="Test Stick"):
    program.call("command.run", id="view.home")
    main = ch.main_title(program)
    ch.wait_card(ui, program, name)
    ui.act(main, "home.card.open", row=name)
    wtools.wait(ui, main, lambda r: any(i["name"] == "rowName" and str(i["text"]).strip() == "Trigger" for i in r), "the row of Button 1 (the Test Stick names it Trigger)")
    return main


def test_device_bindings_list(program, ui, base):     # G85: Test Stick Device Bindings, Button 1 selected, its action pane open (device drop-down left closed)
    ph.load_profile(program, [(n, "Default", "vjoy", n) for n in (1, 2, 5)])
    main = _open_stick_bindings(program, ui)
    ui.act(main, "bindings.select", row="Trigger")
    ui.act(main, "bindings.action.open", row="Trigger", action=0)
    wtools.wait(ui, main, lambda r: any(i["text"] == "Map to vJoy" for i in r), "the Map to vJoy action pane")
    shot(ui, main, "WIN-main-device-bindings.png")


def test_xbox_output_view(program, ui):         # G47: view.xboxOutput (empty until an Xbox module exists)
    program.call("command.run", id="view.xboxOutput")
    main = ch.main_title(program)
    ui.wait_for(main, stable=True)
    shot(ui, main, "WIN-main-xbox-output.png")


def test_osc_page(program, ui, base):                 # G101: Test Stick Button 1 with a Macro and a Send OSC action, pane open (macro.xml + one added send-osc action)
    text = (BEHAVIOUR_PROFILES / "macro.xml").read_text(encoding="utf-8-sig")
    root, macro = "cf179038-154b-4238-be0a-857501b03885", "340f514d-bac6-47da-8005-6d31454ddbcf"
    osc = "aaaaaaaa-0000-4000-8000-0000000000a1"
    root_at = text.index(f'<action id="{root}"')
    head, tail = text[:root_at], text[root_at:]
    tail = tail.replace(f"<action-id>{macro}</action-id>", f"<action-id>{macro}</action-id><action-id>{osc}</action-id>", 1)
    action = (f'<action id="{osc}" type="send-osc"><property type="string"><name>address</name><value>/fader/1</value></property>'
              '<property type="string"><name>action-label</name><value>Send OSC</value></property>'
              '<property type="activation-mode"><name>activation-mode</name><value>press</value></property></action>')
    path = program.home / "profiles" / "piccmp-osc.xml"
    path.parent.mkdir(exist_ok=True)
    path.write_text(head + action + tail, encoding="utf-8")
    program.call("profile.load", path=str(path))
    main = _open_stick_bindings(program, ui)
    ui.act(main, "bindings.select", row="Trigger")
    ui.act(main, "bindings.action.open", row="Trigger", action=0)
    wtools.wait(ui, main, lambda r: any(i["text"] == "Send OSC" for i in r), "the Send OSC action")
    shot(ui, main, "WIN-main-osc-page.png")


def test_live_log_debug_tab(program, ui):               # G102-live-log: the Live Log on its Debug tab
    program.call("window.open", id="debug.liveLog")
    title = [t for t in ui.shown_titles() if "Log" in t][0]
    ui.act(title, "liveLog.tab", value="Debug")
    shot(ui, title, "WIN-debug.liveLog.png")
