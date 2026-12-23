# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/qml_profile.py, qtd_summary.py, qml_leak_check.py and the switch comparison of
memory_parts.py (spec 13 S131-S135, 01 S218-S220). Fake recordings and a fake test
copy: no program and no Qt tool is started."""

import json
import pathlib
import sys
from pathlib import Path

import pytest

TOOLS = pathlib.Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
sys.path.insert(0, str(TOOLS / "gremlin_mcp"))

import qml_leak_check  # noqa: E402  # pyright: ignore[reportMissingImports]
import qml_profile  # noqa: E402  # pyright: ignore[reportMissingImports]
import qtd_summary  # noqa: E402  # pyright: ignore[reportMissingImports]

# ---- qml_profile
# ---------------------------------------------------------------------------


def test_attach_command_names_the_loopback_port_the_output_and_the_preset() -> None:
    cmd = qml_profile.attach_command(
        52431, pathlib.Path("E:/o/x.qtd"), "memory", pathlib.Path("qp.exe")
    )
    assert cmd[:6] == [
        "qp.exe",
        "--attach",
        "127.0.0.1",
        "--port",
        "52431",
        "--interactive",
    ]
    assert cmd[cmd.index("-o") + 1] == str(pathlib.Path("E:/o/x.qtd"))
    assert cmd[cmd.index("--include") + 1] == "memory,pixmapcache,creating,compiling"


def test_launch_command_starts_a_test_home_copy_with_the_profiler_set_alone() -> None:
    cmd = qml_profile.launch_command(
        pathlib.Path("E:/h"),
        pathlib.Path("E:/o/x.qtd"),
        "speed",
        "app.exe",
        pathlib.Path("qp.exe"),
    )
    assert cmd[cmd.index("app.exe") + 1] == "--test-home"
    assert "--qml-debug=profiler" in cmd
    assert not any(
        a.startswith("--qml-debug") and a != "--qml-debug=profiler" for a in cmd
    )
    assert "javascript,binding,handlingsignal,scenegraph,animations,painting" in cmd


def test_all_preset_has_no_include_filter() -> None:
    assert "--include" not in qml_profile.attach_command(
        1, pathlib.Path("o"), "all", pathlib.Path("qp")
    )


def test_unknown_preset_exits() -> None:
    with pytest.raises(SystemExit):
        qml_profile.features("nonsense")


def test_interactive_script_records_waits_and_writes() -> None:
    script = qml_profile.interactive_script(90, pathlib.Path("E:/o/x.qtd"))
    assert [t for _d, t in script][0:2] == ["r\n", "r\n"]
    assert script[1][0] == 90 and script[2][1].startswith("o ")


def test_an_empty_run_still_leaves_a_file(tmp_path: Path) -> None:
    out = tmp_path / "sub" / "x.qtd"
    assert qml_profile._finish(out, False) == 1
    assert out.is_file()


def test_default_time_limit_is_bounded() -> None:
    assert 0 < qml_profile.DEFAULT_SECONDS <= 120


# ---- qtd_summary
# -----------------------------------------------------------------------------

# The shape qmlprofiler 6.11.2 writes: event fields are child elements, ranges carry the
# numbers.
QTD = """<?xml version="1.0" encoding="UTF-8"?>
<trace version="1.02" traceStart="0" traceEnd="3000000000">
 <eventData totalTime="1">
  <event index="0">
   <displayname>x:1</displayname>
   <type>Creating</type>
   <filename>file:///E:/q/qml/Card.qml</filename>
   <line>1</line>
   <column>0</column>
   <details>Card</details>
  </event>
  <event index="1">
   <displayname>x:1</displayname>
   <type>Creating</type>
   <filename>file:///E:/q/qml/Inner.qml</filename>
   <line>1</line>
   <column>0</column>
   <details>Inner</details>
  </event>
  <event index="2">
   <displayname>x:1</displayname>
   <type>Compiling</type>
   <filename>file:///E:/q/qml/Card.qml</filename>
   <line>1</line>
   <column>0</column>
   <details>Card</details>
  </event>
  <event index="3">
   <displayname>x:9</displayname>
   <type>Binding</type>
   <filename>file:///E:/q/qml/Card.qml</filename>
   <line>9</line>
   <column>0</column>
   <details>width: parent.width</details>
  </event>
  <event index="4">
   <displayname>x:0</displayname>
   <type>PixmapCache</type>
   <filename>file:///E:/q/img/big.png</filename>
   <line>0</line>
   <column>0</column>
   <cacheEventType>0</cacheEventType>
  </event>
  <event index="5">
   <displayname>x:0</displayname>
   <type>PixmapCache</type>
   <filename>file:///E:/q/img/big.png</filename>
   <line>0</line>
   <column>0</column>
   <cacheEventType>3</cacheEventType>
  </event>
  <event index="6">
   <displayname>x:0</displayname>
   <type>MemoryAllocation</type>
   <memoryEventType>0</memoryEventType>
  </event>
  <event index="7">
   <displayname>x:0</displayname>
   <type>MemoryAllocation</type>
   <memoryEventType>2</memoryEventType>
  </event>
  <event index="8">
   <displayname>x:0</displayname>
   <type>MemoryAllocation</type>
   <memoryEventType>1</memoryEventType>
  </event>
 </eventData>
 <profilerDataModel>
  <range startTime="1000000" duration="10000000" eventIndex="0"/>
  <range startTime="2000000" duration="4000000" eventIndex="1"/>
  <range startTime="30000000" duration="5000000" eventIndex="2"/>
  <range startTime="40000000" duration="2000000" eventIndex="3"/>
  <range startTime="50000000" eventIndex="4" width="1408" height="1408"/>
  <range startTime="51000000" eventIndex="5"/>
  <range startTime="1000000000" eventIndex="6" amount="1048576"/>
  <range startTime="1100000000" eventIndex="7" amount="4096"/>
  <range startTime="2100000000" eventIndex="8" amount="8192"/>
 </profilerDataModel>
</trace>
"""


@pytest.fixture
def qtd(tmp_path: Path) -> Path:
    f = tmp_path / "t.qtd"
    f.write_text(QTD, encoding="utf-8")
    return f


def test_pictures_by_decoded_size(qtd: object) -> None:
    pics = qtd_summary.summarize(qtd_summary.parse(qtd))["pictures"]
    assert (
        pics[0]["file"] == "big.png"
        and pics[0]["bytes"] == 1408 * 1408 * 4
        and pics[0]["loads"] == 1
    )


def test_summary_tables_are_not_empty_for_the_6_11_2_layout(qtd: object) -> None:
    s = qtd_summary.summarize(qtd_summary.parse(qtd))
    assert (
        s["pictures"]
        and s["creation"]
        and s["compile"]
        and s["slowest_bindings"]
        and s["heap"]
    )


def test_creation_cost_per_file_with_self_time(qtd: object) -> None:
    rows = {
        r["name"]: r for r in qtd_summary.summarize(qtd_summary.parse(qtd))["creation"]
    }
    assert rows["Card.qml"]["total_ms"] == 10.0
    assert (
        rows["Card.qml"]["self_ms"] == 6.0
    )  # the nested Inner.qml creation (4 ms) is not Card's own
    assert rows["Inner.qml"]["count"] == 1


def test_compile_cost_and_slowest_bindings(qtd: object) -> None:
    s = qtd_summary.summarize(qtd_summary.parse(qtd))
    assert s["compile"][0]["name"] == "Card.qml" and s["compile"][0]["total_ms"] == 5.0
    assert "width: parent.width" in s["slowest_bindings"][0]["name"]


def test_heap_over_time_is_cumulative_per_second(qtd: object) -> None:
    heap = qtd_summary.summarize(qtd_summary.parse(qtd))["heap"]
    assert heap[0] == {"second": 1, "allocated_bytes": 1048576, "used_bytes": 4096}
    assert heap[1]["used_bytes"] == 4096 + 8192


def test_diff_shows_the_change(tmp_path: Path, qtd: object) -> None:
    smaller = tmp_path / "s.qtd"
    smaller.write_text(
        QTD.replace('width="1408" height="1408"', 'width="704" height="704"'),
        encoding="utf-8",
    )
    a = qtd_summary.summarize(qtd_summary.parse(qtd))
    b = qtd_summary.summarize(qtd_summary.parse(smaller))
    d = qtd_summary.diff(a, b)
    assert d["pictures_total"]["after"] == 704 * 704 * 4 < d["pictures_total"]["before"]
    assert d["pictures_bytes"][0]["name"] == "big.png"


def test_cli_json_and_text(qtd: object, capsys: pytest.CaptureFixture[str]) -> None:
    assert qtd_summary.main([str(qtd), "--json"]) == 0
    assert json.loads(capsys.readouterr().out)["pictures"][0]["file"] == "big.png"
    assert qtd_summary.main([str(qtd)]) == 0
    assert "Pictures by decoded size" in capsys.readouterr().out


def test_cli_reports_an_unreadable_file(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    bad = tmp_path / "bad.qtd"
    bad.write_text("not xml", encoding="utf-8")
    assert qtd_summary.main([str(bad)]) == 1
    assert "cannot read" in capsys.readouterr().err


def test_diff_needs_two_files(qtd: object) -> None:
    with pytest.raises(SystemExit):
        qtd_summary.main(["--diff", str(qtd)])


# ---- qml_leak_check
# ----------------------------------------------------------------------------


def test_round_one_is_apart_and_flat_later_rounds_are_a_cache() -> None:
    mib = 1048576
    r = qml_leak_check.analyse([150 * mib, 151 * mib, 151 * mib, 151 * mib], 100 * mib)
    assert r["round1_bytes"] == 50 * mib
    assert r["verdict"].startswith("flat")


def test_growth_every_round_is_a_leak() -> None:
    mib = 1048576
    r = qml_leak_check.analyse([150 * mib, 160 * mib, 170 * mib, 180 * mib], 100 * mib)
    assert r["verdict"].startswith("grows")
    assert r["later_per_round_bytes"] == 10 * mib


def test_two_rounds_are_too_few_to_tell() -> None:
    assert "too few" in qml_leak_check.analyse([2, 3], 1)["verdict"]


def test_alive_types_only_those_still_alive() -> None:
    answer = {
        "types": [
            {"type_name": "A", "alive": 0},
            {"type_name": "B", "alive": 3},
            {"type_name": "C", "alive": 7},
        ]
    }
    assert [t["type_name"] for t in qml_leak_check.alive_types(answer)] == ["C", "B"]


class _FakeCopy:
    def __init__(self) -> None:
        self.calls = []
        self.private = 100 * 1048576

    def call(self, name: object, args: dict | None = None) -> object:
        args = args or {}
        self.calls.append((name, args))
        if name == "perf.memory":
            if args.get("release"):
                return {"release": {"after": {"private_bytes": self.private}}}
            return {"process": {"private_bytes": self.private}}
        if name == "window.open":
            self.private += (
                1048576
                if len([c for c in self.calls if c[0] == "window.open"]) == 1
                else 0
            )
            return {"title": "Options"}
        if name == "qml.objects":
            return {"types": [{"type_name": "Leaky", "file": "L.qml", "alive": 2}]}
        if name == "facts.compare":
            return {
                "differences": [{"path": "memory.private_bytes", "a": 1, "b": 2}],
                "same": 0,
            }
        return {}


def test_check_window_marks_runs_rounds_and_reads_since() -> None:
    copy = _FakeCopy()
    r = qml_leak_check.check_window(
        copy,
        "tools.options",
        0,
        rounds=4,
        settle_s=0,
        round_wait_s=0,
        sleep=lambda _s: None,
    )
    names = [c[0] for c in copy.calls]
    assert copy.calls[0] == ("qml.objects", {"mark": True})
    assert names.count("window.open") == 4 and names.count("window.close") == 4
    assert ("qml.objects", {"since": True, "top": 50}) in copy.calls
    assert r["verdict"].startswith("flat") and r["round1_bytes"] == 1048576
    assert r["alive_types"][0]["type_name"] == "Leaky"
    assert "Leaky" in qml_leak_check.format_report([r])


# ---- memory_parts: settle and the switch comparison
# -----------------------------------------------

memory_parts = pytest.importorskip("memory_parts") if sys.platform == "win32" else None


@pytest.mark.skipif(sys.platform != "win32", reason="memory_parts uses the Windows API")
def test_default_settle_is_30_seconds() -> None:
    assert (
        memory_parts.build_parser().parse_args(["--home", "h", "--out", "o"]).settle
        == 30.0
    )


@pytest.mark.skipif(sys.platform != "win32", reason="memory_parts uses the Windows API")
def test_qt_env_sets_parse_and_bad_ones_exit() -> None:
    sets = memory_parts.parse_qt_sets(
        ["QSG_RENDER_LOOP=basic", "QSG_NO_DEPTH_BUFFER=1,QSG_NO_STENCIL_BUFFER=1"]
    )
    assert sets[0][1] == {"QSG_RENDER_LOOP": "basic"}
    assert sets[1][1] == {"QSG_NO_DEPTH_BUFFER": "1", "QSG_NO_STENCIL_BUFFER": "1"}
    with pytest.raises(SystemExit):
        memory_parts.parse_qt_sets(["NOVALUE"])


@pytest.mark.skipif(sys.platform != "win32", reason="memory_parts uses the Windows API")
def test_comparison_table_has_one_column_per_set() -> None:
    mib = 1048576
    table = memory_parts.comparison_table(
        {
            "baseline": [
                {"step": "start", "private_bytes": 100 * mib},
                {"step": "open", "private_bytes": 200 * mib},
            ],
            "QSG_RENDER_LOOP=basic": [{"step": "start", "private_bytes": 90 * mib}],
        }
    )
    lines = table.splitlines()
    assert "baseline" in lines[0] and "QSG_RENDER_LOOP=basic" in lines[0]
    assert "100.0" in lines[1] and "90.0" in lines[1]
    assert lines[2].rstrip().endswith("-")


@pytest.mark.skipif(sys.platform != "win32", reason="memory_parts uses the Windows API")
def test_memory_parts_starts_the_copy_through_test_copy(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    seen = {}

    def fake_popen(command: object, **kw: object) -> None:
        seen["command"], seen["env"] = command, kw["env"]
        raise RuntimeError("stop here")

    monkeypatch.setattr(memory_parts.subprocess, "Popen", fake_popen)
    monkeypatch.setattr(memory_parts, "prepare_home", lambda *a, **k: None)
    a = memory_parts.build_parser().parse_args(
        [
            "--home",
            str(tmp_path / "h"),
            "--out",
            str(tmp_path / "o.jsonl"),
            "--exe",
            "app.exe",
        ]
    )
    run = memory_parts.Run(
        a, "set", {"QSG_RENDER_LOOP": "basic"}, ("--shared-graphics-device",)
    )
    (tmp_path / "h").mkdir()
    with pytest.raises(RuntimeError):
        run.start()
    cmd = seen["command"]
    assert (
        cmd[1] == "--test-home"
        and "--qt-env" in cmd
        and "--shared-graphics-device" in cmd
    )
    assert "--test-api" not in cmd
    assert seen["env"].get("USERPROFILE") == __import__("os").environ.get("USERPROFILE")


@pytest.mark.skipif(sys.platform != "win32", reason="memory_parts uses the Windows API")
def test_run_record_prints_the_client_error_it_used_to_swallow(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    a = memory_parts.build_parser().parse_args(
        ["--home", str(tmp_path), "--out", str(tmp_path / "o.jsonl"), "--settle", "0"]
    )
    run = memory_parts.Run(a, "set")
    run.pid, run.t0 = 0, 0.0
    monkeypatch.setattr(memory_parts, "measure", lambda pid: {})

    def failing(name: object, **args: object) -> None:
        raise memory_parts.ctl.StoppedAnswering()

    monkeypatch.setattr(run, "call", failing)
    run.record("step-x")
    assert "qt.log failed at step step-x" in capsys.readouterr().out


@pytest.mark.skipif(sys.platform != "win32", reason="memory_parts uses the Windows API")
def test_run_stop_opens_a_new_connection_before_program_exit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    a = memory_parts.build_parser().parse_args(
        ["--home", str(tmp_path), "--out", str(tmp_path / "o.jsonl")]
    )
    run = memory_parts.Run(a, "set")
    order = []

    class Old:
        def close(self) -> None:
            order.append("old closed")

    class New:
        def call(self, name: object, **args: object) -> None:
            order.append(name)

        def close(self) -> None:
            order.append("new closed")

    run.client, run.guard = Old(), None
    run.pid = 1
    run.proc = type("P", (), {"wait": lambda self, timeout=None: 0})()
    monkeypatch.setattr(
        memory_parts.ctl,
        "connect",
        lambda endpoint=None: order.append("connect") or New(),
    )
    run.stop()
    assert order == ["old closed", "connect", "program.exit", "new closed"]
