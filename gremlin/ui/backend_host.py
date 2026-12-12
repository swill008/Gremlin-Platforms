# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-253): what the Rust Backend calls out to in Python: removed at J3 (the
#   Rust app owns the profile, configuration and Run).

"""What the Rust Backend (native/crates/ui/src/backend_model.rs) calls out to:
one method per call the Backend rules make (native/crates/ui/src/main_window/
backend.rs, `BackendHost`), by the same name. The profile, the configuration,
the Run, the recovery copies and the signals are Python's; this object does
each one and gives back text, numbers and JSON.

Spec: 01 S95 (no behaviour change).
"""

from __future__ import annotations

import json
import logging
import os
import sys
from pathlib import Path
from typing import Any

from PySide6 import QtCore

from gremlin import (
    audio_player,
    binding_edit,
    code_runner,
    config,
    device_disable,
    input_thread,
    profile,
    shared_state,
    threads,
    trace,
    util,
)
from gremlin.signal import signal
from gremlin.ui.hardware_profile import persist_log
from gremlin.ui.util import to_local_path, updated_recent_profiles


class BackendHost:
    """The Python side of one Backend."""

    def __init__(self, backend: Any) -> None:  # noqa: ANN401
        self.b = backend
        # The last exception a call here caught, for `log_system("exception", ...)`.
        self._exc: BaseException | None = None
        self._pending: profile.Profile | None = None
        self._snapshot: object = None
        # The event `_highlight_input` is deciding about.
        self.event: object = None

    # ---- threads, highlight, the input thread ----

    def assert_main(self, what: str) -> None:
        threads.assert_main(what)

    def hold_highlight(self, holder: str) -> None:
        shared_state.hold_input_highlighting(holder)

    def release_highlight(self, holder: str) -> None:
        shared_state.release_input_highlighting(holder)

    def suspend_highlight(self) -> bool:
        return bool(shared_state.suspend_input_highlighting())

    def profile_snapshot(self) -> str:
        self._snapshot = code_runner.profile_snapshot(self.b.profile)
        return "snapshot"

    def input_is_running(self) -> bool:
        return bool(input_thread.is_running())

    def input_is_inline(self) -> bool:
        return bool(input_thread.is_inline())

    def _command(self, kind: str, a: str, b: str) -> tuple[Any, tuple[Any, ...]]:
        from gremlin.ui import backend

        if kind == "start":
            return self.b._run_control.start, (self._snapshot, b)
        if kind == "stop":
            return self.b._run_control.stop, ()
        return backend._switch_mode, (a,)

    def input_call(self, kind: str, a: str, b: str) -> None:
        fn, args = self._command(kind, a, b)
        input_thread.call(fn, *args)

    def run_direct(self, kind: str, a: str, b: str) -> None:
        fn, args = self._command(kind, a, b)
        fn(*args)

    def runner_is_running(self) -> bool:
        return bool(self.b.runner.is_running())

    # ---- signals ----

    def emit(self, name: str, args: list[str]) -> None:
        if name.startswith("ui:"):
            self.b.ui_state.emit_signal(name[3:])
        elif name == "notify":
            signal.showNotification.emit(args[0], args[1])
        elif name == "setInputIndex":
            signal.setInputIndex.emit(int(args[0]))
        elif name == "reloadCurrentInputItem":
            signal.reloadCurrentInputItem.emit()
        else:
            self.b.emit_own(name, args)

    # ---- configuration and small facts ----

    def config_value(self, key: str) -> str:
        section, group, name = key.split(".", 2)
        return json.dumps(self.b.config.value(section, group, name), default=str)

    def config_set(self, key: str, value: str) -> None:
        section, group, name = key.split(".", 2)
        self.b.config.set(section, group, name, json.loads(value))

    def devices_switching(self) -> bool:
        return bool(device_disable.devices_switching())

    def trace_screen_saver(self, text: str) -> None:
        trace.screen_saver(text)

    def same_path(self, a: str | None, b: str | None) -> bool:
        return bool(util.same_path(a, b))

    def executable(self) -> str:
        return sys.executable

    def profile_regex(self, path: str) -> str | None:
        return config.get_profile_with_regex(path) or None

    def isfile(self, path: str) -> bool:
        return os.path.isfile(path)

    def mode_names(self) -> list[str]:
        return list(self.b.profile.modes.mode_names())

    def profile_path(self) -> str | None:
        fpath = self.b.profile.fpath if self.b.profile else None
        return None if fpath is None else str(fpath)

    def has_unsaved_changes(self) -> bool:
        return bool(self.b.profile.has_unsaved_changes())

    def load_profile_slot(self, path: str) -> None:
        self.b.loadProfile(path)

    def should_process(self) -> bool:
        return bool(self.b.joystick_change_monitor.should_process(self.event))

    def updated_recent_profiles(self, recent: str, path: str, limit: int) -> str:
        return json.dumps(
            updated_recent_profiles(json.loads(recent), Path(path), limit)
        )

    def to_local_path(self, text: str | None) -> str:
        return str(to_local_path(text))

    def persist_log(self, text: str) -> None:
        persist_log(text)

    def log_system(self, level: str, text: str) -> None:
        log = logging.getLogger("system")
        if level == "exception":
            log.error(text, exc_info=self._exc)
        else:
            getattr(log, level)(text)

    def display_error(self, message: str, details: str) -> None:
        from gremlin.ui import backend

        # Through the module's name, as the tests put theirs there.
        if details:
            backend.display_error(message, details)
        else:
            backend.display_error(message)

    # ---- the open profile ----

    def profile_to_xml(self, path: str) -> tuple[str, str, list[str]] | None:
        try:
            self.b.profile.to_xml(Path(path))
        except profile.SaveIncomplete as error:
            return ("incomplete", str(error), [str(f) for f in error.failed])
        except Exception as error:
            self._exc = error
            return ("failed", type(error).__name__, [str(error)])
        return None

    def set_profile_path(self, path: str) -> None:
        self.b.profile.fpath = Path(path)

    def recovery_saved(self, path: str) -> None:
        self.b._recovery.saved(Path(path))

    def recovery_forget_session(self) -> None:
        self.b._recovery.forget_session()

    def recovery_offer_for(self, path: str | None) -> str:
        offer = self.b._recovery.offer_for(Path(path) if path is not None else None)
        return json.dumps(offer, default=str)

    def profile_create_pending(self) -> None:
        self._pending = profile.Profile()

    def profile_from_xml(self, path: str) -> None:
        assert self._pending is not None
        try:
            self._pending.from_xml(Path(path))
        except Exception as error:
            self._exc = error
            raise

    def profile_adopt_pending(self) -> None:
        assert self._pending is not None
        self.b.profile = self._pending

    def profile_open_new(self) -> None:
        self.b.profile = profile.Profile()

    def profile_mark_clean(self) -> None:
        self.b.profile.mark_clean()

    def profile_load_warnings(self) -> list[str]:
        return [str(w) for w in getattr(self.b.profile, "load_warnings", []) or []]

    def sys_path_contains(self, folder: str) -> bool:
        return folder in sys.path

    def sys_path_insert(self, folder: str) -> None:
        sys.path.insert(0, folder)

    def cant_send_bindings(self) -> str:
        from gremlin.modules import output

        return json.dumps(output.cant_send_bindings(self.b.profile), default=str)

    def binding_device_name(self, guid: str) -> str:
        return str(binding_edit.device_name(guid, self.b.profile))

    # ---- properties Python owns ----

    def get_gremlin_version(self) -> str:
        return str(util.get_code_version())

    def get_gremlin_paused(self) -> bool:
        from gremlin import event_handler

        return not event_handler.EventHandler().process_callbacks

    def get_gremlin_active(self) -> bool:
        return bool(self.b.runner.is_running())

    def get_use_dark_mode(self) -> bool:
        return bool(self.b.config.value("ui", "general", "dark-mode"))

    def get_health_broken_count(self) -> int:
        from gremlin import health

        return int(health.broken_count())

    def get_ui_scale(self) -> int:
        from gremlin.ui import ui_scale_option

        return int(ui_scale_option.active_scale())

    def get_recent_profiles(self) -> list[str]:
        return list(self.b.config.value("global", "internal", "recent-profiles") or [])

    def get_profile_contains_unsaved_changes(self) -> bool:
        from gremlin.ui import backend

        return bool(self.b.profile.has_unsaved_changes() or backend._internal_unsaved())

    def get_profile_looks_unsaved(self) -> bool:
        from gremlin.ui import backend

        return bool(self.b.profile.looks_unsaved() or backend._internal_unsaved())

    def get_current_mode(self) -> str:
        from gremlin import mode_manager

        return str(mode_manager.ModeManager().current.name)

    # ---- slots Python owns ----

    def open_program_folder(self) -> None:
        from gremlin.ui import backend

        backend._open_folder(util.program_folder())

    def open_data_folder(self) -> None:
        from gremlin.ui import backend

        backend._open_folder(util.data_folder())

    def request_restart(self) -> None:
        self.b.emit_own("restartRequested", [])

    def set_restart_on_exit(self, restart: bool) -> None:
        self.b.restart_on_exit = bool(restart)

    def emit_config_changed(self) -> None:
        signal.configChanged.emit()
        audio_player.AudioPlayer().refresh()

    def note_save(self, text: str) -> None:
        self.b.emit_own("saveNoted", [str(text or "")])

    def profiles_folder_url(self, _: str = "") -> str:
        return util.profiles_dir().as_uri()

    def scripts_folder_url(self, _: str = "") -> str:
        return util.scripts_dir().as_uri()

    def unfinished_actions(self, _: str = "") -> str:
        try:
            return json.dumps(list(self.b.profile.library.unfinished_actions()))
        except Exception:
            logging.getLogger("system").exception("Listing unfinished actions")
            return "[]"

    def restore_recovery(self, fpath: str) -> bool:
        return self.b._restore_recovery(fpath)

    def discard_logical_device(self) -> None:
        self.b._discard_logical_device()

    def discard_osc_device(self) -> None:
        self.b._discard_osc_device()

    def discard_device_bindings_layouts(self) -> None:
        from gremlin.modules import store as module_store

        if module_store.has_pending():
            module_store.discard_pending()

    def discard_recovery(self, fpath: str) -> None:
        self.b._recovery.discard(fpath or None)


def _unused() -> None:
    """Keeps QtCore imported for the type checker's sake."""
    _ = QtCore
