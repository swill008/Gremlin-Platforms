# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Update backend tests (J2-W4A).

python test/golden_files/make_update_backend.py <repo root> test/golden_files/update_backend.json
(run with a temporary USERPROFILE; it sets one itself; the only network is a scripted server
on 127.0.0.1 with an OS-picked port: nothing leaves this PC, and nothing starts an installer).

It drives `gremlin.ui.update_model.UpdateBackend` (the Python class the Rust
`RustUpdateBackend` replaces) over the program's real settings file in a temporary folder and
records: the settings it reads and writes (as text and flags), the pending-update pair, what
`fetch` and `download` answer for the scripted server's replies (bytes or the failure text,
the file written, the progress it reported, the headers the request carried), and the
offline switch."""

import http.server
import json
import os
import pathlib
import sys
import tempfile
import threading

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="update-backend-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.pop("GREMLIN_OFFLINE", None)

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.config import Configuration  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402
from gremlin.ui import update_model  # noqa: E402

out = {}

# ---------------------------------------------------------------- the settings
cfg = Configuration()
for section, group, name, kind, initial, text in [
    ("global", "general", "check-for-updates", PropertyType.Bool, True, "Check."),
    ("global", "internal", "skipped-update-version", PropertyType.String, "", "Skipped."),
    ("global", "internal", "last-run-version", PropertyType.String, "", "Last."),
    ("global", "internal", "update-feed-url", PropertyType.String, "", "Feed."),
]:
    cfg.register(section, group, name, kind, initial, text, {})
backend = update_model.UpdateBackend()
settings = []


def snapshot():
    return {
        "check_for_updates": backend.check_for_updates(),
        "feed_url": backend.feed_url(),
        "skipped_version": backend.skipped_version(),
        "last_run_version": backend.last_run_version(),
        "pending": list(backend.pending()),
    }


settings.append({"step": "defaults", **snapshot()})
backend.set_skipped_version("1.2.3")
settings.append({"step": "skip 1.2.3", **snapshot()})
backend.set_last_run_version("1.0.39")
settings.append({"step": "last run", **snapshot()})
backend.set_pending("1.3.0", "C:\\Users\\x\\updates\\Setup-1.3.0.exe")
settings.append({"step": "pending", **snapshot()})
backend.set_pending("", "")
settings.append({"step": "pending cleared", **snapshot()})
cfg.set("global", "general", "check-for-updates", False)
cfg.set("global", "internal", "update-feed-url", "http://127.0.0.1:1/feed")
settings.append({"step": "off and a feed", **snapshot()})
backend.save_now()
out["settings"] = settings
out["pending_keys"] = [list(update_model._PENDING), list(update_model._PENDING_SETUP)]

# ------------------------------------------------------------- the scripted server
BODY = bytes(range(256)) * 700  # 179,200 bytes: three chunks of 64 KiB and a bit
seen = []


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        seen.append({"path": self.path, "headers": {k: v for k, v in self.headers.items()}})
        if self.path == "/ok":
            self.send_response(200)
            self.send_header("Content-Length", str(len(BODY)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(BODY)
        elif self.path == "/empty":
            self.send_response(200)
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
        else:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
port = server.server_address[1]
threading.Thread(target=server.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{port}"

net = []
for path in ("/ok", "/empty", "/missing"):
    seen.clear()
    try:
        got = {"bytes": len(backend.fetch(base + path, 5000)), "error": None}
    except Exception as exc:  # noqa: BLE001
        got = {"bytes": None, "error": str(exc)}
    net.append({"kind": "fetch", "path": path, **got, "request": [dict(s, headers={
        k: v for k, v in s["headers"].items() if k != "Host"}) for s in seen]})
for path in ("/ok", "/empty", "/missing"):
    seen.clear()
    part = tmp / ("part" + path.replace("/", "_"))
    progress = []
    result = backend.download(base + path, str(part), 5000, progress.append, lambda: False)
    net.append({"kind": "download", "path": path, "result": list(result), "progress": progress[:],
                "file_size": part.stat().st_size if part.exists() else None,
                "request": [dict(s, headers={k: v for k, v in s["headers"].items() if k != "Host"})
                            for s in seen]})
# Cancelled before the first chunk.
part = tmp / "part_cancelled"
progress = []
result = backend.download(base + "/ok", str(part), 5000, progress.append, lambda: True)
net.append({"kind": "download", "path": "/ok", "cancelled": True, "result": list(result),
            "progress": progress[:], "file_size": part.stat().st_size if part.exists() else None})
# The part file cannot be created.
result = backend.download(base + "/ok", str(tmp / "no folder" / "part"), 5000, lambda n: None, lambda: False)
net.append({"kind": "download", "path": "/ok", "no_folder": True, "result": [result[0], "<text>"]})
# A scheme urllib would open that is no web address.
try:
    backend.fetch("file:///C:/x", 5000)
    error = None
except Exception as exc:  # noqa: BLE001
    error = str(exc)
net.append({"kind": "fetch", "path": "file", "error": error})
server.shutdown()
out["net"] = net
out["chunk"] = update_model._CHUNK
out["body_len"] = len(BODY)

# ----------------------------------------------------------------- offline
os.environ["GREMLIN_OFFLINE"] = "1"
offline = {"offline": backend.offline()}
try:
    backend.fetch("http://127.0.0.1:1/x", 1000)
    offline["fetch"] = None
except Exception as exc:  # noqa: BLE001
    offline["fetch"] = str(exc)
offline["download"] = list(backend.download("http://127.0.0.1:1/x", str(tmp / "off"), 1000, lambda n: None, lambda: False))
os.environ["GREMLIN_OFFLINE"] = ""
offline["empty_value"] = backend.offline()
os.environ.pop("GREMLIN_OFFLINE")
offline["unset"] = backend.offline()
out["offline"] = offline

OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}")
