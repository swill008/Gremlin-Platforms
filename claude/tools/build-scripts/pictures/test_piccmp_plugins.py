# Plugins window and Elite "Map to Control" shots. NOT RUN. Own module = own rig = Elite starts Off.
import os
from pathlib import Path

from parity_ui import wtools
from parity_ui.test_plugins_window import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW, PLUGINS, ask_turn_on, elite_ready, set_elite_folder, open_plugins, pick_command, press_control,
    rig, wait_state,
)

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
W, H = int(os.environ.get("PICCMP_W", "2000")), int(os.environ.get("PICCMP_H", "1200"))


def shot(rig, title, name, resize=True):
    OUT.mkdir(parents=True, exist_ok=True)
    if resize:
        wtools.resize(rig.ui, title, W, H)
    rig.ui.wait_for(title, stable=True)
    rig.ui.screenshot(title, str(OUT / name))


def test_p2_turn_on_question(rig):            # picture 2-turn-on-question.png
    open_plugins(rig)
    ask_turn_on(rig, "elite-dangerous")
    shot(rig, PLUGINS, "PLG-P2-turn-on-question.png", resize=False)
    rig.ui.act(PLUGINS, "message.yes")
    wait_state(rig, "elite-dangerous", "On")


def test_p1b_plugins_window_on(rig):          # picture 1b-plugins-window-on.png
    shot(rig, PLUGINS, "PLG-P1b-plugins-window-on.png", resize=False)


def test_p3_elite_commands(rig):              # picture 3-elite-commands.png
    elite_ready(rig)
    shot(rig, ELITE_WINDOW, "PLG-P3-elite-commands.png")


def test_p4_map_a_command(rig):               # picture 4-elite-map-a-command.png (control pressed, before Map)
    elite_ready(rig)
    set_elite_folder(rig)
    pick_command(rig)
    press_control(rig)
    shot(rig, ELITE_WINDOW, "PLG-P4-map-a-command.png")
