# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: the mouse button, Logical Device and OSC macro steps, and MacroManager start/stop."""

from gremlin import macro, types, user_script

built = macro.Macro()
built.add_action(macro.MouseButtonAction(types.MouseButton.Left, True))
built.add_action(macro.MouseButtonAction(types.MouseButton.WheelUp, False))
built.add_action(macro.LogicalDeviceAction(types.InputType.JoystickButton, 3, True))
axis = macro.LogicalDeviceAction(types.InputType.JoystickAxis, 2, 0.5, types.AxisMode.Relative)
axis.uid = "ld-uid"
built.add_action(axis)
built.add_action(macro.LogicalDeviceAction(types.InputType.JoystickHat, None, (0, 1)))
built.add_action(macro.OscAction("osc-uid", types.InputType.JoystickAxis, 0.25))
built.add_action(macro.OscAction("", types.InputType.JoystickButton, True))

log: list = []


@user_script.periodic(1.0)
def go() -> None:
    """Runs the macro, after a start; checks the setters' effect on `uid`."""
    manager = macro.MacroManager()
    manager.start()
    manager.run_macro(built)
    axis.input_id = 5
    log.append((axis.uid, axis.input_id, axis.input_type.name))
    axis.uid = "again"
    axis.input_type = types.InputType.JoystickButton
    log.append(axis.uid)
    log.append(manager.playing_threads())
    manager.stop()


@user_script.periodic(2.0)
def bad() -> None:
    """A mouse button that is no button."""
    macro.MouseButtonAction("Elbow", True)
