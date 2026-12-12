# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""FROZEN copy of `InputListenerModel` (and `_is_output_device`) as
gremlin/ui/util.py had them before screen 25 moved the class to Rust
(native/crates/ui input_listener*.rs). Only `gen_golden.py` imports it, to write
golden.json for the Rust rules. Not program code: do not edit (apart from this
header and the removed `@ta.QmlElement` line)."""

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import itertools

from PySide6 import (
    QtCore,
)

import dill
import gremlin.ui.type_aliases as ta
from gremlin import (
    device_helpers,
    device_initialization,
    event_handler,
    keyboard,
    shared_state,
    threads,
    windows_event_hook,
)
from gremlin.types import (
    Event,
    HatDirection,
    InputType,
    MouseButton,
)

# Listen lets go of input highlighting this long after it ends, so the press
# that ended it doesn't highlight that input.
LISTEN_RELEASE_DELAY = 2.0

# Numbers the holders of input highlighting (each Listen, each recorder).
_holder_ids = itertools.count(1)


class InputListenerModel(QtCore.QObject):
    """Allows recording user inputs with an on-screen prompt."""

    # Signal emitted when the listening for inputs is done to let the UI
    # know the overlay can be removed and emits the recorded inputs.
    listeningTerminated = QtCore.Signal(list)
    # Signal emitted when the listener is activated or deactivated.
    enabledChanged = QtCore.Signal(bool)
    # Signal emitted when the accepted InputTypes change.
    eventTypesChanged = QtCore.Signal()
    # Signal emitted when the setting to accept multiple inputs changes.
    multipleInputsChanged = QtCore.Signal(bool)

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        # List of InputTypes that will be listened to.
        self._event_types: list[InputType] = []
        # If True more than the first input will be returned.
        self._multiple_inputs = False
        # Esc held 1 s cancels listening (a main-thread timer: it touches
        # Qt signals and the mouse hook).
        self._abort_timer: threads.TimerHandle | None = None
        # Whether this listener holds the shared mouse hook.
        self._mouse_hooked = False
        # Whether its signals are connected (listening right now).
        self._listening = False
        # Received inputs while listening.
        self._inputs: list[Event] = []
        # Flag indicating whether the listener is active or not.
        self._is_enabled = False
        # Its name in the input highlighting holds (03 S114, 09 S33).
        self._highlight_holder = f"listen-{next(_holder_ids)}"

    @QtCore.Slot(list, result=list)
    def plain(self, events: list[Event]) -> list[dict]:
        """The recorded events as plain maps for QML callbacks that go to Rust
        models (the Scripts page, 04 S85): `deviceGuid`, `eventType` (the
        input type's name) and `identifier` (a list: a key's scan code and
        extended flag, or the input's number)."""
        out = []
        for event in events:
            ident = event.identifier
            out.append(
                {
                    "deviceGuid": str(event.device_guid),
                    "eventType": InputType.to_string(event.event_type),
                    "identifier": [int(i) for i in ident]
                    if isinstance(ident, tuple)
                    # A mouse button is a MouseButton member: its number.
                    else [int(getattr(ident, "value", ident))],
                }
            )
        return out

    def _connect_listeners(self) -> None:
        # Start listening to user inputs.
        event_listener = event_handler.EventListener()
        self._listening = True
        # Keyboard events are always listened to in order to catch the ESC
        # key to abort input listening.
        event_listener.keyboard_event.connect(self._kb_event_cb)
        if (
            InputType.JoystickAxis in self._event_types
            or InputType.JoystickButton in self._event_types
            or InputType.JoystickHat in self._event_types
        ):
            event_listener.joystick_event.connect(self._joy_event_cb)
        if InputType.Mouse in self._event_types:
            windows_event_hook.MouseHook().acquire()
            self._mouse_hooked = True
            event_listener.mouse_event.connect(self._mouse_event_cb)

    def _disconnect_listeners(self) -> None:
        if not self._listening:
            return
        self._listening = False
        event_listener = event_handler.EventListener()
        event_listener.keyboard_event.disconnect(self._kb_event_cb)
        if (
            InputType.JoystickAxis in self._event_types
            or InputType.JoystickButton in self._event_types
            or InputType.JoystickHat in self._event_types
        ):
            try:
                event_listener.joystick_event.disconnect(self._joy_event_cb)
            except RuntimeError:
                pass
        if InputType.Mouse in self._event_types:
            try:
                event_listener.mouse_event.disconnect(self._mouse_event_cb)
            except RuntimeError:
                pass

        # Let go of the shared mouse hook; macro Record may still use it.
        if self._mouse_hooked:
            self._mouse_hooked = False
            windows_event_hook.MouseHook().release()

    def _cancel_abort(self) -> None:
        if self._abort_timer is not None:
            self._abort_timer.cancel()
            self._abort_timer = None

    @QtCore.Slot(list, result=list)
    def keyCodes(self, inputs: list) -> list:
        """The listened keys as (scan code, extended) pairs: what the Keyboard
        page's addKey takes (the Rust model cannot read Python's events)."""
        return [list(getattr(i, "identifier", i)) for i in inputs]

    def _listening_done(self) -> None:
        """Stops listening and emits the recorded inputs."""
        self._cancel_abort()
        self._disconnect_listeners()
        # Press order, each input once (05 S119).
        self.listeningTerminated.emit(list(dict.fromkeys(self._inputs)))

    def _abort_listening(self) -> None:
        """Stops all listening activities."""
        self._abort_timer = None
        self._disconnect_listeners()
        self.listeningTerminated.emit([])

    def _process_button(self, event: Event) -> None:
        # Only react to events we're interested in.
        if event.event_type not in self._event_types:
            return

        # When recording multiple inputs we record them on press, as the first
        # release signals the end of input recording.
        if self._multiple_inputs and event.is_pressed:
            self._inputs.append(event)
        elif self._multiple_inputs and not event.is_pressed:
            self._listening_done()
        # When recording a single input we can terminate listening directly
        # with the first button press.
        elif not self._multiple_inputs and event.is_pressed:
            self._inputs = [event]
            self._listening_done()

    def _process_single_input_only(self, event: Event) -> None:
        """Certain inputs do not make sense to be recorded as multiple inputs,
        these cause immediate termination of listening.

        The inputs that fall into this category are:
        - Mouse scroll wheel
        - Joystick axis and hat

        Args:
            event: the input event to process
        """
        self._inputs = [event]
        self._listening_done()

    def _joy_event_cb(self, event: Event) -> None:
        """Processes a joystick event.

        Args:
            event: the input event to process
        """
        # Ignore events from non-physical devices and ones the program made
        # (macro steps, refresh axes, Hat as Buttons: GL-244).
        if getattr(event, "synthetic", False):
            return
        if event.device_guid in (dill.UUID_LogicalDevice, dill.UUID_Virtual):
            return

        # Only react to events we're interested in.
        if event.event_type not in self._event_types:
            return

        # Nor the program's own outputs: while a profile runs, a press comes
        # back from vJoy or the Xbox pad too (02 S63, G22).
        if _is_output_device(event.device_guid):
            return

        # Ensure input highlighting is turned off, even if input request
        # dialogs are spawned in quick succession.
        shared_state.hold_input_highlighting(self._highlight_holder)

        match event.event_type:
            case InputType.JoystickButton:
                self._process_button(event)
            case InputType.JoystickAxis:
                if device_helpers.JoystickInputSignificant().should_process(event):
                    self._process_single_input_only(event)
            case InputType.JoystickHat:
                if event.value != HatDirection.Center:
                    self._process_single_input_only(event)

    def _kb_event_cb(self, event: Event) -> None:
        """Processes a keyboard event.

        Args:
            event: the key event to be processed
        """
        # Special handling for the ESC key, to abort listening if it is held.
        is_esc = keyboard.key_from_code(*event.identifier) == keyboard.key_from_name(
            "esc"
        )
        if is_esc:
            # Only a 1 s hold cancels; letting go sooner is no cancel, also
            # when keys are not being listened for (decision D-02-Q9).
            if event.is_pressed:
                if self._abort_timer is None or not self._abort_timer.is_alive():
                    self._abort_timer = threads.main_timer(
                        "input listening abort", 1.0, self._abort_listening
                    )
            else:
                self._cancel_abort()

            # Avoid processing the ESC key as a regular input if keyboard
            # events are not being listened to.
            if event.event_type not in self._event_types:
                return

            # Standard behavior for multiple inputs case.
            if self._multiple_inputs and event.is_pressed:
                self._inputs.append(event)
            elif self._multiple_inputs and not event.is_pressed:
                self._listening_done()
            # Non-standard behavior, on release rather than press, for single
            # input case.
            elif not self._multiple_inputs and not event.is_pressed:
                self._inputs = [event]
                self._listening_done()
        else:
            self._process_button(event)

    def _mouse_event_cb(self, event: Event) -> None:
        """Processes a mouse event.

        Args:
            event: the mouse event to be processed
        """
        # Only react to events we're interested in.
        if event.event_type not in self._event_types:
            return

        if event.identifier in [MouseButton.WheelUp, MouseButton.WheelDown]:
            self._process_single_input_only(event)
        else:
            self._process_button(event)

    def _get_event_types(self) -> list[str]:
        return [InputType.to_string(v) for v in self._event_types]

    def _set_event_types(self, event_types: list[str]) -> None:
        types = sorted(
            [InputType.to_enum(v) for v in event_types],
            key=lambda v: InputType.to_string(v),
        )
        if types != self._event_types:
            self._event_types = types
            self.eventTypesChanged.emit()

    def _get_current_inputs(self) -> list[Event]:
        return self._inputs

    def _get_is_enabled(self) -> bool:
        return self._is_enabled

    def _set_is_enabled(self, is_enabled: bool) -> None:
        if is_enabled != self._is_enabled:
            self._is_enabled = is_enabled
            if self._is_enabled:
                shared_state.hold_input_highlighting(self._highlight_holder)
                self._inputs = []
                self._connect_listeners()
            else:
                # Closed before any input: stop listening (and let go of
                # the shared mouse hook) all the same.
                self._cancel_abort()
                self._disconnect_listeners()
                shared_state.release_input_highlighting(
                    self._highlight_holder, LISTEN_RELEASE_DELAY
                )
            self.enabledChanged.emit(self._is_enabled)

    def _get_multiple_inputs(self) -> bool:
        return self._multiple_inputs

    def _set_multiple_inputs(self, value: bool) -> None:
        if value != self._multiple_inputs:
            self._multiple_inputs = value
            self.multipleInputsChanged.emit(self._multiple_inputs)

    currentInput = QtCore.Property(
        list, fget=_get_current_inputs, notify=listeningTerminated
    )

    enabled = QtCore.Property(
        bool, fget=_get_is_enabled, fset=_set_is_enabled, notify=enabledChanged
    )

    multipleInputs = QtCore.Property(
        bool,
        fget=_get_multiple_inputs,
        fset=_set_multiple_inputs,
        notify=multipleInputsChanged,
    )

    eventTypes = QtCore.Property(
        list, fget=_get_event_types, fset=_set_event_types, notify=eventTypesChanged
    )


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
