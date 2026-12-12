"""Computes expected files for the Rust library_profiles tests (R-LIBPROFILES).

python test/golden_files/make_library_profiles_expected.py <repo root> <output folder>
(run with a temporary USERPROFILE; it sets one itself)."""

import json
import os
import pathlib
import shutil
import sys
import tempfile
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="libprof-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import history, library_profiles, shared_state, util  # noqa: E402

XML = ROOT / "test/unit/xml/profile_auto_mapping_tool.xml"
LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
OTHER_ID = "11111111-2222-3333-4444-555555555555"
shared_state.current_profile = None
history.folder = lambda: tmp / "history"
history._pruned = True
profiles = tmp / "profiles"
profiles.mkdir()
util.profiles_dir = lambda: profiles
library_profiles._recent = lambda: []

_n = [0]


def counted() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID("00000000-0000-4000-8000-%012d" % _n[0])


uuid.uuid4 = counted

# Saved once by Python first, so the actions are in the form Python writes them.
p = profiles / "lp1.xml"
shutil.copy(XML, p)
first = gremlin.profile.Profile(bind=False)
first.from_xml(p)
first.to_xml(p)
(OUT / "lp1_in.xml").write_bytes(p.read_bytes())
(profiles / "damaged.xml").write_text("<profile", encoding="utf-8")

rows = library_profiles.profiles_using([LEFT_ID])
rows_other = library_profiles.profiles_using([OTHER_ID])


def move(profile: gremlin.profile.Profile, is_open: bool) -> dict[str, list[str]]:
    items = list(profile.inputs.get(uuid.UUID(LEFT_ID), []))
    count = profile.move_inputs(items, uuid.UUID(LEFT_ID), uuid.UUID(OTHER_ID))
    return {"notes": [f"moved {len(items)} ({count} with actions)"]}


res = library_profiles.Batch([p, profiles / "damaged.xml", p], "Move").apply(move)
(OUT / "lp1_profile.xml").write_bytes(p.read_bytes())
(OUT / "lp1.json").write_text(
    json.dumps(
        {
            "rows": [[r["name"], r["open"], r["actions"]] for r in rows],
            "rows_other": [[r["name"], r["open"], r["actions"]] for r in rows_other],
            "result": {k: res[k] for k in ("ok", "error", "notes")},
            "changed": [pathlib.Path(c).name for c in res["changed"]],
            "failed": [pathlib.Path(c).name for c in res["failed"]],
            "warnings": res["warnings"],
        },
        indent=1,
        default=str,
    ),
    encoding="utf-8",
)
print("done")
sys.stdout.flush()
os._exit(0)
