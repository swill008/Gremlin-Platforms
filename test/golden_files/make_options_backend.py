# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/options_backend.json: what today's Python Options
window backend (`gremlin.ui.option.OptionsWindowBackend`, over `settings_layout`,
`Configuration` and `MetaConfigOption`) answers for the program's real settings.
The Rust backend (native/crates/ui/src/backends/options_window.rs) registers the
same settings and the same rows and must answer the same, call by call.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_options_backend.py

Run it with a temporary USERPROFILE (set here); it never loads real vJoy.

NOTE (2026-12-13, F-UI17 / F-CALINFO): 13 rows of the committed JSON are HAND-CORRECTED
and this script does not produce them: Python shows raw setting names ("Keep alive",
"Allow other programs", the 11 Screen Saver Mode rows) where spec 01 S42/S45 and the
glossary want the KEY_TITLES names, and the Rust program shows the titles on purpose
(claude/audits/python-bug-log.md PY-OPTIONS-RAW-NAMES; rust-port-differences.md). A
regenerate silently undoes this: after running it, re-apply the 13 `name`/`title` edits
(git diff the JSON against the previous commit and restore those rows).
"""

from __future__ import annotations

import enum
import json
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="options_backend_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

sys.path.insert(0, str(ROOT / "test" / "golden_files"))
import golden_boot  # noqa: E402
from gremlin import config, settings_layout, startup_entry  # noqa: E402
from gremlin.types import HatDirection, PropertyType  # noqa: E402
from gremlin.ui import option  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "options_backend.json"
ROLES = ("name", "enabled", "description", "value", "data_type", "properties")


def enc(value: Any) -> Any:  # noqa: ANN401
    """A Python value as the models carry it (`value_of_py` in python.rs)."""
    if isinstance(value, PropertyType):
        return PropertyType.to_string(value)
    if isinstance(value, enum.Enum):
        return str(value)
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    if isinstance(value, (list, tuple)):
        return [enc(v) for v in value]
    if isinstance(value, dict):
        return {str(k): enc(v) for k, v in value.items()}
    return str(value)


def registered(cfg: config.Configuration) -> list[dict[str, Any]]:
    out = []
    for key in sorted(cfg._keys()):
        data_type = cfg.data_type(*key)
        value = cfg.value(*key)
        if isinstance(value, HatDirection):
            value = HatDirection.to_string(value)
        elif isinstance(value, Path):
            value = str(value)
        out.append(
            {
                "key": list(key),
                "type": PropertyType.to_string(data_type),
                "value": enc(value),
                "description": cfg.description(*key),
                "properties": enc(cfg.properties(*key)),
                "expose": bool(cfg.expose(*key)),
            }
        )
    return out


def _blocked(*_args: Any, **_kwargs: Any) -> Any:  # noqa: ANN401
    raise startup_entry.RealRegistryBlocked("the real Windows list is not read")


def main() -> None:
    # Start with Windows reads Windows' own list; the golden is made with that read
    # blocked (as under the tests), so it shows the stored value on every PC.
    startup_entry.is_enabled = _blocked  # type: ignore[assignment]
    startup_entry.state = _blocked  # type: ignore[assignment]
    golden_boot.register_config_options()
    cfg = config.Configuration()
    backend = option.OptionsWindowBackend()
    meta = option.MetaConfigOption()

    rows = []
    for key in sorted(meta.keys()):
        rows.append(
            {
                "key": list(key),
                "description": meta.description(*key),
                "qml": meta.qml_widget(*key)().qml_path,
            }
        )

    sections = backend.sections()
    group_rows: list[dict[str, Any]] = []
    entry_keys: list[dict[str, Any]] = []

    def add_groups(section: str, groups: list | None) -> None:
        got = backend.group_rows(section, groups)
        group_rows.append(
            {
                "section": section,
                "groups": enc(groups) if groups is not None else None,
                "out": enc(got),
            }
        )
        for _heading, keys, stored in got:
            keys_arg = enc(keys) if keys is not None else None
            entry_keys.append(
                {
                    "section": section,
                    "group": stored,
                    "keys": keys_arg,
                    "out": enc(backend.entry_keys(section, stored, keys)),
                }
            )

    for _title, groups in sections:
        add_groups("", groups)
    stored_sections = sorted(set(cfg.sections()) | set(meta.sections()))
    for section in stored_sections:
        add_groups(section, None)

    keys: set[tuple[str, str, str]] = set(settings_layout._shown_keys())
    keys |= set(settings_layout.HIDDEN)
    keys |= set(meta.keys())
    keys |= {("nope", "none", "missing")}
    entry_values = []
    for key in sorted(keys):
        answers: dict[str, Any] = {}
        for role in ROLES:
            try:
                answers[role] = enc(backend.entry_value(key, role))
            except Exception as error:  # noqa: BLE001
                answers[role] = {"raised": type(error).__name__}
        entry_values.append(
            {
                "key": list(key),
                "roles": answers,
                "description": backend.entry_description(key),
                "full_title": backend.full_title(key),
                "title": settings_layout.entry_title(key[2]),
            }
        )

    depends = []
    probe = [
        ("profile", "automation", "default-profile"),
        ("profile", "automation", "no-profile-action"),
        ("ui", "general", "ui-scale"),
    ]
    for a in probe:
        for b in probe:
            out = backend.depends_on(a, b)
            depends.append({"key": list(a), "changed": list(b), "out": out})

    searches = ["  Hello World ", "\u00a0Tab\t", "ÄÖ ß", "", " \u3000 "]
    titles = []
    for name, key in [
        ("duration", "action/tempo/duration"),
        ("duration", "action/double-tap/duration"),
        ("duration", "action/smart-toggle/duration"),
        ("duration", ""),
        ("ui-scale", "ui/general/ui-scale"),
        ("01-chip-text", ""),
        ("some_odd--name", ""),
        ("threshold", "action/axis-delta/threshold"),
        ("enabled", "global/screen-saver-mode/enabled"),
        ("hidhide-start", "global/general/hidhide-start"),
        ("zoom-speed", ""),
        ("", ""),
    ]:
        out = settings_layout.entry_title(name, key)
        titles.append({"name": name, "key": key, "out": out})

    data = {
        "registrations": registered(cfg),
        "rows": rows,
        "sections": enc(sections),
        "group_rows": group_rows,
        "entry_keys": entry_keys,
        "entry_values": entry_values,
        "depends_on": depends,
        "search_text": [{"in": t, "out": backend.search_text(t)} for t in searches],
        "titles": titles,
        "priorities": enc(backend.action_priorities()),
        "auto_loading": enc(backend.auto_loading()),
        "saved_voice": backend.saved_voice(),
    }
    text = json.dumps(data, indent=1, ensure_ascii=False)
    # The folders default to places under this run's temporary profile: name it.
    temp = json.dumps(os.environ["USERPROFILE"], ensure_ascii=False)[1:-1]
    text = text.replace(temp, "<PROFILE>")
    OUT.write_text(text + "\n", encoding="utf-8")
    print(f"wrote {OUT} ({len(data['registrations'])} settings, {len(rows)} rows)")


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    # The Rust module's threads keep the interpreter from ending on its own.
    os._exit(0)
