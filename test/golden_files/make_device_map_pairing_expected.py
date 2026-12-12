# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Expected results for the Rust Device Map pairing backend (J2-W6).

python test/golden_files/make_device_map_pairing_expected.py <repo root> test/golden_files/device_map_pairing_expected.json

Runs the program's own `rust_install._DeviceMapBackend.items_for_guid` over profile files
loaded into `shared_state.current_profile`, for every device of each profile, for a device
the profile does not have, for text that is not an id, and with no profile open."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="device-map-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import shared_state  # noqa: E402
from gremlin.modules import output  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

PROFILES = [
    "test/golden_files/profile/actions_all.xml",
    "test/golden_files/profile/devices_mixed.xml",
    "native/crates/core/src/usages/testdata/usages_extra.xml",
    "test/unit/xml/profile_realistic.xml",
    "test/golden_files/profile/empty.xml",
]
EXTRA_GUIDS = ["99999999-9999-4999-8999-999999999999", "not a guid", ""]


def main():
    output.watch_cant_send = lambda: None
    output._refresh_claims = lambda force=False: None
    output.xbox_pad_count = lambda: 2
    output.xbox_available = lambda: True
    output.xbox_modules = lambda: {}
    backend = rust_install._DeviceMapBackend
    out = {"runs": []}
    for rel in PROFILES:
        profile = gremlin.profile.Profile(bind=False)
        shared_state.current_profile = profile
        profile.from_xml(ROOT / rel)
        guids = sorted({str(g) for g in profile.inputs}) + EXTRA_GUIDS
        rows = {}
        for guid in guids:
            rows[guid] = [
                [value, input_id, [[r[0], r[1], r[2], list(r[3])] for r in refs], seqs]
                for value, input_id, refs, seqs in backend.items_for_guid(guid)
            ]
        out["runs"].append({"profile": rel, "guids": guids, "items": rows})
    shared_state.current_profile = None
    out["no_profile"] = len(backend.items_for_guid("11111111-1111-4111-8111-111111111111"))
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True, ensure_ascii=False), encoding="utf-8")


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)
sys.stdout.flush()
os._exit(0)
