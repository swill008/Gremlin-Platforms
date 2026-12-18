# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the golden generators need from the removed `joystick_gremlin.py`.

The generators used to `import joystick_gremlin` for its start-up side
effects: the program's modules loaded in the order it loaded them, the user
data folder made, the settings helpers handed over. That file is gone (J3
gate); the Python it ran lives in reference/python/ (put on sys.path here).
Importing this module does the same start-up, then `register_config_options`
registers the settings as the program did (test/unit/program_options.py).

Run a generator with a temporary USERPROFILE set before it starts.
"""

from __future__ import annotations

import pathlib
import sys

_ROOT = pathlib.Path(__file__).resolve().parents[2]
for _p in (_ROOT / "test" / "unit", _ROOT / "reference" / "python", _ROOT):
    if str(_p) not in sys.path:
        sys.path.insert(0, str(_p))

import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
gremlin.windows_event_hook.enabled = False

import dill  # noqa: E402, F401
import resources  # noqa: E402, F401
from gremlin.config import use as _use_settings_helpers  # noqa: E402


def _settings_trace(action, window, function, path, result) -> None:  # noqa: ANN001
    from gremlin import activity_log

    activity_log.trace(action, window, function, path, result)


def _settings_title(name: str, key: str) -> str:
    from gremlin import settings_layout

    return settings_layout.entry_title(name, key)


def _settings_write(path, text) -> None:  # noqa: ANN001
    from gremlin.modules import module_file

    module_file.write_text(path, text)


_use_settings_helpers(
    trace=_settings_trace, title=_settings_title, write_text=_settings_write
)

import gremlin.util  # noqa: E402

sys.path.insert(0, gremlin.util.data_folder())
gremlin.util.setup_userprofile()

# The order the program loaded them in (several set things up on load); modules
# that went with the removed hybrid (error_report, profile_switch, device_names,
# shell_option) are not in the frozen copy.
# isort: off
import gremlin.audio_player  # noqa: E402, F401
import gremlin.config  # noqa: E402, F401
import gremlin.device_initialization  # noqa: E402, F401
import gremlin.error  # noqa: E402, F401
import gremlin.log_file  # noqa: E402, F401
import gremlin.event_handler  # noqa: E402, F401
import gremlin.gc_guard  # noqa: E402, F401
import gremlin.mode_manager  # noqa: E402, F401
import gremlin.modules.store  # noqa: E402, F401
import gremlin.plugin_manager  # noqa: E402, F401
import gremlin.run_scope  # noqa: E402, F401
import gremlin.signal  # noqa: E402, F401
import gremlin.tts  # noqa: E402, F401
import gremlin.types  # noqa: E402, F401
import gremlin.ui.action_models  # noqa: E402, F401
import gremlin.ui.backend  # noqa: E402, F401
import gremlin.ui.device_map_options  # noqa: E402, F401
import gremlin.ui.hardware_profile  # noqa: E402, F401
import gremlin.ui.option  # noqa: E402, F401
import gremlin.ui.osc_option  # noqa: E402, F401
import gremlin.ui.log_option  # noqa: E402, F401
import gremlin.ui.ui_scale_option  # noqa: E402, F401
import gremlin.ui.windows_scale_option  # noqa: E402, F401
import gremlin.ui.update_model  # noqa: E402, F401
import gremlin.ui.util  # noqa: E402, F401
import gremlin.osc  # noqa: E402, F401
import gremlin.ui.osc_device_model  # noqa: E402, F401
import gremlin.ui.highlight_option  # noqa: E402, F401
import gremlin.ui.screen_saver_mode_model  # noqa: E402, F401
import gremlin.ui.live_debug  # noqa: E402, F401
import gremlin.ui.window_placement  # noqa: E402, F401
import gremlin.ui.module_model  # noqa: E402, F401
import gremlin.activity_log  # noqa: E402, F401
import gremlin.log_level  # noqa: E402, F401
import gremlin.deferred_write  # noqa: E402, F401
import gremlin.threads  # noqa: E402, F401
import gremlin.history  # noqa: E402, F401
import gremlin.watchdog  # noqa: E402, F401
import gremlin.qt_log  # noqa: E402, F401
import gremlin.ui.debug_mode  # noqa: E402, F401
import gremlin.ui.trace_model  # noqa: E402, F401
import gremlin.ui.input_tester_model  # noqa: E402, F401
import gremlin.ui.search_model  # noqa: E402, F401
import gremlin.ui.module_pairing  # noqa: E402, F401
import gremlin.ui.folder_memory  # noqa: E402, F401
import gremlin.ui.model_factory  # noqa: E402, F401
import gremlin.osc_persist  # noqa: E402, F401
# isort: on

from program_options import register_config_options  # noqa: E402, F401


# ---- gremlin/ui/shell_option.py (removed with the hybrid), copied as it was:
# the "display/status" and "auto-mapping-tool" settings the program registered
# at start-up. The frozen copy has no such module; the goldens still carry them.

from PySide6 import QtCore  # noqa: E402

import gremlin.ui.type_aliases as ta  # noqa: E402
from gremlin.config import Configuration  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402
from gremlin.ui.option import (  # noqa: E402
    BaseMetaConfigOptionWidget,
    MetaConfigOption,
)

QML_IMPORT_NAME = "Gremlin.Config"
QML_IMPORT_MAJOR_VERSION = 1

SECTION_DISPLAY = "display"
SECTION_AUTO_MAPPING_TOOL = "auto-mapping-tool"


def ensure_shell_options() -> None:
    cfg = Configuration()
    specs = [
        (SECTION_DISPLAY, "status", "show-stubs", PropertyType.Bool, True,
         "Show a card for each device without a module."),
        (SECTION_AUTO_MAPPING_TOOL, "mapper", "remember-overwrite",
         PropertyType.Bool, True,
         "Remember the Auto Mapping Tool overwrite-used-inputs checkbox."),
        (SECTION_AUTO_MAPPING_TOOL, "mapper", "overwrite-used-inputs",
         PropertyType.Bool, False,
         "Last Auto Mapping Tool overwrite-used-inputs value."),
    ]
    for section, group, name, dtype, initial, desc in specs:
        # The Auto Mapping Tool remembers its own checkbox; not an Options entry.
        shown = section != SECTION_AUTO_MAPPING_TOOL
        if not cfg.exists(section, group, name):
            cfg.register(section, group, name, dtype, initial, desc, {}, shown)
        else:
            cfg.register(section, group, name, dtype,
                         cfg.value(section, group, name), desc, {}, shown)


ensure_shell_options()


@ta.QmlElement
class StatusResetModel(QtCore.QObject, BaseMetaConfigOptionWidget):
    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionStatusCards.qml").fileName()


MetaConfigOption().register(
    SECTION_DISPLAY,
    "status",
    "reset-card-sizes",
    "Puts every Home card back to its default size. Stacks, order and hidden cards stay as they are. To reset one card, right-click it and choose Reset Size or Reset Card Layout (size and stacking).",
    StatusResetModel,
)
