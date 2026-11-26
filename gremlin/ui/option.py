# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import copy
import logging
import re
from pathlib import Path
from typing import (
    Any,
    cast,
)

from PySide6 import QtCore

import gremlin.config
import gremlin.ui.type_aliases as ta
from gremlin.common import SingletonMetaclass
from gremlin.error import (
    GremlinError,
    MissingImplementationError,
)
from gremlin.signal import signal
from gremlin.tts import TTSManager
from gremlin.types import PropertyType

QML_IMPORT_NAME = "Gremlin.Config"
QML_IMPORT_MAJOR_VERSION = 1

# Titles for entries whose key does not read well as a title; any other
# entry shows its key with spaces ("zoom-speed" -> "Zoom speed").
_ENTRY_TITLES = {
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
    "plugin-directory": "Plugins folder",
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
# page, so nothing disappears; _HIDDEN lists the ones that must not show.
_LAYOUT: list[tuple[str, list[tuple[str, list[tuple[str, str, str]]]]]] = [
    ("General", [
        ("Startup and Tray", [
            ("global", "general", "check-for-updates"),
            ("global", "general", "minimize-to-tray"),
            ("global", "general", "start-with-windows"),
            # Only a pointer: the switch is in the HidHide window (02 Q16).
            ("global", "general", "hidhide-start"),
        ]),
        ("Devices", [
            ("global", "general", "device-change-behavior"),
            ("global", "general", "refresh-axis-on-activation"),
            ("global", "general", "refresh-axis-on-mode-change"),
        ]),
        # Off at first: for older vJoy versions only (06 S54).
        ("vJoy", [("global", "vjoy", "keep-alive")]),
        # Off at first; only the user changes it (gremlin/control_api.py).
        ("Control", [("global", "control", "allow-other-programs")]),
        ("Diagnostics", [
            ("global", "general", "debug"),
            ("global", "general", "log-when-not-responding"),
        ]),
        ("History", [
            ("global", "history", "keep-days"),
            ("global", "history", "max-megabytes"),
        ]),
    ]),
    ("Interface", [
        ("Display", [
            ("ui", "general", "dark-mode"),
            ("ui", "general", "ui-scale"),
            ("ui", "general", "disable-windows-scaling"),
        ]),
        ("Inputs", [
            ("ui", "general", "display-mode"),
            ("ui", "general", "input-highlighting"),
        ]),
    ]),
    ("Actions", [
        ("Add Action Menu", [("action", "general", "action-list")]),
        ("Macro", [("action", "macro", "default-delay")]),
        ("Change Mode", [("action", "change-mode", "resolution-mode")]),
        ("Double Tap", [("action", "double-tap", "duration")]),
        ("Smart Toggle", [("action", "smart-toggle", "duration")]),
        ("Tempo", [("action", "tempo", "duration")]),
        ("Axis Delta", [("action", "axis-delta", "threshold")]),
        ("Play Sound", [("action", "play-sound", "playback-mode")]),
        ("Text to Speech", [("action", "text-to-speech", "voice-selection")]),
    ]),
    ("Profiles", [
        ("Auto-load", [
            ("profile", "automation", "enable-auto-loading"),
            ("profile", "automation", "auto-loading"),
            ("profile", "automation", "no-profile-action"),
            ("profile", "automation", "default-profile"),
        ]),
    ]),
    ("Home", [
        ("Cards", [
            ("display", "status", "compact-view"),
            ("display", "status", "show-stubs"),
            ("display", "status", "reset-card-sizes"),
        ]),
    ]),
    ("OSC", [
        # OSC's settings are in its own file, edited in OSC › Module Setup
        # (D-09-OSC-FILE point 4); Options only points there.
        ("", [("osc", "connection", "module-setup")]),
    ]),
    ("Folders", [
        # Each folder its own untitled card, the page showing between them.
        ("", [("global", "files", "data-folder")]),
        ("", [("global", "files", "profiles-folder")]),
        ("", [("global", "files", "modules-folder")]),
        ("", [("global", "files", "scripts-folder")]),
        ("", [("global", "files", "export-folder")]),
        ("", [("global", "files", "logs-folder")]),
        ("", [("global", "files", "history-folder")]),
        ("", [("global", "files", "plugin-directory")]),
    ]),
]

# Choices shown in other words than they are stored (the stored value never
# changes, so saved settings keep working): Device change behavior's
# "Disable" is Stop (glossary Run / Stop; 02 Q2).
_SHOWN_CHOICES: dict[tuple[str, str, str], dict[str, str]] = {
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
_ENABLED_WHEN: dict[tuple[str, str, str], tuple[tuple[str, str, str], Any]] = {
    ("profile", "automation", "default-profile"): (
        ("profile", "automation", "no-profile-action"), "default",
    ),
}

# File rows whose chooser remembers its own kind's folder
# (gremlin/ui/folder_memory.py KINDS); the others use "other".
_PICKER_KINDS: dict[tuple[str, str, str], str] = {
    ("profile", "automation", "default-profile"): "profile",
}


def setting_enabled(key: tuple[str, str, str]) -> bool:
    """False while the row's setting has no effect (_ENABLED_WHEN)."""
    rule = _ENABLED_WHEN.get(key)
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


_LIVE_NOTES: dict[tuple[str, str, str], Any] = {
    ("global", "general", "start-with-windows"): _start_with_windows_note,
}

_LIVE_VALUES: dict[tuple[str, str, str], tuple[Any, Any]] = {
    ("global", "general", "start-with-windows"): (
        _start_with_windows_read, _start_with_windows_write,
    ),
}


def shown_choice(key: tuple[str, str, str], stored: Any) -> Any:  # noqa: ANN401
    """A Selection setting's stored value as Options shows it."""
    if not isinstance(stored, str):
        return stored
    return _SHOWN_CHOICES.get(key, {}).get(stored, stored)


def stored_choice(key: tuple[str, str, str], shown: Any) -> Any:  # noqa: ANN401
    """The stored value of a Selection setting's choice as Options shows it."""
    for stored, text in _SHOWN_CHOICES.get(key, {}).items():
        if shown == text:
            return stored
    return shown


# Stored values that are not settings to show: the Action list's raw data,
# and HidHide's Automatically Start (switched in the HidHide window only,
# 02 Q16; still stored, and History still records it).
_HIDDEN = {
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
_OWN_WINDOW = {"device-mapping-editor"}

# Which sidebar section an unplaced setting's stored section belongs to.
_HOME_OF = {
    "global": "General", "ui": "Interface", "action": "Actions",
    "profile": "Profiles", "display": "Home", "osc": "OSC",
}


def _shown_keys() -> list[tuple[str, str, str]]:
    """Every setting that can show in an Options window, from the registry."""
    cfg = gremlin.config.Configuration()
    option = MetaConfigOption()
    keys: set[tuple[str, str, str]] = set()
    for section in set(cfg.sections() + option.sections()):
        for group in set(cfg.groups(section) + option.groups(section)):
            names = cfg.entries(section, group) + option.entries(section, group)
            for name in set(names):
                keys.add((section, group, name))
    return sorted(keys - _HIDDEN)


def main_layout() -> list[tuple[str, list[tuple[str, list[tuple[str, str, str]]]]]]:
    """The main Options window's sections, groups and settings: _LAYOUT, plus
    any registered setting it does not place (under "Other"), minus settings
    that are not registered here (an option module not loaded)."""
    available = set(_shown_keys())
    placed = {key for _s, groups in _LAYOUT for _g, keys in groups for key in keys}
    out = []
    for title, groups in _LAYOUT:
        shown = [(g, [k for k in keys if k in available]) for g, keys in groups]
        extra = sorted(
            key for key in available - placed
            if key[0] not in _OWN_WINDOW and _HOME_OF.get(key[0], "General") == title
        )
        if extra:
            shown.append(("Other", extra))
        shown = [(g, keys) for g, keys in shown if keys]
        if shown:
            out.append((title, shown))
    return out

# Headings for groups whose stored key is spelled differently (glossary: US).
_GROUP_TITLES = {
    "colours": "colors",
    "recovery": "recovery copies",
    "right-click": "right-click menu",
}

# Names that are only right for one group, by their full key
# ("section/group/name"): Screen Saver Mode's settings are named as its
# window shows them (12 S10), without claiming "enabled" or "action" for
# every group.
_KEY_TITLES = {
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
    if key in _KEY_TITLES:
        return _KEY_TITLES[key]
    shown = re.sub(r"^[0-9]+-", "", name)
    if shown in _ENTRY_TITLES:
        title = _ENTRY_TITLES[shown]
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
    """The Options group title of a setting whose name repeats in _LAYOUT
    (Double Tap, Smart Toggle and Tempo each have a "duration"), else ""."""
    parts = tuple(str(key).split("/", 2))
    if len(parts) != 3:
        return ""
    names = [k[2] for _s, groups in _LAYOUT for _g, keys in groups for k in keys]
    if names.count(parts[2]) < 2:
        return ""
    for _section, groups in _LAYOUT:
        for group, keys in groups:
            if parts in keys:
                return group
    return ""


def group_title(name: str) -> str:
    """A group's heading as Options shows it ("colours" -> "Colors")."""
    return str(_GROUP_TITLES.get(name, name)).capitalize()

# Group order inside a section; others follow by name.
_GROUP_ORDER = {
    "general": 0, "files": 1, "input-names": 2,
    # Device Mapping Editor (gremlin/ui/device_map_options.py)
    "labels": 10, "editing": 11, "right-click": 12, "recovery": 13, "view": 14,
    "export": 15, "colours": 16, "library": 17,
}


# What JavaScript's String.trim() removes.
_JS_SPACE = (
    " \t\n\v\f\r\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007"
    "\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff"
)


def _js_trim(text: str) -> str:
    return text.strip(_JS_SPACE)


def shown_setting(key: tuple[str, str, str]) -> Any:  # noqa: ANN401
    """A setting's value as Options shows it: a live value's reader (Start
    with Windows), a choice in its shown words, a folder as text."""
    section, group, name = key
    cfg = gremlin.config.Configuration()
    if key in _LIVE_VALUES:
        return _LIVE_VALUES[key][0]()
    value = cfg.value(section, group, name)
    if cfg.data_type(section, group, name) == PropertyType.Path:
        value = _path_text(key, value)
    return shown_choice(key, value)


def _path_text(key: tuple[str, str, str], value: Any) -> str:  # noqa: ANN401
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
    live = _LIVE_VALUES.get(key)
    if live is not None and not live[1](value):
        note = _LIVE_NOTES.get(key)
        if note is None or note() is None:
            logging.getLogger("system").warning(
                f"Options: {entry_title(name)} was not changed; the "
                "switch shows Windows' setting again"
            )
        return False
    cfg.set(section, group, name, value)
    signal.configChanged.emit()
    return True


@ta.QmlElement
class ConfigSectionModel(QtCore.QAbstractListModel):
    """The sections the Options window lists (main_layout()), each with its
    groups."""

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"name"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"groupModel"),
    }

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._main_sections: list[tuple[str, list | None]] | None = None
        self._group_models: dict[int, ConfigGroupModel] = {}

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._sections())

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> ConfigGroupModel | str | None:
        if role not in self.roles:
            return None
        sections = self._sections()
        if index.row() >= len(sections):
            return None
        title, groups = sections[index.row()]
        match cast(str, self.roles[role]):
            case "name":
                return title
            case "groupModel":
                # One per row, owned by this model: Qt asks again and again,
                # and a parentless model handed to QML is never freed.
                model = self._group_models.get(index.row())
                if model is None:
                    model = ConfigGroupModel("", self, groups=groups)
                    self._group_models[index.row()] = model
                return model
        return None

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    @QtCore.Slot(str, result=list)
    def matchingSections(self, text: str) -> list[int]:  # noqa: N802 (QML)
        """Rows of the sections with a setting the search text finds, matched
        as ConfigGroup.matches does, from the models alone (no QML built)."""
        needle = _js_trim(text).lower()
        if not needle:
            return []
        return [
            row
            for row, (_title, groups) in enumerate(self._sections())
            if ConfigGroupModel("", groups=groups).matches(needle)
        ]

    def _settings(self) -> list[tuple[int, str, str, str]]:
        """(section row, group title, on-screen label, History-style label)
        of every setting, in page order."""
        name_role = QtCore.Qt.ItemDataRole.UserRole + 5
        out = []
        for row, (_title, groups) in enumerate(self._sections()):
            group_model = ConfigGroupModel("", groups=groups)
            for title, keys, stored in group_model._combined_groups():
                entries = ConfigEntryModel("", stored, keys=keys)
                for index, key in enumerate(entries._keys):
                    label = str(entries.data(entries.index(index), name_role) or "")
                    if label:
                        full = entry_title(key[2], "/".join(key))
                        out.append((row, title, label, full))
        return out

    @QtCore.Slot(result=list)
    def settingLabels(self) -> list[str]:  # noqa: N802 (QML)
        """Every setting's on-screen label, once each, in page order (Help's
        show:option/<label> links)."""
        labels: list[str] = []
        for _row, _group, label, _full in self._settings():
            if label not in labels:
                labels.append(label)
        return labels

    @QtCore.Slot(str, result=list)
    def findSetting(self, label: str) -> list:  # noqa: N802 (QML)
        """[section row, group title, on-screen label] of the setting with
        this label (any case; a repeated label such as "Duration" also by its
        group's name, "Tempo duration"), else []."""
        needle = _js_trim(label).lower()
        if not needle:
            return []
        settings = self._settings()
        for row, group, shown, _full in settings:
            if shown.lower() == needle:
                return [row, group, shown]
        for row, group, shown, full in settings:
            if full.lower() == needle:
                return [row, group, shown]
        return []

    def _sections(self) -> list[tuple[str, list | None]]:
        # main_layout() walks the whole registry; Qt asks for the sections
        # many times while the window opens, so build it once per model. A
        # new model is made each time an Options window opens.
        if self._main_sections is None:
            self._main_sections = [
                (title, groups) for title, groups in main_layout()
            ]
        return self._main_sections


@ta.QmlElement
class ConfigGroupModel(QtCore.QAbstractListModel):
    """The groups of one Options page. With groups given, they are display
    groups of (title, keys); otherwise the stored groups of the section."""

    changed = QtCore.Signal()

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"groupName"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"entryModel"),
    }

    def __init__(
        self,
        section: str,
        parent: ta.OQO = None,
        groups: list[tuple[str, list[tuple[str, str, str]]]] | None = None,
    ) -> None:
        super().__init__(parent)

        self._config = gremlin.config.Configuration()
        self._option = MetaConfigOption()
        self._section_name = section
        self._groups = groups
        self._entry_models: dict[tuple, ConfigEntryModel] = {}

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._combined_groups())

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> ConfigEntryModel | str | None:
        groups = self._combined_groups()
        if index.row() >= len(groups):
            return None

        title, keys, stored = groups[index.row()]
        match cast(str, self.roles[role]):
            case "entryModel":
                # One per group, owned by this model (see groupModel).
                # Untitled groups (Folders) differ only by their keys.
                cache_key = (title, stored, tuple(keys) if keys else None)
                model = self._entry_models.get(cache_key)
                if model is None:
                    model = ConfigEntryModel(
                        self._section_name, stored, self, keys=keys
                    )
                    self._entry_models[cache_key] = model
                return model
            case "groupName":
                return title
            case _:
                return None

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    def matches(self, needle: str) -> bool:
        """Some row of some group contains needle (trimmed, lower case)."""
        name_role = QtCore.Qt.ItemDataRole.UserRole + 5
        text_role = QtCore.Qt.ItemDataRole.UserRole + 3
        for title, keys, stored in self._combined_groups():
            # As ConfigGroup.qml: "Other" only gathers, so its title never counts.
            heading = "" if title == "Other" else title
            entries = ConfigEntryModel(self._section_name, stored, keys=keys)
            for row in range(entries.rowCount()):
                ix = entries.index(row)
                name = entries.data(ix, name_role) or ""
                try:
                    text = entries.data(ix, text_role) or ""
                except KeyError:
                    # A stored setting without a description: the page
                    # shows none either.
                    text = ""
                if needle in f"{heading} {name} {text}".lower():
                    return True
        return False

    def _combined_groups(
        self,
    ) -> list[tuple[str, list[tuple[str, str, str]] | None, str]]:
        """(heading, keys or None, stored group name) for each group."""
        if self._groups is not None:
            return [(title, keys, title) for title, keys in self._groups]
        names = set(
            self._config.groups(self._section_name)
            + self._option.groups(self._section_name)
        )
        ordered = sorted(names, key=lambda name: (_GROUP_ORDER.get(name, 50), name))
        # Shown as the group's heading; the stored key itself never changes.
        return [
            (str(_GROUP_TITLES.get(name, name)), None, str(name)) for name in ordered
        ]


@ta.QmlElement
class ConfigEntryModel(QtCore.QAbstractListModel):
    """The settings of one Options group. With keys given, exactly those
    (section, group, name) settings in that order; otherwise every setting
    stored in the section's group."""

    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"data_type"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"value"),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray(b"description"),
        QtCore.Qt.ItemDataRole.UserRole + 4: QtCore.QByteArray(b"properties"),
        QtCore.Qt.ItemDataRole.UserRole + 5: QtCore.QByteArray(b"name"),
        # False while the setting has no effect (_ENABLED_WHEN).
        QtCore.Qt.ItemDataRole.UserRole + 6: QtCore.QByteArray(b"enabled"),
    }

    def __init__(
        self,
        section: str,
        group: str,
        parent: ta.OQO = None,
        keys: list[tuple[str, str, str]] | None = None,
    ) -> None:
        super().__init__(parent)

        self._config = gremlin.config.Configuration()
        self._option = MetaConfigOption()
        self._section_name = section
        self._group_name = group
        if keys is None:
            stored = set(
                self._config.entries(section, group)
                + self._option.entries(section, group)
            )
            keys = [(section, group, name) for name in sorted(stored)]
        self._keys = [key for key in keys if key not in _HIDDEN]

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._keys)

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> Any:  # noqa: ANN401  (a value, its text or its properties)
        if (
            not index.isValid()
            or index.row() >= len(self._keys)
            or role not in self.roles
        ):
            return None
        section, group, name = self._keys[index.row()]
        role_name = bytes(self.roles[role].data()).decode()
        if role_name == "name":
            return entry_title(name)
        if role_name == "enabled":
            return setting_enabled((section, group, name))
        value = None
        # A custom widget wins over a stored value of the same name.
        if name in self._option.entries(section, group):
            match role_name:
                case "description":
                    value = self._option.description(section, group, name)
                case "value":
                    value = self._option.qml_widget(section, group, name)().qml_path
                case "data_type":
                    value = "meta_option"
        elif self._config.exists(section, group, name):
            key = (section, group, name)
            value = self._config.get(section, group, name, role_name)
            if role_name == "description" and key in _LIVE_NOTES:
                value = _LIVE_NOTES[key]() or value
            elif role_name == "value" and key in _LIVE_VALUES:
                value = _LIVE_VALUES[key][0]()
            elif role_name == "value":
                if self._config.data_type(section, group, name) == PropertyType.Path:
                    value = _path_text(key, value)
                value = shown_choice(key, value)
            elif role_name == "properties" and key in _SHOWN_CHOICES:
                value = dict(value)
                value["valid_options"] = [
                    shown_choice(key, v) for v in value.get("valid_options", [])
                ]
            elif role_name == "properties" and key in _PICKER_KINDS:
                value = dict(value)
                value["picker_kind"] = _PICKER_KINDS[key]
            if isinstance(value, PropertyType):
                value = PropertyType.to_string(value)
        return value

    def setData(
        self,
        index: ta.ModelIndex,
        value: Any,  # noqa: ANN401  (a switch's bool, a field's text)
        role: int = QtCore.Qt.ItemDataRole.EditRole,
    ) -> bool:
        if not index.isValid() or index.row() >= len(self._keys):
            return False
        section, group, name = self._keys[index.row()]
        if not self._config.exists(section, group, name):
            raise GremlinError(
                f"Cannot set data for non-config entry {section}.{group}.{name}"
            )
        if self.roles[role] == "value":
            done = change_setting((section, group, name), value)
            self.dataChanged.emit(index, index, [role])
            # Rows that depend on this one turn usable or greyed out.
            enabled_role = QtCore.Qt.ItemDataRole.UserRole + 6
            for row, key in enumerate(self._keys):
                rule = _ENABLED_WHEN.get(key)
                if rule is not None and rule[0] == (section, group, name):
                    dependent = self.index(row, 0)
                    self.dataChanged.emit(dependent, dependent, [enabled_role])
            return done
        return False

    def flags(self, index: ta.ModelIndex) -> QtCore.Qt.ItemFlag:
        return super().flags(index) | QtCore.Qt.ItemFlag.ItemIsEditable

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles


class BaseMetaConfigOptionWidget:
    @property
    def qml_path(self) -> str:
        return self._qml_path()

    def _qml_path(self) -> str:
        raise MissingImplementationError(
            "BaseMetaConfigOptionWidget: Subclasses must implement the "
            + "qml_path method."
        )


@ta.QmlElement
class ActionSequenceOrdering(QtCore.QAbstractListModel, BaseMetaConfigOptionWidget):
    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"name"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"visible"),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray(b"index"),
    }

    def __init__(self, parent: ta.OQO = None) -> None:
        QtCore.QAbstractListModel.__init__(self, parent)
        BaseMetaConfigOptionWidget.__init__(self)

        self._config = gremlin.config.Configuration()
        self._cfg_key = ["action", "general", "action-priorities"]

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._config.value(*self._cfg_key))

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> bool | int | str:
        if role not in self.roles:
            raise GremlinError("Invalid role encountered")

        data = self._config.value(*self._cfg_key)[index.row()]
        match cast(str, self.roles[role]):
            case "name":
                return data[0]
            case "visible":
                return data[1]
            case "index":
                return index.row()
            case _:
                raise GremlinError(f"Unknown role name {role}")

    def setData(
        self,
        index: ta.ModelIndex,
        value: bool,
        role: int = QtCore.Qt.ItemDataRole.EditRole,
    ) -> bool:
        # A copy: editing the stored list in place would defeat set()'s
        # "changed?" check and save every time.
        data = copy.deepcopy(self._config.value(*self._cfg_key))
        match cast(str, self.roles[role]):
            case "visible":
                data[index.row()][1] = value
                self._config.set(*self._cfg_key, data)
                self.dataChanged.emit(index, index, [role])
                return True
            case "index":
                return False
            case _:
                return False

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    @QtCore.Slot(int, int)
    def move(self, source_index: int, target_index: int) -> None:
        """Moves the row to sit just before target_index (as shown before the move)."""
        if source_index < target_index:
            # The rows below the source shift up once it is taken out.
            target_index -= 1
        if source_index == target_index:
            return
        self.layoutAboutToBeChanged.emit()
        # A copy: editing the stored list in place would defeat set()'s
        # "changed?" check and save every time.
        data = copy.deepcopy(self._config.value(*self._cfg_key))
        item = data.pop(source_index)
        data.insert(target_index, item)
        self._config.set(*self._cfg_key, data)
        self.layoutChanged.emit()

    @QtCore.Slot(int, bool)
    def setShown(self, row: int, shown: bool) -> None:
        """Offers the action in the Add Action menu, or not."""
        self.setData(self.index(row, 0), shown, QtCore.Qt.ItemDataRole.UserRole + 2)

    @QtCore.Slot("QVariantList", int, int)
    def moveAmong(self, rows: list, source: int, before: int) -> None:
        """Reorders one kind of action among its own rows: source goes just
        before the row before (-1: after the last). Every other action keeps
        its place, so the order across kinds (the first three are the quick
        adds in an action's menu) stays as it was."""
        rows = [int(r) for r in rows]
        if source not in rows or source == before:
            return
        order = [r for r in rows if r != source]
        order.insert(order.index(before) if before in order else len(order), source)
        if order == rows:
            return
        self.layoutAboutToBeChanged.emit()
        # A copy: editing the stored list in place would defeat set()'s
        # "changed?" check and save every time.
        data = copy.deepcopy(self._config.value(*self._cfg_key))
        items = [data[r] for r in order]
        for slot, item in zip(rows, items):
            data[slot] = item
        self._config.set(*self._cfg_key, data)
        self.layoutChanged.emit()

    @QtCore.Slot()
    def resetDefaults(self) -> None:
        """The order and choice a new install starts with: Map to vJoy, Macro
        and Response Curve first, the rest by name, every one offered."""
        first = ["Map to vJoy", "Macro", "Response Curve"]
        names = [name for name, _shown in self._config.value(*self._cfg_key)]
        rest = sorted(n for n in names if n not in first)
        ordered = [n for n in first if n in names] + rest
        self.beginResetModel()
        self._config.set(*self._cfg_key, [[name, True] for name in ordered])
        self.endResetModel()

    def _qml_path(self) -> str:
        return (
            "file:///" + QtCore.QFile("qml:OptionActionSequenceOrdering.qml").fileName()
        )


@ta.QmlElement
class ProfileAutoLoadingModel(QtCore.QAbstractListModel, BaseMetaConfigOptionWidget):
    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"profile"),
        QtCore.Qt.ItemDataRole.UserRole + 2: QtCore.QByteArray(b"executable"),
        QtCore.Qt.ItemDataRole.UserRole + 3: QtCore.QByteArray(b"isEnabled"),
    }

    def __init__(self, parent: ta.OQO = None) -> None:
        QtCore.QAbstractListModel.__init__(self, parent)
        BaseMetaConfigOptionWidget.__init__(self)

        self._config = gremlin.config.Configuration()
        self._cfg_key = ["profile", "automation", "entries-auto-loading"]

    @QtCore.Slot()
    def newEntry(self) -> None:
        """Creates a new empty auto-load entry."""
        self.beginInsertRows(QtCore.QModelIndex(), self.rowCount(), self.rowCount())
        # A copy: editing the stored list in place would defeat set()'s
        # "changed?" check and save every time.
        data = copy.deepcopy(self._config.value(*self._cfg_key))
        data.append(["", "", False])
        self._config.set(*self._cfg_key, data)
        self.endInsertRows()

    @QtCore.Slot(int)
    def removeEntry(self, index: int) -> None:
        self.beginRemoveRows(QtCore.QModelIndex(), index, index)
        # A copy: editing the stored list in place would defeat set()'s
        # "changed?" check and save every time.
        data = copy.deepcopy(self._config.value(*self._cfg_key))
        del data[index]
        self._config.set(*self._cfg_key, data)
        self.endRemoveRows()

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._config.value(*self._cfg_key))

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> bool | str:
        data = self._config.value(*self._cfg_key)[index.row()]
        match cast(str, self.roles[role]):
            case "profile":
                return data[0]
            case "executable":
                return data[1]
            case "isEnabled":
                return data[2]
            case _:
                raise GremlinError(f"Unknown role name {role}")

    def setData(
        self,
        index: ta.ModelIndex,
        value: bool | str,
        role: int = QtCore.Qt.ItemDataRole.EditRole,
    ) -> bool:
        # A copy: editing the stored list in place would defeat set()'s
        # "changed?" check and save every time.
        data = copy.deepcopy(self._config.value(*self._cfg_key))
        match cast(str, self.roles[role]):
            case "profile":
                data[index.row()][0] = value
                self._config.set(*self._cfg_key, data)
                return True
            case "executable":
                data[index.row()][1] = value
                self._config.set(*self._cfg_key, data)
                return True
            case "isEnabled":
                data[index.row()][2] = value
                self._config.set(*self._cfg_key, data)
                return True
            case _:
                return False

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionProfileAutoLoading.qml").fileName()


_DEFAULT_VOICE = "(default)"


@ta.QmlElement
class TTSVoiceSelectionModel(QtCore.QAbstractListModel, BaseMetaConfigOptionWidget):
    roles = {
        QtCore.Qt.ItemDataRole.UserRole + 1: QtCore.QByteArray(b"name"),
    }

    currentIndexChanged = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        QtCore.QAbstractListModel.__init__(self, parent)
        BaseMetaConfigOptionWidget.__init__(self)

        TTSManager().prepare_engine()
        # Row 0 is the system's default voice: shown when none is saved or
        # the saved one is no longer installed (09 Q12, S59).
        self._voices = [_DEFAULT_VOICE] + [
            voice.name() for voice in TTSManager().available_voices()
        ]
        self._config = gremlin.config.Configuration()
        self._cfg_key = ["action", "text-to-speech", "voice"]

    def rowCount(self, parent: ta.ModelIndex = QtCore.QModelIndex()) -> int:
        return len(self._voices)

    def data(
        self, index: ta.ModelIndex, role: int = QtCore.Qt.ItemDataRole.DisplayRole
    ) -> str | None:
        if role == QtCore.Qt.ItemDataRole.UserRole + 1:
            return self._voices[index.row()]
        return None

    def roleNames(self) -> dict[int, QtCore.QByteArray]:
        return self.roles

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionTTSVoiceSelection.qml").fileName()

    def _get_current_index(self) -> int:
        saved = self._config.value(*self._cfg_key)
        if saved and saved in self._voices[1:]:
            return self._voices.index(saved, 1)
        return 0

    def _set_current_index(self, index: int) -> None:
        if not (0 <= index < len(self._voices)):
            return
        name = self._voices[index] if index > 0 else ""
        self._config.set(*self._cfg_key, name)
        TTSManager().update_voice(name)
        self.currentIndexChanged.emit()

    currentIndex = QtCore.Property(
        int,
        fget=_get_current_index,
        fset=_set_current_index,
        notify=currentIndexChanged,
    )


class OptionPointer(BaseMetaConfigOptionWidget):
    """An Options row that only explains where a setting lives: its text is
    the description, no control."""

    def _qml_path(self) -> str:
        return ""


class MetaConfigOption(metaclass=SingletonMetaclass):
    def __init__(self) -> None:
        self._options = {}

    def count(self) -> int:
        return len(self._options)

    def register(
        self,
        section: str,
        group: str,
        name: str,
        description: str,
        qml_widget: type[BaseMetaConfigOptionWidget],
    ) -> None:
        key = (section, group, name)
        if key in self._options:
            logging.getLogger("system").warning(
                f"Option {section}.{group}.{name} already registered."
            )
            return

        self._options[key] = {"description": description, "qml_widget": qml_widget}

    def sections(self) -> list[str]:
        return list(set(section for section, _, _ in self._options.keys()))

    def groups(self, section: str) -> list[str]:
        return list(
            set(group for sec, group, _ in self._options.keys() if sec == section)
        )

    def entries(self, section: str, group: str) -> list[str]:
        return list(
            name
            for sec, grp, name in self._options.keys()
            if sec == section and grp == group
        )

    def qml_widget(
        self, section: str, group: str, name: str
    ) -> type[BaseMetaConfigOptionWidget]:
        return cast(
            type[BaseMetaConfigOptionWidget],
            self._retrieve_value(section, group, name, "qml_widget"),
        )

    def description(self, section: str, group: str, name: str) -> str | None:
        return cast(str, self._retrieve_value(section, group, name, "description"))

    def _retrieve_value(
        self, section: str, group: str, name: str, entry: str
    ) -> str | type[BaseMetaConfigOptionWidget]:
        key = (section, group, name)
        if key not in self._options:
            raise GremlinError(f"No option with key {key} exists.")

        match entry:
            case "description":
                return self._options[key]["description"]
            case "qml_widget":
                return self._options[key]["qml_widget"]
            case _:
                raise GremlinError(f"Unknown entry '{entry}' requested.")


MetaConfigOption().register(
    "action",
    "general",
    "action-list",
    "Choose which actions the Add Action menu offers. Drag one by its handle "
    "to change its place among its kind.",
    ActionSequenceOrdering,
)

MetaConfigOption().register(
    "profile",
    "automation",
    "auto-loading",
    "Each program and the profile it loads. A program's path can be typed "
    "by hand, or written as a regular expression to match several.",
    ProfileAutoLoadingModel,
)

MetaConfigOption().register(
    "action",
    "text-to-speech",
    "voice-selection",
    "Voices available for use with Text to Speech actions.",
    TTSVoiceSelectionModel,
)

MetaConfigOption().register(
    "global",
    "general",
    "hidhide-start",
    "To turn HidHide on each time the program starts, use Automatically "
    "Start in Tools → Device Setup → HidHide.",
    OptionPointer,
)

import gremlin.ui.ui_scale_option  # noqa: F401
import gremlin.ui.windows_scale_option  # noqa: F401
