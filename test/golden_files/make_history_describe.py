# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/history_describe.json: what today's Python History
shows for a varied set of entries (`history_restore.describe`, `_when`, `_time`,
`_day`, `_tags`, `history.restore_title` / `original_title`), read by
native/crates/core/tests/history_golden.rs.

Only texts are kept (the UI-only diffRows / diffBlocks are dropped). Text that
Python gets from other subsystems (Device Pack module text, Options names and
choices, settings titles, Device Library text, plug-in names) is recorded as
what Python answered; the Rust test's fake host gives the same answers, so
only history.rs's own text is compared. The local time offset of every time
used is recorded too (it depends on this PC's time zone), and the clock is
fixed.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_history_describe.py

Run it with a temporary USERPROFILE (set here); it never loads real vJoy.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from datetime import UTC, datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="history_describe_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import (  # noqa: E402
    clock,
    config,
    device_library,
    device_pack,
    history,
    history_profile,
    history_restore,
    settings_layout,
)

NOW = 1_780_100_000.0  # fixed clock
DAY = 86400.0
HOST: dict[str, list] = {
    "moduleText": [],
    "entryTitle": [],
    "shownChoice": [],
    "settingsTitle": [],
    "libraryText": [],
    "pluginName": [],
}
OFFSETS: dict[float, int] = {}


def _wrap(holder: object, name: object, bucket: object, record: object) -> object:
    real = getattr(holder, name)

    def wrapper(*args: object, **kwargs: object) -> object:
        out = real(*args, **kwargs)
        record(bucket, args, out)
        return out

    setattr(holder, name, wrapper)


def _add(bucket: object, item: object) -> None:
    if item not in HOST[bucket]:
        HOST[bucket].append(item)


_wrap(
    device_pack,
    "module_text",
    "moduleText",
    lambda b, a, o: _add(
        b, {"doc": a[0], "shown": list(a[1]) if a[1] is not None else None, "out": o}
    ),
)
_wrap(
    history_restore,
    "entry_title",
    "entryTitle",
    lambda b, a, o: _add(b, {"name": a[0], "key": a[1], "out": o}),
)
_wrap(
    settings_layout,
    "shown_choice",
    "shownChoice",
    lambda b, a, o: _add(b, {"key": list(a[0]), "value": a[1], "out": f"{o}"}),
)
_wrap(
    config,
    "settings_history_title",
    "settingsTitle",
    lambda b, a, o: _add(b, {"keys": list(a[0]), "out": o}),
)
_wrap(
    device_library,
    "history_text",
    "libraryText",
    lambda b, a, o: _add(b, {"side": a[0], "out": o}),
)
_wrap(
    history_restore,
    "_plugin_name",
    "pluginName",
    lambda b, a, o: _add(b, {"tag": a[0], "out": o}),
)
clock.now = lambda: NOW  # type: ignore[assignment]


def offset(at: object) -> None:
    try:
        value = float(at)  # type: ignore[arg-type]
        OFFSETS[value] = int(
            (
                datetime.fromtimestamp(value)
                - datetime.fromtimestamp(value, UTC).replace(tzinfo=None)
            ).total_seconds()
        )
    except (TypeError, ValueError, OSError, OverflowError):
        pass


def pack(text: str | None) -> dict:
    return {"packed": history_profile.pack_text(text)}


# --- sample data -----------------------------------------------------------------

A1 = "11111111-1111-1111-1111-111111111111"
A2 = "22222222-2222-2222-2222-222222222222"
A3 = "33333333-3333-3333-3333-333333333333"
INPUT = (
    "<input><action-configuration><root-action>"
    + A1
    + "</root-action></action-configuration></input>"
)
ACTIONS = [
    f'<action id="{A1}" type="map-to-vjoy"><property><name>vjoy-id</name>'
    "<value>1</value></property><property><name>action-label</name>"
    "<value>skip</value></property><property><name>axis-mode</name>"
    f"<value>absolute</value></property><child>{A2}</child>"
    f"<other>{A3.upper()}</other></action>",
    f'<action id="{A2}" type="description"><property><name>text</name>'
    "<value> hello </value></property></action>",
    f'<action id="{A3}" type="no-such-plugin"/>',
]
INPUT_DOC = {"input": INPUT, "actions": ACTIONS}
INPUT_NO_ACTIONS = {"input": INPUT, "actions": []}
INPUT_NO_ROOT = {
    "input": "<input><action-configuration><root-action>"
    + "99999999-9999-9999-9999-999999999999"
    + "</root-action></action-configuration></input>",
    "actions": ACTIONS,
}
MODULE_DOC = {
    "claim": {"buttons": [1, 2]},
    "names": {"axes": {"1": "Roll"}},
    "pictures": [],
}
MODULE_SIDE = {"text": json.dumps(MODULE_DOC), "pictures": [{"keptFile": "x.png"}]}
BIG = "<profile>" + "x" * 1536 + "</profile>"  # 1.5 KB-ish: round(1.5)
BIG2 = "<profile>" + "y" * 2560 + "</profile>"  # banker's rounding probe
LIB_DOC = {
    "devices": [
        {"name": "EVO  OT\tL", "setups": [{"name": "Takeoff"}, {"name": ""}]},
        {"ownName": "Own", "setups": []},
        "junk",
        {},
    ]
}


def ent(**kw: object) -> dict:
    kw.setdefault("id", "e" + str(len(CASES)))
    kw.setdefault("at", NOW - 3600)
    kw.setdefault("title", "A title")
    return kw


CASES: list[tuple[str, dict]] = []


def add(name: str, entry: dict) -> None:
    CASES.append((name, entry))


add(
    "profile_save",
    ent(
        area="profile",
        kind="save",
        title="Saved Foo.xml",
        subject={"profile": "foo.xml", "profileName": "Foo"},
        before=pack(BIG),
        after=pack(BIG2),
    ),
)
add(
    "profile_save_small_and_missing",
    ent(
        area="profile",
        kind="save",
        subject={"profile": "foo.xml"},
        before=pack(None),
        after=pack("<p/>"),
    ),
)
add(
    "profile_save_no_before_key",
    ent(area="profile", kind="save", subject={}, after=pack(BIG)),
)
add(
    "profile_save_damaged_packed",
    ent(
        area="profile",
        kind="save",
        before={"packed": "!!!not base64"},
        after={"packed": 42},
    ),
)
add(
    "profile_save_plain_string_sides",
    ent(area="profile", kind="save", before="plain text", after=["a", "list"]),
)
add(
    "profile_save_bad_zlib",
    ent(
        area="profile", kind="save", before={"packed": "aGVsbG8="}, after={"packed": ""}
    ),
)
add(
    "profile_input",
    ent(
        area="profile",
        kind="input",
        title="Changed input",
        subject={"profileName": "Foo", "deviceId": "{ABC}", "inputType": "button"},
        before=INPUT_DOC,
        after=INPUT_NO_ACTIONS,
    ),
)
add(
    "profile_input_no_profile_name",
    ent(area="profile", kind="input", subject={}, before=None, after=INPUT_NO_ROOT),
)
add(
    "profile_input_damaged",
    ent(
        area="profile",
        kind="input",
        before={"input": "<not xml", "actions": []},
        after={"input": INPUT, "actions": "text"},
    ),
)
add(
    "profile_input_other_types",
    ent(area="profile", kind="input", before="a string", after={}),
)
add(
    "profile_input_bad_action_block",
    ent(
        area="profile",
        kind="input",
        before={"input": INPUT, "actions": ["<broken"]},
        after={"input": INPUT},
    ),
)
add(
    "profile_input_missing_input_key",
    ent(area="profile", kind="input", before={"actions": ACTIONS}, after={"x": 1}),
)
add(
    "profile_section",
    ent(
        area="profile",
        kind="section",
        title="Changed modes",
        subject={"profile": "foo.xml"},
        before="<modes>old</modes>",
        after=None,
    ),
)
add("profile_section_empty", ent(area="profile", kind="section", before="", after=""))
add(
    "settings_two_keys",
    ent(
        area="settings",
        kind="settings",
        title="Changed (old title)",
        subject={"keys": ["global/ui/ui-scale", "global/ui/01-chip-text"]},
        before={"global/ui/ui-scale": 1.0, "global/ui/01-chip-text": True},
        after={"global/ui/ui-scale": 1.25, "global/ui/01-chip-text": False},
    ),
)
add(
    "settings_real_options",
    ent(
        area="settings",
        kind="settings",
        subject={"keys": ["global/logging/disable-logs"]},
        before={"global/logging/disable-logs": "Disable", "bare": 3, "a/b": "x/y"},
        after={"global/logging/disable-logs": "Enable"},
    ),
)
add(
    "settings_no_keys",
    ent(
        area="settings",
        kind="settings",
        title="Plain",
        subject={},
        before=None,
        after={},
    ),
)
add(
    "settings_empty_keys_list",
    ent(
        area="settings",
        kind="settings",
        title="Kept title",
        subject={"keys": []},
        before={"a/b/c": None},
        after="string side",
    ),
)
add(
    "settings_keys_not_list",
    ent(
        area="settings",
        kind="settings",
        subject={"keys": "x"},
        before={"a/b/c/d": 1},
        after={},
    ),
)
add(
    "settings_one_key",
    ent(
        area="settings",
        kind="settings",
        subject={"keys": ["global/ui/ui-scale"]},
        before={"global/ui/ui-scale": 1},
        after={"global/ui/ui-scale": 2},
    ),
)
add(
    "module",
    ent(
        area="modules",
        kind="module",
        title="Saved Evo.json",
        subject={"device": "EVO  OT L", "deviceId": "{G}", "fileName": "evo.json"},
        before=MODULE_SIDE,
        after={"text": json.dumps({**MODULE_DOC, "claim": {"axes": [1]}})},
    ),
)
add(
    "module_parts",
    ent(
        area="device-mapping-editor",
        kind="module",
        subject={"fileName": "C:/x/Evo.json", "parts": ["names", "nothere"]},
        before=MODULE_SIDE,
        after=MODULE_SIDE,
    ),
)
add(
    "module_parts_none_shown",
    ent(
        area="modules",
        kind="module",
        subject={"parts": ["nothere"]},
        before=MODULE_SIDE,
        after=None,
    ),
)
add(
    "module_parts_not_list",
    ent(
        area="modules",
        kind="module",
        subject={"parts": "names"},
        before=None,
        after=MODULE_SIDE,
    ),
)
add(
    "module_damaged",
    ent(
        area="modules",
        kind="module",
        before={"text": "{not json"},
        after={"text": "[1, 2]"},
    ),
)
add(
    "module_text_null_and_empty_doc",
    ent(area="modules", kind="module", before={"text": None}, after={"text": "{}"}),
)
add(
    "module_plain_string_sides",
    ent(area="modules", kind="module", before="a file", after=5),
)
add(
    "module_no_subject",
    ent(area="modules", kind="module", subject=None, before={}, after={"text": "{}"}),
)
add(
    "library",
    ent(
        area="modules",
        kind="library",
        title="Device Library",
        subject={"devices": [{"guid": "G", "name": "Evo"}]},
        before={
            "text": json.dumps(LIB_DOC),
            "files": [
                {"file": "a.json", "exists": True},
                {"file": "b.json", "exists": False},
            ],
        },
        after={"text": None, "files": []},
    ),
)
add(
    "library_damaged",
    ent(
        area="device-mapping-editor",
        kind="library",
        before={"text": "nope"},
        after={"text": "[1]"},
    ),
)
add(
    "library_empty_and_missing",
    ent(
        area="modules",
        kind="library",
        before={"text": json.dumps({"devices": []})},
        after=None,
    ),
)
add("library_string_side", ent(area="modules", kind="library", before="x", after={}))
add(
    "cleared",
    ent(
        area="history",
        kind="cleared",
        title="History cleared",
        subject={"entries": 1, "bytes": 5},
        before=None,
        after=None,
    ),
)
add(
    "cleared_sizes",
    ent(
        area="history",
        kind="cleared",
        subject={"entries": 12, "bytes": 3 * 1024 * 1024 + 700000},
    ),
)
add(
    "cleared_kb_and_halves",
    ent(area="history", kind="cleared", subject={"entries": 0, "bytes": 2560}),
)
add("cleared_no_subject", ent(area="history", kind="cleared", subject=None))
add(
    "cleared_float_counts",
    ent(area="history", kind="cleared", subject={"entries": 2.7, "bytes": 1536.5}),
)
add(
    "cleared_bad_counts",
    ent(area="history", kind="cleared", subject={"entries": "3", "bytes": None}),
)
add(
    "restore_entry",
    ent(
        area="modules",
        kind="restore",
        title="Restored: Saved Evo.json",
        of="abc",
        restore="before",
        subject={"device": "Evo"},
        before=MODULE_SIDE,
        after=MODULE_SIDE,
    ),
)
add(
    "api_mark_title",
    ent(
        area="profile",
        kind="save",
        title="Saved Foo.xml (by API)",
        by="api",
        before=pack(BIG),
        after=pack(BIG),
    ),
)
add(
    "by_other_title",
    ent(area="settings", kind="settings", title="X (by tool)", by="tool"),
)
add(
    "restored_stacked_title",
    ent(
        area="profile",
        kind="section",
        title="Reapplied: Restored: Restored: Changed (by API)",
        by="api",
        of="zz",
    ),
)
add("title_missing", {"id": "t", "at": NOW, "area": "profile", "kind": "section"})
add("title_none", ent(area="profile", kind="section", title=None))
add("title_number", ent(area="profile", kind="section", title=12))
add("area_unknown", ent(area="weird", kind="module", before=None, after=None))
add("area_none", {"id": "n", "at": NOW, "kind": "module"})
add(
    "kind_none_profile_area",
    ent(area="profile", kind=None, before=pack(BIG), after=pack(BIG)),
)
GROUP_PARTS_B = [
    {
        "area": "profile",
        "kind": "input",
        "title": "Input A",
        "subject": {"profileName": "Foo"},
        "side": INPUT_DOC,
    },
    {
        "area": "modules",
        "kind": "module",
        "title": "Module B",
        "subject": {"device": "Evo", "fileName": "evo.json"},
        "side": MODULE_SIDE,
    },
    {
        "area": "profile",
        "kind": "section",
        "title": "Sec C",
        "subject": {},
        "side": "<s/>",
    },
    "junk",
]
GROUP_PARTS_A = [
    {**GROUP_PARTS_B[0], "side": INPUT_NO_ACTIONS},
    {**GROUP_PARTS_B[1], "side": None},
    {**GROUP_PARTS_B[2], "side": None},
    {"area": "x"},
]
add(
    "group",
    ent(
        area="profile",
        kind="group",
        title="Several steps",
        subject={},
        before=GROUP_PARTS_B,
        after=GROUP_PARTS_A,
    ),
)
add(
    "group_library",
    ent(
        area="modules",
        kind="group",
        title="Library change",
        before=[
            {
                "area": "modules",
                "kind": "library",
                "title": "Lib",
                "subject": {},
                "side": {"text": json.dumps(LIB_DOC), "files": []},
            }
        ],
        after=[
            {
                "area": "modules",
                "kind": "library",
                "title": "Lib",
                "subject": {},
                "side": None,
            }
        ],
    ),
)
add("group_empty", ent(area="profile", kind="group", before=[], after=[]))
add("group_not_lists", ent(area="profile", kind="group", before="x", after=None))
add(
    "group_uneven",
    ent(
        area="modules",
        kind="group",
        before=GROUP_PARTS_B[:2],
        after=GROUP_PARTS_A[:1],
    ),
)
add(
    "group_part_title_none",
    ent(
        area="modules",
        kind="group",
        before=[{"area": "settings", "kind": "settings", "side": {"a/b/c": 1}}],
        after=[{"area": "settings", "kind": "settings", "side": {"a/b/c": 2}}],
    ),
)
add(
    "group_settings_parts",
    ent(
        area="settings",
        kind="group",
        title="Settings group",
        before=[
            {
                "area": "settings",
                "kind": "settings",
                "title": "Changed x",
                "subject": {"keys": ["global/ui/ui-scale"]},
                "side": {"global/ui/ui-scale": 1},
            }
        ],
        after=[
            {
                "area": "settings",
                "kind": "settings",
                "title": "Changed x",
                "subject": {"keys": ["global/ui/ui-scale"]},
                "side": {"global/ui/ui-scale": 2},
            }
        ],
    ),
)
# times
add("at_now", ent(area="profile", kind="section", at=NOW))
add("at_yesterday", ent(area="profile", kind="section", at=NOW - DAY))
add("at_two_days", ent(area="profile", kind="section", at=NOW - 2 * DAY))
add("at_future_tomorrow", ent(area="profile", kind="section", at=NOW + DAY))
add("at_string_number", ent(area="profile", kind="section", at="1780000000"))
add("at_bad_string", ent(area="profile", kind="section", at="abc"))
add("at_none", ent(area="profile", kind="section", at=None))
add("at_missing", {"id": "m", "area": "profile", "kind": "section", "title": "T"})
add("at_huge", ent(area="profile", kind="section", at=1e30))
add("at_epoch", ent(area="profile", kind="section", at=86400 * 2.5))
add("at_int", ent(area="profile", kind="section", at=1780050000))
add("at_bool", ent(area="profile", kind="section", at=True))


def restore_entry(
    at: object, of: object, which: object, of_all: object = None, extra: object = None
) -> dict:
    e = {"id": f"r{at}{of}", "at": at, "kind": "restore", "of": of, "restore": which}
    if of_all is not None:
        e["ofAll"] = of_all
    if extra:
        e.update(extra)
    return e


TAG_LISTS = {
    "basic": [
        restore_entry(NOW - 3000, "e1", "before"),
        restore_entry(NOW - 2000, "e1", "after"),
        restore_entry(NOW - 4000, "e2", "after"),
        restore_entry(NOW - 2500, "e3", "weird"),
        {"id": "plain", "at": NOW, "kind": "module"},
    ],
    "of_all_and_missing_restore_word": [
        restore_entry(NOW - 10, "e4", "after", of_all=["e5", "e6"]),
        restore_entry(NOW - 20, "e5", "before", of_all=["e5"]),
        {"id": "x", "at": NOW - 5, "of": "e7"},
        restore_entry(NOW - 8, "e8", "before", of_all="notalist"),
    ],
    "equal_times_and_bad_at": [
        restore_entry(NOW - 100, "e9", "before"),
        restore_entry(NOW - 100, "e9", "after"),
        {"id": "y", "at": None, "of": "e10", "restore": "after"},
        {"id": "z", "of": "e11"},
    ],
    "numeric_ids": [
        {"id": "n1", "at": NOW - 50, "of": 5, "restore": "before"},
        {
            "id": "n2",
            "at": NOW - 60,
            "of": "e13",
            "restore": "after",
            "ofAll": [7, None],
        },
    ],
}


def main() -> None:
    cases = []
    for name, entry in CASES:
        offset(entry.get("at") or 0)
        out = history_restore.describe(entry)
        out.pop("diffRows")
        out.pop("diffBlocks")
        at = entry.get("at", 0)
        cases.append(
            {
                "name": name,
                "entry": entry,
                "describe": out,
                "originalTitle": history.original_title(entry),
                "restoreTitleBefore": history.restore_title(entry, "before"),
                "restoreTitleAfter": history.restore_title(entry, "after"),
                "isRestore": history.is_restore(entry),
                "when": history_restore._when(at),
                "time": history_restore._time(at),
                "day": history_restore._day(at),
            }
        )
    offset(NOW)
    tags = {}
    for name, entries in TAG_LISTS.items():
        for e in entries:
            offset(e.get("at") or 0)
        tags[name] = {"entries": entries, "tags": history_restore._tags(entries)}
    words = {w: history.restore_word(w) for w in ("before", "after", "", "other")}
    doc = {
        "about": "Made by make_history_describe.py from today's Python; "
        "see its docstring.",
        "now": NOW,
        "offsets": [[k, v] for k, v in sorted(OFFSETS.items())],
        "host": HOST,
        "restoreWords": words,
        "cases": cases,
        "tagLists": tags,
    }
    path = ROOT / "test" / "golden_files" / "history_describe.json"
    path.write_text(
        json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {path}: {len(cases)} cases")


main()
