# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Audit Q17: a plugin's window sees none of the program's own objects.

Its QML context shadows every property of the engine's root context with null. A
QQmlContext
can't list its properties, so the program notes each name as it sets it
(native/crates/ui_shim/include/gremlin_root_context.h) and the plugin window shadows
that
list when it opens. These tests read the C++ source; the windows need the built program.

Fail on the code before the fix: the window shadowed six names written out in
`engine_open_plugin_window`, and the root context's properties were set directly, so a
program object added later (deviceLibrary, updater, whatsNew, errorString, ...) stayed
visible
to every plugin.
"""

from __future__ import annotations

import pathlib
import re

CRATES = pathlib.Path(__file__).resolve().parents[2] / "native" / "crates"
HEADER = CRATES / "ui_shim" / "include" / "gremlin_root_context.h"
APP = CRATES / "ui_shim" / "src" / "app.cpp"

# Code that sets root-context properties of the PROGRAM's engine. Not covered: the Input
# Tester (its own program, no plugin windows) and profile_qml.cpp (a throwaway engine
# for a
# QML check).
OTHER_ENGINES = {"input_tester", "target"}
THROWAWAY = {"profile_qml.cpp"}


def _program_sources() -> list[pathlib.Path]:
    found = []
    for path in sorted(CRATES.rglob("*")):
        if path.suffix not in {".cpp", ".h"} or path == HEADER:
            continue
        rel = path.relative_to(CRATES).parts
        if rel[0] in OTHER_ENGINES or path.name in THROWAWAY or "target" in rel:
            continue
        found.append(path)
    return found


def test_every_root_context_property_is_noted_by_name() -> None:
    direct = re.compile(r"rootContext\(\)\s*->\s*setContextProperty")
    offenders = [
        str(p.relative_to(CRATES))
        for p in _program_sources()
        if direct.search(p.read_text(encoding="utf-8", errors="replace"))
    ]
    assert not offenders, (
        f"{offenders} set a root-context property directly: use "
        "gremlin_root_context::set_root_property so plugin windows shadow it"
    )


def test_the_header_notes_the_name_before_setting_it() -> None:
    text = HEADER.read_text(encoding="utf-8")
    sets = re.findall(
        r"names\(\)\.insert\(name\);\s*"
        r"engine->rootContext\(\)->setContextProperty\(name,",
        text,
    )
    assert len(sets) == 2, "both overloads (variant and object) note the name first"


def test_the_plugin_window_shadows_the_noted_names_not_a_fixed_list() -> None:
    text = APP.read_text(encoding="utf-8")
    start = text.index("bool engine_open_plugin_window")
    body = text[
        start : text.index("QObject* object = component.create(context);", start)
    ]
    assert "gremlin_root_context::names()" in body
    assert "devicePhotoMaker" not in body and "memoryRelease" not in body
    # Shadowed first, then `plugin`, so a root property can never replace the bridge.
    assert body.index("names()") < body.index('QStringLiteral("plugin")')
