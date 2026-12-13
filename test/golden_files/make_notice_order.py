# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/notice_order.json: the order and thread in which
today's `gremlin.signal` (PySide6) calls its slots, the order the screens'
tests pin (test_notice_hub.py, test_notice_hub_app.py and the owner-notice
tests). The Rust notice hub (native/crates/core/src/notices/hub.rs, J1 group
B) must call its subscribers in the same order, on the same thread, at the
same moment.

Each case is a list of rows `[label, thread, args]` in the order the slots
ran. `thread` is "main" or "worker". A case that sends from another thread
is recorded twice: what had run when `send` returned ("at_once") and what
ran after the main thread's events were processed ("after_loop"). The kinds
of subscriber are Qt's connection types, as the screens use them:
`auto` (the default connect; `Delivery::Auto`), `queued`
(`QueuedConnection`; `Delivery::Queued`) and `direct`
(`DirectConnection`; `Delivery::Direct`).

Cases:
- `topics`: every one of the 27 topics with three Auto subscribers, sent on
  the main thread and on another thread, with its arguments;
- `mixed`: Auto, Queued and Direct subscribers on one topic, sent from each
  thread (subscription order, who runs at once);
- `across_topics`: queued notices of different topics keep one global send
  order, from either thread;
- `nested`: a subscriber that sends again (an Auto one runs the inner
  subscribers at once, a Queued one after the current event);
- `raising`: a subscriber that raises does not stop the rest;
- `removal`: a queued notice posted before a subscriber is removed still
  reaches it; one posted before a subscriber was added does not;
- `main_while_pending`: a main-thread Auto send while a queued one waits.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_notice_order.py [out.json]

It sets a temporary USERPROFILE and an offscreen Qt platform; it touches no
device, clipboard or window.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="notice_order_")
os.environ["QT_QPA_PLATFORM"] = "offscreen"
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore, QtGui  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import signal as signal_module  # noqa: E402

OUT = Path(__file__).with_name("notice_order.json")

# Arguments for the topics that carry them (gremlin/signal.py).
ARGS = {
    "inputItemChanged": [7],
    "setInputIndex": [2],
    "modeRenamed": ["Old", "New"],
    "modeDeleted": ["Gone"],
    "openOscModuleSetupAt": ["Feedback"],
    "showError": ["message", "details"],
    "showNotification": ["title", "text"],
}

CONNECTION = {
    "auto": QtCore.Qt.ConnectionType.AutoConnection,
    "queued": QtCore.Qt.ConnectionType.QueuedConnection,
    "direct": QtCore.Qt.ConnectionType.DirectConnection,
}

app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication(["notice_order"])
assert QtGui.QGuiApplication.platformName() == "offscreen"
hub = signal_module.signal
log: list[list] = []
Slot = Callable[..., None]
Job = Callable[[], None]
Pairs = list[tuple[str, Slot]]


def where() -> str:
    return "main" if threading.current_thread() is threading.main_thread() else "worker"


def record(label: str) -> Slot:
    def slot(*args: Any) -> None:  # noqa: ANN401
        log.append([label, where(), list(args)])

    return slot


def settle() -> None:
    for _ in range(5):
        app.processEvents()


def on_worker(job: Job) -> None:
    thread = threading.Thread(target=job, name="notice-order-worker")
    thread.start()
    thread.join(10)
    assert not thread.is_alive()


def topics() -> list[str]:
    return [n for n, v in vars(type(hub)).items() if isinstance(v, QtCore.Signal)]


def connect(name: str, label: str, kind: str, slot: Slot | None = None) -> Slot:
    slot = slot or record(label)
    getattr(hub, name).connect(slot, CONNECTION[kind])
    return slot


def disconnect(name: str, slot: Slot) -> None:
    getattr(hub, name).disconnect(slot)


def emit(name: str, *args: Any) -> None:  # noqa: ANN401
    getattr(hub, name).emit(*args)


def take() -> list[list]:
    rows = list(log)
    log.clear()
    return rows


def sent(job: Job) -> dict:
    """What `job` (a send on the main thread) did at once and after the loop."""
    log.clear()
    job()
    at_once = take()
    settle()
    return {"at_once": at_once, "after_loop": take()}


def sent_from_worker(job: Job) -> dict:
    log.clear()
    on_worker(job)
    at_once = take()
    settle()
    return {"at_once": at_once, "after_loop": take()}


def case(subscribe: Callable[[], Pairs], job: Job) -> dict:
    """The case run from the main thread and from a worker thread; `subscribe`
    returns the (name, slot) pairs to disconnect afterwards."""
    result = {}
    for origin, runner in (("main", sent), ("worker", sent_from_worker)):
        pairs = subscribe()
        result[origin] = runner(job)
        for name, slot in pairs:
            disconnect(name, slot)
    return result


def per_topic() -> dict:
    result = {}
    for name in topics():
        args = ARGS.get(name, [])

        def subscribe(name: str = name) -> Pairs:
            return [(name, connect(name, label, "auto")) for label in "ABC"]

        result[name] = case(subscribe, lambda name=name, args=args: emit(name, *args))
    return result


def mixed() -> dict:
    kinds = [
        ("A", "auto"),
        ("B", "queued"),
        ("C", "direct"),
        ("D", "auto"),
        ("E", "queued"),
    ]

    def subscribe() -> Pairs:
        return [
            ("modeRenamed", connect("modeRenamed", label, kind))
            for label, kind in kinds
        ]

    result = case(subscribe, lambda: emit("modeRenamed", "x", "y"))
    result["subscribers"] = [list(k) for k in kinds]
    return result


def across_topics() -> dict:
    def subscribe() -> Pairs:
        pairs = []
        for name, label in (
            ("modesChanged", "modes"),
            ("profileChanged", "profile"),
            ("configChanged", "config"),
        ):
            pairs.append((name, connect(name, label, "queued")))
        return pairs

    def job() -> None:
        emit("modesChanged")
        emit("profileChanged")
        emit("modesChanged")
        emit("configChanged")
        emit("profileChanged")

    return case(subscribe, job)


def nested() -> dict:
    result = {}

    # An Auto subscriber of "modesChanged" sends "profileChanged" (Auto and Queued
    # subscribers there); the rest of modesChanged's subscribers come after the
    # inner Auto ones, the inner Queued one after the event.
    def subscribe() -> Pairs:
        pairs = [
            ("profileChanged", connect("profileChanged", "inner-auto", "auto")),
            ("profileChanged", connect("profileChanged", "inner-queued", "queued")),
        ]

        def first(*_args: Any) -> None:  # noqa: ANN401
            log.append(["outer-first", where(), []])
            emit("profileChanged")

        pairs.append(("modesChanged", connect("modesChanged", "", "auto", first)))
        pairs.append(("modesChanged", connect("modesChanged", "outer-second", "auto")))
        return pairs

    result["auto_sends_auto_and_queued"] = case(subscribe, lambda: emit("modesChanged"))

    def subscribe_queued() -> Pairs:
        pairs = [("profileChanged", connect("profileChanged", "inner-auto", "auto"))]

        def first(*_args: Any) -> None:  # noqa: ANN401
            log.append(["outer-queued-first", where(), []])
            emit("profileChanged")

        pairs.append(("modesChanged", connect("modesChanged", "", "queued", first)))
        pairs.append(
            ("modesChanged", connect("modesChanged", "outer-queued-second", "queued"))
        )
        return pairs

    result["queued_sends_auto"] = case(subscribe_queued, lambda: emit("modesChanged"))
    return result


def raising() -> dict:
    def subscribe() -> Pairs:
        def boom(*_args: Any) -> None:  # noqa: ANN401
            log.append(["B-raises", where(), []])
            raise ValueError("slot error")

        return [
            ("profileChanged", connect("profileChanged", "A", "auto")),
            ("profileChanged", connect("profileChanged", "", "auto", boom)),
            ("profileChanged", connect("profileChanged", "C", "auto")),
            ("profileChanged", connect("profileChanged", "D", "queued")),
        ]

    stderr = sys.stderr
    sys.stderr = open(os.devnull, "w", encoding="utf-8")  # PySide prints the traceback
    try:
        return case(subscribe, lambda: emit("profileChanged"))
    finally:
        sys.stderr.close()
        sys.stderr = stderr


def removal() -> dict:
    result = {}
    # Posted from the worker, then the subscriber is removed before the loop runs.
    gone = connect("configChanged", "removed-after-post", "auto")
    log.clear()
    on_worker(lambda: emit("configChanged"))
    disconnect("configChanged", gone)
    settle()
    result["removed_after_post"] = take()
    # Posted, then a subscriber is added: it does not hear that notice.
    log.clear()
    on_worker(lambda: emit("configChanged"))
    late = connect("configChanged", "added-after-post", "auto")
    settle()
    result["added_after_post"] = take()
    emit("configChanged")
    settle()
    result["added_then_main_send"] = take()
    disconnect("configChanged", late)
    # The same on the main thread with a Queued subscriber.
    queued = connect("configChanged", "queued-removed-after-post", "queued")
    log.clear()
    emit("configChanged")
    disconnect("configChanged", queued)
    settle()
    result["queued_main_removed_after_post"] = take()
    return result


def main_while_pending() -> dict:
    queued = connect("modesChanged", "queued-modes", "queued")
    auto = connect("profileChanged", "auto-profile", "auto")
    log.clear()
    emit("modesChanged")
    emit("profileChanged")
    at_once = take()
    settle()
    after = take()
    disconnect("modesChanged", queued)
    disconnect("profileChanged", auto)
    return {"at_once": at_once, "after_loop": after}


def build() -> dict:
    return {
        "note": "make_notice_order.py: gremlin.signal under PySide6 today; rows are "
        "[label, thread, args]",
        "topics": per_topic(),
        "mixed": mixed(),
        "across_topics": across_topics(),
        "nested": nested(),
        "raising": raising(),
        "removal": removal(),
        "main_while_pending": main_while_pending(),
    }


def main() -> int:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    data = build()
    assert len(data["topics"]) == 27
    out.write_text(json.dumps(data, indent=1, sort_keys=False) + "\n", encoding="utf-8")
    print(f"wrote {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
