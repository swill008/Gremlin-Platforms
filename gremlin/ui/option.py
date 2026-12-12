# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
from typing import (
    Any,
    cast,
)

from PySide6 import QtCore

import gremlin.config
from gremlin import process_monitor, settings_layout
from gremlin.common import SingletonMetaclass
from gremlin.error import (
    GremlinError,
    MissingImplementationError,
)
from gremlin.settings_layout import (
    ENABLED_WHEN,
    GROUP_ORDER,
    GROUP_TITLES,
    HIDDEN,
    LIVE_NOTES,
    LIVE_VALUES,
    PICKER_KINDS,
    SHOWN_CHOICES,
    change_setting,
    entry_title,
    js_trim,
    main_layout,
    path_text,
    setting_enabled,
    shown_choice,
)
from gremlin.tts import TTSManager
from gremlin.types import PropertyType

QML_IMPORT_NAME = "Gremlin.Config"
QML_IMPORT_MAJOR_VERSION = 1


class OptionsWindowBackend:
    """The Options window's data for the Rust list models (ConfigSectionModel,
    ConfigGroupModel, ConfigEntryModel, ActionSequenceOrdering,
    ProfileAutoLoadingModel, TTSVoiceSelectionModel, ProcessListModel;
    native/crates/ui options_window.rs). The models hold the rules; the
    settings stay in Configuration and the option registry, the voices in
    TTSManager and the processes in process_monitor, so this one object reads
    and writes them. Installed by gremlin.ui.rust_install."""

    ACTION_KEY = ("action", "general", "action-priorities")
    AUTO_LOADING_KEY = ("profile", "automation", "entries-auto-loading")
    VOICE_KEY = ("action", "text-to-speech", "voice")

    # The live singletons, asked each time: a test (or a restore) may replace
    # them while this one object stays installed.
    @property
    def _config(self) -> gremlin.config.Configuration:
        return gremlin.config.Configuration()

    @property
    def _option(self) -> MetaConfigOption:
        return MetaConfigOption()

    # The sections, groups and settings.

    def sections(self) -> list[tuple[str, list | None]]:
        """The sections the Options window lists (main_layout()), each with its
        display groups; the Rust model asks once per model (a new model is made
        each time an Options window opens)."""
        return [(title, groups) for title, groups in main_layout()]

    def group_rows(
        self, section: str, groups: list[tuple[str, list[tuple[str, str, str]]]] | None
    ) -> list[tuple[str, list | None, str]]:
        """(heading, keys or None, stored group name) for each group. With
        groups given, they are display groups of (title, keys); otherwise the
        stored groups of the section."""
        if groups is not None:
            return [(title, keys, title) for title, keys in groups]
        names = set(self._config.groups(section) + self._option.groups(section))
        ordered = sorted(names, key=lambda name: (GROUP_ORDER.get(name, 50), name))
        # Shown as the group's heading; the stored key itself never changes.
        return [
            (str(GROUP_TITLES.get(name, name)), None, str(name)) for name in ordered
        ]

    def entry_keys(
        self, section: str, group: str, keys: list[tuple[str, str, str]] | None
    ) -> list[tuple[str, str, str]]:
        """The settings of one group: exactly keys given, in that order;
        otherwise every setting stored in the section's group. Hidden ones are
        left out."""
        if keys is None:
            stored = set(
                self._config.entries(section, group)
                + self._option.entries(section, group)
            )
            keys = [(section, group, name) for name in sorted(stored)]
        shown = [(k[0], k[1], k[2]) for k in keys]
        return [key for key in shown if key not in HIDDEN]

    def entry_value(self, key: tuple[str, str, str], role_name: str) -> Any:  # noqa: ANN401
        """One role of one setting (a value, its text or its properties)."""
        section, group, name = key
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
            if role_name == "description" and key in LIVE_NOTES:
                value = LIVE_NOTES[key]() or value
            elif role_name == "value" and key in LIVE_VALUES:
                value = LIVE_VALUES[key][0]()
            elif role_name == "value":
                if self._config.data_type(section, group, name) == PropertyType.Path:
                    value = path_text(key, value)
                value = shown_choice(key, value)
            elif role_name == "properties" and key in SHOWN_CHOICES:
                value = dict(value)
                value["valid_options"] = [
                    shown_choice(key, v) for v in value.get("valid_options", [])
                ]
            elif role_name == "properties" and key in PICKER_KINDS:
                value = dict(value)
                value["picker_kind"] = PICKER_KINDS[key]
            if isinstance(value, PropertyType):
                value = PropertyType.to_string(value)
        return value

    def entry_description(self, key: tuple[str, str, str]) -> str:
        """A setting's description as the search reads it: "" for a stored
        setting without one (the page shows none either)."""
        try:
            return self.entry_value(key, "description") or ""
        except KeyError:
            return ""

    def full_title(self, key: tuple[str, str, str]) -> str:
        """The History-style title: a name Options shows in more than one
        group gets its group's title first."""
        return entry_title(key[2], "/".join(key))

    def search_text(self, text: str) -> str:
        """Search text as the Options search compares it."""
        return js_trim(text).lower()

    def set_entry(self, key: tuple[str, str, str], value: Any) -> bool:  # noqa: ANN401
        """Changes a stored setting (a switch's bool, a field's text); raises
        for a setting that is not stored."""
        section, group, name = key
        if not self._config.exists(section, group, name):
            raise GremlinError(
                f"Cannot set data for non-config entry {section}.{group}.{name}"
            )
        return change_setting((section, group, name), value)

    def depends_on(
        self, key: tuple[str, str, str], changed: tuple[str, str, str]
    ) -> bool:
        """key has a rule (ENABLED_WHEN) that names changed as the setting it
        depends on."""
        rule = ENABLED_WHEN.get((key[0], key[1], key[2]))
        return rule is not None and rule[0] == (changed[0], changed[1], changed[2])

    # The Add Action menu (ActionSequenceOrdering).

    def action_priorities(self) -> list[tuple[str, bool]]:
        rows = self._config.value(*self.ACTION_KEY)
        return [(name, bool(shown)) for name, shown in rows]

    def set_action_priorities(self, rows: list[tuple[str, bool]]) -> None:
        # Lists, as stored: set() compares with ==, and a list is not a tuple.
        self._config.set(*self.ACTION_KEY, [[name, shown] for name, shown in rows])

    # Profile auto-loading (ProfileAutoLoadingModel).

    def auto_loading(self) -> list[tuple[str, str, bool]]:
        return [
            (profile, executable, bool(enabled))
            for profile, executable, enabled in self._config.value(
                *self.AUTO_LOADING_KEY
            )
        ]

    def set_auto_loading(self, rows: list[tuple[str, str, bool]]) -> None:
        self._config.set(
            *self.AUTO_LOADING_KEY,
            [[profile, executable, enabled] for profile, executable, enabled in rows],
        )

    # Text-to-speech voices (TTSVoiceSelectionModel).

    def voices(self) -> list[str]:
        """Starts the speech engine and lists the installed voices' names."""
        TTSManager().prepare_engine()
        return [voice.name() for voice in TTSManager().available_voices()]

    def saved_voice(self) -> str:
        return self._config.value(*self.VOICE_KEY) or ""

    def set_voice(self, name: str) -> None:
        self._config.set(*self.VOICE_KEY, name)
        TTSManager().update_voice(name)

    # Running processes (ProcessListModel).

    def processes(self) -> list[str]:
        return list(process_monitor.list_current_processes())


class BaseMetaConfigOptionWidget:
    @property
    def qml_path(self) -> str:
        return self._qml_path()

    def _qml_path(self) -> str:
        raise MissingImplementationError(
            "BaseMetaConfigOptionWidget: Subclasses must implement the "
            + "qml_path method."
        )


class ActionSequenceOrdering(BaseMetaConfigOptionWidget):
    """The Options row's page; its model is the Rust ActionSequenceOrdering
    (Gremlin.Backend)."""

    def _qml_path(self) -> str:
        return (
            "file:///" + QtCore.QFile("qml:OptionActionSequenceOrdering.qml").fileName()
        )


class ProfileAutoLoadingModel(BaseMetaConfigOptionWidget):
    """The Options row's page; its model is the Rust ProfileAutoLoadingModel
    (Gremlin.Backend)."""

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionProfileAutoLoading.qml").fileName()


class TTSVoiceSelectionModel(BaseMetaConfigOptionWidget):
    """The Options row's page; its model is the Rust TTSVoiceSelectionModel
    (Gremlin.Backend)."""

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionTTSVoiceSelection.qml").fileName()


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

    def keys(self) -> list[tuple[str, str, str]]:
        return list(self._options)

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


settings_layout.set_row_keys(MetaConfigOption().keys)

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
