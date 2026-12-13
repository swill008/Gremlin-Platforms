# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Feedback section of OSC's Module Setup (D-09-OSC-FEEDBACK): the
feedback switches in "server" and the feedback rows, both kept in OSC's own
file. Each change is checked, then written at once."""

from __future__ import annotations

import logging
from typing import Any

from gremlin import osc_device_file

QML_IMPORT_NAME = "Gremlin.Config"
QML_IMPORT_MAJOR_VERSION = 1

syslog = logging.getLogger("system")

WHO = "OSC Module Setup"

# Server keys this section edits.
_FLAGS = (
    "feedback_enabled",
    "resend_run",
    "resend_mode",
    "resend_profile",
    "sync_enabled",
)

KIND_LABELS = {
    "mode": "Current mode",
    "vjoy_button": "vJoy button",
    "vjoy_axis": "vJoy axis",
    "logical": "Logical Device control",
    "osc_input": "OSC input",
    "action_state": "Action state",
    "paused": "Running / Paused",
}

TYPE_LABELS = {
    "auto": "Auto",
    "int": "Int",
    "float": "Float",
    "bool": "Bool",
    "text": "Text",
}

REPLY_LABEL = "Reply to sender"


def _number(text: object) -> float | None:
    try:
        return float(str(text).replace(",", "").strip())
    except (TypeError, ValueError):
        return None


def _whole(text: object) -> int | None:
    number = _number(text)
    if number is None or number != int(number):
        return None
    return int(number)


ACTION_MISSING = "This action is not in the current profile"


def check_address(text: object) -> str:
    """Why text can't be an outgoing OSC address ("" when it can)."""
    address = str(text or "").strip()
    if not address.startswith("/") or " " in address:
        return "An OSC address starts with / and has no spaces, e.g. /fire."
    from gremlin import osc_pattern

    # Outgoing addresses are exact (S149).
    return osc_pattern.check(address, allow_pattern=False)


def action_inputs(profile: object) -> dict[str, str]:
    """Action id -> uid of the OSC input it sits on (any mode, nested
    actions too); the first input found wins."""
    from gremlin.osc import OSC_DEVICE_UUID, OscDevice

    out: dict[str, str] = {}
    inputs = getattr(profile, "inputs", None) or {}
    rows = OscDevice().rows
    for item in inputs.get(OSC_DEVICE_UUID, []):
        uid = rows.uid_of(item.input_type, item.input_id)
        if not uid:
            continue
        stack = [b.root_action for b in item.action_sequences if b.root_action]
        seen: set[int] = set()
        while stack:
            action = stack.pop()
            if id(action) in seen:
                continue
            seen.add(id(action))
            out.setdefault(str(action.id), str(uid))
            try:
                stack.extend(action.get_actions()[0])
            except Exception:
                pass
    return out


def placement(row: dict, actions: dict[str, str]) -> str | None:
    """The OSC input uid a row shows under (S153); None: the group
    "Feedback not tied to an input"."""
    if row.get("input"):
        return str(row["input"])
    source = row.get("source") or {}
    kind = source.get("kind")
    if kind == "osc_input" and source.get("input") not in (None, ""):
        return str(source["input"])
    if kind == "action_state" and source.get("action"):
        return actions.get(str(source["action"]))
    return None


def _current_profile() -> Any:  # noqa: ANN401
    from gremlin import shared_state

    return shared_state.current_profile


def _entry(row: dict) -> dict:
    """A row flattened for QML (numbers as text; off/on "" when not set)."""
    source = row["source"]
    return {
        "id": row["id"],
        "enabled": row["enabled"],
        "kind": source["kind"],
        "device": "" if source["device"] is None else source["device"],
        "input": "" if source["input"] is None else source["input"],
        "action": source.get("action") or "",
        "target": row["target"],
        "address": row["address"],
        "min": _show(row["min"]),
        "max": _show(row["max"]),
        "type": row["type"],
        "offValue": _show_off_on(row.get("off_value")),
        "onValue": _show_off_on(row.get("on_value")),
        "template": row.get("template") or "",
        "showUnder": row.get("input") or "",
    }


def rows_for_page(rows: list[dict] | None = None, profile: object = None) -> list[dict]:
    """Each feedback row for the OSC page with its placement (an OSC input
    uid, or None for "Feedback not tied to an input")."""
    rows = osc_device_file.read_feedback() if rows is None else rows
    profile = _current_profile() if profile is None else profile
    actions = action_inputs(profile) if profile is not None else {}
    out = []
    for row in rows:
        entry = _entry(row)
        entry["placement"] = placement(row, actions)
        out.append(entry)
    return out


def new_row() -> dict:
    """A new feedback row: current mode name, reply to sender."""
    return osc_device_file.clean_feedback(
        [
            {
                "enabled": True,
                "source": {"kind": "mode", "device": None, "input": None},
                "target": osc_device_file.REPLY,
                "address": "/gremlin/mode",
                "min": 0.0,
                "max": 1.0,
                "type": "auto",
            }
        ]
    )[0]


# Companion templates (D-09-OSC-COMPANION): defaults the Add Row dialogs show.
COMPANION_VARIABLE = "gremlin_mode"
COLOR_OFF = "#333333"
COLOR_ON = "#2a7a46"
VARIABLE_NOTE = "Create the custom variable in Companion first."
KEY_NOTE = "Turn on Companion's OSC Listener (Settings › OSC) first."


def _off_on(value: object) -> str | int | float | None:
    """What an Off/On box holds: blank is not set, a number is a number,
    anything else is text."""
    text = str(value if value is not None else "").strip()
    if not text:
        return None
    number = _number(text)
    if number is not None and not text.startswith("#"):
        return int(number) if number.is_integer() else number
    return text


def template_row(kind: str, params: dict, target_id: str) -> dict | str:
    """The row a Companion template builds, or why it can't (text).

    kind: companion_variable (params name), companion_text and
    companion_color (params page, row, column; color also off, on).
    """
    row = new_row()
    row["target"] = target_id
    row["template"] = kind
    if kind == "companion_variable":
        name = str(params.get("name") or "").strip()
        if not name or any(c in name for c in " /$():"):
            return "A variable name has no spaces, e.g. gremlin_mode."
        row["address"] = f"/custom-variable/{name}/value"
        row["type"] = "text"
        return row
    page = _whole(params.get("page", 1))
    key_row = _whole(params.get("row", 0))
    column = _whole(params.get("column", 0))
    if page is None or page < 1:
        return "Page is a whole number, 1 or more."
    if key_row is None or key_row < 0 or column is None or column < 0:
        return "Row and column are whole numbers, 0 or more."
    where = f"/location/{page}/{key_row}/{column}/style"
    if kind == "companion_text":
        row["address"] = f"{where}/text"
        row["type"] = "text"
        return row
    if kind == "companion_color":
        colors = []
        for key, default in (("off", COLOR_OFF), ("on", COLOR_ON)):
            text = str(params.get(key) or default).strip()
            if not text.startswith("#"):
                text = "#" + text
            digits = text[1:]
            hex_digits = "0123456789abcdefABCDEF"
            if len(digits) != 6 or any(c not in hex_digits for c in digits):
                return "A color is #rrggbb, e.g. #2a7a46."
            colors.append(text.lower())
        row["address"] = f"{where}/bgcolor"
        row["type"] = "auto"
        row["source"] = {"kind": "vjoy_button", "device": _vjoy_ids()[0], "input": 1}
        row["off_value"], row["on_value"] = colors
        return row
    return "Unknown template."


def logical_choices() -> list[dict]:
    """The Logical Device's controls in memory, unsaved ones included
    (D-01-OWNER-NOTICES 5a): [{value: uid, text: shown name}]."""
    from gremlin.logical_device import LogicalDevice

    out = []
    for control in LogicalDevice().to_dict()["controls"]:
        uid = str(control.get("uid") or "")
        if uid:
            name = str(control.get("user-label") or control.get("label") or uid)
            out.append({"value": uid, "text": name})
    return out


def _vjoy_ids() -> list[int]:
    """vJoy devices set up in the driver (1-16 when it can't be read)."""
    try:
        from gremlin.modules.output import vjoy_ids

        ids = vjoy_ids()
    except Exception:
        ids = []
    return ids or list(range(1, 17))


def _show(number: float) -> str:
    return str(int(number)) if float(number).is_integer() else str(number)


def _show_off_on(value: object) -> str:
    if value is None:
        return ""
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return _show(float(value))
    return str(value)
