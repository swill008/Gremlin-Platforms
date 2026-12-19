# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The program's settings, registered as the Python program's start-up did
(`register_config_options` of the removed joystick_gremlin.py). The unit tests'
conftest calls it so fixtures that read settings find them registered."""

from __future__ import annotations

from pathlib import Path

import gremlin.config
import gremlin.util
import gremlin.ui.device_map_options
import gremlin.ui.hardware_profile
import gremlin.ui.highlight_option
import gremlin.ui.live_debug
import gremlin.ui.log_option
import gremlin.ui.module_model
import gremlin.ui.screen_saver_mode_model
import gremlin.ui.ui_scale_option
import gremlin.ui.update_model
import gremlin.ui.window_placement
import gremlin.ui.windows_scale_option
from gremlin.types import PropertyType


def register_config_options() -> None:
    cfg = gremlin.config.Configuration()

    cfg.register(
        "global", "internal", "last-mode-per-profile", PropertyType.Dict, {},
        "Last active mode for each profile path", {},
    )
    cfg.register(
        "global", "internal", "twin-device-names", PropertyType.Dict, {},
        "Names given to identical devices, by device id", {},
    )
    cfg.register(
        "global", "internal", "own-xbox-pads", PropertyType.List, [],
        "The devices that are virtual Xbox pads made by Gremlin-Platforms", {},
    )
    cfg.register(
        "global", "internal", "last-profile", PropertyType.String, "",
        "Most recently used profile", {},
    )
    cfg.register(
        "global", "internal", "recent-profiles", PropertyType.List, [],
        "List of recently opened profiles", {},
    )
    cfg.register(
        "global", "general", "check-for-updates", PropertyType.Bool, True,
        "Check online for a new version when the program starts.", {}, True,
    )
    cfg.register(
        "global", "internal", "skipped-update-version", PropertyType.String, "",
        "Release the user chose to skip in the Update dialog.", {},
    )
    cfg.register(
        "global", "internal", "device-map-recent-colours", PropertyType.List, [],
        "Colors last applied in the Device Mapping Editor, newest first.", {},
    )
    cfg.register(
        "global", "internal", "last-folders", PropertyType.Dict, {},
        "The last folder used for each kind of file, by kind.", {},
    )
    cfg.register(
        "global", "internal", "last-run-version", PropertyType.String, "",
        "Version that ran last, to say so once after an update.", {},
    )
    cfg.register(
        "global", "internal", "update-feed-url", PropertyType.String, "",
        "Release feed used instead of GitHub (testing only).", {},
    )
    cfg.register(
        "global", "files", "data-folder", PropertyType.Path,
        gremlin.util.userprofile_path(),
        "Root folder for user files. Takes effect on the next start.",
        {
            "is_folder": True,
            "allow_reset": True,
            "default_path": gremlin.util.userprofile_path(),
        },
        True,
    )
    for name, key, description in (
        ("modules", "modules-folder", "Device files, pictures, and imported copies."),
        (
            "logs",
            "logs-folder",
            "Live log and the diagnostic logs. Takes effect on the next start.",
        ),
        ("profiles", "profiles-folder", "Folder the profile dialogs open in."),
        ("scripts", "scripts-folder", "User scripts."),
        ("export", "export-folder", "Device packs saved from the program."),
        (
            "history",
            "history-folder",
            "The history of every saved change. Changes saved before the "
            "folder is moved stay in the old folder.",
        ),
        # The Device Library's folder: chosen in Device Library Settings, not
        # Options (10 S37); there is no deleted devices folder any more.
        (
            "device library",
            "device-library-folder",
            "The Device Library: configurations and autosaved configurations.",
        ),
    ):
        default = str(Path(gremlin.util.data_folder()) / name)
        cfg.register(
            "global", "files", key, PropertyType.Path, default, description,
            {"is_folder": True, "allow_reset": True, "default_path": default},
            True,
        )
    gremlin.util.ensure_data_folders()
    cfg.register(
        "action", "general", "action-priorities", PropertyType.List, [],
        "Priority order of the actions", {}, True,
    )
    cfg.register(
        "global", "general", "device-change-behavior", PropertyType.Selection,
        "Reload",
        "What a running profile does when a controller is plugged in or "
        "removed: Stop stops it, Ignore does nothing, Reload stops it and runs "
        "it again.",
        # "Disable" is shown as Stop (gremlin.settings_layout; 02 Q2).
        {"valid_options": ["Disable", "Ignore", "Reload"]}, True,
    )
    cfg.register(
        "ui", "general", "dark-mode", PropertyType.Bool, True,
        "Use the dark mode UI.", {}, True,
    )
    # Defined once, by the modules that show them in Options.
    gremlin.ui.ui_scale_option.register()
    gremlin.ui.windows_scale_option.register()
    # One setting covers minimizing and closing.
    cfg.register(
        "global", "general", "minimize-to-tray", PropertyType.Bool, False,
        "Minimizing or closing the window hides it to the system tray, and the "
        "profile keeps running. Exit from File > Exit or the tray icon's menu.",
        {}, True,
    )
    # Options shows and changes Windows' own sign-in list (01 S194,
    # gremlin/startup_entry.py); the stored value only follows it.
    cfg.register(
        "global", "general", "start-with-windows", PropertyType.Bool, False,
        "Gremlin-Platforms opens minimized when you sign in to Windows; "
        "Run is not started.",
        {}, True,
    )
    cfg.register(
        "global", "internal", "tray-notice-shown", PropertyType.Bool, False,
        "The one-time notice that closing kept the program in the tray was shown.",
        {}, False,
    )
    # Unexposed: Options shows it through the Diagnostic logs row
    # (gremlin.ui.log_option); History records it anyway (gremlin.config).
    cfg.register(
        "global", "general", "log-level", PropertyType.String, "Warning",
        "Diagnostic log level written to the user-profile log files.", {}, False,
    )
    cfg.register(
        "global", "general", "refresh-axis-on-activation", PropertyType.Bool, True,
        "Use known physical device state to perform actions using these values "
        "when the profile starts running.", {}, True,
    )
    cfg.register(
        "global", "general", "refresh-axis-on-mode-change", PropertyType.Bool, True,
        "Force an update of all axes by emitting axis events upon a mode change.",
        {}, True,
    )
    cfg.register(
        "global", "history", "keep-days", PropertyType.Int,
        gremlin.history.KEEP_DAYS,
        "Days the history keeps each saved change (Tools > History). "
        "Checked at start.",
        {"min": 1, "max": 3650}, True,
    )
    cfg.register(
        "global", "history", "max-megabytes", PropertyType.Int,
        gremlin.history.MAX_MEGABYTES,
        "Largest size of each history file, in MB. The oldest changes go "
        "first. Checked at start.",
        {"min": 1, "max": 500}, True,
    )
    cfg.register(
        "global", "general", "log-when-not-responding", PropertyType.Bool, False,
        "When the program stops responding for 5 seconds, write where it is "
        "stuck to the log.",
        {}, True,
    )
    cfg.register(
        "ui", "general", "input-highlighting", PropertyType.Bool, True,
        "Select the input in the UI by using an input on the physical device. "
        "Selects only inputs if the active tab matches the device.", {}, True,
    )
    cfg.register(
        "profile", "automation", "enable-auto-loading", PropertyType.Bool, False,
        "Load and run a profile when its program comes to the front.", {},
        True,
    )
    # 02 S90, S90a (D-B5-UPSTREAM).
    cfg.register(
        "profile", "automation", "no-profile-action", PropertyType.Selection,
        "stop",
        "What happens when a program with no profile comes to the front: "
        "stop the profile, keep it running or load the default profile.",
        {"valid_options": ["stop", "keep", "default"]}, True,
    )
    cfg.register(
        "profile", "automation", "default-profile", PropertyType.Path, "",
        "The profile loaded when a program with no profile comes to the "
        "front, with Load the default profile chosen.",
        {"is_folder": False}, True,
    )
    cfg.register(
        "profile", "automation", "entries-auto-loading", PropertyType.List, [],
        "List of executable and profile combinations for automatic loading.",
        {}, False,
    )
    cfg.register(
        "devices", "display", "aliases", PropertyType.List, [],
        "Friendly display names for devices and inputs.", {}, False,
    )
    # Status layout and the chosen module file must be registered before
    # purge_unused() or the next launch deletes them.
    gremlin.ui.module_model._ensure_display_options()
    from gremlin import hidhide_setup
    hidhide_setup.ensure_options()
    gremlin.ui.screen_saver_mode_model.register_options()  # 12 S2-S7, S10
    from gremlin import trace

    trace._ensure_options()  # noqa: SLF001 - the Trace ticks (D-01-TRACE)
    gremlin.ui.window_placement._ensure()
    gremlin.ui.device_map_options.register()
    gremlin.ui.hardware_profile.register_options()
    gremlin.ui.live_debug.register_options()
    gremlin.ui.update_model._register(cfg)
    # Registered when its module loads (through device_names); named here so
    # this list stays the one place every setting is registered before the
    # purge (01 S6, section 7).
    gremlin.ui.highlight_option.ensure_registered()
    from gremlin import control_api

    control_api.register_options()  # Allow control from other programs
