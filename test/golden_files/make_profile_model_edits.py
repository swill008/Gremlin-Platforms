"""Makes native/crates/core/src/profile_model/testdata/: what gremlin/profile.py
writes after the edits the Rust profile model tests make (R-PROFILE, 2026-12-11).

Run with a temporary USERPROFILE:
  python test/golden_files/make_profile_model_edits.py <repo root> \
    native/crates/core/src/profile_model/testdata
"""

# Expected XML for the Rust profile_model edit tests (R-PROFILE).
import importlib.util
import os
import pathlib
import sys
import tempfile
import uuid

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="rprofile-")
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
spec = importlib.util.spec_from_file_location(
    "fh", ROOT / "test" / "fake_hardware.py"
)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
m.install(vjoy_ids=(1,))
# isort: split
import joystick_gremlin  # noqa: E402, F401

# isort: split
from gremlin import plugin_manager, shared_state  # noqa: E402

# isort: split
from gremlin.profile import (  # noqa: E402
    Profile,
    VirtualAxisButton,
    VirtualHatButton,
)

# isort: split
from gremlin.types import InputType  # noqa: E402

# isort: split
import gremlin.swap_devices as sd  # noqa: E402

plugin_manager.PluginManager()

_n = [0]


def fake_uuid4() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID(f"00000000-0000-4000-8000-{_n[0]:012d}")


uuid.uuid4 = fake_uuid4

G = ROOT / "test" / "golden_files" / "profile"
STICK = uuid.UUID("11111111-1111-4111-8111-111111111111")
THROTTLE = uuid.UUID("22222222-2222-4222-8222-222222222222")


def load(name: str) -> Profile:
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(G / name)
    return p


def dump(p: Profile, name: str) -> None:
    (OUT / name).write_text(p._xml_text(), encoding="utf-8", newline="")


# 1 golden xml_text
for n in ["actions_all.xml", "devices_mixed.xml", "empty.xml", "raw_xml.xml"]:
    dump(load(n), "load_" + n)

# 2 modes
p = load("actions_all.xml")
p.modes.add_mode("Extra")
p.modes.set_parent("Extra", "Combat")
p.modes.add_mode("Zulu")
p.modes.rename_mode("Combat", "Fight")
dump(p, "modes_1.xml")
p.modes.delete_mode("Fight")
dump(p, "modes_2.xml")
p.modes.set_parent("Default", "Zulu")
dump(p, "modes_3.xml")

# 3 bindings
_n[0] = 0
p = load("actions_all.xml")
item = p.get_input_item(STICK, InputType.JoystickButton, 9, "Default", True)
item.add_item_binding()
item.add_item_binding()
two = p.get_input_item(STICK, InputType.JoystickButton, 2, "Default")
two.remove_item_binding(two.action_sequences[0])
dump(p, "bindings_1.xml")
hat = p.get_input_item(STICK, InputType.JoystickHat, 1, "Combat", True)
hat.add_item_binding()
b = hat.action_sequences[0]
b.behavior = InputType.JoystickButton
b.virtual_button = VirtualHatButton()
ax = p.get_input_item(STICK, InputType.JoystickAxis, 1, "Default")
b = ax.action_sequences[0]
b.behavior = InputType.JoystickButton
b.virtual_button = VirtualAxisButton()
root = b.root_action
kids, sels = root.get_actions()
for i in range(len(kids) - 1, -1, -1):
    root.remove_action(i, sels[i])
p.library.release(kids)
dump(p, "bindings_2.xml")

# 4 swap
p = load("actions_all.xml")
r = sd.swap_devices(p, STICK, THROTTLE)
(OUT / "swap_counts.txt").write_text(
    f"{r.action_swaps} {r.input_swaps} {r.user_script_swaps}"
)
dump(p, "swap_1.xml")

# 5 drop inputs of a device and a mode
p = load("devices_mixed.xml")
for dev, items in list(p.inputs.items()):
    p.drop_inputs(dev, [i for i in items if i.input_type == InputType.JoystickButton])
dump(p, "drop_1.xml")
print("ok", _n[0])
# The program's Qt modules can hang a normal exit (DLL unload); end at once.
sys.stdout.flush()
os._exit(0)
