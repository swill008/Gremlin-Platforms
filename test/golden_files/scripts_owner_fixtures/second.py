# SPDX-License-Identifier: GPL-3.0-only

"""Fixture of the scripts owner golden: two required variables."""

from gremlin import user_script

count = user_script.IntegerVariable("Count", "Another integer", False, 5, 1, 9)
name = user_script.StringVariable("Name", "A name", False, "")
