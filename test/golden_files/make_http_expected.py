# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# Stand-in classes for the library under test: no annotations needed.
# ruff: noqa: ANN001, ANN002, ANN201, ANN202, ANN204, E501

"""Builds native/crates/os_win/src/http/testdata/{url,proxy,net}.json: what today's Python does
for the updater's HTTP (Rust port stage J1, group I), read by native/crates/os_win/src/http/
tests.rs.

    python test/golden_files/make_http_expected.py <repo root> <out dir>

Run it with a temporary USERPROFILE. Only 127.0.0.1 with OS-picked ports is used: a small
scripted server on a thread answers `UpdateBackend.fetch` / `download` of
`gremlin/ui/update_model.py`; nothing leaves this PC. Three files:

- url.json:   `urljoin`, `urlparse` round trips, `quote` and the redirect handler's address
              (`HTTPRedirectHandler.http_error_302`), including its refusals and loop limits.
- proxy.json: which proxy `ProxyHandler` picks for environment and Internet Settings values
              (the real `getproxies_environment`, `getproxies_registry`, `proxy_bypass`).
- net.json:   scripted server replies and what `fetch` / `download` return for each.
"""

from __future__ import annotations

import hashlib
import io
import json
import os
import socket
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from types import SimpleNamespace

ROOT = (
    Path(sys.argv[1]).resolve()
    if len(sys.argv) > 1
    else Path(__file__).resolve().parents[2]
)
OUT = (
    Path(sys.argv[2])
    if len(sys.argv) > 2
    else ROOT / "native/crates/os_win/src/http/testdata"
)
TMP = Path(tempfile.mkdtemp(prefix="http_golden_"))
os.environ["USERPROFILE"] = str(TMP)
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.ui import update_model  # noqa: E402

TIMEOUT_MS = 400


# --- url.json ----------------------------------------------------------------------------

JOIN_CASES = [
    ("http://a/b/c/d;p?q", "g"),
    ("http://a/b/c/d;p?q", "./g"),
    ("http://a/b/c/d;p?q", "g/"),
    ("http://a/b/c/d;p?q", "/g"),
    ("http://a/b/c/d;p?q", "//g"),
    ("http://a/b/c/d;p?q", "?y"),
    ("http://a/b/c/d;p?q", "g?y"),
    ("http://a/b/c/d;p?q", "#s"),
    ("http://a/b/c/d;p?q", "g#s"),
    ("http://a/b/c/d;p?q", ";x"),
    ("http://a/b/c/d;p?q", "g;x"),
    ("http://a/b/c/d;p?q", ""),
    ("http://a/b/c/d;p?q", "."),
    ("http://a/b/c/d;p?q", "./"),
    ("http://a/b/c/d;p?q", ".."),
    ("http://a/b/c/d;p?q", "../"),
    ("http://a/b/c/d;p?q", "../g"),
    ("http://a/b/c/d;p?q", "../.."),
    ("http://a/b/c/d;p?q", "../../g"),
    ("http://a/b/c/d;p?q", "../../../g"),
    ("http://a/b/c/d;p?q", "/./g"),
    ("http://a/b/c/d;p?q", "/../g"),
    ("http://a/b/c/d;p?q", "g."),
    ("http://a/b/c/d;p?q", ".g"),
    ("http://a/b/c/d;p?q", "g.."),
    ("http://a/b/c/d;p?q", "..g"),
    ("http://a/b/c/d;p?q", "./../g"),
    ("http://a/b/c/d;p?q", "./g/."),
    ("http://a/b/c/d;p?q", "g/./h"),
    ("http://a/b/c/d;p?q", "g/../h"),
    ("http://a/b/c/d;p?q", "g;x=1/./y"),
    ("http://a/b/c/d;p?q", "http://x/y"),
    ("http://a/b/c/d;p?q", "https://x/y"),
    ("http://a/b/c/d;p?q", "ftp://x/y"),
    ("http://a/b/c/d;p?q", "file:///c:/x"),
    ("http://a", "g"),
    ("http://a", "/g"),
    ("http://a/", "g"),
    ("http://a/b", "g"),
    ("https://a/b/c", "http:g"),
    ("http://a/b/c", "http:g"),
    ("http://a/b/c", "http:"),
    ("http://127.0.0.1:8000/x/y", "/ok"),
    ("http://127.0.0.1:8000/x/y", "z%20z"),
    ("http://a/b//c", "d"),
    ("http://a/b/c/", "../d"),
    ("http://a/b/c/?z", "?y"),
]

REDIRECT_LOCATIONS = [
    "/ok",
    "ok",
    "../ok",
    "http://127.0.0.1:1/ok",
    "https://x.example/p",
    "//x.example/p",
    "http://x.example",
    "http://x.example?q=1",
    "/a b",
    "/a%20b",
    "/ä",
    "/é?x=ü",
    "ftp://x.example/f",
    "file:///c:/x",
    "javascript:alert(1)",
    "data:text/plain,x",
    "HTTP://X.EXAMPLE/Q",
    "/ok#frag",
    "?q=2",
    "#only",
    "",
    "  /padded ",
    "/tab\there",
    "/semi;colon;x",
    "/q?a=b&c=d",
    "http://[::1]:8000/ok",
    "/\\back",
]
REDIRECT_BASES = ["http://127.0.0.1:8000/dir/page?x=1", "https://api.example/a/b"]


def redirect_target(base: str, location: str, code: int = 302) -> dict:
    handler = urllib.request.HTTPRedirectHandler()
    handler.parent = SimpleNamespace(open=lambda new, timeout=None: new)
    req = urllib.request.Request(base)
    req.timeout = None
    headers = {"location": location}
    try:
        new = handler.http_error_302(req, io.BytesIO(b""), code, "Found", headers)
    except urllib.error.HTTPError as exc:
        return {"error": str(exc)}
    if new is None:
        return {"none": True}
    return {"url": new.full_url}


def loop_cases() -> list[dict]:
    """Chains of redirects: how many hops, repeats and the text of the refusal."""
    out = []
    for name, urls in {
        "ten": [f"http://h/c{i}" for i in range(1, 11)],
        "eleven": [f"http://h/c{i}" for i in range(1, 12)],
        "same_four": ["http://h/loop"] * 4,
        "same_five": ["http://h/loop"] * 5,
        "two_cycle": ["http://h/a", "http://h/b"] * 5,
    }.items():
        handler = urllib.request.HTTPRedirectHandler()
        handler.parent = SimpleNamespace(open=lambda new, timeout=None: new)
        req = urllib.request.Request("http://h/start")
        req.timeout = None
        result = None
        hops = 0
        for target in urls:
            try:
                new = handler.http_error_302(
                    req, io.BytesIO(b""), 302, "Found", {"location": target}
                )
            except urllib.error.HTTPError as exc:
                result = str(exc)
                break
            hops += 1
            req = new
            req.timeout = None
        out.append({"name": name, "targets": urls, "hops": hops, "error": result})
    return out


def url_json() -> dict:
    parse_cases = [
        "http://a/b;p?q#f",
        "HTTP://A/B",
        "a/b",
        "//h/p",
        "http:p",
        "http://h",
        "http://h?q",
        "?q",
        "#f",
        "http:///p",
        "http://h/p;a;b",
        "http://h/a;b/c;d",
        "x:y",
        "1x:y",
        "+x:y",
        "a+b-c.d:e",
        "\t http://h/p\n",
        "http://h/p\tq",
        "ftp://h/p;type=a",
        "mailto:x@y",
        "http://h:80/p",
        "http://u:p@h/p",
        "http://[::1]/p",
        "",
    ]
    return {
        "join": [
            {"base": b, "url": u, "joined": urllib.parse.urljoin(b, u)}
            for b, u in JOIN_CASES
        ],
        "parse": [
            {
                "url": u,
                "default": d,
                "parts": list(urllib.parse.urlparse(u, d)),
                "unparsed": urllib.parse.urlunparse(urllib.parse.urlparse(u, d)),
            }
            for u in parse_cases
            for d in ("", "http")
        ],
        "quote": [
            {
                "text": t,
                "quoted": urllib.parse.quote(
                    t, encoding="iso-8859-1", safe="!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"
                ),
            }
            for t in [
                "",
                "plain",
                "a b",
                "a%20b",
                "é",
                "ÿ",
                "\x01\x7f",
                "~._-",
                "a/b?c=d&e#f",
                "\u00e4\u00f6",
            ]
        ],
        "splitport": [
            {"host": h, "result": list(urllib.parse._splitport(h))}
            for h in [
                "h",
                "h:80",
                "h:",
                "h:x",
                "a:b:80",
                "a:b:",
                ":80",
                ":",
                "[::1]:80",
                "[::1]",
                "h:1:2x",
                "h:١٢",
            ]
        ],
        "redirect": [
            {"base": b, "location": loc, "code": 302, **redirect_target(b, loc)}
            for b in REDIRECT_BASES
            for loc in REDIRECT_LOCATIONS
        ],
        "loops": loop_cases(),
    }


# --- proxy.json --------------------------------------------------------------------------


class FakeKey:
    def Close(self) -> None:  # noqa: N802
        pass


class FakeWinreg:
    """`winreg` over a dict: ProxyEnable, ProxyServer, ProxyOverride (missing: OSError)."""

    HKEY_CURRENT_USER = 1

    def __init__(self, values: dict) -> None:
        self.values = values

    def OpenKey(self, *_a):  # noqa: N802
        return FakeKey()

    def QueryValueEx(self, _key, name):  # noqa: N802
        if name not in self.values:
            raise FileNotFoundError(2, "no value")
        return (self.values[name], 1)


def proxy_for(url: str, env: dict, registry: dict | None) -> dict:
    import winreg as real_winreg

    saved_env = dict(os.environ)
    for key in list(os.environ):
        if key.upper().endswith("_PROXY"):
            del os.environ[key]
    os.environ.update(env)
    sys.modules["winreg"] = FakeWinreg(registry or {})  # type: ignore[assignment]
    try:
        handler = urllib.request.ProxyHandler()
        req = urllib.request.Request(url)
        req.timeout = None
        scheme = req.type
        result: dict
        opened: list[str] = []

        def reopen(new, timeout=None):
            opened.append(new.type)
            if new.type not in ("http", "https"):
                raise urllib.error.URLError("unknown url type: %s" % new.type)
            return "reopened"

        handler.parent = SimpleNamespace(open=reopen)
        method = getattr(handler, f"{scheme}_open", None)
        if method is None:
            result = {"direct": True}
        else:
            try:
                out = method(req)
            except urllib.error.URLError as exc:
                result = {"url_error": str(exc.reason)}
            except ValueError as exc:
                result = {"value_error": str(exc)}
            else:
                if out == "reopened":
                    result = {"reopened_as": opened[-1], "hostport": req.host}
                elif req.host == urllib.request.Request(url).host:
                    result = {"direct": True}
                else:
                    result = {
                        "proxy": req.host,
                        "auth": req.headers.get("Proxy-authorization"),
                    }
        result["proxies"] = {
            k: v for k, v in sorted(urllib.request.getproxies().items())
        }
        return result
    finally:
        sys.modules["winreg"] = real_winreg
        os.environ.clear()
        os.environ.update(saved_env)


def proxy_json() -> list[dict]:
    envs = {
        "none": {},
        "http_proxy": {"http_proxy": "http://proxy.example:3128"},
        "HTTPS_PROXY": {"HTTPS_PROXY": "proxy2.example:8080"},
        "both": {"http_proxy": "http://p1:1", "https_proxy": "http://p2:2"},
        "auth": {"http_proxy": "http://user:pa%40ss@p1:1"},
        "auth_empty_pw": {"http_proxy": "http://user:@p1:1"},
        "user_only": {"http_proxy": "http://user@p1:1"},
        "empty_value": {"http_proxy": ""},
        "no_proxy": {"http_proxy": "http://p1:1", "no_proxy": "127.0.0.1,.example.com"},
        "no_proxy_star": {"http_proxy": "http://p1:1", "NO_PROXY": "*"},
        "no_proxy_port": {
            "http_proxy": "http://p1:1",
            "no_proxy": "127.0.0.1:8000, other",
        },
        "no_proxy_dot": {
            "http_proxy": "http://p1:1",
            "no_proxy": " .API.example.com ,",
        },
        "socks": {"http_proxy": "socks4://p1:1"},
        "https_scheme": {"http_proxy": "https://p1:1", "https_proxy": "https://p2:2"},
        "ftp_scheme": {"http_proxy": "ftp://p1:1"},
        "no_authority": {"http_proxy": "http:/p1"},
        "request_method": {"http_proxy": "http://p1:1", "REQUEST_METHOD": "GET"},
        "path_in_proxy": {"http_proxy": "http://p1:1/some/path"},
        "all_proxy": {"all_proxy": "http://p1:1"},
        "weird_name": {"x_proxy": "http://p1:1", "_proxy": "http://p3:3"},
    }
    regs = {
        "none": None,
        "off": {"ProxyEnable": 0, "ProxyServer": "p:1"},
        "all": {"ProxyEnable": 1, "ProxyServer": "winproxy:8080"},
        "per_scheme": {"ProxyEnable": 1, "ProxyServer": "http=a:1;https=b:2;ftp=c:3"},
        "http_only": {"ProxyEnable": 1, "ProxyServer": "http=a:1"},
        "socks_only": {"ProxyEnable": 1, "ProxyServer": "socks=s:9"},
        "socks_and_http": {"ProxyEnable": 1, "ProxyServer": "http=a:1;socks=s:9"},
        "with_type": {
            "ProxyEnable": 1,
            "ProxyServer": "http=https://a:1;https=http://b:2",
        },
        "bad_segment": {"ProxyEnable": 1, "ProxyServer": "http=a:1;nonsense;https=b:2"},
        "enable_no_server": {"ProxyEnable": 1},
        "override": {
            "ProxyEnable": 1,
            "ProxyServer": "winproxy:8080",
            "ProxyOverride": "127.*;*.corp.example;<local>;192.168.?.1;[ab]x",
        },
        "override_empty": {
            "ProxyEnable": 1,
            "ProxyServer": "winproxy:8080",
            "ProxyOverride": "",
        },
        "override_spaces": {
            "ProxyEnable": 1,
            "ProxyServer": "winproxy:8080",
            "ProxyOverride": " localhost ; API.GITHUB.COM ;",
        },
        "override_off": {
            "ProxyEnable": 0,
            "ProxyServer": "winproxy:8080",
            "ProxyOverride": "<local>",
        },
        "override_only": {"ProxyEnable": 1, "ProxyOverride": "<local>"},
    }
    urls = [
        "http://127.0.0.1:8000/x",
        "https://api.github.com/repos/x",
        "http://localhost/y",
        "http://intranet/z",
        "http://api.example.com/z",
        "https://a.corp.example/z",
        "http://192.168.1.1/z",
        "http://ax/z",
        "http://API.GITHUB.COM:80/z",
    ]
    out = []
    for ename, env in envs.items():
        for rname, reg in regs.items():
            if (
                rname not in ("none", "all", "override", "per_scheme")
                and ename != "none"
            ):
                continue
            for url in urls:
                if (
                    env.get("no_proxy") is None
                    and env.get("NO_PROXY") is None
                    and rname == "none"
                    and ename != "none"
                    and url not in urls[:3]
                ):
                    continue
                out.append(
                    {
                        "env": env,
                        "registry": reg,
                        "url": url,
                        "env_name": ename,
                        "reg_name": rname,
                        **proxy_for(url, env, reg),
                    }
                )
    return out


# --- net.json ----------------------------------------------------------------------------


def body_of(n: int) -> bytes:
    return bytes((i * 7 + 3) % 251 for i in range(n))


SCRIPT: dict[str, dict] = {
    "/ok": {"status": "200 OK", "body_len": 5},
    "/empty": {"status": "200 OK", "body_len": 0},
    "/nocontent": {"status": "204 No Content", "body_len": 0, "no_length": True},
    "/big": {"status": "200 OK", "body_len": 200_000},
    "/exact": {"status": "200 OK", "body_len": 131_072},
    "/chunked": {"status": "200 OK", "chunks": [3, 3, 1]},
    "/chunked_big": {"status": "200 OK", "chunks": [70_000, 70_000, 1000]},
    "/until_close": {"status": "200 OK", "body_len": 300, "no_length": True},
    "/notfound": {"status": "404 Not Found", "body_len": 3},
    "/nope": {"status": "404 Nope", "body_len": 0},
    "/noreason": {"status": "404", "body_len": 0},
    "/e500": {"status": "500 Internal Server Error", "body_len": 3},
    "/e503": {"status": "503 Service Unavailable", "body_len": 0},
    "/e401": {
        "status": "401 Unauthorized",
        "body_len": 0,
        "headers": [["WWW-Authenticate", "Basic realm=x"]],
    },
    "/e407": {"status": "407 Proxy Authentication Required", "body_len": 0},
    "/e304": {"status": "304 Not Modified", "body_len": 0, "no_length": True},
    "/e300": {
        "status": "300 Multiple Choices",
        "body_len": 0,
        "headers": [["Location", "/ok"]],
    },
    "/r301": {
        "status": "301 Moved Permanently",
        "headers": [["Location", "/ok"]],
        "body_len": 0,
    },
    "/r302": {"status": "302 Found", "headers": [["Location", "/ok"]], "body_len": 0},
    "/r303": {
        "status": "303 See Other",
        "headers": [["Location", "/ok"]],
        "body_len": 0,
    },
    "/r307": {
        "status": "307 Temporary Redirect",
        "headers": [["Location", "/ok"]],
        "body_len": 0,
    },
    "/r308": {
        "status": "308 Permanent Redirect",
        "headers": [["Location", "/ok"]],
        "body_len": 0,
    },
    "/rabs": {
        "status": "302 Found",
        "headers": [["Location", "{base}/ok"]],
        "body_len": 0,
    },
    "/rrel": {"status": "302 Found", "headers": [["Location", "../ok"]], "body_len": 0},
    "/dir/rrel": {
        "status": "302 Found",
        "headers": [["Location", "../ok"]],
        "body_len": 0,
    },
    "/rscheme": {
        "status": "302 Found",
        "headers": [["Location", "//{host}/ok"]],
        "body_len": 0,
    },
    "/rnopath": {
        "status": "302 Found",
        "headers": [["Location", "{base}"]],
        "body_len": 0,
    },
    "/rspace": {
        "status": "302 Found",
        "headers": [["Location", "/a b"]],
        "body_len": 0,
    },
    "/a%20b": {"status": "200 OK", "body_len": 4},
    "/rquery": {
        "status": "302 Found",
        "headers": [["Location", "/ok?x=1"]],
        "body_len": 0,
    },
    "/rfrag": {
        "status": "302 Found",
        "headers": [["Location", "/ok#frag"]],
        "body_len": 0,
    },
    "/ruri": {"status": "302 Found", "headers": [["URI", "/ok"]], "body_len": 0},
    "/rnoloc": {"status": "302 Found", "body_len": 0},
    "/rfile": {
        "status": "302 Found",
        "headers": [["Location", "file:///c:/x"]],
        "body_len": 0,
    },
    "/rdata": {
        "status": "302 Found",
        "headers": [["Location", "data:text/plain,x"]],
        "body_len": 0,
    },
    "/rloop": {
        "status": "302 Found",
        "headers": [["Location", "/rloop"]],
        "body_len": 0,
    },
    "/rping": {
        "status": "302 Found",
        "headers": [["Location", "/rpong"]],
        "body_len": 0,
    },
    "/rpong": {
        "status": "302 Found",
        "headers": [["Location", "/rping"]],
        "body_len": 0,
    },
    "/rdeep": {
        "status": "302 Found",
        "headers": [["Location", "/rdeep1"]],
        "body_len": 0,
    },
    "/rtoobig": {"status": "400 Bad Request", "body_len": 0},
    "/slow_headers": {"mode": "stall_before_headers"},
    "/slow_body": {
        "status": "200 OK",
        "body_len": 100,
        "send": 10,
        "mode": "stall_after_part",
    },
    "/slow_chunked": {"status": "200 OK", "chunks": [5], "mode": "stall_after_part"},
    "/truncated": {
        "status": "200 OK",
        "body_len": 100,
        "send": 10,
        "mode": "close_after_part",
    },
    "/truncated_big": {
        "status": "200 OK",
        "body_len": 150_000,
        "send": 70_000,
        "mode": "close_after_part",
    },
    "/truncated_chunked": {
        "status": "200 OK",
        "chunks": [3, 3],
        "mode": "close_after_first_chunk",
    },
    "/hangup": {"mode": "close_immediately"},
    "/garbage": {"mode": "garbage"},
    "/http10": {
        "status": "200 OK",
        "body_len": 6,
        "version": "HTTP/1.0",
        "no_length": True,
    },
}
for i in range(1, 12):
    SCRIPT[f"/rdeep{i}"] = {
        "status": "302 Found",
        "headers": [["Location", f"/rdeep{i + 1}" if i < 11 else "/ok"]],
        "body_len": 0,
    }
SCRIPT["/rdeep9"]["headers"] = [["Location", "/rdeep10"]]
SCRIPT["/rtenok"] = {
    "status": "302 Found",
    "headers": [["Location", "/rdeep3"]],
    "body_len": 0,
}


class Server:
    def __init__(self) -> None:
        self.sock = socket.socket()
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(16)
        self.port = self.sock.getsockname()[1]
        self.base = f"http://127.0.0.1:{self.port}"
        self.requests: list[dict] = []
        self.stop = False
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self) -> None:
        self.sock.settimeout(0.2)
        while not self.stop:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                continue
            threading.Thread(target=self.handle, args=(conn,), daemon=True).start()

    def handle(self, conn: socket.socket) -> None:
        try:
            data = b""
            conn.settimeout(5)
            while b"\r\n\r\n" not in data:
                part = conn.recv(4096)
                if not part:
                    return
                data += part
            head = data.split(b"\r\n\r\n")[0].decode("latin-1")
            lines = head.split("\r\n")
            method, path, version = lines[0].split(" ", 2)
            headers = {}
            for line in lines[1:]:
                k, _, v = line.partition(":")
                headers[k.strip().lower()] = v.strip()
            self.requests.append({"method": method, "path": path, "headers": headers})
            spec = SCRIPT.get(path)
            if spec is None:
                conn.sendall(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                return
            self.reply(conn, spec)
        except OSError:
            pass
        finally:
            try:
                conn.close()
            except OSError:
                pass

    def reply(self, conn: socket.socket, spec: dict) -> None:
        mode = spec.get("mode", "")
        if mode == "close_immediately":
            return
        if mode == "garbage":
            conn.sendall(b"\x00\x01 this is not http\r\n\r\n")
            return
        if mode == "stall_before_headers":
            time.sleep(2)
            return
        host = f"127.0.0.1:{self.port}"
        version = spec.get("version", "HTTP/1.1")
        out = f"{version} {spec['status']}\r\n"
        for k, v in spec.get("headers", []):
            out += f"{k}: {v.replace('{base}', self.base).replace('{host}', host)}\r\n"
        chunks = spec.get("chunks")
        if chunks is not None:
            out += "Transfer-Encoding: chunked\r\n"
        elif not spec.get("no_length"):
            out += f"Content-Length: {spec.get('body_len', 0)}\r\n"
        out += "Connection: close\r\n\r\n"
        conn.sendall(out.encode("latin-1"))
        if chunks is not None:
            for i, n in enumerate(chunks):
                conn.sendall(f"{n:x}\r\n".encode() + body_of(n) + b"\r\n")
                if mode == "close_after_first_chunk" and i == 0:
                    return
                if mode == "stall_after_part":
                    time.sleep(2)
                    return
            conn.sendall(b"0\r\n\r\n")
            return
        body = body_of(spec.get("body_len", 0))
        send = spec.get("send", len(body))
        conn.sendall(body[:send])
        if mode == "stall_after_part":
            time.sleep(2)

    def close(self) -> None:
        self.stop = True
        self.sock.close()


def run_fetch(backend, url: str) -> dict:
    try:
        data = backend.fetch(url, TIMEOUT_MS)
    except Exception as exc:  # noqa: BLE001
        return {"error": str(exc)}
    return {"ok_len": len(data), "ok_sha": hashlib.sha256(data).hexdigest()}


def run_download(
    backend, url: str, part: Path, cancel_after: int | None = None
) -> dict:
    progress: list[int] = []
    cancelled_flag = {"n": 0}

    def cancelled() -> bool:
        cancelled_flag["n"] += 1
        return cancel_after is not None and cancelled_flag["n"] > cancel_after

    kind, text = backend.download(
        url, str(part), TIMEOUT_MS, progress.append, cancelled
    )
    size = part.stat().st_size if part.exists() else None
    sha = hashlib.sha256(part.read_bytes()).hexdigest() if part.exists() else None
    return {
        "kind": kind,
        "text": text.replace(str(TMP).replace("\\", "\\\\"), "{tmp}"),
        "progress": progress,
        "size": size,
        "sha": sha,
    }


def net_json() -> dict:
    server = Server()
    backend = update_model.UpdateBackend.__new__(update_model.UpdateBackend)
    cases = []
    for path in SCRIPT:
        url = server.base + path
        part = TMP / "dl" / (path.strip("/").replace("/", "_") + ".part")
        part.parent.mkdir(exist_ok=True)
        cases.append(
            {
                "path": path,
                "fetch": run_fetch(backend, url),
                "download": run_download(backend, url, part),
            }
        )
    # Request headers as Python sends them.
    server.requests.clear()
    run_fetch(backend, server.base + "/ok")
    fetch_headers = dict(server.requests[-1]["headers"])
    server.requests.clear()
    run_download(backend, server.base + "/ok", TMP / "dl" / "h.part")
    download_headers = dict(server.requests[-1]["headers"])
    # Redirect hops count: how many requests the server saw for each chain.
    chain_requests = {}
    for path in ["/rdeep", "/rloop", "/rping", "/r302", "/rtenok"]:
        server.requests.clear()
        run_fetch(backend, server.base + path)
        chain_requests[path] = [r["path"] for r in server.requests]
    # The fixed tails: addresses that never reach the server.
    others = {}
    dead = socket.socket()
    dead.bind(("127.0.0.1", 0))
    dead_port = dead.getsockname()[1]
    dead.close()
    for name, url in {
        "refused": f"http://127.0.0.1:{dead_port}/x",
        "ftp": "ftp://x/y",
        "file": "file:///c:/x",
        "noscheme": "x",
        "empty": "",
        "nohost": "http:///x",
        "nonnumeric_port": "http://127.0.0.1:abc/x",
        "port_too_big": "http://127.0.0.1:99999/x",
        "space": f"{server.base}/x y",
        "ctl_host": "http://a\x01b/x",
        "colon_only": "http://127.0.0.1:/ok".replace(
            "127.0.0.1", f"127.0.0.1:{server.port}"
        )[:0]
        or "http:x",
        "userinfo": f"http://user@127.0.0.1:{server.port}/ok",
        "upper_scheme": f"HTTP://127.0.0.1:{server.port}/ok",
        "wrapped": f"<URL:{server.base}/ok>",
        "padded": f"  {server.base}/ok  ",
        "fragment": f"{server.base}/ok#frag",
        "query": f"{server.base}/ok?a=b",
        "bare_host": server.base,
    }.items():
        part = TMP / "dl" / f"o_{name}.part"
        norm = lambda r, b=server.base: json.loads(  # noqa: E731
            json.dumps(r, ensure_ascii=False).replace(b, "{base}")
        )
        others[name] = {
            "url": url.replace(server.base, "{base}")
            .replace(f"127.0.0.1:{dead_port}", "127.0.0.1:{dead}")
            .replace(f"127.0.0.1:{server.port}", "127.0.0.1:{port}"),
            "fetch": norm(run_fetch(backend, url)),
            "download": norm(run_download(backend, url, part)),
        }
    # Download edge cases.
    nodir = TMP / "no_such_dir" / "a.part"
    edge = {
        "write_missing_dir": run_download(backend, server.base + "/ok", nodir),
        "cancel_at_once": run_download(
            backend, server.base + "/big", TMP / "dl" / "c0.part", 0
        ),
        "cancel_after_two": run_download(
            backend, server.base + "/big", TMP / "dl" / "c2.part", 2
        ),
    }
    server.close()
    return {
        "script": SCRIPT,
        "timeout_ms": TIMEOUT_MS,
        "cases": cases,
        "fetch_headers": fetch_headers,
        "download_headers": download_headers,
        "chain_requests": chain_requests,
        "others": others,
        "edge": edge,
    }


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, doc in (
        ("url", url_json()),
        ("proxy", proxy_json()),
        ("net", net_json()),
    ):
        (OUT / f"{name}.json").write_text(
            json.dumps(doc, ensure_ascii=False, separators=(",", ":")) + "\n",
            encoding="utf-8",
        )
        print(name, "ok")


main()
