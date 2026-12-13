# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import itertools
import logging
import time
from collections.abc import Callable
from pathlib import Path

from PySide6 import (
    QtCore,
    QtGui,
)

import dill
from gremlin import (
    device_helpers,
    device_initialization,
    event_handler,
    shared_state,
    windows_event_hook,
)
from gremlin.config import Configuration
from gremlin.keyboard import key_from_code
from gremlin.macro import (
    AbstractAction,
    JoystickAction,
    KeyAction,
    MouseButtonAction,
    OscAction,
    PauseAction,
)
from gremlin.types import (
    Event,
    InputType,
)

# Listen lets go of input highlighting this long after it ends, so the press
# that ended it doesn't highlight that input.
LISTEN_RELEASE_DELAY = 2.0

# Numbers the holders of input highlighting (each Listen, each recorder).
_holder_ids = itertools.count(1)


def _is_output_device(device_guid: object) -> bool:
    """A vJoy device the profile writes to (not one used as input) or one of
    Gremlin's own Xbox pads."""
    inputs = {dev.device_guid.uuid for dev in device_initialization.input_devices()}
    if device_guid in inputs:
        return False
    if any(
        dev.device_guid.uuid == device_guid
        for dev in device_initialization.vjoy_devices()
    ):
        return True
    from vigem.ids import is_vigem_xbox_guid

    return is_vigem_xbox_guid(device_guid)


class MacroRecorder:
    """Records keyboard, mouse, and joystick inputs and creates appropriate
    macro actions.

    The class requires a callback that is called for every recorded action. It is the
    callback's responsability to handle the addition of the new action.
    """

    def __init__(
        self,
        append_action_callback: Callable[[AbstractAction], None],
    ) -> None:
        self._append_action_callback = append_action_callback
        self._valid_event_types: list[InputType] = []
        self._record_timings: bool = False
        self._last_event_time: int = 0
        self._last_recordings: dict[Event, int] = {}
        self._axis_recordings: dict[
            Event | tuple[str, str],
            device_helpers.AxisChangeSignificanceTracker,
        ] = {}
        self._is_recording: bool = False
        # Registered with the OSC runtime while recording (09 S159).
        self._osc_recording: bool = False
        self._config = Configuration()
        # Its name in the input highlighting holds (03 S114, 09 S33).
        self._highlight_holder = f"record-{next(_holder_ids)}"

    @property
    def is_recording(self) -> bool:
        return self._is_recording

    def start(self, events_to_record: list[InputType], record_timings: bool) -> None:
        if self._is_recording:
            logging.getLogger("system").warning(
                "MacroRecorder.start() called while already recording"
            )
            return

        # Configure recording parameters.
        self._valid_event_types = events_to_record
        self._record_timings = record_timings

        # Reset internal state.
        self._last_recordings = {}
        self._axis_recordings = {}
        # A new recording has no step before its first one, so no pause.
        self._last_event_time = 0
        self._is_recording = True
        shared_state.hold_input_highlighting(self._highlight_holder)

        # Hookup required event listeners.
        el = event_handler.EventListener()
        if InputType.Keyboard in self._valid_event_types:
            el.keyboard_event.connect(self._queue_event_recording)
        if InputType.Mouse in self._valid_event_types:
            windows_event_hook.MouseHook().acquire()
            el.mouse_event.connect(self._queue_event_recording)
        if any(
            input_type in self._valid_event_types
            for input_type in (
                InputType.JoystickButton,
                InputType.JoystickAxis,
                InputType.JoystickHat,
            )
        ):
            el.joystick_event.connect(self._queue_event_recording)
            self._start_osc()

    def _start_osc(self) -> None:
        """OSC inputs are recorded from the OSC runtime, which holds the port
        open while a recorder is registered, with or without a Run (09
        S159). Only when there are OSC inputs to match."""
        from gremlin.osc import OscDevice, OscRuntime

        if not OscDevice().rows.rows():
            return
        OscRuntime().add_recorder(self._queue_osc_recording)
        self._osc_recording = True

    def stop(self) -> None:
        if not self._is_recording:
            logging.getLogger("system").warning(
                "MacroRecorder.stop() called while not recording"
            )
            return

        # Attempt to disconnect all event handlers, failure is silently ignored.
        el = event_handler.EventListener()
        for event_signal in (el.keyboard_event, el.mouse_event, el.joystick_event):
            try:
                event_signal.disconnect(self._queue_event_recording)
            except RuntimeError:
                pass
        if InputType.Mouse in self._valid_event_types:
            windows_event_hook.MouseHook().release()
        if self._osc_recording:
            from gremlin.osc import OscRuntime

            OscRuntime().remove_recorder(self._queue_osc_recording)
            self._osc_recording = False
        shared_state.release_input_highlighting(self._highlight_holder)
        self._is_recording = False

    def _queue_event_recording(self, event: Event) -> None:
        # Only what the hardware does: not macro steps, refresh axes or
        # Hat as Buttons (GL-244).
        if getattr(event, "synthetic", False):
            return
        QtCore.QTimer.singleShot(0, lambda: self._record_event(event))

    def _record_event(self, event: Event) -> None:
        if not self._is_recording or event.event_type not in self._valid_event_types:
            return

        # Ignore events from non-physical devices; OSC inputs come from the
        # OSC runtime's recorder hook instead (09 S159).
        from gremlin.osc import OSC_DEVICE_UUID

        if event.device_guid in (
            dill.UUID_LogicalDevice,
            dill.UUID_Virtual,
            OSC_DEVICE_UUID,
        ):
            return

        # Check if the event corressponds to an axis that has a significant
        # enough change to record it again.
        if event.event_type == InputType.JoystickAxis:
            if event in self._axis_recordings:
                if not self._axis_recordings[event].is_significant_change(event.value):
                    return
            else:
                self._axis_recordings[event] = (
                    device_helpers.AxisChangeSignificanceTracker(
                        event.value,
                        self._config.value(
                            "action", "macro", "axis-minimum-change-amount"
                        ),
                        self._config.value(
                            "action", "macro", "axis-minimum-time-interval"
                        ),
                        True,
                    )
                )

        match event.event_type:
            case InputType.Keyboard:
                action = KeyAction(key_from_code(*event.identifier), event.is_pressed)
            case InputType.Mouse:
                action = MouseButtonAction(event.identifier, event.is_pressed)
            case InputType.JoystickButton:
                action = JoystickAction(
                    event.device_guid,
                    event.event_type,
                    event.identifier,
                    event.is_pressed,
                )
            case InputType.JoystickAxis | InputType.JoystickHat:
                action = JoystickAction(
                    event.device_guid,
                    event.event_type,
                    event.identifier,
                    event.value,
                )
            case _:
                return

        self._append_recorded(action)

    def _queue_osc_recording(self, uid: str, kind: str, value: object) -> None:
        QtCore.QTimer.singleShot(0, lambda: self._record_osc(uid, kind, value))

    def _record_osc(self, uid: str, kind: str, value: object) -> None:
        """One matched OSC input event as an OSC step: a button's press or
        release, an axis's -1..1 value (significant changes only)."""
        if not self._is_recording:
            return
        if kind == "axis":
            if InputType.JoystickAxis not in self._valid_event_types:
                return
            number = float(value)  # type: ignore[arg-type]
            key = ("osc", uid)
            tracker = self._axis_recordings.get(key)
            if tracker is not None:
                if not tracker.is_significant_change(number):
                    return
            else:
                self._axis_recordings[key] = (
                    device_helpers.AxisChangeSignificanceTracker(
                        number,
                        self._config.value(
                            "action", "macro", "axis-minimum-change-amount"
                        ),
                        self._config.value(
                            "action", "macro", "axis-minimum-time-interval"
                        ),
                        True,
                    )
                )
            action = OscAction(uid, InputType.JoystickAxis, number)
        else:
            if InputType.JoystickButton not in self._valid_event_types:
                return
            action = OscAction(uid, InputType.JoystickButton, bool(value))
        self._append_recorded(action)

    def _append_recorded(self, action: AbstractAction) -> None:
        time_now = time.monotonic_ns()
        if self._record_timings and self._last_event_time > 0:
            self._append_action_callback(
                PauseAction((time_now - self._last_event_time) / 1e9)
            )
        self._last_event_time = time_now
        self._append_action_callback(action)


def to_local_path(path_or_url) -> Path:
    """Returns a Path irrespective of the input path formatting.

    Args:
        path_or_url: path to a local file as either a string or QUrl

    Returns:
        Path object representing the local file path
    """
    if path_or_url is None:
        return Path()
    if isinstance(path_or_url, QtCore.QUrl):
        local = path_or_url.toLocalFile()
        return Path(local) if local else Path()
    text = str(path_or_url).strip()
    if not text:
        return Path()
    if text.startswith("file:"):
        local = QtCore.QUrl(text).toLocalFile()
        return Path(local) if local else Path()
    return Path(text)


def updated_recent_profiles(recent: list[str], path: Path, limit: int) -> list[str]:
    """Returns the recent profile list with the given path moved to the front.

    Args:
        recent: current list of recently used profile paths
        path: path of the profile that was just used
        limit: maximum number of entries to keep

    Returns:
        New list of recently used profile paths, most recent first
    """
    new_path = path.resolve()
    # WindowsPath equality ignores case and separator differences.
    remaining = [entry for entry in recent if Path(entry).resolve() != new_path]
    return [str(new_path), *remaining][:limit]


# The papers the Device Mapping Editor prints and exports on (Print & Export), and
# their margins in inches. "fit": the page is the print area's own shape.
PAPERS = {
    "letter": QtGui.QPageSize.PageSizeId.Letter,
    "legal": QtGui.QPageSize.PageSizeId.Legal,
    "tabloid": QtGui.QPageSize.PageSizeId.Tabloid,
    "a3": QtGui.QPageSize.PageSizeId.A3,
    "a4": QtGui.QPageSize.PageSizeId.A4,
    "a5": QtGui.QPageSize.PageSizeId.A5,
}
MARGINS = {"none": 0.0, "quarter": 0.25, "half": 0.5}


def page_layout(setup: dict | None) -> QtGui.QPageLayout | None:
    """The page for a print or PDF: the paper, its orientation and margins
    ({"paper", "landscape", "margin"}), or None for "fit" (the page takes
    the picture's own shape)."""
    setup = setup if isinstance(setup, dict) else {}
    paper = PAPERS.get(str(setup.get("paper") or "fit"))
    if paper is None:
        return None
    margin = MARGINS.get(str(setup.get("margin") or "quarter"), 0.25)
    orientation = (
        QtGui.QPageLayout.Orientation.Landscape
        if setup.get("landscape")
        else QtGui.QPageLayout.Orientation.Portrait
    )
    return QtGui.QPageLayout(
        QtGui.QPageSize(paper),
        orientation,
        QtCore.QMarginsF(margin, margin, margin, margin),
        QtGui.QPageLayout.Unit.Inch,
    )


def paint_fitted(painter: QtGui.QPainter, image: QtGui.QImage) -> None:
    """Draws image as large as fits in the painter's page (inside its
    margins), keeping its shape, centred."""
    area = painter.viewport()
    size = image.size().scaled(area.size(), QtCore.Qt.AspectRatioMode.KeepAspectRatio)
    x = area.x() + (area.width() - size.width()) // 2
    y = area.y() + (area.height() - size.height()) // 2
    painter.setWindow(area)
    painter.setRenderHint(QtGui.QPainter.RenderHint.SmoothPixmapTransform)
    painter.drawImage(QtCore.QRect(x, y, size.width(), size.height()), image)


def save_image_as_pdf(image: QtGui.QImage, path: Path, scale: float = 1.0) -> bool:
    """Writes image to path as a one-page PDF sized to the image.

    Args:
        image: picture to write
        path: file to create
        scale: how many image pixels make one point of the page; a picture
            drawn larger for sharpness keeps the page its usual size

    Returns:
        True when the file was written
    """
    return save_images_as_pdf([image], path, scale)


def save_images_as_pdf(
    images: list[QtGui.QImage],
    path: Path,
    scale: float = 1.0,
    layout: QtGui.QPageLayout | None = None,
) -> bool:
    """Writes images to path as a PDF with one page per image, each page
    sized to its image (see save_image_as_pdf for scale), or, with a page
    layout (page_layout), each on that paper inside its margins, as large
    as fits and centred.

    Returns:
        True when the file was written
    """
    images = [image for image in images if not image.isNull()]
    if not images or not str(path):
        return False
    factor = max(1.0, scale)

    def page_size(image: QtGui.QImage) -> QtGui.QPageSize:
        return QtGui.QPageSize(
            QtCore.QSizeF(image.width() / factor, image.height() / factor),
            QtGui.QPageSize.Unit.Point,
        )

    writer = QtGui.QPdfWriter(str(path))
    writer.setResolution(96)
    if layout is not None:
        writer.setPageLayout(layout)
    else:
        writer.setPageMargins(QtCore.QMarginsF(0, 0, 0, 0))
        writer.setPageSize(page_size(images[0]))
    painter = QtGui.QPainter()
    if not painter.begin(writer):
        return False
    for index, image in enumerate(images):
        if index:
            if layout is None:
                writer.setPageSize(page_size(image))
            writer.newPage()
        if layout is not None:
            paint_fitted(painter, image)
        else:
            painter.drawImage(QtCore.QRectF(painter.viewport()), image)
    return painter.end()
