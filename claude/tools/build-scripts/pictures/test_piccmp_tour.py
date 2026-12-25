# Tour (2026-12-23) picture-compare shots. NOT RUN. Same pattern as test_piccmp_shots.py / _windows.py:
# parity_ui rig (test mode, off-screen, temp USERPROFILE), the module's `program` + `ui` fixtures.
# Window ids: help.diagnostics (title "Save Diagnostics"), debug.liveLog ("Live Log Reader"), debug.logFiles
# ("Log Files"), tools.options ("Options", page by options.showSection section=<name>).
# Action ids read from qml/DialogSaveDiagnostics.qml, DialogLiveLog.qml, LiveLogTrace*.qml, WindowLogFiles.qml
# and test/parity_ui/test_diagnostics.py / test_trace_tab.py (wave 1 tests); a first run may need fix-ups
# (marked UNVERIFIED). Test ORDER MATTERS: the scanning shot must be the first Save Diagnostics open
# (the privacy check caches per file), so it is test_01.
import os
import time
import zipfile
from pathlib import Path

from parity_ui import wtools
from parity_ui.conftest import program, ui  # noqa: F401
from parity_ui.harness import has_text, log_mark
from parity_ui.test_plugins_window import wait_until

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
DIAG, LOG, LOGFILES, OPTIONS = "Save Diagnostics", "Live Log Reader", "Log Files", "Options"
PARTS_LOGS = "Logs (with the trace when there is one)"
SHOTS_PART = "Window screenshots (every open window)"
PROFILE_PART = "The open profile"
ERRORS_PART = "Windows errors"


def shot(ui, title, name, size=None):
    OUT.mkdir(parents=True, exist_ok=True)
    if size:
        try:
            wtools.resize(ui, title, *size)
        except Exception:
            pass
    ui.wait_for(title, stable=True)
    time.sleep(0.5)
    ui.screenshot(title, str(OUT / name))


def logs_dir(program):
    return program.home / "Gremlin Platforms" / "logs"      # UNVERIFIED folder name; Options > Logs shows it


def _files_listed(ui):
    return wtools.wait(ui, DIAG, lambda i: any(str(x.get("text", "")).endswith((" selected)", " ticked)")) for x in i), "the file list")


def _open_logs_part(ui):
    for row in ("logs", PARTS_LOGS):                         # UNVERIFIED row key; the report's is "report"
        try:
            ui.act(DIAG, "diagnostics.expand", row=row, open=True)
            return
        except Exception:
            continue


# ---- Save Diagnostics (picture size 906 x 2078 for tree/suggested, 906 x 1898 for scanning) ----

def test_01_diag_scanning(program, ui):                      # save-diagnostics-scanning.png (T1)
    """State: 13 MB of Suggested-ticked log text (crash.log) so the check takes ~35 s (2.9 s/MB, tour list T1),
    shot as soon as the waiting box is up. Must be the FIRST open of the window in this module (cache)."""
    d = logs_dir(program)
    d.mkdir(parents=True, exist_ok=True)
    line = "2026-12-23 05:00:00 padding line for the scanning picture\n"
    (d / "crash.log").write_text(line * (13 * 1024 * 1024 // len(line)), encoding="utf-8")
    ui.open("help.diagnostics", DIAG)
    wtools.resize(ui, DIAG, 906, 1898)
    wtools.wait(ui, DIAG, lambda i: any(x.get("name") == "diagPrivacyWaiting" and x.get("visible", True) for x in i), "the waiting box")
    _open_logs_part(ui)
    shot(ui, DIAG, "TOUR-diag-scanning.png")
    # don't wait for the ~35 s scan: close the window and remove the big log so tests 02-05 scan a normal home fast
    ui.close(DIAG)
    for _ in range(20):
        try:
            (d / "crash.log").unlink()
            break
        except FileNotFoundError:
            break
        except OSError:
            time.sleep(0.5)


def test_02_diag_suggested(program, ui):                     # save-diagnostics-suggested.png (T14, T19)
    ui.open("help.diagnostics", DIAG)
    wtools.resize(ui, DIAG, 906, 2078)
    _files_listed(ui)
    ui.act(DIAG, "diagnostics.suggested")
    _open_logs_part(ui)
    wtools.wait(ui, DIAG, lambda i: any(str(x.get("text", "")).startswith("Privacy check: ") for x in i), "the privacy box")
    shot(ui, DIAG, "TOUR-diag-suggested.png")


def test_03_diag_tree(program, ui):                          # save-diagnostics-tree.png (T14): All, three parts off
    ui.open("help.diagnostics", DIAG)
    wtools.resize(ui, DIAG, 906, 2078)
    _files_listed(ui)
    ui.act(DIAG, "diagnostics.all")
    for part in (SHOTS_PART, PROFILE_PART, ERRORS_PART):
        ui.act(DIAG, "diagnostics.part", row=part, checked=False)
    _open_logs_part(ui)
    wtools.wait(ui, DIAG, lambda i: any(str(x.get("text", "")).startswith("Privacy check: ") for x in i), "the privacy box")
    shot(ui, DIAG, "TOUR-diag-tree.png")


def test_04_diag_description_and_privacy_found(program, ui):   # SCREENSHOT ONLY: T15 box + the privacy box with found lines
    for n in range(3):
        log_mark(program, f"Picture compare privacy line {n}: someone{n}@example.com")
    ui.open("help.diagnostics", DIAG)
    wtools.resize(ui, DIAG, 906, 2078)
    _files_listed(ui)
    ui.act(DIAG, "diagnostics.describe", text="The stick stops after a minute. I was running the profile in Elite.")
    wtools.wait(ui, DIAG, lambda i: any(str(x.get("text", "")).startswith("Privacy check: ") and not str(x.get("text", "")).startswith("Privacy check: 0 ") for x in i), "found lines")
    shot(ui, DIAG, "TOUR-diag-description-and-privacy.png")


def test_05_diag_show_zip_after_save(program, ui):           # SCREENSHOT ONLY: T22 Show Zip File beside the result line
    dest = program.home / "piccmp-saved.zip"
    ui.open("help.diagnostics", DIAG)
    wtools.resize(ui, DIAG, 906, 2078)
    _files_listed(ui)
    program.call("test.answer_dialog", path=str(dest))
    wtools.wait_save_enabled(ui)
    ui.act(DIAG, "diagnostics.save")
    wtools.wait(ui, DIAG, lambda i: any(str(x.get("text", "")).startswith("Diagnostics saved to ") for x in i), "the saved line")
    assert zipfile.is_zipfile(dest)
    # Do NOT press Show Zip File (opens File Explorer).
    shot(ui, DIAG, "TOUR-diag-show-zip.png")


# ---- Debug > Log Files (window title "Log Files"; picture 906 x 1074, picture 7 1086 x 1086) ----

def test_06_log_files(program, ui):                          # log-files-window.png (T20) and 7-log-files-window-after.png
    d = logs_dir(program)
    d.mkdir(parents=True, exist_ok=True)
    program.call("option.set", key="global/logs/copies", value=3)
    for name, kb in (("trace.log.1", 5000), ("qt.log.1", 1100), ("qt.log.2", 777), ("system.log.1", 1000),
                     ("system.log.2", 1000), ("system.log.3", 1000), ("logs.txt.1", 3), ("system-before-2026-12-22.log", 982)):
        (d / name).write_bytes(b"x" * kb * 1024)             # sizes are the picture's; dates are "now" (known difference)
    ui.open("debug.logFiles", LOGFILES)
    wtools.resize(ui, LOGFILES, 1086, 1086)
    wtools.wait(ui, LOGFILES, lambda i: any(x.get("name") == "logFilesList" for x in i), "the list")
    ui.act(LOGFILES, "logFiles.suggested")
    shot(ui, LOGFILES, "TOUR-log-files-window.png")           # hover tool tips cannot be held: not in the shot


# ---- Live Log Reader: Debug and Trace tabs (the picture's window is 2000 x 1473) ----

def _trace(ui):
    ui.open("debug.liveLog", LOG)
    wtools.resize(ui, LOG, 2000, 1473)
    ui.act(LOG, "liveLog.tab", value="Trace")
    wtools.wait(ui, LOG, lambda i: bool(wtools.named_all(i, "traceTree")), "the Trace list")


def test_07_debug_tab(program, ui):                          # 3-livelog-debug.png
    ui.open("debug.liveLog", LOG)
    wtools.resize(ui, LOG, 2000, 1473)
    ui.act(LOG, "liveLog.tab", value="Debug")
    wtools.wait(ui, LOG, lambda i: bool(wtools.named_all(i, "liveLogLogFiles")), "Log Files... button")
    shot(ui, LOG, "TOUR-livelog-debug.png")


def test_08_trace_list_open(program, ui):                    # trace-list-open.png (T8, T10) and 5-trace.png
    _trace(ui)
    shot(ui, LOG, "TOUR-trace-list-open.png")


def test_09_trace_options_panel(program, ui):                # 6-trace-options.png
    _trace(ui)
    ui.press(LOG, "Options \u25be")
    wtools.wait(ui, LOG, lambda i: bool(wtools.named_all(i, "traceLogSettings")), "the options panel")
    shot(ui, LOG, "TOUR-trace-options.png")
    wtools.key(ui, LOG, "Esc")


def test_10_trace_list_tab(program, ui):                     # trace-list-tab.png (T10)
    _trace(ui)
    ui.act(LOG, "liveLog.trace.foldList", checked=True)
    wtools.wait(ui, LOG, lambda i: bool(wtools.named_all(i, "traceListTab")), "the folded tab")
    shot(ui, LOG, "TOUR-trace-list-tab.png")
    ui.act(LOG, "liveLog.trace.foldList", checked=False)


def test_11_trace_state_folded(program, ui):                 # SCREENSHOT ONLY: T11 folded State line
    _trace(ui)
    ui.act(LOG, "liveLog.trace.switch", checked=True)
    time.sleep(1.5)
    ui.act(LOG, "liveLog.trace.switch", checked=False)
    wtools.wait(ui, LOG, lambda i: any(str(x.get("text", "")).startswith("State (") and str(x.get("text", "")).endswith(" lines) \u25b8") for x in i), "State folded")
    shot(ui, LOG, "TOUR-trace-state-folded.png")


def test_12_trace_points_count(program, ui):                 # SCREENSHOT ONLY: T25 "Points: 18 of 19"
    _trace(ui)
    ui.act(LOG, "liveLog.trace.point", row="Raw", checked=False)
    wtools.wait(ui, LOG, lambda i: str(wtools.first(i, "tracePoints")["text"]) == "Points: 18 of 19 \u25be", "the count")
    shot(ui, LOG, "TOUR-trace-points-count.png")
    ui.act(LOG, "liveLog.trace.point", row="Raw", checked=True)


# ---- Options pages (picture ~1154 x 1052) ----

def _options(ui, page):
    ui.open("tools.options", OPTIONS)
    ui.act(OPTIONS, "options.showSection", section=page)
    ui.wait_for(OPTIONS, text=page, stable=True)
    time.sleep(1.0)


def test_13_options_general(program, ui):                    # 1-options-general.png
    _options(ui, "General")
    shot(ui, OPTIONS, "TOUR-options-general.png", (1154, 1052))


def test_14_options_folders(program, ui):                    # 2-options-folders.png
    _options(ui, "Folders")
    shot(ui, OPTIONS, "TOUR-options-folders.png", (1154, 1052))


def test_15_options_logs(program, ui):                       # 1b-options-logs-page.png
    _options(ui, "Logs")
    shot(ui, OPTIONS, "TOUR-options-logs.png", (1154, 1052))
