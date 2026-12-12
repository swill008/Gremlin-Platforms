# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: a thread the script starts itself calls gremlin.clock."""

import threading

from gremlin import clock
from gremlin.user_script import periodic

result: list = []


@periodic(1.0)
def from_a_thread() -> None:
    """Calls gremlin.clock.monotonic on a thread of its own."""

    def work() -> None:
        try:
            result.append(clock.monotonic() >= 0)
        except RuntimeError as error:
            result.append(str(error))

    thread = threading.Thread(target=work)
    thread.start()
    thread.join()
