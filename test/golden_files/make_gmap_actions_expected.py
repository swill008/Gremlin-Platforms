"""Computes expected `to_xml()` text of every action type for the Rust write hooks
(RUST-GMAP-DIFFS): `native/crates/actions/src/gmap_write/<tag>.rs`.

Run with the Poetry venv Python and a temporary USERPROFILE:
    python test/golden_files/make_gmap_actions_expected.py <repo> [<in dir> <out dir>]
Defaults: native/crates/actions/testdata/gmap_in and gmap_out. Set GMAP_TAGS=tag1,tag2
to make only those types' files.

Each `<in dir>/<tag>.xml` is `<cases>` holding library `<action>` elements in file
order (an action's children come before it). Each is loaded into one Python Library
through `_parse_xml_action` (as `Library.from_xml` does) and written with `to_xml()`;
`<out dir>/<tag>.json` is a list of {"id", "loaded", "xml"} in the same order (`loaded`:
the action is in the library for the cases after it, even unfinished), `xml` the
`ElementTree.tostring(.., encoding="unicode")` text, or null when Python leaves the
action out: it fails to load, it is unfinished (`is_valid` false), or `_to_xml` raises.
"""

import importlib.util
import json
import os
import pathlib
import sys
import tempfile
from xml.etree import ElementTree

ROOT = pathlib.Path(sys.argv[1])
IN = (
    pathlib.Path(sys.argv[2])
    if len(sys.argv) > 2
    else ROOT / "native/crates/actions/testdata/gmap_in"
)
OUT = (
    pathlib.Path(sys.argv[3])
    if len(sys.argv) > 3
    else ROOT / "native/crates/actions/testdata/gmap_out"
)
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="gmap-act-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import shared_state, util  # noqa: E402
from gremlin.profile import Library, Profile  # noqa: E402

# Some actions read the open profile when made (Change Mode: its first mode).
shared_state.current_profile = Profile(bind=False)

_KEY_JSON = (ROOT / "test/golden_files/key_tables.json").read_text(encoding="utf-8")
# The world around the actions, fixed (the Rust test reads the same files): the Logical
# Device and OSC rows, OSC's targets, and the keyboard layout of make_key_tables.py.
ENV = json.loads((IN.parent / "gmap_env.json").read_text(encoding="utf-8"))
_keys_spec = importlib.util.spec_from_file_location(
    "_make_key_tables", ROOT / "test/golden_files/make_key_tables.py"
)
_keys = importlib.util.module_from_spec(_keys_spec)
_home = os.environ["USERPROFILE"]
_keys_spec.loader.exec_module(_keys)
os.environ["USERPROFILE"] = os.environ["HOME"] = _home
_keys.install_fake(json.loads(_KEY_JSON)["layout"])
from gremlin import osc_device_file  # noqa: E402
from gremlin.logical_device import LogicalDevice  # noqa: E402
from gremlin.osc import OscDevice  # noqa: E402

LogicalDevice().load_dict(ENV["logical"])
OscDevice().rows.load_dict(ENV["osc"])
osc_device_file.read_targets = lambda: [dict(t) for t in ENV["osc_targets"]]

only = set(filter(None, os.environ.get("GMAP_TAGS", "").split(",")))
for case in sorted(IN.glob("*.xml")):
    if only and case.stem not in only:
        continue
    root = ElementTree.parse(case).getroot()
    library = Library(None)
    results = []
    for entry in root.findall("action"):
        aid = entry.get("id")
        xml = None
        loaded = False
        try:
            library._parse_xml_action(entry)
            loaded = True
            node = library.get_action(util.read_action_id(entry)).to_xml()
            if node is not None:
                xml = ElementTree.tostring(node, encoding="unicode")
        except Exception:
            xml = None
        results.append({"id": aid, "loaded": loaded, "xml": xml})
    text = json.dumps(results, ensure_ascii=False, indent=1) + "\n"
    (OUT / (case.stem + ".json")).write_bytes(text.encode("utf-8"))
    print(case.stem, len(results), sum(r["xml"] is None for r in results), "dropped")
