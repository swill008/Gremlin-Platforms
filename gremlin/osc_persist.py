# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""OSC references and labels.

OSC's inputs live in OSC's module file (D-09-OSC-FILE); every reference
stores the input's permanent id (uid). resolve_osc_reference finds what a
saved reference points at now. osc_label is the one "OSC - <address>"
label (InputIdentifier and the OSC page use it); InputIdentifier asks
this module for the OSC device's label and linear index.
"""

from __future__ import annotations

from typing import Any

from gremlin.osc import OscDevice
from gremlin.types import InputType


def osc_rows() -> Any:  # noqa: ANN401 - gremlin.osc_rows.OscRows
    """The shared OSC rows (OscDevice().rows)."""
    return OscDevice().rows


def resolve_osc_reference(
    uid: str | None, input_type: InputType | None, input_id: int | None
) -> tuple[Any, str | None]:
    """Current (type, number) and uid of a saved OSC reference.

    A uid wins; one OSC's file doesn't have is missing (None), never
    re-targeted by number (D-09-OSC-FILE 2). No uid: type+number.
    (None, None): nothing matches.
    """
    rows = osc_rows()
    if uid:
        return rows.identifier_of_uid(uid), uid
    if input_type is None or input_id is None:
        return None, None
    row = rows.by_number(input_type, int(input_id))
    if row is None:
        return None, None
    return row.identifier, row.uid


def osc_label(input_type: InputType, input_id: int) -> str:
    """"OSC - <address>" for an OSC input by its number; one that isn't in
    OSC's file: "OSC - Button 3"."""
    row = osc_rows().by_number(input_type, int(input_id))
    if row is not None:
        return f"OSC - {row.label}"
    return f"OSC - {InputType.to_string(input_type).capitalize()} {input_id}"


def osc_address(input_type: InputType, input_id: int) -> str:
    """An OSC input's address by its number ("/fire"); "" when none."""
    row = osc_rows().by_number(input_type, int(input_id))
    return str(row.address) if row is not None else ""


def osc_addresses() -> dict[str, str]:
    """{"btn:1": "/fire", "axis:2": "/throttle"}: every OSC input's address,
    keyed as the Device Mapping Editor's chips are."""
    kinds = {InputType.JoystickButton: "btn", InputType.JoystickAxis: "axis",
             InputType.JoystickHat: "hat"}
    out: dict[str, str] = {}
    for row in osc_rows().rows():
        kind = kinds.get(row.input_type)
        if kind:
            out[f"{kind}:{int(row.input_id)}"] = str(row.address)
    return out


def osc_linear_index(input_id: int) -> int:
    return max(int(input_id) - 1, 0)
