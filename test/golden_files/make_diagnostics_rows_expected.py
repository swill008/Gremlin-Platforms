# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""R15 (J1-G (d) and (e)): the zip header fields `diagnostics.write_zip` leaves, and the rows
`diagnostics.devices` keeps when a read fails midway.

python test/golden_files/make_diagnostics_rows_expected.py <repo root> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here; needs the built
gremlin_ui.pyd, which `gremlin.config` loads)."""

import json
import os
import pathlib
import struct
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="diagrows-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ["USERNAME"] = "Zed"
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook, whatever the modules start on import.
_hooks.enabled = False

from gremlin import diagnostics as diag  # noqa: E402
from gremlin.modules import hardware, registry  # noqa: E402

out = {}

# ---- the zip's header fields (not the times, sizes, checksums or names)
plan = diag.Plan(
    logs=None, settings=None, devices={"devices": [], "modules": []}, versions={"program": "P"},
    profile_name="p.xml", profile_text="<profile/>", tester=None, names=["Zed"],
    made="2026-01-02T03:04:05", window_state="ws", recent_events="ev", state="st",
)
dest = tmp / "d.zip"
diag.write_zip(plan, dest)
data = dest.read_bytes()
local, central = [], []
at = 0
while data[at:at + 4] == b"PK\x03\x04":
    h = struct.unpack("<4s5H3I2H", data[at:at + 30])
    local.append({"version": h[1], "flags": h[2], "method": h[3], "extra": h[10]})
    at += 30 + h[9] + h[10] + h[7]
at = data.index(b"PK\x01\x02")
while data[at:at + 4] == b"PK\x01\x02":
    h = struct.unpack("<4s6H3I5H2I", data[at:at + 46])
    central.append({"made_by": h[1], "needed": h[2], "flags": h[3], "method": h[4], "extra": h[11],
                    "comment": h[12], "disk": h[13], "internal": h[14], "external": h[15]})
    at += 46 + h[10] + h[11] + h[12]
eocd = struct.unpack("<4s4H2IH", data[at:at + 22])
out["zip"] = {"entries": len(local), "local": local, "central": central,
              "eocd": {"disk": eocd[1], "cd_disk": eocd[2], "here": eocd[3], "total": eocd[4],
                       "comment": eocd[7]}}


# ---- the device rows kept when a read fails midway
class Dev:
    def __init__(self, name, guid, virtual, vid, pid, axes, buttons, hats):
        self.name, self.device_guid, self.is_virtual = name, guid, virtual
        self.vendor_id, self.product_id = vid, pid
        self.axis_count, self.button_count, self.hat_count = axes, buttons, hats


class Mod:
    def __init__(self, name, guid, output, folder, file):
        self.name, self.bound_guid, self.is_output = name, guid, output
        self.dir, self.path = pathlib.Path("C:/m") / folder, pathlib.Path("C:/m") / folder / file


DEVICE_ROWS = [
    ("Stick", "{AB-12}", False, 0x46d, 0xc216, 6, 24, 1),
    ("vJoy Device", " {cd-34} ", True, 0x1234, 0xbead, 8, 32, 4),
    ("Third", "{ee-00}", False, 1, 2, 0, 0, 0),
]
MODULE_ROWS = [
    ("Stick module", "{AB-12}", False, "stick-1", "module.json"),
    ("Out module", "{cd-34}", True, "out-1", "module.json"),
    ("Unbound", "", False, "u", "module.json"),
]
real = hardware.devices, hardware.device_connected, registry.modules
out["partial"] = []
for label, dev_after, mod_after in [("devices_after_2", 2, None), ("modules_after_1", None, 1),
                                    ("both_after_1_and_2", 1, 2), ("devices_after_0", 0, None)]:
    def devs(after=dev_after):
        for i, r in enumerate(DEVICE_ROWS):
            if after is not None and i == after:
                raise RuntimeError("stopped")
            yield Dev(*r)

    def mods(after=mod_after):
        for i, r in enumerate(MODULE_ROWS):
            if after is not None and i == after:
                raise ValueError("cut")
            yield Mod(*r)

    def conn(guid):
        if "ee" in str(guid):
            raise RuntimeError("x")
        return str(guid).strip("{}").lower() in {"ab-12"}

    hardware.devices, hardware.device_connected, registry.modules = devs, conn, mods
    got = diag.devices()
    out["partial"].append({"label": label, "device_rows": DEVICE_ROWS, "module_rows": MODULE_ROWS,
                           "device_after": dev_after, "module_after": mod_after, "result": got,
                           "json": json.dumps(got, indent=2)})
hardware.devices, hardware.device_connected, registry.modules = real
OUT.write_text(json.dumps(out, indent=1), encoding="utf-8")
print("ok", OUT, json.dumps(out["zip"])[:300])
sys.stdout.flush()
os._exit(0)
