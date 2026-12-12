# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: builds its variable after a pause, so two loads overlap."""

import time

from gremlin import user_script

time.sleep(0.4)
count = user_script.IntegerVariable("Count", "An integer", True, 3, 0, 100)
seen = count.value
