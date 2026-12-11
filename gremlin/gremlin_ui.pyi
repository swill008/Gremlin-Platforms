# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Typed interface of the Rust UI module gremlin/gremlin_ui.pyd
(native/crates/ui/src/python.rs; built by tools/build_ui.py, loaded through
gremlin/rust_ui.py). Pointers cross as integers."""

from collections.abc import Callable

def rust_qt() -> tuple[str, str, str]:
    """(built, running, Qt6Core.dll path) of the Qt the module is bound to."""

def check_qt(pyside_version: str, pyside_qtcore_path: str) -> None:
    """The start-up guard; RuntimeError unless PySide6 and the module run one Qt."""

def init_qml() -> None:
    """Registers the QML module Gremlin.Backend."""

def qml_uri() -> str: ...

def set_context_property(engine: int, name: str, object: int) -> bool:
    """engine.rootContext().setContextProperty(name, object); False if
    engine is not a QQmlEngine."""

def new_whats_new_model(current: str, last_run: str, notes_dir: str) -> int:
    """A new parentless WhatsNewModel (01 S183); its QObject* address."""

def set_xbox_backend(
    pad_count: Callable[[], int],
    set_pad_count: Callable[[int], None],
    bindings_on_pads: Callable[[list[int]], list[str]],
) -> None:
    """Installs the output module's side of Xbox Setup (06); replaces an
    earlier one. A callable that raises is logged and reads as no change."""

def xbox_pads_changed() -> None:
    """The signal hub's xboxPadsChanged: every live XboxSetupModel re-reads
    the pad count and emits padCountChanged."""

class OptionBackend:
    """The object set_option_backend takes (gremlin.ui.rust_install._OptionBackend)."""

    def ui_scale(self) -> int: ...
    def set_ui_scale(self, value: int) -> None: ...
    def windows_scaling_active(self) -> bool: ...
    def windows_scale_disabled(self) -> bool: ...
    def set_windows_scale_disabled(self, value: bool) -> None: ...
    def highlight_speed(self) -> str: ...
    def set_highlight_speed(self, value: str) -> None: ...
    def log_level(self) -> str: ...
    def set_log_level(self, value: str) -> None: ...

def set_option_backend(backend: OptionBackend) -> None:
    """Installs the Python side of the Options window's small setting rows
    (UiScaleModel, WindowsScaleModel, HighlightSpeedModel, LogLevelModel);
    replaces an earlier one. A method that raises is logged and reads as the
    setting's default."""

def options_changed() -> None:
    """Python changed an option elsewhere: every live option model re-reads
    its setting and emits its changed signal."""

def available_versions(notes_dir: str) -> list[str]:
    """Every version with a notes file, newest first."""

def notes_html(entries: list[tuple[str, str]]) -> str:
    """Release notes (version, body) as HTML (01 S133); "" when none has a
    What's new part."""
