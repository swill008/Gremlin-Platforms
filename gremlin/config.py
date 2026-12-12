# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-34): removed at J3 (the switch); facade over the Rust owner, goes with the Python sources

from __future__ import annotations

import json
import logging
import os
import re
import threading
import uuid
import weakref
from collections.abc import Callable, Iterator, MutableMapping
from pathlib import Path, PurePath
from typing import Any

from gremlin import (
    clock,
    common,
    error,
    util,
)
from gremlin.types import HatDirection, PropertyType

_config_file_path = os.path.join(util.userprofile_path(), "configuration.json")


def _write_file(path: Path, text: str) -> None:
    """A temporary file, then a swap: a crash mid-write leaves the old file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(text, encoding="utf-8")
    os.replace(temporary, path)


# The settings core imports no UI or module code (01 section 7): the program
# hands it these at start (use()). Until then (a test, a tool): no activity
# line, a setting's own name in History titles, and _write_file.
def _no_trace(
    _action: str, _window: str, _function: str, _path: object, _result: str
) -> None:
    return None


def _own_name(name: str, _key: str) -> str:
    return name


_trace: Callable[[str, str, str, object, str], None] = _no_trace
_title: Callable[[str, str], str] = _own_name
_write_text: Callable[[Path, str], None] = _write_file


def use(
    trace: Callable[[str, str, str, object, str], None] | None = None,
    title: Callable[[str, str], str] | None = None,
    write_text: Callable[[Path, str], None] | None = None,
) -> None:
    """Hands the settings core what it needs from the layers above: the
    activity trace (Live Log Reader), the names Options shows (History
    titles) and the safe file write the program's other files use."""
    global _trace, _title, _write_text
    if trace is not None:
        _trace = trace
    if title is not None:
        _title = title
    if write_text is not None:
        _write_text = write_text


# Where a settings file that could not be read was kept aside, until the
# user has been told (announce_damaged_settings). Set by the settings owner's
# load (core::config::Config, through RustConfig.take_damaged_copy).
_damaged_copy: str = ""


def announce_damaged_settings() -> None:
    """Tells the user once (when the main window is up) that the settings
    file could not be read and where it was kept."""
    global _damaged_copy
    if not _damaged_copy:
        return
    from gremlin.signal import signal

    signal.showNotification.emit(
        "Settings Reset",
        "Your settings file could not be read, so Gremlin-Platforms started "
        "with default settings. The old file was kept as:\n" + _damaged_copy,
    )
    _damaged_copy = ""


# Told once per session when configuration.json could not be written.
_write_failure_told = False


def _tell_write_failure(reason: str) -> None:
    """A settings file that can't be written (read-only, locked) is logged
    every time (by the settings owner, which fails the write) and told once
    per session (01 Q6). It never stops a quit or an update install: nothing
    waits on the answer."""
    global _write_failure_told
    if _write_failure_told:
        return
    _write_failure_told = True
    from gremlin.signal import signal

    signal.showNotification.emit(
        "Settings Not Saved", f"Settings could not be saved: {reason}"
    )


def settings_history_title(keys: list[str]) -> str:
    """A settings entry's title in Tools > History, by the names Options
    shows ("ui-scale" -> "UI scale", a repeated name with its
    group: "Tempo duration"). Old entries are shown with it too."""
    return _rust().config_settings_history_title(
        [str(key) for key in keys], _hook_title
    )


def _rust() -> Any:  # noqa: ANN401
    """The Rust UI module (gremlin_ui), loaded once: it holds the settings owner."""
    from gremlin import rust_ui

    return rust_ui.load()


# What the settings owner calls back. Each looks the module's current seam up on
# every call, so use() and a test's replacement take effect at once.
def _hook_trace(
    action: str, window: str, function: str, path: object, result: str
) -> None:
    _trace(action, window, function, path, result)


def _hook_title(name: str, key: str) -> str:
    return _title(name, key)


def _hook_write(path: str, text: str) -> None:
    _write_text(Path(path), text)


def _hook_record(title: str, subject: dict, before: dict, after: dict) -> None:
    from gremlin import history

    history.record("settings", title, subject, before, after)


def _wire(value: Any) -> tuple[str, str]:  # noqa: ANN401
    """A Python value as the (kind, text) pair the settings owner takes."""
    if isinstance(value, bool):
        return "bool", str(value)
    if isinstance(value, HatDirection):
        return "hat", HatDirection.to_string(value)
    if isinstance(value, int):
        return "int", str(value)
    if isinstance(value, float):
        return "float", repr(value)
    if isinstance(value, str):
        return "text", value
    if isinstance(value, PurePath):
        return "path", str(value)
    if value is None or isinstance(value, (list, tuple, dict)):
        return "json", json.dumps(value)
    raise TypeError(f"not a settings value: {type(value)}")


def _unwire(kind: str, text: str) -> Any:  # noqa: ANN401
    """The Python value of a (kind, text) pair from the settings owner."""
    if kind == "text":
        return text
    if kind == "path":
        return Path(text)
    if kind == "int":
        return int(text)
    if kind == "float":
        return float(text)
    if kind == "bool":
        return text == "True"
    if kind == "hat":
        return HatDirection.to_enum(text)
    return json.loads(text)


def _entry_fields(raw: tuple) -> dict[str, Any]:
    """One setting as Python held it: the owner's entry tuple as a dict."""
    kind, text, type_name, description, properties, expose, registered = raw
    return {
        "value": _unwire(kind, text),
        "data_type": PropertyType.to_enum(type_name),
        "description": description,
        "properties": json.loads(properties),
        "expose": expose,
        "is_registered": registered,
    }


def _entry_tuple(fields: dict[str, Any]) -> tuple:
    """The owner's entry tuple of a dict a caller built (what _entry_fields reads)."""
    kind, text = _wire(fields["value"])
    return (
        kind,
        text,
        PropertyType.to_string(fields["data_type"]),
        fields.get("description", ""),
        json.dumps(fields.get("properties", {})),
        bool(fields.get("expose", False)),
        bool(fields.get("is_registered", False)),
    )


class _EntryView(MutableMapping):
    """One setting as the old `_data[key]` dict: reads and writes go to the owner."""

    def __init__(self, rust: Any, key: tuple[str, str, str]) -> None:  # noqa: ANN401
        self._rust = rust
        self._key = key

    def _fields(self) -> dict[str, Any]:
        raw = self._rust.entry_raw(*self._key)
        if raw is None:
            raise KeyError(self._key)
        return _entry_fields(raw)

    def __getitem__(self, field: str) -> Any:  # noqa: ANN401
        return self._fields()[field]

    def __setitem__(self, field: str, value: Any) -> None:  # noqa: ANN401
        fields = self._fields()
        fields[field] = value
        self._rust.put_raw(*self._key, _entry_tuple(fields))

    def __delitem__(self, field: str) -> None:
        raise TypeError("a setting's fields are not removed")

    def __iter__(self) -> Iterator[str]:
        return iter(self._fields())

    def __len__(self) -> int:
        return len(self._fields())


class _DataView(MutableMapping):
    """What `Configuration._data` was: key to entry. It reads and writes the
    owner's settings. It also remembers the settings as they were when it was
    made, so a test that swaps `_data` for a copy and puts the first object back
    gets the first settings back."""

    def __init__(self, rust: Any) -> None:  # noqa: ANN401
        self._rust = rust
        self.snapshot = rust.snapshot()

    def __getitem__(self, key: tuple[str, str, str]) -> _EntryView:
        if self._rust.entry_raw(*key) is None:
            raise KeyError(key)
        return _EntryView(self._rust, key)

    def __setitem__(self, key: tuple[str, str, str], fields: dict) -> None:
        self._rust.put_raw(*key, _entry_tuple(dict(fields)))

    def __delitem__(self, key: tuple[str, str, str]) -> None:
        try:
            self._rust.remove_raw(*key)
        except KeyError:
            raise KeyError(key) from None

    def __iter__(self) -> Iterator[tuple[str, str, str]]:
        return iter([key for key, _entry in self._rust.snapshot()])

    def __len__(self) -> int:
        return self._rust.count()

    def __contains__(self, key: object) -> bool:
        return isinstance(key, tuple) and len(key) == 3 and self._rust.exists(*key)


class Configuration(metaclass=common.SingletonMetaclass):
    """Responsible for loading and saving configuration data. The settings
    themselves live in the Rust owner (core::config::Config, through
    gremlin_ui.RustConfig); this class keeps the names, the deferred save and
    the Python seams (use())."""

    def __init__(self) -> None:
        """Creates a new instance, loading the current configuration."""
        # Settings may be changed from another thread (device hot-plug,
        # History). The owner makes every change atomic; this lock is the
        # gate a change waits at (taken, then let go: a save made inside it
        # could meet History's own lock the wrong way round).
        self._lock = threading.RLock()
        self._last_reload = None
        self._rust_config: Any = None
        # The Python object each setting was last given or handed out as, with
        # the owner's form of it then. value() hands out the stored object, and
        # setting that very object again is a change (a list edited in place
        # equals itself), so the object is remembered.
        self._objects: dict[tuple[str, str, str], tuple[tuple[str, str], Any]] = {}
        self.load()

    @property
    def _owner(self) -> Any:  # noqa: ANN401
        """The settings owner (one per file this object has read)."""
        return self._rust_config

    def _open(self) -> Any:  # noqa: ANN401
        """The settings owner for the file `_config_file_path` names now: a
        read replaces every setting, so a new file is a new owner."""
        owner = self._rust_config
        if owner is None or owner.path() != _config_file_path:
            owner = _rust().RustConfig(_config_file_path)
            owner.use_hooks(
                _hook_trace,
                _hook_title,
                _hook_record,
                _hook_write,
                _save_after_change(weakref.ref(self)),
            )
            self._rust_config = owner
        return owner

    def _gate(self) -> None:
        """Waits while another thread holds the settings lock."""
        with self._lock:
            pass

    def count(self) -> int:
        return self._owner.count()

    def load(self) -> None:
        if self._should_skip_reload():
            return
        # A save still waiting goes to disk first, so the file read is current.
        from gremlin import deferred_write

        deferred_write.flush("configuration")

        global _damaged_copy
        owner = self._open()
        owner.load_now()
        damaged = owner.take_damaged_copy()
        if damaged:
            _damaged_copy = damaged

        with self._lock:
            self._objects.clear()
            self._last_reload = clock.monotonic()

    # Settings the user chooses (Options, HidHide, OSC, folders) go in the
    # history; window places, sizes and other things the program remembers
    # for itself don't. The owner holds these rules; the two sets here are
    # what the tests read (test_history_not_recorded, test_audit_saving).
    # (module-links: which module's picture each hidden device shows, worked
    # out by the HidHide window itself.)
    _HIDHIDE_PLACES = {"window-width", "window-height", "split-ratio", "module-links"}
    # Saved and kept across restarts, but never recorded in History: History
    # is for configuration, not for troubleshooting or debugging (user
    # 2026-11-20). Diagnostic logs, the not-responding log, the whole Screen
    # Saver Mode group, HidHide's managed flag and the keep-on trace.
    _NOT_IN_HISTORY = {
        ("global", "general", "log-level"),
        ("global", "general", "log-when-not-responding"),
        ("display", "hidhide", "managed"),
        ("global", "trace", "keep-on"),
    }
    _NOT_IN_HISTORY_GROUPS = {("global", "screen-saver-mode")}

    @property
    def _data(self) -> _DataView:
        """The settings as the old key-to-entry dict (tests read and set it)."""
        return _DataView(self._owner)

    @_data.setter
    def _data(self, value: Any) -> None:  # noqa: ANN401
        owner = self._owner
        if isinstance(value, _DataView):
            owner.restore(value.snapshot)
            return
        owner.restore(
            [(tuple(key), _entry_tuple(dict(fields))) for key, fields in value.items()]
        )

    @property
    def _history_view(self) -> dict[str, str] | None:
        """The settings History compares, as of the last read or save."""
        text = self._owner.history_view()
        if text is None:
            return None
        return {
            key: json.dumps(shown, sort_keys=True)
            for key, shown in json.loads(text).items()
        }

    @_history_view.setter
    def _history_view(self, view: dict[str, str] | None) -> None:
        self._owner.set_history_view(
            None
            if view is None
            else json.dumps({key: json.loads(shown) for key, shown in view.items()})
        )

    def _view_entry(self, key: tuple[str, str, str], entry: dict) -> str | None:
        """A setting's value as History compares it, or None for one History
        leaves out (window places and other things the program remembers)."""
        shown = self._owner.view_entry(*key)
        return None if shown is None else json.dumps(json.loads(shown), sort_keys=True)

    def _settings_view(self) -> dict[str, str]:
        return {
            key: json.dumps(shown, sort_keys=True)
            for key, shown in json.loads(self._owner.current_view()).items()
        }

    def save(self) -> None:
        """Save soon: one write about a second after the last change (and
        always on quit), not one per change (gremlin.deferred_write)."""
        from gremlin import deferred_write

        # The file as it is named now: a later path change cannot redirect it.
        path = _config_file_path
        deferred_write.schedule("configuration", lambda: self.save_now(path))

    def save_now(self, path: str | None = None) -> None:
        """Write configuration.json now. It is written to a temporary file
        first and then swapped in, so a crash mid-write cannot leave a
        broken file."""
        path = path or _config_file_path
        failed = self._owner.save_now_to(path)
        if failed is not None:
            _tell_write_failure(failed)

    def register(
        self,
        section: str,
        group: str,
        name: str,
        data_type: PropertyType,
        initial_value: Any,  # noqa: ANN401
        description: str,
        properties: dict[str, Any],
        expose: bool = False,
    ) -> None:
        self._gate()
        kind, text = _wire(initial_value)
        new = not self._owner.exists(section, group, name)
        try:
            self._owner.register(
                section,
                group,
                name,
                PropertyType.to_string(data_type),
                kind,
                text,
                description,
                json.dumps(properties),
                bool(expose),
            )
        except TypeError:
            logging.getLogger("system").error(
                "Failed to save configuration after registering parameter "
                f"{(section, group, name)}."
            )
        if new:
            self._objects[(section, group, name)] = ((kind, text), initial_value)

    def purge_unused(self) -> None:
        """Remove settings no option uses any more (run at start, once every
        option is registered). Settings saved by a newer version are kept: an
        older copy of the program does not know that version's settings and
        must not delete them."""
        self._gate()
        try:
            self._owner.purge_unused(util.get_code_version())
        finally:
            self._objects.clear()

    def get(self, section: str, group: str, name: str, entry: str) -> Any:  # noqa: ANN401
        return self._retrieve_value(section, group, name, entry)

    def set(self, section: str, group: str, name: str, value: Any) -> None:  # noqa: ANN401
        self._gate()
        try:
            kind, text = _wire(value)
        except TypeError:
            # Not a value any setting holds: the key's own error comes first.
            data_type = self.data_type(section, group, name)
            raise error.GremlinError(
                "Value has wrong data type, expted: "
                + f"'{data_type}' got '{type(value)}'"
            ) from None
        key = (section, group, name)
        owner = self._owner
        # The object stored now, when this object is the one handed out.
        held = self._objects.get(key)
        same_object = (
            held is not None and held[1] is value and held[0] == owner.value(*key)
            if owner.exists(*key)
            else False
        )
        _after_change.called = False
        owner.set(section, group, name, kind, text)
        self._objects[key] = ((kind, text), value)
        if same_object and not _after_change.called:
            self.save()

    def _keys(self) -> list[tuple[str, str, str]]:
        """Every setting's key."""
        return [key for key, _entry in self._owner.snapshot()]

    def exists(self, section: str, group: str, name: str) -> bool:
        return self._owner.exists(section, group, name)

    def sections(self, only_exposed: bool = True) -> list[str]:
        return self._owner.sections(only_exposed)

    def groups(self, section: str, only_exposed: bool = True) -> list[str]:
        return self._owner.groups(section, only_exposed)

    def entries(self, section: str, group: str, only_exposed: bool = True) -> list[str]:
        return self._owner.entries(section, group, only_exposed)

    def value(self, section: str, group: str, name: str) -> Any:  # noqa: ANN401
        wired = self._owner.value(section, group, name)
        key = (section, group, name)
        held = self._objects.get(key)
        if held is not None and held[0] == wired:
            return held[1]
        stored = _unwire(*wired)
        self._objects[key] = (wired, stored)
        return stored

    def data_type(self, section: str, group: str, name: str) -> PropertyType:
        return PropertyType.to_enum(self._owner.data_type(section, group, name))

    def description(self, section: str, group: str, name: str) -> str:
        return self._owner.description(section, group, name)

    def properties(self, section: str, group: str, name: str) -> dict[str, Any]:
        return json.loads(self._owner.properties(section, group, name))

    def expose(self, section: str, group: str, name: str) -> bool:
        return self._owner.expose(section, group, name)

    def init_calibration(self, uuid: uuid.UUID, axis_id: int) -> None:
        uuid_str = str(uuid).upper()
        if not self.exists("calibration", uuid_str, str(axis_id)):
            self.register(
                "calibration",
                uuid_str,
                str(axis_id),
                PropertyType.List,
                [-32768, 0, 0, 32767, True],
                "",
                {},
                False,
            )

    def get_calibration(
        self, uuid: uuid.UUID, axis_id: int
    ) -> tuple[int, int, int, int, bool]:
        if self.exists("calibration", str(uuid).upper(), str(axis_id)):
            return self.value("calibration", str(uuid).upper(), str(axis_id))
        return (-32768, 0, 0, 32767, True)

    def set_calibration(
        self, uuid: uuid.UUID, axis_id: int, data: tuple[int, int, int, int, bool]
    ) -> None:
        self.set("calibration", str(uuid).upper(), str(axis_id), list(data))

    def _retrieve_value(self, section: str, group: str, name: str, entry: str) -> Any:  # noqa: ANN401
        fields = {
            "value": self.value,
            "data_type": self.data_type,
            "description": self.description,
            "properties": self.properties,
            "expose": self.expose,
        }
        if entry not in fields:
            # A key that does not exist is told first, as the old lookup did.
            self.value(section, group, name)
            raise KeyError(entry)
        return fields[entry](section, group, name)

    def _should_skip_reload(self) -> bool:
        return (
            self._last_reload is not None
            and clock.monotonic() - self._last_reload < 1.0
        )


# Set on the thread that ran the save the owner asked for (set() reads it).
_after_change = threading.local()


def _save_after_change(
    owner: "weakref.ReferenceType[Configuration]",
) -> Callable[[], None]:
    """What the settings owner calls after a change: the Configuration's own
    save() (the deferred write), as every change called it before."""

    def after_change() -> None:
        _after_change.called = True
        configuration = owner()
        if configuration is not None:
            configuration.save()

    return after_change


def _same_program(a: str, b: str) -> bool:
    """Paths name the same program whichever slashes or case were typed."""

    def clean(path: str) -> str:
        return os.path.normcase(os.path.normpath(path.strip())).replace("\\", "/")

    return bool(a.strip()) and clean(a) == clean(b)


def get_profile(exec_path: str) -> str | None:
    for entry in Configuration().value("profile", "automation", "entries-auto-loading"):
        if entry[2] and _same_program(entry[1], exec_path):
            return entry[0]
    return None


def get_profile_with_regex(exec_path: str) -> str | None:
    profile_path = get_profile(exec_path)
    if profile_path:
        logging.getLogger("system").info(
            f"Found exact match for {exec_path}, returning {profile_path}"
        )
        return profile_path
    for entry in sorted(
        Configuration().value("profile", "automation", "entries-auto-loading"),
        key=lambda x: x[1].lower(),
    ):
        profile_path = entry[0]
        entry_path = entry[1]
        # Off, blank (would match every program) or a real file (exact only).
        if not entry[2] or not entry_path.strip() or os.path.exists(entry_path):
            continue
        try:
            found = re.search(entry_path, exec_path, re.IGNORECASE) is not None
        except re.error:
            logging.getLogger("system").warning(
                f"Auto-load pattern {entry_path!r} is not a valid pattern"
            )
            continue
        if found:
            logging.getLogger("system").info(
                f"Found regex match in {entry_path} for {exec_path}, "
                f"returning {profile_path}"
            )
            return profile_path
    return None
