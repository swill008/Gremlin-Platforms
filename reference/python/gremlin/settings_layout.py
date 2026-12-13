# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Options window's layout and setting helpers: where each setting
shows, its titles and shown words, live values (Start with Windows) and the
one place a setting changes (the Options row and the control API both come
here). No Qt: the window's models are in gremlin.ui.option."""

from __future__ import annotations

import logging
import re
from collections.abc import Callable
from pathlib import Path
from typing import Any

import gremlin.config
from gremlin.signal import signal
from gremlin.types import PropertyType

# Titles for entries whose key does not read well as a title; any other
# entry shows its key with spaces ("zoom-speed" -> "Zoom speed").
ENTRY_TITLES = {
    "ui-scale": "UI scale",
    "refresh-axis-on-activation": "Refresh axes when Run starts",
    "keep-days": "Days to keep changes",
    "max-megabytes": "Largest history file (MB)",
    "disable-windows-scaling": "Ignore Windows display scaling",
    "show-stubs": "Show devices without a module",
    "debug": "Diagnostic logs",
    "start-with-windows": "Start Gremlin-Platforms when Windows starts",
    # The Diagnostic logs level (not a row of its own; recorded for History).
    "log-level": "Diagnostic logs",
    "log-when-not-responding": "Log When Not Responding",
    # Not shown in Options (the HidHide window has the switch); History
    # names it by the switch's own words.
    "hidhide-on-start": "HidHide Automatically Start",
    "hidhide-start": "HidHide",
    "autorelease-no-arg": "Auto-release address-only messages",
    "pad-args": "Treat address-only messages as 1.0",
    "delay-presets": "Auto-release delay presets",
    # Device Map Options; "Autosave" is only the Device Library's word
    # (D-07-RECOVERY-COPIES).
    "recovery-copies": "Keep recovery copies",
    "recovery-seconds": "Seconds between recovery copies",
    # 02 S90, S90a (D-B5-UPSTREAM).
    "no-profile-action": "When a program with no profile comes to the front",
    "default-profile": "Default profile",
    "enable-auto-loading": "Load profiles automatically",
    "auto-loading": "Programs and their profiles",
    "resolution-mode": "Mode cycle resolution",
    "unbound": "No actions",
    "recent-colours": "Recent colors",
    "display-mode": "Input names",
    "action-list": "Actions offered",
    # The Actions offered list's stored order (History names it).
    "action-priorities": "Actions offered",
}

# Where the main Options window shows each setting: sidebar sections, their
# groups, and the stored keys in each (section, group, name). Showing a
# setting somewhere else never changes its stored key. A registered setting
# missing from here still shows, under "Other" at the end of its section's
# page, so nothing disappears; HIDDEN lists the ones that must not show.
LAYOUT: list[tuple[str, list[tuple[str, list[tuple[str, str, str]]]]]] = [
    (
        "General",
        [
            (
                "Startup and Tray",
                [
                    ("global", "general", "check-for-updates"),
                    ("global", "general", "minimize-to-tray"),
                    ("global", "general", "start-with-windows"),
                    # Only a pointer: the switch is in the HidHide window (02 Q16).
                    ("global", "general", "hidhide-start"),
                ],
            ),
            (
                "Devices",
                [
                    ("global", "general", "device-change-behavior"),
                    ("global", "general", "refresh-axis-on-activation"),
                    ("global", "general", "refresh-axis-on-mode-change"),
                ],
            ),
            # Off at first: for older vJoy versions only (06 S54).
            ("vJoy", [("global", "vjoy", "keep-alive")]),
            # Off at first; only the user changes it (gremlin/control_api.py).
            ("Control", [("global", "control", "allow-other-programs")]),
            (
                "Diagnostics",
                [
                    ("global", "general", "debug"),
                    ("global", "general", "log-when-not-responding"),
                ],
            ),
            (
                "History",
                [
                    ("global", "history", "keep-days"),
                    ("global", "history", "max-megabytes"),
                ],
            ),
        ],
    ),
    (
        "Interface",
        [
            (
                "Display",
                [
                    ("ui", "general", "dark-mode"),
                    ("ui", "general", "ui-scale"),
                    ("ui", "general", "disable-windows-scaling"),
                ],
            ),
            (
                "Inputs",
                [
                    ("ui", "general", "display-mode"),
                    ("ui", "general", "input-highlighting"),
                ],
            ),
        ],
    ),
    (
        "Actions",
        [
            ("Add Action Menu", [("action", "general", "action-list")]),
            ("Macro", [("action", "macro", "default-delay")]),
            ("Change Mode", [("action", "change-mode", "resolution-mode")]),
            ("Double Tap", [("action", "double-tap", "duration")]),
            ("Smart Toggle", [("action", "smart-toggle", "duration")]),
            ("Tempo", [("action", "tempo", "duration")]),
            ("Axis Delta", [("action", "axis-delta", "threshold")]),
            ("Play Sound", [("action", "play-sound", "playback-mode")]),
            ("Text to Speech", [("action", "text-to-speech", "voice-selection")]),
        ],
    ),
    (
        "Profiles",
        [
            (
                "Auto-load",
                [
                    ("profile", "automation", "enable-auto-loading"),
                    ("profile", "automation", "auto-loading"),
                    ("profile", "automation", "no-profile-action"),
                    ("profile", "automation", "default-profile"),
                ],
            ),
        ],
    ),
    (
        "Home",
        [
            (
                "Cards",
                [
                    ("display", "status", "compact-view"),
                    ("display", "status", "show-stubs"),
                    ("display", "status", "reset-card-sizes"),
                ],
            ),
        ],
    ),
    (
        "OSC",
        [
            # OSC's settings are in its own file, edited in OSC › Module Setup
            # (D-09-OSC-FILE point 4); Options only points there.
            ("", [("osc", "connection", "module-setup")]),
        ],
    ),
    (
        "Folders",
        [
            # Each folder its own untitled card, the page showing between them.
            ("", [("global", "files", "data-folder")]),
            ("", [("global", "files", "profiles-folder")]),
            ("", [("global", "files", "modules-folder")]),
            ("", [("global", "files", "scripts-folder")]),
            ("", [("global", "files", "export-folder")]),
            ("", [("global", "files", "logs-folder")]),
            ("", [("global", "files", "history-folder")]),
        ],
    ),
]

# Choices shown in other words than they are stored (the stored value never
# changes, so saved settings keep working): Device change behavior's
# "Disable" is Stop (glossary Run / Stop; 02 Q2).
SHOWN_CHOICES: dict[tuple[str, str, str], dict[str, str]] = {
    ("global", "general", "device-change-behavior"): {"Disable": "Stop"},
    # 02 S90: what Auto-load does when a program with no profile comes to
    # the front.
    ("profile", "automation", "no-profile-action"): {
        "stop": "Stop the profile",
        "keep": "Keep running",
        "default": "Load the default profile",
    },
}

# Rows usable only while another setting holds one value (shown greyed out
# otherwise): the Default profile file only with "Load the default profile"
# (02 S90a).
ENABLED_WHEN: dict[tuple[str, str, str], tuple[tuple[str, str, str], Any]] = {
    ("profile", "automation", "default-profile"): (
        ("profile", "automation", "no-profile-action"),
        "default",
    ),
}

# File rows whose chooser remembers its own kind's folder
# (gremlin/ui/folder_memory.py KINDS); the others use "other".
PICKER_KINDS: dict[tuple[str, str, str], str] = {
    ("profile", "automation", "default-profile"): "profile",
}


def setting_enabled(key: tuple[str, str, str]) -> bool:
    """False while the row's setting has no effect (ENABLED_WHEN)."""
    rule = ENABLED_WHEN.get(key)
    if rule is None:
        return True
    other, wanted = rule
    cfg = gremlin.config.Configuration()
    if not cfg.exists(*other):
        return True
    return cfg.value(*other) == wanted


# Settings whose truth is outside the settings file: Options shows the
# reader's value and a change goes through the writer (False: not done, the
# switch goes back). The stored value only follows. Start with Windows is
# Windows' own sign-in list (01 S194).
def _start_with_windows_read() -> bool:
    from gremlin import startup_entry

    try:
        return startup_entry.is_enabled()
    except startup_entry.RealRegistryBlocked:
        # A test showing Options without a fake store: the stored value.
        cfg = gremlin.config.Configuration()
        return bool(cfg.value("global", "general", "start-with-windows"))


def _start_with_windows_note() -> str | None:
    """Shown as the row's description when Windows has it switched off."""
    from gremlin import startup_entry

    try:
        if startup_entry.state() == "off_in_windows":
            return startup_entry.NOTE_OFF_IN_WINDOWS
    except startup_entry.RealRegistryBlocked:
        pass
    return None


def _start_with_windows_write(value: Any) -> bool:  # noqa: ANN401
    from gremlin import startup_entry

    if value and startup_entry.state() == "off_in_windows":
        # Only the user can switch it on there; the entry stays as it is.
        startup_entry.open_windows_startup_settings()
        return False
    return startup_entry.set_enabled(bool(value))


LIVE_NOTES: dict[tuple[str, str, str], Any] = {
    ("global", "general", "start-with-windows"): _start_with_windows_note,
}

LIVE_VALUES: dict[tuple[str, str, str], tuple[Any, Any]] = {
    ("global", "general", "start-with-windows"): (
        _start_with_windows_read,
        _start_with_windows_write,
    ),
}


def shown_choice(key: tuple[str, str, str], stored: Any) -> Any:  # noqa: ANN401
    """A Selection setting's stored value as Options shows it."""
    if not isinstance(stored, str):
        return stored
    return SHOWN_CHOICES.get(key, {}).get(stored, stored)


def stored_choice(key: tuple[str, str, str], shown: Any) -> Any:  # noqa: ANN401
    """The stored value of a Selection setting's choice as Options shows it."""
    for stored, text in SHOWN_CHOICES.get(key, {}).items():
        if shown == text:
            return stored
    return shown


# Stored values that are not settings to show: the Action list's raw data,
# and HidHide's Automatically Start (switched in the HidHide window only,
# 02 Q16; still stored, and History still records it).
HIDDEN = {
    ("action", "general", "action-priorities"),
    ("global", "general", "hidhide-on-start"),
    # Chosen in Device Library Settings only (10 S37, 01 S124).
    ("global", "files", "device-library-folder"),
    # Set in the Screen Saver Mode window only (12 S2-S7).
    ("global", "screen-saver-mode", "enabled"),
    ("global", "screen-saver-mode", "screen-saver-on"),
    ("global", "screen-saver-mode", "screen-saver-wait-s"),
    ("global", "screen-saver-mode", "power-off-on"),
    ("global", "screen-saver-mode", "power-off-wait-s"),
    ("global", "screen-saver-mode", "hold-fullscreen"),
    # Hold off while a game controller is in use (12 S7b).
    ("global", "screen-saver-mode", "hold-controller"),
    ("global", "screen-saver-mode", "controller-movement-pct"),
    ("global", "screen-saver-mode", "controller-hold-min"),
    # Wait for devices to switch off (12 S36): set in its own window.
    ("global", "screen-saver-mode", "devices-wait-s"),
    # The last Refresh Devices result (12 S27).
    ("global", "screen-saver-mode", "devices"),
    # The Wake PC tab's list (12 S28).
    ("global", "screen-saver-mode", "wake-pc"),
}

# Sections with a window of their own (the Device Mapping Editor's options).
OWN_WINDOW = {"device-mapping-editor"}

# Which sidebar section an unplaced setting's stored section belongs to.
HOME_OF = {
    "global": "General",
    "ui": "Interface",
    "action": "Actions",
    "profile": "Profiles",
    "display": "Home",
    "osc": "OSC",
}


# The Options window's own registry of rows (gremlin.ui.option sets it when
# it loads); the core knows the settings file and this provider only.
_row_keys: Callable[[], list[tuple[str, str, str]]] = list


def set_row_keys(provider: Callable[[], list[tuple[str, str, str]]]) -> None:
    """The window's registered rows join the settings file's in main_layout()."""
    global _row_keys
    _row_keys = provider


def _shown_keys() -> list[tuple[str, str, str]]:
    """Every setting that can show in an Options window: the settings file's
    and the window's registered rows."""
    cfg = gremlin.config.Configuration()
    keys: set[tuple[str, str, str]] = set(_row_keys())
    for section in cfg.sections():
        for group in cfg.groups(section):
            for name in cfg.entries(section, group):
                keys.add((section, group, name))
    return sorted(keys - HIDDEN)


def main_layout() -> list[tuple[str, list[tuple[str, list[tuple[str, str, str]]]]]]:
    """The main Options window's sections, groups and settings: LAYOUT, plus
    any registered setting it does not place (under "Other"), minus settings
    that are not registered here (an option module not loaded)."""
    available = set(_shown_keys())
    placed = {key for _s, groups in LAYOUT for _g, keys in groups for key in keys}
    out = []
    for title, groups in LAYOUT:
        shown = [(g, [k for k in keys if k in available]) for g, keys in groups]
        extra = sorted(
            key
            for key in available - placed
            if key[0] not in OWN_WINDOW and HOME_OF.get(key[0], "General") == title
        )
        if extra:
            shown.append(("Other", extra))
        shown = [(g, keys) for g, keys in shown if keys]
        if shown:
            out.append((title, shown))
    return out


# Headings for groups whose stored key is spelled differently (glossary: US).
GROUP_TITLES = {
    "colours": "colors",
    "recovery": "recovery copies",
    "right-click": "right-click menu",
}

# Names that are only right for one group, by their full key
# ("section/group/name"): Screen Saver Mode's settings are named as its
# window shows them (12 S10), without claiming "enabled" or "action" for
# every group.
KEY_TITLES = {
    "global/screen-saver-mode/enabled": "Screen Saver Mode",
    "global/screen-saver-mode/screen-saver-on": "Screen saver",
    "global/screen-saver-mode/screen-saver-wait-s": "Screen saver wait",
    "global/screen-saver-mode/power-off-on": "Power off displays",
    "global/screen-saver-mode/power-off-wait-s": "Power off wait",
    "global/screen-saver-mode/hold-fullscreen": "Hold off during full-screen programs",
    "global/screen-saver-mode/hold-controller": (
        "Hold off while a game controller is in use"
    ),
    "global/screen-saver-mode/controller-movement-pct": "Movement needed",
    "global/screen-saver-mode/controller-hold-min": "Hold for",
    "global/screen-saver-mode/devices": "Saved Devices list",
    "global/screen-saver-mode/wake-pc": "Wake PC list",
    "global/vjoy/keep-alive": "Keep vJoy devices awake",
    "global/control/allow-other-programs": "Allow control from other programs",
}


def entry_title(name: str, key: str = "") -> str:
    """An option's name as Options shows it ("01-chip-text" -> "Chip text").
    key ("section/group/name", for History): a name Options shows in more
    than one group gets its group's title first ("Tempo duration")."""
    if key in KEY_TITLES:
        return KEY_TITLES[key]
    shown = re.sub(r"^[0-9]+-", "", name)
    if shown in ENTRY_TITLES:
        title = ENTRY_TITLES[shown]
    else:
        title = re.sub(r"[_-]+", " ", shown).capitalize()
    group = _repeated_name_group(key) if key else ""
    if group:
        # "Duration" -> "Tempo duration"; "UI scale" keeps its capitals.
        if not title[:2].isupper():
            title = title[:1].lower() + title[1:]
        title = f"{group} {title}"
    return title


def _repeated_name_group(key: str) -> str:
    """The Options group title of a setting whose name repeats in LAYOUT
    (Double Tap, Smart Toggle and Tempo each have a "duration"), else ""."""
    parts = tuple(str(key).split("/", 2))
    if len(parts) != 3:
        return ""
    names = [k[2] for _s, groups in LAYOUT for _g, keys in groups for k in keys]
    if names.count(parts[2]) < 2:
        return ""
    for _section, groups in LAYOUT:
        for group, keys in groups:
            if parts in keys:
                return group
    return ""


def group_title(name: str) -> str:
    """A group's heading as Options shows it ("colours" -> "Colors")."""
    return str(GROUP_TITLES.get(name, name)).capitalize()


# Group order inside a section; others follow by name.
GROUP_ORDER = {
    "general": 0,
    "files": 1,
    "input-names": 2,
    # Device Mapping Editor (gremlin/ui/device_map_options.py)
    "labels": 10,
    "editing": 11,
    "right-click": 12,
    "recovery": 13,
    "view": 14,
    "export": 15,
    "colours": 16,
    "library": 17,
}


# What JavaScript's String.trim() removes.
_JS_SPACE = (
    " \t\n\v\f\r\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007"
    "\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff"
)


def js_trim(text: str) -> str:
    return text.strip(_JS_SPACE)


def shown_setting(key: tuple[str, str, str]) -> Any:  # noqa: ANN401
    """A setting's value as Options shows it: a live value's reader (Start
    with Windows), a choice in its shown words, a folder as text."""
    section, group, name = key
    cfg = gremlin.config.Configuration()
    if key in LIVE_VALUES:
        return LIVE_VALUES[key][0]()
    value = cfg.value(section, group, name)
    if cfg.data_type(section, group, name) == PropertyType.Path:
        value = path_text(key, value)
    return shown_choice(key, value)


def path_text(key: tuple[str, str, str], value: Any) -> str:  # noqa: ANN401
    """A path setting as text; a file row with no file chosen shows empty,
    not Path("")'s "." (a folder's "." stays: its row reads it)."""
    text = str(value)
    if text == ".":
        props = gremlin.config.Configuration().get(*key, "properties") or {}
        if not props.get("is_folder", False):
            return ""
    return text


def change_setting(key: tuple[str, str, str], value: Any) -> bool:  # noqa: ANN401
    """Changes a setting as its Options row does (the row and the control
    API both come here): a choice in its shown words is stored as stored,
    a live value goes through its writer first. False when not changed
    (the writer refused; Options shows the real value again)."""
    section, group, name = key
    cfg = gremlin.config.Configuration()
    if cfg.data_type(section, group, name) == PropertyType.Path:
        value = Path(value)
    value = stored_choice(key, value)
    live = LIVE_VALUES.get(key)
    if live is not None and not live[1](value):
        note = LIVE_NOTES.get(key)
        if note is None or note() is None:
            logging.getLogger("system").warning(
                f"Options: {entry_title(name)} was not changed; the "
                "switch shows Windows' setting again"
            )
        return False
    cfg.set(section, group, name, value)
    signal.configChanged.emit()
    return True
