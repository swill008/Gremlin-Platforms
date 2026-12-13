# SPDX-License-Identifier: GPL-3.0-only
"""`gremlin.osc_rows.OscRow` for user scripts: the row an
`OscInputVariable.value` gives.

The class of gremlin/osc_rows.py without the file handling: the fields, `identifier`,
`address`, `is_pattern` and `match_key`. The host fills it from OSC's inputs."""

import collections
import dataclasses
import math
import typing

from gremlin.types import InputType

Identifier = collections.namedtuple("Identifier", ["type", "id"])


def _norm_value(value: object) -> tuple[int, typing.Any]:
    # Numbers compare as numbers ("1" == 1.0), everything else as text.
    if not isinstance(value, bool):
        try:
            if isinstance(value, str):
                number = float(value.strip())
            else:
                number = float(value)  # type: ignore[arg-type]
            if math.isfinite(number):
                return (0, number)
        except (TypeError, ValueError):
            pass
    return (1, str(value))


@dataclasses.dataclass
class OscRow:
    uid: str
    input_type: InputType
    input_id: int
    label: str
    mode: str = "button"
    cmd_mode: str = "message"
    data: list[str] = dataclasses.field(default_factory=list)
    source: int = 0
    range_min: float = 0.0
    range_max: float = 1.0
    trigger: bool | None = None
    delay_ms: int | None = None
    enc_format: str = "auto"
    enc_step: float = 0.05
    enc_output: str = "axis"
    invert: bool = False
    deadzone: tuple[float, float] = (0.0, 0.0)
    enc_accel: str = "off"

    @property
    def identifier(self) -> Identifier:
        return Identifier(self.input_type, self.input_id)

    @property
    def address(self) -> str:
        return self.label

    @property
    def is_pattern(self) -> bool:
        """True when the address is an OSC pattern (S147)."""
        return any(c in "?*[]{}" for c in self.label)

    def match_key(self) -> tuple:
        """Two rows with the same key would answer the same messages."""
        data: tuple = ()
        if self.cmd_mode == "data":
            data = tuple(_norm_value(v) for v in self.data)
        return (self.label.casefold(), self.cmd_mode, data, self.source)
