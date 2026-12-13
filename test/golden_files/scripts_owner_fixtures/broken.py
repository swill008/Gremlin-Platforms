# SPDX-License-Identifier: GPL-3.0-only

"""Fixture of the scripts owner golden: its top-level code fails on purpose."""

from gremlin import user_script

flag = user_script.BoolVariable("Flag", "Never seen", True, False)
raise ValueError("this fixture fails on purpose")
