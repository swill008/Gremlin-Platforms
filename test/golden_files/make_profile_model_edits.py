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
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

# isort: split
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import golden_boot  # noqa: E402, F401  # the start-up the removed joystick_gremlin.py did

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

# ---- GAP-EDIT (RUST-PROFILE-MODEL-REST): drafts, copies, prune, is_valid filter,
# scripts ----
# One shared starting profile (ops_in.xml, written here and read by the Rust tests).


def _prop(kind: str, name: str, val: str) -> str:
    return (
        f'<property type="{kind}"><name>{name}</name><value>{val}</value></property>'
    )


def _act(
    aid: str, tag: str, body: str, mode: str = "both", label: str = ""
) -> str:
    return (
        f'<action id="{aid}" type="{tag}">{body}'
        f'{_prop("string", "action-label", label)}'
        f'{_prop("activation-mode", "activation-mode", mode)}</action>'
    )


def _ids(tag: str, lst: list) -> str:
    inner = "".join(f"<action-id>{i}</action-id>" for i in lst)
    return f"<{tag}>" + inner + f"</{tag}>"


def _fid(n: int) -> str:
    return f"aaaaaaaa-0000-4000-8000-{n:012d}"


def _root(n: int, kids: list) -> str:
    return _act(
        _fid(n), "root", _ids("actions", [_fid(k) for k in kids]), "disallowed"
    )


def _vjoy(n: int, dev: int, btn: int, label: str = "") -> str:
    body = (
        _prop("int", "vjoy-device-id", dev)
        + _prop("int", "vjoy-input-id", btn)
        + _prop("input_type", "vjoy-input-type", "button")
        + _prop("bool", "button-inverted", "False")
    )
    return _act(_fid(n), "map-to-vjoy", body, label=label)


def _chain(n: int, seqs: list) -> str:
    body = "".join(
        _ids(f"chain-{i}", [_fid(k) for k in seq]) for i, seq in enumerate(seqs)
    ) + _prop("float", "timeout", "2.0")
    return _act(_fid(n), "chain", body)


def _input(num: int, mode: str, root: str) -> str:
    return (
        f"<input><device-id>{STICK}</device-id><input-type>button</input-type>"
        f"<mode>{mode}</mode><input-id>{num}</input-id><action-configuration>"
        f"<root-action>{_fid(root)}</root-action><behavior>button</behavior>"
        "</action-configuration></input>"
    )


OPS_ACTIONS = [
    _root(1, [2, 5]),  # button 1: a chain and a vjoy
    _chain(2, [[3], [4], []]),
    _act(
        _fid(3), "play-sound",
        _prop("string", "filename", "") + _prop("int", "volume", "75"),
    ),  # unfinished: no file
    _act(
        _fid(4), "run-command",
        _prop("string", "executable", "ok.exe") + _prop("string", "arguments", ""),
    ),
    _vjoy(5, 1, 5, "vj5"),
    _root(6, [7, 8]),  # button 2: two unfinished actions at the top
    _act(
        _fid(7), "text-to-speech",
        _prop("string", "text", "") + _prop("string", "queue-mode", "queue-front")
        + _prop("float", "playback-rate", "0.0")
        + _prop("float", "playback-volume", "1.0")
        + _prop("float", "playback-pitch", "0.0"),
    ),
    _act(
        _fid(8), "run-command",
        _prop("string", "executable", "") + _prop("string", "arguments", ""),
    ),
    _root(9, [10]),  # button 4: shares S
    _vjoy(10, 1, 6, "shared"),
    _root(11, [10, 12]),  # button 5: S and a chain
    _chain(12, [[13]]),
    _vjoy(13, 2, 7, "inner"),
    _root(14, []),  # button 6: nothing inside
    _act(
        _fid(15), "text-to-speech",
        _prop("string", "text", "") + _prop("string", "queue-mode", "queue-front")
        + _prop("float", "playback-rate", "0.0")
        + _prop("float", "playback-volume", "1.0")
        + _prop("float", "playback-pitch", "0.0"),
    ),  # unfinished, no input uses it
]
OPS_IN = (
    '<?xml version="1.0" ?><profile version="16"><inputs>'
    + _input(1, "Default", 1)
    + _input(2, "Default", 6)
    + _input(4, "Default", 9)
    + _input(5, "Default", 11)
    + _input(6, "Default", 14)
    + "</inputs><settings><startup-mode>Last Active</startup-mode>"
    "<macro-default-delay>0.05</macro-default-delay>"
    "<macro-delay-source>options</macro-delay-source></settings><library>"
    + "".join(OPS_ACTIONS)
    + '</library><modes><mode>Default</mode></modes><scripts/><devices/></profile>'
)
(OUT / "ops_in.xml").write_text(OPS_IN, encoding="utf-8", newline="")
OPS_PATH = OUT / "ops_in.xml"


def ops() -> Profile:
    p = Profile()
    shared_state.current_profile = p
    p.from_xml(OPS_PATH)
    # Reading made an object per action (each drew an id); the counting starts after it.
    _n[0] = 0
    return p


def btn(p, n: int):  # noqa: ANN001, ANN201  (p is a Profile, kept untyped here)
    return p.get_input_item(STICK, InputType.JoystickButton, n, "Default")


# prune and the is_valid filter
p = ops()
dump(p, "ops_filter.xml")
(OUT / "ops_unfinished.txt").write_text(
    "\n".join(p.library.unfinished_actions()), encoding="utf-8", newline=""
)
p.library.prune_for_save()
dump(p, "ops_pruned.xml")

# drafts: edit through a pane, OK writes a shared action back for both inputs
p = ops()
lib = p.library
item4 = btn(p, 4)
d = lib.draft(item4, 0)
shared_copy = d.item.action_sequences[0].root_action.get_actions()[0][0]
shared_copy.action_label = "edited shared"
assert lib.commit(d, item4) == 0
dump(p, "drafts_commit.xml")

# Cancel leaves everything
d = lib.draft(item4, 0)
d.item.action_sequences[0].root_action.get_actions()[0][0].action_label = "never"
lib.discard(d)
dump(p, "drafts_discard.xml")

# a blank draft is a new binding
d = lib.draft(item4, blank=True)
d.item.action_sequences[0].root_action.action_label = "second"
(OUT / "drafts_blank_index.txt").write_text(str(lib.commit(d, item4)))
dump(p, "drafts_blank.xml")

# the whole input (every binding), a new binding added in the pane
item5 = btn(p, 5)
d = lib.draft(item5)
d.item.add_item_binding()
d.item.action_sequences[0].root_action.action_label = "top"
lib.commit(d, item5)
dump(p, "drafts_whole.xml")

# a pane for an input that has nothing yet, written to a new input
d = lib.draft(None, key=(STICK, InputType.JoystickButton, 20, "Default"))
real = p.get_input_item(STICK, InputType.JoystickButton, 20, "Default", True)
lib.commit(d, real)
dump(p, "drafts_new_input.xml")

# the input changed under an open pane: OK is refused and writes nothing
d = lib.draft(item5, 0)
item5.action_sequences[0].root_action.action_label = "changed under it"
mid = p._xml_text()
try:
    lib.commit(d, item5)
    raise SystemExit("commit should have been refused")
except Exception as e:
    assert type(e).__name__ == "DraftOutdated", e
assert p._xml_text() == mid
dump(p, "drafts_outdated.xml")
lib.discard(d)

# Duplicate: an independent copy of the action and everything inside it
p = ops()
lib = p.library
dup = lib.duplicate(lib.get_action(uuid.UUID(_fid(12))))
r14 = lib.get_action(uuid.UUID(_fid(14)))
r14.insert_action(dup, "children")
dump(p, "drafts_duplicate.xml")

# pick lists
p = ops()
lib = p.library
item = btn(p, 5)
d = lib.draft(item, 0)
copy_root = d.item.action_sequences[0].root_action
pred = lambda a: a.tag == "map-to-vjoy"  # noqa: E731
(OUT / "drafts_picklist.txt").write_text(
    "\n".join(
        [
            "item=" + ",".join(str(a.id) for a in lib.pick_list(pred, None, item)),
            "draft=" + ",".join(str(a.id) for a in lib.pick_list(pred, None, d.item)),
            "all="
            + ",".join(
                str(a.id) for a in lib.pick_list(lambda a: True, None, d.item)
            ),
            "none=" + ",".join(str(a.id) for a in lib.pick_list(pred, None, None)),
        ]
    ),
    encoding="utf-8", newline="",
)
(OUT / "drafts_picklist_map.txt").write_text(
    "\n".join(
        f"{c}={o}"
        for c, o in sorted(d.originals.items(), key=lambda kv: str(kv[0]))
    ),
    encoding="utf-8", newline="",
)

# the vJoy outputs inputs send to, per mode
p = load("actions_all.xml")
(OUT / "vjoy_used.txt").write_text(
    "\n".join(
        f"{mode}: "
        + ",".join(
            f"{u.vjoy_id}/{InputType.to_string(u.input_type)}/{u.input_id}"
            for u in p.vjoy_outputs_used(mode)
        )
        for mode in ("Default", "Combat", "Landing", "Nope")
    ),
    encoding="utf-8", newline="",
)

# scripts: add, remove, rename, order (the scripts folder is fixed for the run)
from gremlin import util as gutil  # noqa: E402

gutil.scripts_dir = lambda: pathlib.Path(r"C:\GremlinTest\scripts")
_n[0] = 0
p = load("devices_mixed.xml")
_n[0] = 0
p.scripts.add_script(pathlib.Path(r"C:\Scripts\golden_a.py"))
p.scripts.add_script(pathlib.Path(r"C:\Scripts\aaa.py"))
p.scripts.add_script(pathlib.Path(r"C:\Scripts\aaa.py"))
p.scripts.add_script(pathlib.Path("inside.py"))
dump(p, "scripts_1.xml")
p.scripts.rename_script(pathlib.Path(r"C:\Scripts\aaa.py"), "Instance 2", "Zed")
# taken: nothing
p.scripts.rename_script(pathlib.Path(r"C:\Scripts\aaa.py"), "Instance 1", "Zed")
p.scripts.remove_script(pathlib.Path(r"C:\Scripts\golden_a.py"), "Instance 2")
(OUT / "scripts_index.txt").write_text(
    str(p.scripts.index_of(pathlib.Path(r"C:\Scripts\aaa.py"), "Zed")),
    encoding="utf-8",
    newline="",
)
dump(p, "scripts_2.xml")


# An unfinished action that holds valid ones: Library.to_xml leaves it out, its
# children are written while an input reaches them (and gone once a save pruned it
# from its parent).
_dual_body = (
    _prop("string", "label", "d")
    + _prop("float", "inner-deadzone", "0.5")
    + _prop("float", "outer-deadzone", "0.505")
    + _prop("uuid", "axis1-guid", STICK)
    + _prop("int", "axis1-axis", "1")
    + _prop("uuid", "axis2-guid", STICK)
    + _prop("int", "axis2-axis", "2")
    + _ids("output1-actions", [_fid(32)])
    + _ids("output2-actions", [_fid(33)])
)
ORPHAN_IN = (
    '<?xml version="1.0" ?><profile version="16"><inputs>'
    + _input(1, "Default", 30)
    + "</inputs><settings><startup-mode>Last Active</startup-mode>"
    "<macro-default-delay>0.05</macro-default-delay>"
    "<macro-delay-source>options</macro-delay-source></settings><library>"
    + _root(30, [31])
    + _act(_fid(31), "dual-axis-deadzone", _dual_body)
    + _vjoy(32, 1, 8, "kept one")
    + _vjoy(33, 1, 9, "kept two")
    + '</library><modes><mode>Default</mode></modes><scripts/><devices/></profile>'
)
(OUT / "orphan_in.xml").write_text(ORPHAN_IN, encoding="utf-8", newline="")
p = Profile()
shared_state.current_profile = p
p.from_xml(OUT / "orphan_in.xml")
dump(p, "orphan_filter.xml")
p.library.prune_for_save()
dump(p, "orphan_pruned.xml")


# Library.create: a new action of every type, as to_xml(True) writes it, per input type.
from xml.etree import ElementTree as _ET  # noqa: E402

_n[0] = 0
p = Profile()
shared_state.current_profile = p
_out = []
for _tag, _cls in sorted(plugin_manager.PluginManager().tag_map.items()):
    if _tag == "root":
        continue
    for _kind in (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
    ):
        if _kind not in _cls.input_types:
            continue
        try:
            _made = p.library.create(_cls.name, _kind)
        except Exception as _e:  # noqa: BLE001
            _out.append(f"== {_tag} {InputType.to_string(_kind)}\nERROR {_e}")
            continue
        if _made is None:
            _out.append(f"== {_tag} {InputType.to_string(_kind)}\nNONE can't create")
            continue
        _node = _made.to_xml(True)
        _text = (
            "NONE unwritable"
            if _node is None
            else _ET.tostring(_node, encoding="unicode")
        )
        _out.append(f"== {_tag} {InputType.to_string(_kind)} {_made.id}\n{_text}")
(OUT / "create_all.txt").write_text("\n".join(_out), encoding="utf-8", newline="")


# Map to vJoy needs a vJoy output device (can_create): a fake one for the run.
import types as _types  # noqa: E402

import action_plugins.map_to_vjoy as _mv  # noqa: E402

_mv.device_initialization.output_vjoy_devices = lambda: [
    _types.SimpleNamespace(vjoy_id=2, axis_map=[_types.SimpleNamespace(axis_index=3)])
]
_vj = []
for _kind in (InputType.JoystickAxis, InputType.JoystickButton, InputType.JoystickHat):
    _made = p.library.create("Map to vJoy", _kind)
    _vj.append(
        f"== map-to-vjoy {InputType.to_string(_kind)} {_made.id}"
        + chr(10)
        + _ET.tostring(_made.to_xml(True), encoding="unicode")
    )
(OUT / "create_vjoy.txt").write_text(chr(10).join(_vj), encoding="utf-8", newline="")

# Logical Device with its controls already made (the create_all run above made the first
# axis, button and hat): a new action takes the first control and draws only its own id.
# Send OSC with no OSC target at all: the reply target with an empty name.
_n[0] = 0
_ld = []
for _kind in (InputType.JoystickAxis, InputType.JoystickButton, InputType.JoystickHat):
    _made = p.library.create("Map to Logical Device", _kind)
    _ld.append(
        f"== map-to-logical-device {InputType.to_string(_kind)} {_made.id}"
        + chr(10)
        + _ET.tostring(_made.to_xml(True), encoding="unicode")
    )
(OUT / "create_logical_existing.txt").write_text(
    chr(10).join(_ld), encoding="utf-8", newline=""
)

from gremlin import osc_device_file as _odf  # noqa: E402

_odf.read_targets = lambda: []
_n[0] = 0
_osc = []
for _kind in (InputType.JoystickAxis, InputType.JoystickButton):
    _made = p.library.create("Send OSC", _kind)
    _osc.append(
        f"== send-osc {InputType.to_string(_kind)} {_made.id}"
        + chr(10)
        + _ET.tostring(_made.to_xml(True), encoding="unicode")
    )
(OUT / "create_osc_no_target.txt").write_text(
    chr(10).join(_osc), encoding="utf-8", newline=""
)

# A draft's behaviour change: a new virtual button and the root emptied (the UI's
# _set_behavior)
p = load("actions_all.xml")
_n[0] = 0
lib = p.library
ax = p.get_input_item(STICK, InputType.JoystickAxis, 1, "Default")
d = lib.draft(ax, 0)
b = d.item.action_sequences[0]
b.behavior = InputType.JoystickButton
b.virtual_button = VirtualAxisButton()
root = b.root_action
kids, sels = root.get_actions()
for i in range(len(kids) - 1, -1, -1):
    root.remove_action(i, sels[i])
lib.release(kids)
lib.commit(d, ax)
dump(p, "drafts_behavior.xml")

print("ok", _n[0])
# The program's Qt modules can hang a normal exit (DLL unload); end at once.
sys.stdout.flush()
os._exit(0)
