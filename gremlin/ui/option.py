# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import copy
import logging
from typing import (
    Any,
    cast,
)

from PySide6 import QtCore

import gremlin.config
import gremlin.ui.type_aliases as ta
from gremlin import settings_layout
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
        needle = js_trim(text).lower()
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
        needle = js_trim(label).lower()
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
        ordered = sorted(names, key=lambda name: (GROUP_ORDER.get(name, 50), name))
        # Shown as the group's heading; the stored key itself never changes.
        return [
            (str(GROUP_TITLES.get(name, name)), None, str(name)) for name in ordered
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
        # False while the setting has no effect (ENABLED_WHEN).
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
        self._keys = [key for key in keys if key not in HIDDEN]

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
                rule = ENABLED_WHEN.get(key)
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
