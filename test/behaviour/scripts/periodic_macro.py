# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of test_scripts.py: no input callbacks, only a periodic one that
runs a macro (vJoy 1 button 14). Macros run whether or not a callback is bound."""

from gremlin import types, user_script
from gremlin.macro import Macro, MacroManager, VJoyAction

macro = Macro()
macro.add_action(VJoyAction(1, types.InputType.JoystickButton, 14, True))


@user_script.periodic(0.5)
def tick() -> None:
    """Runs the macro every half second."""
    MacroManager().run_macro(macro)
