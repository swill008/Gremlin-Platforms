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
  {"action": "open", "id": "tools.options"}      window.open (wait true); remembers the title
  {"action": "close", "id": "tools.options"}     closes the window that id opened
  {"action": "close_all"}                        window.close_all
  {"action": "page", "id": "view.deviceBindings"} command.run (a page in the main window)
  {"action": "tray_in"} / {"action": "tray_out"} minimize the main window to the tray / restore
  {"action": "wait", "seconds": 5}
  {"action": "call", "call": "run.start", "args": {}}   any control call
  {"action": "input", "device": "Test Stick", "kind": "axis", "id": 1,
   "rate_hz": 60, "seconds": 5}                  fake stick input at a set rate (sine wave)
  {"action": "mark"}                             only record
A "start" row is recorded first; every row is taken after --settle seconds.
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

DEPLOY = Path("E:/RustBuild/act-stage2-deploy")
SKIP_TOP = {"api", "gremlin.lock", "voices", "_old", "backup", "logs", "updates", "export"}
GPU_PATTERNS = ["nv*", "amd*", "ati*", "igd*", "d3d*", "opengl*", "vulkan*", "dxgi*", "igc*"]
MARKER = "gremlin-test-home.marker"
DATA = "Gremlin Platforms"

k32 = ctypes.WinDLL("kernel32", use_last_error=True)
u32 = ctypes.WinDLL("user32", use_last_error=True)
HANDLE = ctypes.c_void_p
for fn, res, args in [
    (k32.OpenProcess, HANDLE, [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]),
    (k32.CloseHandle, wintypes.BOOL, [HANDLE]),
    (k32.GetProcessHandleCount, wintypes.BOOL, [HANDLE, ctypes.POINTER(wintypes.DWORD)]),
    (k32.K32QueryWorkingSet, wintypes.BOOL, [HANDLE, ctypes.c_void_p, wintypes.DWORD]),
    (k32.K32EnumProcessModulesEx, wintypes.BOOL, [HANDLE, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD), wintypes.DWORD]),
    (k32.K32GetModuleFileNameExW, wintypes.DWORD, [HANDLE, HANDLE, wintypes.LPWSTR, wintypes.DWORD]),
    (k32.CreateToolhelp32Snapshot, HANDLE, [wintypes.DWORD, wintypes.DWORD]),
    (u32.ShowWindow, wintypes.BOOL, [HANDLE, ctypes.c_int]),
    (u32.GetWindowRect, wintypes.BOOL, [HANDLE, ctypes.POINTER(wintypes.RECT)]),
    (u32.IsWindowVisible, wintypes.BOOL, [HANDLE]),
    (u32.GetWindow, HANDLE, [HANDLE, wintypes.UINT]),
    (u32.SetWindowPos, wintypes.BOOL, [HANDLE, HANDLE, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.UINT]),
    (u32.GetWindowThreadProcessId, wintypes.DWORD, [HANDLE, ctypes.POINTER(wintypes.DWORD)]),
    (u32.MonitorFromRect, HANDLE, [ctypes.POINTER(wintypes.RECT), wintypes.DWORD]),
]:
    fn.restype, fn.argtypes = res, args
try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)  # physical pixels, like the program's
except OSError:
    u32.SetProcessDPIAware()


class MemCounters(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
        (n, ctypes.c_size_t) for n in ("PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage",
        "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage",
        "PagefileUsage", "PeakPagefileUsage", "PrivateUsage")]


class MonitorInfoEx(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT), ("rcWork", wintypes.RECT),
                ("dwFlags", wintypes.DWORD), ("szDevice", ctypes.c_wchar * 32)]


class ThreadEntry(ctypes.Structure):
    _fields_ = [(n, wintypes.DWORD) for n in ("dwSize", "cntUsage", "th32ThreadID", "th32OwnerProcessID", "tpBasePri", "tpDeltaPri", "dwFlags")]


# ---- measuring ------------------------------------------------------------------------

def private_working_set(h) -> int:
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


def modules(h) -> list[str]:
    need = wintypes.DWORD()
    arr = (HANDLE * 4096)()
    if not k32.K32EnumProcessModulesEx(h, arr, ctypes.sizeof(arr), ctypes.byref(need), 3):
        return []
    names = []
    for m in arr[: need.value // ctypes.sizeof(HANDLE)]:
        buf = ctypes.create_unicode_buffer(520)
        if k32.K32GetModuleFileNameExW(h, m, buf, 520):
            names.append(os.path.basename(buf.value))
    return names


def measure(pid: int) -> dict:
    h = k32.OpenProcess(0x1000 | 0x0010 | 0x0400, False, pid)  # QUERY_LIMITED | VM_READ | QUERY
    if not h:
        h = k32.OpenProcess(0x1000, False, pid)
    if not h:
        return {"error": "OpenProcess failed"}
    try:
        c = MemCounters()
        c.cb = ctypes.sizeof(c)
        k32.K32GetProcessMemoryInfo.argtypes = [HANDLE, ctypes.POINTER(MemCounters), wintypes.DWORD]
        k32.K32GetProcessMemoryInfo(h, ctypes.byref(c), c.cb)
        hc = wintypes.DWORD()
        k32.GetProcessHandleCount(h, ctypes.byref(hc))
        mods = modules(h)
        gpu = sorted({m for m in mods if any(fnmatch.fnmatch(m.lower(), p) for p in GPU_PATTERNS)})
        return {"private_bytes": c.PrivateUsage, "private_ws": private_working_set(h), "ws": c.WorkingSetSize,
                "peak_ws": c.PeakWorkingSetSize, "pagefile": c.PagefileUsage, "handles": hc.value,
                "threads": thread_count(pid), "modules": len(mods), "gpu_modules": gpu}
    finally:
        k32.CloseHandle(h)


# ---- windows and screens ----------------------------------------------------------------

def monitors() -> dict[str, tuple[int, int, int, int]]:
    """{'DISPLAY5': (left, top, right, bottom)} in physical pixels."""
    found: dict[str, tuple[int, int, int, int]] = {}
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, HANDLE, HANDLE, ctypes.POINTER(wintypes.RECT), wintypes.LPARAM)

    def cb(mon, _dc, _rect, _lp):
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
        ctypes.windll.shcore.GetDpiForMonitor(ctypes.c_void_p(mon), 0, ctypes.byref(x), ctypes.byref(y))
        return x.value / 96.0
    except OSError:
        return 1.0


def own_windows(pid: int) -> list[tuple[int, str, tuple[int, int, int, int], bool]]:
    """[(hwnd, class, rect, visible)] of the top-level windows with no owner of pid."""
    out = []
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, HANDLE, wintypes.LPARAM)

    def cb(hwnd, _lp):
        owner = wintypes.DWORD()
        u32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and not u32.GetWindow(hwnd, 4):  # GW_OWNER
            r, cls = wintypes.RECT(), ctypes.create_unicode_buffer(128)
            u32.GetWindowRect(hwnd, ctypes.byref(r))
            u32.GetClassNameW(hwnd, cls, 128)
            out.append((hwnd or 0, cls.value, (r.left, r.top, r.right, r.bottom), bool(u32.IsWindowVisible(hwnd))))
        return True

    u32.EnumWindows(proc(cb), 0)
    return out


def which_monitor(rect, mons) -> str:
    cx, cy = (rect[0] + rect[2]) // 2, (rect[1] + rect[3]) // 2
    for name, (l, t, r, b) in mons.items():
        if l <= cx < r and t <= cy < b:
            return name
    return "none"


class ScreenGuard(threading.Thread):
    """Moves any visible window of the copy that sits on a forbidden screen (default
    DISPLAY1, the OLED) to the target screen at once (polls every 10 ms; a window still shows briefly at Qt's default place before the program restores its own)."""

    def __init__(self, pid: int, forbid: set[str], target: str) -> None:
        super().__init__(daemon=True)
        self.pid, self.forbid, self.target, self.moved, self.stop = pid, forbid, target, 0, threading.Event()
        self.log: list[str] = []

    def run(self) -> None:
        while not self.stop.wait(0.01):
            mons = monitors()
            for hwnd, _cls, rect, visible in own_windows(self.pid):
                if visible and which_monitor(rect, mons) in self.forbid and self.target in mons:
                    l, t, _r, _b = mons[self.target]
                    # SWP_NOSIZE | NOZORDER | NOACTIVATE
                    u32.SetWindowPos(ctypes.c_void_p(hwnd), None, l + 60, t + 60, 0, 0, 0x0001 | 0x0004 | 0x0010)
                    self.moved += 1
                    self.log.append(f"{_cls} {rect} on {which_monitor(rect, mons)}")


# ---- the test home ------------------------------------------------------------------------

def set_cfg(cfg: dict, path: str, value, kind: str) -> None:
    """Sets one setting. The file stores every value as text ("1105", "False"); an entry
    already there keeps its own fields, a new one gets the program's usual ones."""
    section, group, key = path.split("/")
    text = ("True" if value else "False") if kind == "bool" else str(value)
    entry = cfg.setdefault(section, {}).setdefault(group, {}).get(key)
    if isinstance(entry, dict) and "value" in entry:
        entry["value"] = text
        return
    props = {"max": 100000, "min": -100000} if kind == "int" else {}
    expose = not path.startswith("global/internal/")
    cfg[section][group][key] = {"data_type": kind, "expose": expose, "properties": props, "value": text}


def prepare_home(home: Path, data_from: Path | None, allow_root: Path, place: dict | None) -> None:
    home_r, root_r = home.resolve(), allow_root.resolve()
    real = Path(os.environ.get("USERPROFILE", "")).resolve()
    if root_r not in home_r.parents or home_r == real or str(home_r)[0].upper() == "C":
        sys.exit(f"refused: home {home_r} must be inside {root_r} (never C:, never the real user profile)")
    if home.exists() and any(home.iterdir()):
        if not (home / MARKER).is_file():
            sys.exit(f"refused: {home} is not empty and is not a test home (no {MARKER})")
        if data_from:
            shutil.rmtree(home)  # our own test home under the allowed root
    (home / DATA).mkdir(parents=True, exist_ok=True)
    (home / MARKER).write_text("test home\n", encoding="utf-8")
    for sub in ("tmp",):
        (home / sub).mkdir(exist_ok=True)
    cfg: dict = {}
    if data_from:
        for item in data_from.iterdir():
            if item.name.lower() in SKIP_TOP or ".bak" in item.name.lower():
                continue
            dest = home / DATA / item.name
            shutil.copytree(item, dest) if item.is_dir() else shutil.copy2(item, dest)
        (home / DATA / "screen saver mode" / "devices.json").unlink(missing_ok=True)
        try:
            cfg = json.loads((home / DATA / "configuration.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            cfg = {}
    for path, kind in [("global/screen-saver-mode/enabled", "bool"), ("global/screen-saver-mode/power-off-on", "bool"),
                       ("global/screen-saver-mode/screen-saver-on", "bool"), ("global/general/start-with-windows", "bool"),
                       ("global/general/hidhide-on-start", "bool")]:
        set_cfg(cfg, path, False, kind)
    set_cfg(cfg, "global/general/minimize-to-tray", True, "bool")  # the tray steps need it
    set_cfg(cfg, "global/internal/tool-windows", "{}", "string")  # saved places point at DISPLAY1
    if place:
        for k, v in place.items():
            set_cfg(cfg, f"global/internal/window-{k}", v, "bool" if k == "maximized" else "int")
    (home / DATA / "configuration.json").write_text(json.dumps(cfg, indent=1), encoding="utf-8")
    if data_from:
        # Safety (2026-12-22): the copied files name the user's real data folder (every
        # folder setting, last profile, recent profiles). Point them at the test home and
        # refuse to go on if any copied text file still names the real folder.
        real_data = Path(os.environ.get("USERPROFILE", "")) / DATA
        new_data = home / DATA
        for f in (home / DATA).rglob("*"):
            if f.is_file() and f.suffix.lower() in TEXT_SUFFIXES:
                text = f.read_text(encoding="utf-8", errors="surrogateescape")
                fixed = repoint(text, real_data, new_data)
                if fixed != text:
                    f.write_text(fixed, encoding="utf-8", errors="surrogateescape")
        left = [str(f) for f in (home / DATA).rglob("*")
                if f.is_file() and f.suffix.lower() in TEXT_SUFFIXES
                and names_path(f.read_text(encoding="utf-8", errors="surrogateescape"), real_data)]
        if left:
            sys.exit("refused: copied files still name the real data folder: " + "; ".join(left[:5]))


TEXT_SUFFIXES = {".json", ".jsonl", ".xml", ".txt", ".ini", ".cfg", ".toml"}


def _path_pattern(folder: Path) -> re.Pattern:
    """The folder written with / or \\ or JSON's \\\\ between parts, any case."""
    parts = [re.escape(p) for p in str(folder).replace("/", "\\").split("\\") if p]
    return re.compile(r"(?:\\\\|\\|/)+".join(parts), re.IGNORECASE)


def repoint(text: str, old: Path, new: Path) -> str:
    """Every mention of the folder `old` becomes `new`, keeping the mention's own separator."""
    def swap(m: re.Match) -> str:
        found = m.group(0)
        sep = "\\\\" if "\\\\" in found else ("/" if "/" in found else "\\")
        return sep.join(p for p in str(new).replace("/", "\\").split("\\") if p)
    return _path_pattern(old).sub(swap, text)


def names_path(text: str, folder: Path) -> bool:
    return _path_pattern(folder).search(text) is not None


def check_paths(answer, allowed: list[Path]) -> list[str]:
    """Absolute paths in a program.paths answer that are not under an allowed folder."""
    found: list[str] = []
    def walk(v):
        if isinstance(v, dict):
            for x in v.values():
                walk(x)
        elif isinstance(v, list):
            for x in v:
                walk(x)
        elif isinstance(v, str) and re.match(r"^[A-Za-z]:[\\/]", v):
            p = Path(v).resolve()
            if not any(p == a or a in p.parents for a in allowed):
                found.append(v)
    walk(answer)
    return found


def placement(screen: str, width: int, height: int) -> dict:
    mons = monitors()
    if screen not in mons:
        sys.exit(f"no screen {screen}; found {sorted(mons)}")
    l, t, r, b = mons[screen]
    scale = monitor_dpi_scale((l, t, r, b))
    w, h = min(width, int((r - l) / scale) - 80), min(height, int((b - t) / scale) - 80)
    return {"x": l + 40, "y": t + 40, "width": w, "height": h, "maximized": False}


# ---- the run ------------------------------------------------------------------------------

def rhi_summary(lines: list[str]) -> dict:
    out = {"rhi": "", "adapter": ""}
    for i, line in enumerate(lines):
        m = re.search(r"Creating QRhi with backend (\w+)", line)
        if m:
            out["rhi"] = m.group(1)
        if "using this adapter" in line and i:
            m = re.search(r"Adapter \d+: '([^']*)'", lines[i - 1])
            out["adapter"] = m.group(1) if m else ""
        if re.search(r"software|Software", line) and "scenegraph" in line and not out["rhi"]:
            out["rhi"] = "software"
    return out


class Run:
    def __init__(self, a: argparse.Namespace) -> None:
        self.a, self.rows, self.t0, self.opened, self.main_hwnd = a, [], 0.0, {}, 0
        self.qt_lines: list[str] = []
        self.guard: ScreenGuard | None = None

    def call(self, name: str, **args):
        return self.client.call(name, **args)

    def start(self) -> None:
        a = self.a
        home = Path(a.home)
        place = placement(a.screen, 1200, 760) if a.screen and a.platform == "windows" else None
        prepare_home(home, Path(a.data_from) if a.data_from else None, Path(a.allow_root), place)
        exe = Path(a.exe)
        env = dict(os.environ, USERPROFILE=str(home), TEMP=str(home / "tmp"), TMP=str(home / "tmp"),
                   QT_QPA_PLATFORM=a.platform, GREMLIN_TEST_API="1", GREMLIN_OFFLINE="1",
                   HTTPS_PROXY="http://127.0.0.1:9", GREMLIN_RESOURCE_DIR=a.resource_dir, QSG_INFO="1")
        for name in (ctl.ENDPOINT_ENV, "QSG_RHI_BACKEND", "QT_QUICK_BACKEND", "QT_D3D_ADAPTER_INDEX"):
            env.pop(name, None)
        if a.rhi:
            env["QSG_RHI_BACKEND"] = a.rhi
        if a.software:
            env["QT_QUICK_BACKEND"] = "software"
        if a.adapter is not None:
            env["QT_D3D_ADAPTER_INDEX"] = str(a.adapter)
        self.out_log = open(home / "program-output.txt", "w", encoding="utf-8", errors="replace")
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen([str(exe), "--test-api"], cwd=exe.parent, env=env, stdout=self.out_log,
                                     stderr=self.out_log, creationflags=0x00000200)
        self.pid = self.proc.pid
        if a.platform == "windows":
            forbid = set(a.forbid.split(",")) if a.forbid else set()
            self.guard = ScreenGuard(self.pid, forbid, a.screen or "") if a.screen else None
            if self.guard:
                self.guard.start()
        endpoint = home / DATA / "api" / "endpoint.json"
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline and not endpoint.is_file():
            if self.proc.poll() is not None:
                sys.exit(f"program ended at start (exit {self.proc.returncode}): see {home / 'program-output.txt'}")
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
            sys.exit("refused: the test copy uses folders outside its home, stopped it: " + "; ".join(outside[:6]))

    def record(self, name: str) -> None:
        time.sleep(self.a.settle)
        row = {"step": name, "t_s": round(time.monotonic() - self.t0, 1), "pid": self.pid}
        row.update(measure(self.pid))
        try:
            more = self.call("qt.log", after=len(self.qt_lines))
            self.qt_lines += more["lines"]
        except ctl.ClientError:
            pass
        row.update(rhi_summary(self.qt_lines))
        if self.a.platform == "windows":
            mons = monitors()
            row["windows"] = [{"class": c, "visible": v, "screen": which_monitor(r, mons), "rect": list(r)}
                              for _h, c, r, v in own_windows(self.pid) if v]
            row["guard_moves"] = self.guard.moved if self.guard else 0
            row["guard_log"] = self.guard.log[-3:] if self.guard else []
        self.rows.append(row)
        print(f"{name:28} private {row.get('private_bytes', 0) / 1048576:8.1f} MiB  privWS {row.get('private_ws', 0) / 1048576:8.1f}  "
              f"WS {row.get('ws', 0) / 1048576:8.1f}  handles {row.get('handles')}  threads {row.get('threads')}", flush=True)
        with open(self.a.out, "a", encoding="utf-8") as f:
            f.write(json.dumps(row) + "\n")

    def main_window(self) -> int:
        wins = [w for w in own_windows(self.pid) if w[1].startswith("Qt") and w[3]]
        return max(wins, key=lambda w: (w[2][2] - w[2][0]) * (w[2][3] - w[2][1]))[0] if wins else 0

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
            u32.ShowWindow(ctypes.c_void_p(self.main_hwnd), 6)  # SW_MINIMIZE; the program hides it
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
            self.call("test.send_input", device=s.get("device", "Test Stick"), kind=s.get("kind", "axis"),
                      id=int(s.get("id", 1)), value=value if s.get("kind", "axis") == "axis" else value > 0)
            n += 1
            time.sleep(max(0.0, period - 0.002))

    def stop(self) -> None:
        try:
            if not self.a.keep_open and getattr(self, "client", None):
                self.call("program.exit", discard=True)
                self.client.close()
        except ctl.ClientError:
            pass
        if self.a.keep_open:
            print(f"--keep-open: copy left running, pid {self.pid}; stop it yourself (by that pid).")
            return
        if self.guard:
            self.guard.stop.set()
        try:
            self.proc.wait(timeout=self.a.exit_wait)
        except subprocess.TimeoutExpired:
            self.proc.kill()  # our own child, by its own pid
            self.proc.wait(timeout=10)
            print(f"killed pid {self.pid} after {self.a.exit_wait} s")
        (Path(self.a.out).with_suffix(".qtlog.txt")).write_text("\n".join(self.qt_lines), encoding="utf-8")


def main() -> int:
    p = argparse.ArgumentParser(description="Starts one Gremlin-Platforms test copy, runs steps and records its memory "
                                "after each (see the header of this file for the steps format).")
    p.add_argument("--home", required=True, help="temp USERPROFILE, inside --allow-root (the copy's data is HOME\\Gremlin Platforms)")
    p.add_argument("--data-from", help="folder to copy the data from (skips api, gremlin.lock, voices, _Old, backup, logs, updates, export; "
                   "drops devices.json; switches Screen Saver Mode and Start with Windows off)")
    p.add_argument("--platform", choices=["offscreen", "windows"], default="offscreen")
    p.add_argument("--screen", help="DISPLAYn to put the main window on (windows platform); windows on --forbid screens are moved there")
    p.add_argument("--forbid", default="DISPLAY1", help="comma list of screens no window may stay on (default DISPLAY1)")
    p.add_argument("--rhi", choices=["d3d11", "d3d12", "opengl", "vulkan", "null"], help="QSG_RHI_BACKEND")
    p.add_argument("--adapter", type=int, help="QT_D3D_ADAPTER_INDEX (D3D11/D3D12 adapter number)")
    p.add_argument("--software", action="store_true", help="QT_QUICK_BACKEND=software")
    p.add_argument("--steps", help="steps JSON file (default: just the start row)")
    p.add_argument("--settle", type=float, default=3.0, help="seconds to wait before each measurement (default 3)")
    p.add_argument("--out", required=True, help="JSON lines file (appended)")
    p.add_argument("--keep-open", action="store_true", help="leave the copy running at the end (prints its pid)")
    p.add_argument("--exe", default=str(DEPLOY / "app" / "gremlin_app.exe"))
    p.add_argument("--resource-dir", default=str(DEPLOY / "res"), help="GREMLIN_RESOURCE_DIR (the folder with qml/Main.qml)")
    p.add_argument("--allow-root", default="E:/RustBuild/mem")
    p.add_argument("--exit-wait", type=float, default=30.0, help="seconds to wait for program.exit before killing by pid")
    a = p.parse_args()
    if a.platform == "windows" and not a.screen:
        sys.exit("--platform windows needs --screen DISPLAYn (windows never on the main screen)")
    steps = json.loads(Path(a.steps).read_text(encoding="utf-8")) if a.steps else []
    run = Run(a)
    try:
        run.start()
        run.record("start")
        for i, s in enumerate(steps):
            run.step(s)
            run.record(s.get("name") or f"{i + 1}:{s.get('action', 'mark')} {s.get('id', s.get('call', ''))}".strip())
    finally:
        if hasattr(run, "proc"):
            run.stop()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
