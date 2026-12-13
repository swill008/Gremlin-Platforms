# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/driver_abi.json: the binary interface the Python
code declares today for the drivers and the Windows calls the core makes
(Rust port, claude/audits/2026-12-11-rust-port-study/RP-WINAPI.md item 9).

The Rust declarations are checked against that one file: every structure's
size, alignment and field offsets, every function's argument and return types
and calling convention, every callback's signature.

Nothing here loads vJoy, dill.dll or ViGEmClient.dll:
  - dill: its declarations are module-level (the DLL loads on first use only);
  - ViGEm: ``_bind`` is run against a recording stand-in;
  - vJoy: its module loads the DLL while it is imported, so
    ``api_functions`` is read from the source text and evaluated alone;
  - Windows (SendInput, keyboard): user32 functions as declared.

Update the file ONLY when the interface changes on purpose:

    poetry run python test/golden_files/make_driver_abi.py
"""

from __future__ import annotations

import ast
import ctypes
import json
import sys
from ctypes import wintypes
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(__file__).resolve().parent / "driver_abi.json"


def type_name(t: object) -> str:
    """A stable text for a ctypes type (None is "void")."""
    if t is None:
        return "void"
    if isinstance(t, type) and issubclass(t, ctypes._Pointer):  # type: ignore[attr-defined]
        return f"POINTER({type_name(t._type_)})"  # type: ignore[attr-defined]
    if isinstance(t, type) and issubclass(t, ctypes.Array):
        return f"{type_name(t._type_)}[{t._length_}]"  # type: ignore[attr-defined]
    if isinstance(t, type) and issubclass(t, ctypes._CFuncPtr):  # type: ignore[attr-defined]
        return "callback"
    return t.__name__  # type: ignore[attr-defined]


def structure(cls: type) -> dict[str, object]:
    kind = "union" if issubclass(cls, ctypes.Union) else "struct"
    fields = []
    for name, ftype, *_ in cls._fields_:  # type: ignore[attr-defined]
        desc = getattr(cls, name)
        fields.append(
            {
                "name": name,
                "type": type_name(ftype),
                "offset": desc.offset,
                "size": ctypes.sizeof(ftype),
            }
        )
    return {
        "kind": kind,
        "size": ctypes.sizeof(cls),
        "alignment": ctypes.alignment(cls),
        "pack": getattr(cls, "_pack_", None),
        "fields": fields,
    }


def function(
    args: object, res: object, convention: str, declared: bool = True
) -> dict[str, object]:
    return {
        "convention": convention,
        "declared": declared,
        "argtypes": None if args is None else [type_name(a) for a in args],  # type: ignore[attr-defined]
        "restype": type_name(res),
    }


def callback(cls: type) -> dict[str, object]:
    conv = "stdcall" if cls._flags_ & 0x1 == 0 else "cdecl"  # type: ignore[attr-defined]
    return {
        "convention": conv,
        "argtypes": [type_name(a) for a in cls._argtypes_],  # type: ignore[attr-defined]
        "restype": type_name(cls._restype_),  # type: ignore[attr-defined]
    }


def _api_table(table: dict[str, dict[str, object]], conv: str) -> dict[str, object]:
    return {
        name: function(p.get("arguments"), p.get("returns"), conv)
        for name, p in table.items()
    }


def _dill() -> dict[str, object]:
    import dill

    return {
        "dll": "dill.dll",
        "structures": {
            n: structure(getattr(dill, n))
            for n in ("_GUID", "_JoystickInputData", "_AxisMap", "_DeviceSummary")
        },
        # ctypes.CDLL: C calling convention
        "functions": _api_table(dill.DILL.api_functions, "cdecl"),
        "callbacks": {
            "C_EVENT_CALLBACK": callback(dill.C_EVENT_CALLBACK),
            "C_DEVICE_CHANGE_CALLBACK": callback(dill.C_DEVICE_CHANGE_CALLBACK),
        },
    }


def _vjoy() -> dict[str, object]:
    """api_functions read from the source: importing the module loads vJoy."""
    src = (ROOT / "vjoy" / "vjoy_interface.py").read_text(encoding="utf-8")
    table = None
    for node in ast.walk(ast.parse(src)):
        if isinstance(node, ast.Assign) and any(
            isinstance(t, ast.Name) and t.id == "api_functions" for t in node.targets
        ):
            table = eval(  # noqa: S307  (a dict literal of ctypes names, our own file)
                compile(ast.Expression(node.value), "vjoy_interface", "eval"),
                {"ctypes": ctypes},
            )
    assert table is not None, "api_functions not found in vjoy/vjoy_interface.py"
    return {
        "dll": "vJoyInterface.dll",
        "structures": {},
        "functions": _api_table(table, "cdecl"),  # ctypes.cdll.LoadLibrary
        "callbacks": {},
    }


class _Recorder:
    """Stands in for the ViGEm CDLL; remembers argtypes/restype per function."""

    def __init__(self) -> None:
        object.__setattr__(self, "_fns", {})

    def __getattr__(self, name: str) -> object:
        fn_class = type("Fn", (), {"argtypes": None, "restype": ctypes.c_int})
        return self._fns.setdefault(name, fn_class())


def _vigem() -> dict[str, object]:
    from vigem import vigem_client, vigem_commons

    rec = _Recorder()
    vigem_client._bind(rec)  # type: ignore[arg-type]
    functions = {
        name: function(fn.argtypes, fn.restype, "cdecl")  # cdll.LoadLibrary
        for name, fn in rec._fns.items()
    }
    return {
        "dll": "ViGEmClient.dll",
        "structures": {"XUSB_REPORT": structure(vigem_commons.XUSB_REPORT)},
        "functions": functions,
        "callbacks": {},
    }


def _windows() -> dict[str, object]:
    from gremlin import keyboard, sendinput

    functions: dict[str, object] = {
        # no argtypes/restype declared: ctypes passes int, the _INPUT array
        # and a c_int, and reads an int back
        "user32.SendInput": function(None, ctypes.c_int, "stdcall", declared=False),
    }
    for attr, fn in sorted(vars(keyboard).items()):
        if isinstance(fn, ctypes._CFuncPtr) and fn.argtypes is not None:  # type: ignore[attr-defined]
            functions[f"user32.{fn.__name__}"] = function(
                fn.argtypes, fn.restype, "stdcall"
            )
    return {
        "dll": "user32.dll",
        "structures": {
            n: structure(getattr(sendinput, n))
            for n in ("_MOUSEINPUT", "_KEYBDINPUT", "_INPUTunion", "_INPUT")
        },
        "functions": functions,
        "callbacks": {},
    }


def build() -> dict[str, object]:
    if sys.maxsize <= 2**32:
        raise SystemExit("driver_abi.json is the 64-bit interface; use 64-bit Python")
    return {
        "_note": "The interface the Python code declares today (64-bit Windows). "
        "Regenerate only on purpose: python test/golden_files/make_driver_abi.py",
        "pointer_size": ctypes.sizeof(ctypes.c_void_p),
        "wintypes": {
            n: type_name(getattr(wintypes, n))
            for n in ("DWORD", "LONG", "ULONG", "WORD", "HKL", "HANDLE")
        },
        "dill": _dill(),
        "vjoy": _vjoy(),
        "vigem": _vigem(),
        "windows": _windows(),
    }


def render(doc: dict[str, object]) -> str:
    return json.dumps(doc, indent=2, sort_keys=True) + "\n"


if __name__ == "__main__":
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    OUT.write_text(render(build()), encoding="utf-8", newline="\n")
    print(f"wrote {OUT}")
