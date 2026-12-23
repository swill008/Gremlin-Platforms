# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The reusable memory measuring tool: starts ONE Gremlin-Platforms test copy,
runs a list of steps through its control pipe and records the copy's memory
after each step (one JSON line per step). Windows only; standard library +
ctypes. The lead may later add it to the trace (claude/audits/2026-12-22-memory/).

The recipe, the safety proof and the figures: claude/audits/2026-12-22-memory/RECIPE.md.

Safety (all proven in RECIPE.md): the copy runs in test mode (--test-api and
GREMLIN_TEST_API=1: fake drivers, no second-copy check, real ports refuse), with its
own temp USERPROFILE under --allow-root (default E:\\RustBuild\\mem). Data copied
with --data-from skips api, gremlin.lock, voices, _Old, backup, logs, updates and
export, loses "screen saver mode/devices.json", and has Screen Saver Mode, Start with
Windows, HidHide on start and the saved tool-window places switched off. This tool
only ever stops the process it started, by its own pid.

Steps file (JSON list; each item has an optional "name"):
  {"action": "open", "id": "tools.options"}      window.open (wait true); remembers the
  title
  {"action": "close", "id": "tools.options"}     closes the window that id opened
  {"action": "close_all"}                        window.close_all
  {"action": "page", "id": "view.deviceBindings"} command.run (a page in the main
  window)
  {"action": "tray_in"} / {"action": "tray_out"} minimize the main window to the tray /
  restore
  {"action": "wait", "seconds": 5}
  {"action": "call", "call": "run.start", "args": {}}   any control call
  {"action": "input", "device": "Test Stick", "kind": "axis", "id": 1,
   "rate_hz": 60, "seconds": 5}                  fake stick input at a set rate (sine
   wave)
  {"action": "mark"}                             only record
A "start" row is recorded first; every row is taken after --settle seconds (default 30:
memory settles slowly).

Switch comparison: each --qt-env "NAME=VALUE[,NAME=VALUE...]" is one Qt switch set
(repeatable);
the steps run once for the baseline (no switches) and once per set, each in its own copy
and
home, and one table is printed per set, then one table of private MiB per step across
the sets.
--graphics-flags adds the two graphics start flags (--release-hidden-graphics,
--shared-graphics-device) as two more sets. The copy starts through tools/test_copy.py
(--test-home); the real data folder is fingerprinted before and after the whole run.
"""

from __future__ import annotations

import argparse
import ctypes
import fnmatch
import json
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools" / "gremlin_mcp"))
import mcp_ctl_client as ctl  # noqa: E402  (tools/gremlin_mcp/)

sys.path.insert(0, str(ROOT / "tools"))
import test_copy  # noqa: E402  (tools/test_copy.py: the one way to start a test copy)
from test_copy import (  # noqa: E402,F401
    DATA,
    DEPLOY,
    MARKER,
    check_paths,
    copy_user_data,
    set_cfg,
)

GPU_PATTERNS = [
    "nv*",
    "amd*",
    "ati*",
    "igd*",
    "d3d*",
    "opengl*",
    "vulkan*",
    "dxgi*",
    "igc*",
]

k32 = ctypes.WinDLL("kernel32", use_last_error=True)
u32 = ctypes.WinDLL("user32", use_last_error=True)
HANDLE = ctypes.c_void_p
for fn, res, args in [
    (k32.OpenProcess, HANDLE, [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]),
    (k32.CloseHandle, wintypes.BOOL, [HANDLE]),
    (
        k32.GetProcessHandleCount,
        wintypes.BOOL,
        [HANDLE, ctypes.POINTER(wintypes.DWORD)],
    ),
    (k32.K32QueryWorkingSet, wintypes.BOOL, [HANDLE, ctypes.c_void_p, wintypes.DWORD]),
    (
        k32.K32EnumProcessModulesEx,
        wintypes.BOOL,
        [
            HANDLE,
            ctypes.c_void_p,
            wintypes.DWORD,
            ctypes.POINTER(wintypes.DWORD),
            wintypes.DWORD,
        ],
    ),
    (
        k32.K32GetModuleFileNameExW,
        wintypes.DWORD,
        [HANDLE, HANDLE, wintypes.LPWSTR, wintypes.DWORD],
    ),
    (k32.CreateToolhelp32Snapshot, HANDLE, [wintypes.DWORD, wintypes.DWORD]),
    (u32.ShowWindow, wintypes.BOOL, [HANDLE, ctypes.c_int]),
    (u32.GetWindowRect, wintypes.BOOL, [HANDLE, ctypes.POINTER(wintypes.RECT)]),
    (u32.IsWindowVisible, wintypes.BOOL, [HANDLE]),
    (u32.GetWindow, HANDLE, [HANDLE, wintypes.UINT]),
    (
        u32.SetWindowPos,
        wintypes.BOOL,
        [
            HANDLE,
            HANDLE,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
            wintypes.UINT,
        ],
    ),
    (
        u32.GetWindowThreadProcessId,
        wintypes.DWORD,
        [HANDLE, ctypes.POINTER(wintypes.DWORD)],
    ),
    (u32.MonitorFromRect, HANDLE, [ctypes.POINTER(wintypes.RECT), wintypes.DWORD]),
]:
    fn.restype, fn.argtypes = res, args
try:
    ctypes.windll.shcore.SetProcessDpiAwareness(
        2
    )  # physical pixels, like the program's
except OSError:
    u32.SetProcessDPIAware()


class MemCounters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
        (n, ctypes.c_size_t)
        for n in (
            "PeakWorkingSetSize",
            "WorkingSetSize",
            "QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage",
            "QuotaPeakNonPagedPoolUsage",
            "QuotaNonPagedPoolUsage",
            "PagefileUsage",
            "PeakPagefileUsage",
            "PrivateUsage",
        )
    ]


class MonitorInfoEx(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("rcMonitor", wintypes.RECT),
        ("rcWork", wintypes.RECT),
        ("dwFlags", wintypes.DWORD),
        ("szDevice", ctypes.c_wchar * 32),
    ]


class ThreadEntry(ctypes.Structure):
    _fields_ = [
        (n, wintypes.DWORD)
        for n in (
            "dwSize",
            "cntUsage",
            "th32ThreadID",
            "th32OwnerProcessID",
            "tpBasePri",
            "tpDeltaPri",
            "dwFlags",
        )
    ]


# ---- measuring
# ------------------------------------------------------------------------


def private_working_set(h: object) -> int:
    """Bytes of working-set pages not shared with another process (ShareCount <= 1), as
    K32QueryWorkingSet lists them; Task Manager's 'Memory (private working set)'."""
    count = 200000
    for _ in range(6):
        buf = (ctypes.c_size_t * (count + 1))()
        if k32.K32QueryWorkingSet(h, buf, ctypes.sizeof(buf)):
            n = buf[0]
            return 4096 * sum(1 for i in range(1, n + 1) if ((buf[i] >> 5) & 7) <= 1)
        count = buf[0] + 50000 if buf[0] else count * 2
    return -1


def thread_count(pid: int) -> int:
    snap = k32.CreateToolhelp32Snapshot(4, 0)  # TH32CS_SNAPTHREAD
    if not snap or snap == ctypes.c_void_p(-1).value:
        return -1
    entry, total = ThreadEntry(), 0
    entry.dwSize = ctypes.sizeof(entry)
    ok = k32.Thread32First(ctypes.c_void_p(snap), ctypes.byref(entry))
    while ok:
        total += entry.th32OwnerProcessID == pid
        ok = k32.Thread32Next(ctypes.c_void_p(snap), ctypes.byref(entry))
    k32.CloseHandle(ctypes.c_void_p(snap))
    return total


def modules(h: object) -> list[str]:
    need = wintypes.DWORD()
    arr = (HANDLE * 4096)()
    if not k32.K32EnumProcessModulesEx(
        h, arr, ctypes.sizeof(arr), ctypes.byref(need), 3
    ):
        return []
    names = []
    for m in arr[: need.value // ctypes.sizeof(HANDLE)]:
        buf = ctypes.create_unicode_buffer(520)
        if k32.K32GetModuleFileNameExW(h, m, buf, 520):
            names.append(os.path.basename(buf.value))
    return names


def measure(pid: int) -> dict:
    h = k32.OpenProcess(
        0x1000 | 0x0010 | 0x0400, False, pid
    )  # QUERY_LIMITED | VM_READ | QUERY
    if not h:
        h = k32.OpenProcess(0x1000, False, pid)
    if not h:
        return {"error": "OpenProcess failed"}
    try:
        c = MemCounters()
        c.cb = ctypes.sizeof(c)
        k32.K32GetProcessMemoryInfo.argtypes = [
            HANDLE,
            ctypes.POINTER(MemCounters),
            wintypes.DWORD,
        ]
        k32.K32GetProcessMemoryInfo(h, ctypes.byref(c), c.cb)
        hc = wintypes.DWORD()
        k32.GetProcessHandleCount(h, ctypes.byref(hc))
        mods = modules(h)
        gpu = sorted(
            {
                m
                for m in mods
                if any(fnmatch.fnmatch(m.lower(), p) for p in GPU_PATTERNS)
            }
        )
        return {
            "private_bytes": c.PrivateUsage,
            "private_ws": private_working_set(h),
            "ws": c.WorkingSetSize,
            "peak_ws": c.PeakWorkingSetSize,
            "pagefile": c.PagefileUsage,
            "handles": hc.value,
            "threads": thread_count(pid),
            "modules": len(mods),
            "gpu_modules": gpu,
        }
    finally:
        k32.CloseHandle(h)


# ---- windows and screens
# ----------------------------------------------------------------


def monitors() -> dict[str, tuple[int, int, int, int]]:
    """{'DISPLAY5': (left, top, right, bottom)} in physical pixels."""
    found: dict[str, tuple[int, int, int, int]] = {}
    proc = ctypes.WINFUNCTYPE(
        wintypes.BOOL, HANDLE, HANDLE, ctypes.POINTER(wintypes.RECT), wintypes.LPARAM
    )

    def cb(mon: object, _dc: object, _rect: object, _lp: object) -> bool:
        info = MonitorInfoEx()
        info.cbSize = ctypes.sizeof(info)
        u32.GetMonitorInfoW(mon, ctypes.byref(info))
        r = info.rcMonitor
        found[info.szDevice.replace("\\\\.\\", "")] = (r.left, r.top, r.right, r.bottom)
        return True

    u32.EnumDisplayMonitors(None, None, proc(cb), 0)
    return found


def monitor_dpi_scale(rect: tuple[int, int, int, int]) -> float:
    r = wintypes.RECT(*rect)
    mon = u32.MonitorFromRect(ctypes.byref(r), 2)
    x, y = ctypes.c_uint(), ctypes.c_uint()
    try:
        ctypes.windll.shcore.GetDpiForMonitor(
            ctypes.c_void_p(mon), 0, ctypes.byref(x), ctypes.byref(y)
        )
        return x.value / 96.0
    except OSError:
        return 1.0


def own_windows(pid: int) -> list[tuple[int, str, tuple[int, int, int, int], bool]]:
    """[(hwnd, class, rect, visible)] of the top-level windows with no owner of pid."""
    out = []
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, HANDLE, wintypes.LPARAM)

    def cb(hwnd: object, _lp: object) -> bool:
        owner = wintypes.DWORD()
        u32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and not u32.GetWindow(hwnd, 4):  # GW_OWNER
            r, cls = wintypes.RECT(), ctypes.create_unicode_buffer(128)
            u32.GetWindowRect(hwnd, ctypes.byref(r))
            u32.GetClassNameW(hwnd, cls, 128)
            out.append(
                (
                    hwnd or 0,
                    cls.value,
                    (r.left, r.top, r.right, r.bottom),
                    bool(u32.IsWindowVisible(hwnd)),
                )
            )
        return True

    u32.EnumWindows(proc(cb), 0)
    return out


def which_monitor(
    rect: tuple[int, int, int, int], mons: dict[str, tuple[int, int, int, int]]
) -> str:
    cx, cy = (rect[0] + rect[2]) // 2, (rect[1] + rect[3]) // 2
    for name, (left, t, r, b) in mons.items():
        if left <= cx < r and t <= cy < b:
            return name
    return "none"


class ScreenGuard(threading.Thread):
    """Moves any visible window of the copy that sits on a forbidden screen (default
    DISPLAY1, the OLED) to the target screen at once (polls every 10 ms; a window still
    shows briefly at Qt's default place before the program restores its own)."""

    def __init__(self, pid: int, forbid: set[str], target: str) -> None:
        super().__init__(daemon=True)
        self.pid, self.forbid, self.target, self.moved, self.stop = (
            pid,
            forbid,
            target,
            0,
            threading.Event(),
        )
        self.log: list[str] = []

    def run(self) -> None:
        while not self.stop.wait(0.01):
            mons = monitors()
            for hwnd, _cls, rect, visible in own_windows(self.pid):
                if (
                    visible
                    and which_monitor(rect, mons) in self.forbid
                    and self.target in mons
                ):
                    left, t, _r, _b = mons[self.target]
                    # SWP_NOSIZE | NOZORDER | NOACTIVATE
                    u32.SetWindowPos(
                        ctypes.c_void_p(hwnd),
                        None,
                        left + 60,
                        t + 60,
                        0,
                        0,
                        0x0001 | 0x0004 | 0x0010,
                    )
                    self.moved += 1
                    self.log.append(f"{_cls} {rect} on {which_monitor(rect, mons)}")


# ---- the test home
# ------------------------------------------------------------------------


def prepare_home(
    home: Path, data_from: Path | None, allow_root: Path, place: dict | None
) -> None:
    """Makes the test home (data copy through test_copy.copy_user_data) and writes the
    window place for --platform windows. The program itself writes the test-home
    marker."""
    home_r, root_r = home.resolve(), allow_root.resolve()
    real = Path(os.environ.get("USERPROFILE", "")).resolve()
    if root_r not in home_r.parents or home_r == real or str(home_r)[0].upper() == "C":
        sys.exit(
            f"refused: home {home_r} must be inside {root_r} (never C:, never the real "
            "user profile)"
        )
    if home.exists() and any(home.iterdir()):
        if not (home / MARKER).is_file():
            sys.exit(
                f"refused: {home} is not empty and is not a test home (no {MARKER})"
            )
        shutil.rmtree(home)  # our own test home under the allowed root
    (home / DATA).mkdir(parents=True, exist_ok=True)
    (home / MARKER).write_text(
        "test home\n", encoding="utf-8"
    )  # the program rewrites it at start
    (home / "tmp").mkdir(exist_ok=True)
    if data_from:
        try:
            copy_user_data(home, data_from)
        except RuntimeError as e:
            sys.exit(f"refused: {e}")
    cfg_path = home / DATA / "configuration.json"
    try:
        cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        cfg = {}
    for path in (
        "global/screen-saver-mode/enabled",
        "global/screen-saver-mode/power-off-on",
        "global/screen-saver-mode/screen-saver-on",
        "global/general/start-with-windows",
        "global/general/hidhide-on-start",
    ):
        set_cfg(cfg, path, False, "bool")
    set_cfg(
        cfg, "global/general/minimize-to-tray", True, "bool"
    )  # the tray steps need it
    set_cfg(
        cfg, "global/internal/tool-windows", "{}", "string"
    )  # saved places point at DISPLAY1
    for k, v in (place or {}).items():
        set_cfg(
            cfg, f"global/internal/window-{k}", v, "bool" if k == "maximized" else "int"
        )
    cfg_path.write_text(json.dumps(cfg, indent=1), encoding="utf-8")


def placement(screen: str, width: int, height: int) -> dict:
    mons = monitors()
    if screen not in mons:
        sys.exit(f"no screen {screen}; found {sorted(mons)}")
    left, t, r, b = mons[screen]
    scale = monitor_dpi_scale((left, t, r, b))
    w, h = (
        min(width, int((r - left) / scale) - 80),
        min(height, int((b - t) / scale) - 80),
    )
    return {"x": left + 40, "y": t + 40, "width": w, "height": h, "maximized": False}


# ---- the run
# ------------------------------------------------------------------------------


def rhi_summary(lines: list[str]) -> dict:
    out = {"rhi": "", "adapter": ""}
    for i, line in enumerate(lines):
        m = re.search(r"Creating QRhi with backend (\w+)", line)
        if m:
            out["rhi"] = m.group(1)
        if "using this adapter" in line and i:
            m = re.search(r"Adapter \d+: '([^']*)'", lines[i - 1])
            out["adapter"] = m.group(1) if m else ""
        if (
            re.search(r"software|Software", line)
            and "scenegraph" in line
            and not out["rhi"]
        ):
            out["rhi"] = "software"
    return out


class Run:
    def __init__(
        self,
        a: argparse.Namespace,
        label: str = "baseline",
        qt_env: dict[str, str] | None = None,
        extra_args: tuple[str, ...] = (),
        out: str | None = None,
    ) -> None:
        self.a, self.rows, self.t0, self.opened, self.main_hwnd = a, [], 0.0, {}, 0
        self.label, self.qt_env, self.extra_args, self.out = (
            label,
            qt_env or {},
            extra_args,
            out or a.out,
        )
        self.qt_lines: list[str] = []
        self.guard: ScreenGuard | None = None

    def call(self, name: str, **args: object) -> object:
        return self.client.call(name, **args)

    def start(self) -> None:
        a = self.a
        home = Path(a.home)
        place = (
            placement(a.screen, 1200, 760)
            if a.screen and a.platform == "windows"
            else None
        )
        prepare_home(
            home, Path(a.data_from) if a.data_from else None, Path(a.allow_root), place
        )
        exe = Path(a.exe)
        # The program sets USERPROFILE, test mode, offline and off-screen itself
        # (--test-home).
        env = test_copy._clean_env()
        env.update(
            TEMP=str(home / "tmp"),
            TMP=str(home / "tmp"),
            HTTPS_PROXY="http://127.0.0.1:9",
            GREMLIN_RESOURCE_DIR=a.resource_dir,
            QSG_INFO="1",
        )
        for name in ("QSG_RHI_BACKEND", "QT_QUICK_BACKEND", "QT_D3D_ADAPTER_INDEX"):
            env.pop(name, None)
        if a.rhi:
            env["QSG_RHI_BACKEND"] = a.rhi
        if a.software:
            env["QT_QUICK_BACKEND"] = "software"
        if a.adapter is not None:
            env["QT_D3D_ADAPTER_INDEX"] = str(a.adapter)
        screen = a.screen if a.platform == "windows" else None
        command = test_copy.build_command(
            home, exe=exe, screen=screen, qt_env=self.qt_env, args=self.extra_args
        )
        self.out_log = open(
            home / "program-output.txt", "w", encoding="utf-8", errors="replace"
        )
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen(
            command,
            cwd=exe.parent,
            env=env,
            stdout=self.out_log,
            stderr=self.out_log,
            creationflags=0x00000200,
        )
        self.pid = self.proc.pid
        if a.platform == "windows":
            forbid = set(a.forbid.split(",")) if a.forbid else set()
            self.guard = (
                ScreenGuard(self.pid, forbid, a.screen or "") if a.screen else None
            )
            if self.guard:
                self.guard.start()
        endpoint = home / DATA / "api" / "endpoint.json"
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline and not endpoint.is_file():
            if self.proc.poll() is not None:
                sys.exit(
                    f"program ended at start (exit {self.proc.returncode}): see "
                    f"{home / 'program-output.txt'}"
                )
            time.sleep(0.2)
        time.sleep(1.0)
        self.client = ctl.connect(endpoint=endpoint)
        # Safety (2026-12-22): every folder the copy uses must be its own home or the
        # program's files; otherwise stop it at once, before any step.
        allowed = [home.resolve(), exe.parent.resolve(), Path(a.resource_dir).resolve()]
        try:
            outside = check_paths(self.call("program.paths"), allowed)
        except Exception as e:  # noqa: BLE001
            outside = [f"program.paths failed: {e}"]
        if outside:
            self.proc.kill()
            sys.exit(
                "refused: the test copy uses folders outside its home, stopped it: "
                + "; ".join(outside[:6])
            )

    def record(self, name: str) -> None:
        time.sleep(self.a.settle)
        row = {
            "set": self.label,
            "step": name,
            "t_s": round(time.monotonic() - self.t0, 1),
            "pid": self.pid,
        }
        row.update(measure(self.pid))
        try:
            more = self.call("qt.log", after=len(self.qt_lines))
            self.qt_lines += more["lines"]
        except ctl.ClientError as e:
            print(f"qt.log failed at step {name}: {e}", flush=True)
        row.update(rhi_summary(self.qt_lines))
        if self.a.platform == "windows":
            mons = monitors()
            row["windows"] = [
                {
                    "class": c,
                    "visible": v,
                    "screen": which_monitor(r, mons),
                    "rect": list(r),
                }
                for _h, c, r, v in own_windows(self.pid)
                if v
            ]
            row["guard_moves"] = self.guard.moved if self.guard else 0
            row["guard_log"] = self.guard.log[-3:] if self.guard else []
        self.rows.append(row)
        print(
            f"{name:28} private {row.get('private_bytes', 0) / 1048576:8.1f} MiB  "
            f"privWS {row.get('private_ws', 0) / 1048576:8.1f}  "
            f"WS {row.get('ws', 0) / 1048576:8.1f}  handles {row.get('handles')}  "
            f"threads {row.get('threads')}",
            flush=True,
        )
        with open(self.out, "a", encoding="utf-8") as f:
            f.write(json.dumps(row) + "\n")

    def main_window(self) -> int:
        wins = [w for w in own_windows(self.pid) if w[1].startswith("Qt") and w[3]]
        return (
            max(wins, key=lambda w: (w[2][2] - w[2][0]) * (w[2][3] - w[2][1]))[0]
            if wins
            else 0
        )

    def titles(self) -> list[str]:
        return [w["title"] for w in self.call("window.list") if not w.get("popup")]

    def step(self, s: dict) -> None:
        act = s.get("action", "mark")
        if act == "open":
            before = set(self.titles())
            self.call("window.open", id=s["id"], wait=True)
            new = [t for t in self.titles() if t not in before]
            self.opened[s["id"]] = new[0] if new else ""
        elif act == "close":
            title = self.opened.get(s["id"]) or s.get("window", "")
            if title:
                self.call("window.close", window=title, wait=True)
        elif act == "close_all":
            self.call("window.close_all")
        elif act == "page":
            self.call("command.run", id=s["id"])
        elif act == "wait":
            time.sleep(float(s.get("seconds", 1)))
        elif act == "call":
            self.call(s["call"], **s.get("args", {}))
        elif act in ("tray_in", "tray_out"):
            self.tray(act == "tray_in")
        elif act == "input":
            self.stream(s)

    def tray(self, enter: bool) -> None:
        if self.a.platform != "windows":
            print("tray: not possible off-screen (no window handle)")
            return
        if enter:
            self.main_hwnd = self.main_window()
            u32.ShowWindow(
                ctypes.c_void_p(self.main_hwnd), 6
            )  # SW_MINIMIZE; the program hides it
        else:
            u32.ShowWindow(ctypes.c_void_p(self.main_hwnd), 9)  # SW_RESTORE
        for _ in range(100):
            if bool(self.call("test.read_tray")["trayed"]) == enter:
                return
            time.sleep(0.1)
        print(f"tray: trayed did not become {enter} within 10 s")

    def stream(self, s: dict) -> None:
        rate, secs = float(s.get("rate_hz", 60)), float(s.get("seconds", 5))
        end, n, period = time.monotonic() + secs, 0, 1.0 / rate
        while time.monotonic() < end:
            value = math.sin(n * period * 2 * math.pi * 0.5)
            self.call(
                "test.send_input",
                device=s.get("device", "Test Stick"),
                kind=s.get("kind", "axis"),
                id=int(s.get("id", 1)),
                value=value if s.get("kind", "axis") == "axis" else value > 0,
            )
            n += 1
            time.sleep(max(0.0, period - 0.002))

    def stop(self) -> None:
        try:
            if not self.a.keep_open and getattr(self, "client", None):
                # A connection left idle may have been closed by the program:
                # open a new one before the exit call.
                self.client.close()
                endpoint = Path(self.a.home) / DATA / "api" / "endpoint.json"
                self.client = ctl.connect(endpoint=endpoint)
                self.call("program.exit", discard=True)
                self.client.close()
        except ctl.ClientError:
            pass
        if self.a.keep_open:
            print(
                f"--keep-open: copy left running, pid {self.pid}; stop it yourself (by "
                "that pid)."
            )
            return
        if self.guard:
            self.guard.stop.set()
        try:
            self.proc.wait(timeout=self.a.exit_wait)
        except subprocess.TimeoutExpired:
            self.proc.kill()  # our own child, by its own pid
            self.proc.wait(timeout=10)
            print(f"killed pid {self.pid} after {self.a.exit_wait} s")
        (Path(self.out).with_suffix(".qtlog.txt")).write_text(
            "\n".join(self.qt_lines), encoding="utf-8"
        )


def parse_qt_sets(texts: list[str]) -> list[tuple[str, dict[str, str]]]:
    """["A=1,B=2", "C=x"] -> [("A=1,B=2", {A:1,B:2}), ("C=x", {C:x})]; bad text
    exits."""
    out = []
    for text in texts:
        env: dict[str, str] = {}
        for pair in text.split(","):
            name, eq, value = pair.partition("=")
            if not eq or not name.strip():
                sys.exit(f"--qt-env {text!r}: each item must be NAME=VALUE")
            env[name.strip()] = value.strip()
        out.append((text, env))
    return out


GRAPHICS_FLAGS = (
    ("--release-hidden-graphics", "--release-hidden-graphics"),
    ("--shared-graphics-device", "--shared-graphics-device"),
)


def comparison_table(results: dict[str, list[dict]]) -> str:
    """One row per step, one column per set: private MiB. `results` maps a set label to
    its rows."""
    labels = list(results)
    steps: list[str] = []
    for rows in results.values():
        for r in rows:
            if r["step"] not in steps:
                steps.append(r["step"])
    head = "private MiB".ljust(30) + "".join(f"{lab[:24]:>26}" for lab in labels)
    lines = [head]
    for step in steps:
        cells = []
        for lab in labels:
            row = next((r for r in results[lab] if r["step"] == step), None)
            cells.append(
                f"{row['private_bytes'] / 1048576:26.1f}"
                if row and "private_bytes" in row
                else f"{'-':>26}"
            )
        lines.append(step[:29].ljust(30) + "".join(cells))
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        description="Starts one Gremlin-Platforms test copy, runs steps and records "
        "its memory after each (see the header of this file for the steps format)."
    )
    p.add_argument(
        "--home",
        required=True,
        help="temp USERPROFILE, inside --allow-root "
        "(the copy's data is HOME\\Gremlin Platforms)",
    )
    p.add_argument(
        "--data-from",
        help="folder to copy the data from (skips api, gremlin.lock, voices, _Old, "
        "backup, logs, updates, export; "
        "drops devices.json; switches Screen Saver Mode and Start with Windows off)",
    )
    p.add_argument("--platform", choices=["offscreen", "windows"], default="offscreen")
    p.add_argument(
        "--screen",
        help="DISPLAYn to put the main window on (windows platform); windows on "
        "--forbid screens are moved there",
    )
    p.add_argument(
        "--forbid",
        default="DISPLAY1",
        help="comma list of screens no window may stay on (default DISPLAY1)",
    )
    p.add_argument(
        "--rhi",
        choices=["d3d11", "d3d12", "opengl", "vulkan", "null"],
        help="QSG_RHI_BACKEND",
    )
    p.add_argument(
        "--adapter", type=int, help="QT_D3D_ADAPTER_INDEX (D3D11/D3D12 adapter number)"
    )
    p.add_argument("--software", action="store_true", help="QT_QUICK_BACKEND=software")
    p.add_argument("--steps", help="steps JSON file (default: just the start row)")
    p.add_argument(
        "--settle",
        type=float,
        default=30.0,
        help="seconds to wait before each measurement (default 30)",
    )
    p.add_argument(
        "--qt-env",
        action="append",
        default=[],
        metavar="NAME=VALUE[,NAME=VALUE]",
        help="one Qt switch set to compare against the baseline (repeatable)",
    )
    p.add_argument(
        "--graphics-flags",
        action="store_true",
        help="also run --release-hidden-graphics and --shared-graphics-device "
        "as two more sets",
    )
    p.add_argument("--out", required=True, help="JSON lines file (appended)")
    p.add_argument(
        "--keep-open",
        action="store_true",
        help="leave the copy running at the end (prints its pid)",
    )
    p.add_argument("--exe", default=str(DEPLOY / "app" / "gremlin_app.exe"))
    p.add_argument(
        "--resource-dir",
        default=str(DEPLOY / "res"),
        help="GREMLIN_RESOURCE_DIR (the folder with qml/Main.qml)",
    )
    p.add_argument("--allow-root", default="E:/RustBuild/mem")
    p.add_argument(
        "--exit-wait",
        type=float,
        default=30.0,
        help="seconds to wait for program.exit before killing by pid",
    )
    return p


def main() -> int:
    a = build_parser().parse_args()
    if a.platform == "windows" and not a.screen:
        sys.exit(
            "--platform windows needs --screen DISPLAYn (windows never on the main "
            "screen)"
        )
    steps = json.loads(Path(a.steps).read_text(encoding="utf-8")) if a.steps else []
    sets: list[tuple[str, dict[str, str], tuple[str, ...]]] = [("baseline", {}, ())]
    sets += [(label, env, ()) for label, env in parse_qt_sets(a.qt_env)]
    if a.graphics_flags:
        sets += [(label, {}, (flag,)) for label, flag in GRAPHICS_FLAGS]
    results: dict[str, list[dict]] = {}
    with test_copy.RealDataGuard():
        print(test_copy.report())
        for i, (label, env, extra) in enumerate(sets):
            one = argparse.Namespace(**vars(a))
            out = a.out
            if len(sets) > 1:
                one.home = f"{a.home}-{i}"
                out = str(Path(a.out).with_suffix(f".{i}{Path(a.out).suffix}"))
                print(f"\n== set {i}: {label} ==")
            run = Run(one, label, env, extra, out)
            try:
                run.start()
                run.record("start")
                for n, s in enumerate(steps):
                    run.step(s)
                    label = f"{n + 1}:{s.get('action', 'mark')}"
                    run.record(
                        s.get("name")
                        or f"{label} {s.get('id', s.get('call', ''))}".strip()
                    )
            finally:
                if hasattr(run, "proc"):
                    run.stop()
            results[label] = run.rows
        if len(sets) > 1:
            print("\n" + comparison_table(results))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
