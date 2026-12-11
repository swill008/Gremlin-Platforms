# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Feeds the Rust UI module's models (Rust port stage H): the What's New
model, the Xbox Setup backend and the Options rows' backend. UI code: it
reads the option modules. The loader itself is gremlin/rust_ui.py (core)."""

from __future__ import annotations

from PySide6 import QtCore

from gremlin import rust_ui

_xbox_connected = False
_options_connected = False


def new_whats_new_model(parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """The "Updated" banner and What's New window's model, `whatsNew` in QML
    (01 S183). Reads the last-run version, so it is made before UpdateModel,
    which records the running one (01 S121)."""
    import logging

    from gremlin import util
    from gremlin.config import Configuration

    try:
        last = Configuration().value("global", "internal", "last-run-version")
        last = str(last or "")
    except Exception:
        logging.getLogger("system").exception("What's New: start check failed")
        last = ""
    address = rust_ui.load().new_whats_new_model(
        util.get_code_version(), last, str(util.resource_path("release-notes"))
    )
    return rust_ui.wrap(address, parent)


def install_xbox_setup() -> None:
    """Connects the Rust XboxSetupModel (Xbox Setup window, 06) to the output
    module: the pad count, applying it and the bindings a lower count leaves
    behind, and the hub's xboxPadsChanged. The app does it at start-up, before
    any QML loads; installing again replaces the first."""
    from gremlin.modules import output
    from gremlin.signal import signal

    module = rust_ui.load()
    module.set_xbox_backend(
        lambda: int(output.xbox_pad_count()),
        lambda n: output.set_xbox_pad_count(int(n)),
        lambda pads: list(output.xbox_bindings_on_pads(pads)),
    )
    global _xbox_connected
    if not _xbox_connected:
        signal.xboxPadsChanged.connect(module.xbox_pads_changed)
        _xbox_connected = True


class _OptionBackend:
    """The Options window's small setting rows (01), as the Rust models
    (UiScaleModel, WindowsScaleModel, HighlightSpeedModel, LogLevelModel) use
    them: one object whose methods read and write Python's Configuration and
    apply a log level. The Rust models hold the rules; the settings stay here
    while Configuration is Python's."""

    @staticmethod
    def ui_scale() -> int:
        from gremlin.ui import ui_scale_option

        return ui_scale_option.saved_scale()

    @staticmethod
    def set_ui_scale(value: int) -> None:
        from gremlin.ui import ui_scale_option

        ui_scale_option.set_scale(value)

    @staticmethod
    def windows_scaling_active() -> bool:
        from gremlin.ui import ui_scale_option

        return ui_scale_option.windows_scaling_active()

    @staticmethod
    def windows_scale_disabled() -> bool:
        from gremlin.ui import windows_scale_option

        return windows_scale_option.saved_disabled()

    @staticmethod
    def set_windows_scale_disabled(value: bool) -> None:
        from gremlin.ui import windows_scale_option

        windows_scale_option.set_disabled(value)

    @staticmethod
    def highlight_speed() -> str:
        from gremlin.ui import highlight_option

        return highlight_option.saved_speed()

    @staticmethod
    def set_highlight_speed(value: str) -> None:
        from gremlin.ui import highlight_option

        highlight_option.set_speed(value)

    @staticmethod
    def log_level() -> str:
        from gremlin.ui import log_option

        return log_option.saved_level()

    @staticmethod
    def set_log_level(value: str) -> None:
        from gremlin.ui import log_option

        log_option.set_level(value)


def install_option_models() -> None:
    """Connects the Rust option models to the settings and to the UI scale
    signal (log_option connects the log level notifier to options_changed).
    Importing the option modules does it (before any QML loads), the app too;
    installing again is a no-op. A missing module is left to the app's
    start-up check."""
    global _options_connected
    if _options_connected:
        return
    import logging

    from gremlin.signal import signal

    try:
        module = rust_ui.load()
    except rust_ui.RustUiError:
        logging.getLogger("system").exception("Rust UI module not loaded")
        return
    module.set_option_backend(_OptionBackend())
    signal.uiScaleChanged.connect(module.options_changed)
    _options_connected = True


def options_changed() -> None:
    """Python changed an option elsewhere (the log level notifier): the live
    Rust option models re-read it. Nothing before the models are installed."""
    module = rust_ui.loaded()
    if _options_connected and module is not None:
        module.options_changed()
