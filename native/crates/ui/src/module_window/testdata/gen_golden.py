# A one-off test-data generator (fakes, literal tables): no annotations, no line limit.
# ruff: noqa: ANN001, ANN201, ANN202, ANN204, ANN205, E501, E731, F841
"""Writes golden.json: what Python's module_model.py answers (module_model_frozen.py here:
the Python model as it was when it moved to Rust, kept as a test-only copy).

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/module_window/testdata/gen_golden.py
The Python rules run unchanged; only the option store (config.Configuration), the Home
divider (window_placement), the module store, the profile wires and the can't-send bindings
are replaced by fakes, and a plain object stands in for the Qt model (the methods are the
real ModuleListModel ones, bound to it).
"""

import json
import random
import sys
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

sys.path.insert(0, str(Path(__file__).resolve().parent))
import module_model_frozen as mm  # noqa: E402

from gremlin.ui import window_placement  # noqa: E402

OUT = Path(__file__).with_name("golden.json")
REAL_READ_DOC = mm.read_doc

DEFAULTS = {
    "hidden-slugs": "",
    "show-stubs": True,
    "card-order": "",
    "compact-view": False,
    "split-mode": "none",
    "split-ratio": 0.5,
    "card-stacks": "",
    "card-sizes": "",
    "kept-stubs": "",
}


class FakeConfig:
    def __init__(self, values):
        self.values = dict(DEFAULTS)
        self.values.update(values)

    def value(self, section, group, name):
        return self.values.get(name)

    def set(self, section, group, name, value):
        self.values[name] = value


class World:
    """The fakes one scenario runs against."""

    def __init__(self, values=None):
        self.cfg = FakeConfig(values or {})
        self.divider = {}
        self.effects = []
        mm.config = types.SimpleNamespace(Configuration=lambda: self.cfg)
        mm._ensure_display_options = lambda: None
        mm.signal = types.SimpleNamespace(
            configChanged=types.SimpleNamespace(
                emit=lambda: self.effects.append("ConfigChanged")
            )
        )
        window_placement.split_ratio = lambda name, old: self.divider.get(name, old)
        window_placement.save_split = lambda name, value: self.divider.__setitem__(
            name, value
        )


class Fake:
    """A stand-in for ModuleListModel: the real methods, recorded effects."""


for _name, _obj in vars(mm.ModuleListModel).items():
    if _name.startswith("__"):
        continue
    if hasattr(_obj, "fget") and _obj.fget is not None:
        setattr(Fake, _name, property(_obj.fget))
    elif callable(_obj):
        setattr(Fake, _name, _obj)


def make_model(world, rows, hidden_names):
    model = Fake()
    model._rows = rows
    model._focus = ""
    model._hidden_names = dict(hidden_names)
    model._undo_steps = []
    model._redo_steps = []
    model._step_depth = 0
    model._divider_before = None
    model._steps_profile = None
    emit = lambda name: types.SimpleNamespace(emit=lambda: world.effects.append(name))  # noqa: E731
    model.panesChanged = emit("PanesChanged")
    model.stepsChanged = emit("StepsChanged")
    model._reload = lambda: world.effects.append("Reload")
    model._set_card_photo = lambda slug: world.effects.append(f"Photo:{slug}")
    return model


def row(slug, direction):
    r = mm.ModuleRow()
    r.slug, r.direction = slug, direction
    return r


def jsonable(value):
    return json.loads(json.dumps(value))


def snapshot(world, model):
    steps = lambda items: [[label, undo, redo] for (label, undo, redo) in items]  # noqa: E731
    slugs = [r.slug for r in model._rows]
    return {
        "config": jsonable(world.cfg.values),
        "divider": world.divider.get("home"),
        "undo": jsonable(steps(model._undo_steps)),
        "redo": jsonable(steps(model._redo_steps)),
        "focus": model._focus,
        "hiddenList": model.hiddenList(),
        "hiddenCards": model.hiddenCards(),
        "leaders": model.pileLeaders(""),
        "leaders_source": model.pileLeaders("source"),
        "leaders_dest": model.pileLeaders("dest"),
        "members": {s: model.pileMembers(s) for s in slugs + ["", "nobody"]},
        "widths": {s: model.cardWidth(s) for s in slugs},
        "heights": {s: model.cardHeight(s) for s in slugs},
        "splitMode": model.splitMode,
        "splitRatio": model.splitRatio,
        "compact": model.compactView,
        "canUndo": model.canUndo,
        "canRedo": model.canRedo,
        "visibleCount": model.visibleCount(),
    }


def run_scenario(scn):
    world = World(scn.get("config"))
    rows = [row(s, d) for s, d in scn["rows"]]
    model = make_model(world, rows, scn.get("hidden_names", {}))
    model._focus = scn.get("focus", "")
    results = []
    for op in scn["ops"]:
        name, args = op[0], op[1:]
        world.effects.clear()
        getattr(model, name)(*args)
        results.append(
            {"op": op, "effects": list(world.effects), **snapshot(world, model)}
        )
    return {**scn, "results": results}


HAND = [
    {
        "name": "stack and unstack",
        "rows": [
            ["a", "source"],
            ["b", "source"],
            ["c", "source"],
            ["d", "dest"],
            ["e", "dest"],
        ],
        "config": {"card-sizes": "a=300x200,c=400x300", "card-order": "a,b,c,d,e,z"},
        "ops": [
            ["stackSelected", "a", "b, c"],
            ["raiseSlug", "a"],
            ["raiseSlug", "c"],
            ["unstackSlug", "b"],
            ["undo"],
            ["undo"],
            ["redo"],
            ["stackSelected", "d", "a,e"],
            ["stackSelected", "d", "e"],
            ["unstackAll", "d"],
            ["dropSlugBefore", "c", "a"],
            ["dropSlugBefore", "b", ""],
            ["dropSlugBefore", "q", "d"],
        ],
    },
    {
        "name": "hidden cards and steps",
        "rows": [["a", "source"], ["b", "source"], ["c", "dest"]],
        "hidden_names": {"x": "Zeta", "y": "alpha", "z": "Beta"},
        "config": {"hidden-slugs": "x, y ,z"},
        "focus": "b",
        "ops": [
            ["ignoreSlug", "b"],
            ["hideSelected", "a, c,x"],
            ["hideSelected", "a"],
            ["undo"],
            ["undo"],
            ["unignoreSlug", "x"],
            ["unignoreAll"],
            ["unignoreAll"],
            ["redo"],
            ["forgetSteps"],
            ["forgetSteps"],
        ],
    },
    {
        "name": "sizes",
        "rows": [["a", "source"], ["b", "source"], ["c", "source"]],
        "config": {
            "card-stacks": "a+b|c+gone",
            "card-sizes": " a = 300X200 ,b=1x1,bad,c=0x5,d=1_0x20,e=+7x8",
        },
        "ops": [
            ["setPileSize", "a", 100, 100],
            ["setPileSize", "c", 5000, 5000],
            ["resetCardSize", "a"],
            ["resetSelectedSizes", "a,c"],
            ["resetSelectedSizes", " "],
            ["clearCardSettings", "a"],
            ["setPileSize", "b", 640, 480],
            ["resetAllCardSizes"],
            ["undo"],
            ["undo"],
            ["undo"],
        ],
    },
    {
        "name": "view options and divider",
        "rows": [["a", "source"]],
        "config": {"split-mode": "Vertical", "split-ratio": "0.3"},
        "ops": [
            ["setCompactView", True],
            ["setCompactView", True],
            ["setCompactView", False],
            ["setSplitMode", "HORIZONTAL"],
            ["setSplitMode", "sideways"],
            ["setSplitMode", ""],
            ["setSplitRatio", 0.9],
            ["setSplitRatio", 0.9],
            ["setSplitRatio", 0.1],
            ["beginDivider"],
            ["endDivider", 0.6543219],
            ["beginDivider"],
            ["endDivider", 0.6543219],
            ["endDivider", 0.4],
            ["undo"],
            ["undo"],
            ["redo"],
            ["redo"],
        ],
    },
]


def random_scenario(rng, n):
    pool = ["a", "b", "c", "d", "e", "f", "g", "h"]
    rows = [
        [s, rng.choice(["source", "source", "dest"])]
        for s in rng.sample(pool, rng.randint(3, 8))
    ]
    cfg = {}
    if rng.random() < 0.6:
        cfg["card-stacks"] = "|".join(
            "+".join(rng.sample(pool, rng.randint(2, 4)))
            for _ in range(rng.randint(1, 2))
        )
    if rng.random() < 0.6:
        cfg["card-sizes"] = ",".join(
            f"{s}={rng.randint(200, 900)}x{rng.randint(150, 700)}"
            for s in rng.sample(pool, 3)
        )
    if rng.random() < 0.6:
        cfg["card-order"] = ",".join(rng.sample(pool + ["x", "y"], rng.randint(2, 8)))
    if rng.random() < 0.4:
        cfg["hidden-slugs"] = ",".join(rng.sample(pool, 2))
    names = {
        s: rng.choice(["Alpha", "beta", "GAMMA", "Straße", "delta"]) + s for s in pool
    }  # unique: a tie sorts by set order in Python

    def slug():
        return rng.choice(pool + ["", "zz"])

    def csv():
        return rng.choice([" ", ",", ""]).join(rng.sample(pool, rng.randint(0, 4)))

    makers = [
        lambda: ["ignoreSlug", slug()],
        lambda: ["hideSelected", csv()],
        lambda: ["unignoreSlug", slug()],
        lambda: ["unignoreAll"],
        lambda: ["dropSlugBefore", slug(), slug()],
        lambda: ["stackSelected", slug(), csv()],
        lambda: ["unstackSlug", slug()],
        lambda: ["unstackAll", slug()],
        lambda: ["raiseSlug", slug()],
        lambda: ["setPileSize", slug(), rng.randint(50, 1300), rng.randint(50, 900)],
        lambda: ["resetCardSize", slug()],
        lambda: ["resetSelectedSizes", csv()],
        lambda: ["clearCardSettings", slug()],
        lambda: ["resetAllCardSizes"],
        lambda: ["setCompactView", rng.random() < 0.5],
        lambda: [
            "setSplitMode",
            rng.choice(["none", "vertical", "horizontal", "Vertical", "x"]),
        ],
        lambda: ["setSplitRatio", round(rng.random(), 5)],
        lambda: ["beginDivider"],
        lambda: ["endDivider", round(rng.random(), 5)],
        lambda: ["undo"],
        lambda: ["undo"],
        lambda: ["redo"],
        lambda: ["forgetSteps"],
    ]
    ops = [rng.choice(makers)() for _ in range(rng.randint(15, 40))]
    return {
        "name": f"random {n}",
        "rows": rows,
        "config": cfg,
        "hidden_names": names,
        "focus": rng.choice(pool),
        "ops": ops,
    }


def pure_cases():
    out = {}
    out["osc_friendly_key"] = [[u, mm.osc_friendly_key(u)] for u in ["", "abc", "A-1"]]
    out["unplugged_reason"] = [
        [n, mm._unplugged_reason(n)] for n in ["", "Stick", "A  B"]
    ]
    out["clamp"] = [
        [w, h, list(mm._clamp_size(w, h))]
        for w in (-5, 0, 219, 220, 500, 1080, 1081, 9999)
        for h in (0, 139, 140, 700, 780, 781)
    ]
    out["cant_send_line"] = [[n, mm.cant_send_line(n)] for n in (-1, 0, 1, 2, 30)]
    items = [
        {
            "input_label": f"Button {i}",
            "mode": "Default" if i % 2 else "Alt",
            "text": f"vJoy {i}",
        }
        for i in range(14)
    ]
    out["cant_send_tip"] = [
        [items[:n], mm.cant_send_tip(items[:n])] for n in (0, 1, 3, 10, 11, 14)
    ]
    out["cant_send_tip"].append([[{"x": 1}], mm.cant_send_tip([{"x": 1}])])

    ints = [
        "12",
        " 12 ",
        "+5",
        "-5",
        "1_0",
        "1__0",
        "_1",
        "1_",
        "",
        "x",
        "٣٤",
        "1.5",
        "0x10",
        " 7 ",
        "99999999999999999999",
    ]
    out["py_int"] = []
    for text in ints:
        try:
            value = str(int(text))  # any size, as Python reads it
        except ValueError:
            value = None
        out["py_int"].append([text, value])

    out["sizes"] = []
    for raw in [
        "",
        "a=1x2",
        " a = 3X4 , b=5x6",
        "a=0x5,b=5x0",
        "a=1x2,a=3x4,b=5x6",
        "bad,=1x2,c=x",
        "d=1_0x2_0",
        "e=-1x5",
        "f=1x2x3",
        "a=Ax2",
        "g=99999999999999999999x5,h=2x-99999999999999999999",
    ]:
        world = World({"card-sizes": raw})
        parsed = mm._sizes()
        out["sizes"].append([raw, [[k, [str(n) for n in v]] for k, v in parsed.items()]])
    out["packed"] = [[[["a", [1, 2]], ["b", [3, 4]]], "a=1x2,b=3x4"]]

    out["merged_order"] = []
    cases = [
        ([], []),
        (["a", "b"], []),
        ([], ["a", "b"]),
        (["a", "b", "c"], ["c", "a"]),
        (["a", "x", "b"], ["b", "a", "n"]),
        (["a", "a", "b"], ["b", "a"]),
        (["x", "y"], ["a"]),
        (["a", "b", "c", "d"], ["d", "c", "b", "a"]),
    ]
    for saved, showing in cases:
        out["merged_order"].append([saved, showing, mm._merged_order(saved, showing)])
    out["renamed_into_order"] = [
        [
            ["a", "b", "c"],
            [["a", "z"], ["c", "y"]],
            mm._renamed_into_order(["a", "b", "c"], {"a": "z", "c": "y"}),
        ]
    ]

    out["show_unconfigured"] = []
    for slug in ["a", "b"]:
        for saved in (True, False):
            for stubs in (True, False):
                for kept in ([], ["a"]):
                    released = set()
                    shown = mm._show_unconfigured(
                        slug, saved, stubs, set(kept), released
                    )
                    out["show_unconfigured"].append(
                        [slug, saved, stubs, kept, shown, sorted(released)]
                    )

    out["collect_bound"] = []
    bound_cases = [
        (
            {"g1": "Stick", "g2": "Pedals"},
            {1: "vJoy One", 2: "Two"},
            "Pad",
            [
                ["g1", "vjoy", 1],
                ["g1", "vjoy", 1],
                ["g2", "vjoy", 3],
                ["g1", "xbox", 1],
                ["g2", "xbox", 2],
                ["zz", "vjoy", 2],
                ["", "vjoy", 1],
            ],
        ),
        ({"g1": ""}, {}, "", [["g1", "xbox", 1], ["g1", "vjoy", 7]]),
        ({}, {}, "", []),
    ]
    for src, dst, xbox, maps in bound_cases:
        s, d = mm.collect_bound_names(
            src, {int(k): v for k, v in dst.items()}, xbox, [tuple(m) for m in maps]
        )
        out["collect_bound"].append(
            [src, {str(k): v for k, v in dst.items()}, xbox, maps, s, d]
        )

    out["bound_targets"] = []
    row_sets = [
        [
            {
                "direction": "source",
                "guid": "{AAAA-1}",
                "name": "Stick  One ",
                "raw_name": "Stick One",
            },
            {"direction": "source", "guid": "bbbb2", "name": "Pedals"},
            {
                "direction": "dest",
                "name": "vJoy Device 1",
                "raw_name": "vJoy Device 1",
                "tab": "vjoy",
            },
            {
                "direction": "dest",
                "name": "My Pad",
                "raw_name": "Xbox 360 Controller",
                "tab": "xbox",
            },
            {
                "direction": "dest",
                "name": "Whatever",
                "raw_name": "Something",
                "tab": "other",
            },
            {"direction": "dest", "name": "vJoy 2", "raw_name": "", "tab": "vjoy"},
        ],
    ]
    wires = [
        ["aaaa1", "vjoy", 1],
        ["aaaa1", "xbox", 1],
        ["bbbb2", "vjoy", 2],
        ["bbbb2", "vjoy", 9],
        ["aaaa1", "vjoy", 2],
    ]
    for spec in row_sets:
        rows = []
        for fields in spec:
            r = mm.ModuleRow()
            for k, v in fields.items():
                setattr(r, k, v)
            rows.append(r)
        mm._profile_wire_maps = lambda: [tuple(w) for w in wires]
        mm.apply_bound_targets(rows)
        out["bound_targets"].append([spec, wires, [r.target for r in rows]])

    out["cant_send"] = []
    bindings = [
        {
            "device_guid": "{AAAA-1}",
            "input_label": "B1",
            "mode": "Default",
            "text": "no 1",
        },
        {
            "device_guid": "aaaa1",
            "input_label": "B2",
            "mode": "Default",
            "text": "no 2",
        },
        {"device_guid": "bbbb2", "input_label": "A1", "mode": "M", "text": "no 3"},
    ] + [
        {"device_guid": "cccc3", "input_label": f"X{i}", "mode": "D", "text": f"t{i}"}
        for i in range(12)
    ]
    import gremlin.modules.output as output

    output.cant_send_bindings = lambda: bindings
    rows = []
    for guid, direction, count, tip in [
        ("aaaa1", "source", 0, ""),
        ("bbbb2", "source", 1, "stale"),
        ("cccc3", "source", 0, ""),
        ("dddd4", "source", 0, ""),
        ("aaaa1", "dest", 2, "x"),
        ("dddd4", "source", 3, "t"),
    ]:
        r = mm.ModuleRow()
        r.guid, r.direction, r.cant_send_count, r.cant_send_tip = (
            guid,
            direction,
            count,
            tip,
        )
        rows.append(r)
    before = [[r.guid, r.direction, r.cant_send_count, r.cant_send_tip] for r in rows]
    changed = mm.apply_cant_send(rows)
    out["cant_send"].append(
        {
            "rows": before,
            "bindings": bindings,
            "changed": changed,
            "after": [[r.cant_send_count, r.cant_send_tip] for r in rows],
        }
    )

    out["card_status"] = []
    for damaged in ("", "bad"):
        for direction in ("source", "dest"):
            for vjoy_id in (0, 1, 2):
                for is_module in (False, True):
                    for busy in (False, True):
                        r = mm.ModuleRow()
                        r.damaged, r.direction, r.vjoy_id, r.is_module = (
                            damaged,
                            direction,
                            vjoy_id,
                            is_module,
                        )
                        import gremlin.modules.output as o2

                        o2.vjoy_in_use_elsewhere = lambda n, busy=busy: busy and n == 1
                        out["card_status"].append(
                            [
                                damaged,
                                direction,
                                vjoy_id,
                                is_module,
                                busy,
                                mm._card_status(r),
                            ]
                        )

    out["map_parts"] = []
    docs = [
        None,
        {},
        {"nodes": []},
        {"nodes": [{"b": 1, "a": [1, 2.5, "é"]}], "other": 1},
        {"other": 1},
        {"nodes": None},
    ]
    for doc in docs:
        mm.store = types.SimpleNamespace(read=lambda name, guid="", doc=doc: doc)
        out["map_parts"].append([doc, mm.map_parts("Dev", "g")])
    out["map_parts"].append([None, mm.map_parts("", "g")])

    out["photo_ext"] = []
    for suffix in [".png", ".PNG", ".JPeg", ".gif", "", ".webp", ".tiff"]:
        ext = suffix.lower()
        if ext not in mm._PHOTO_EXT:
            ext = ".jpg"
        out["photo_ext"].append([suffix, ext])

    # takes_image
    out["takes_image"] = []
    for direction in ("source", "dest"):
        for slug in ("a", "logical"):
            r = mm.ModuleRow()
            r.direction, r.slug = direction, slug
            out["takes_image"].append([direction, slug, mm._takes_image(r)])

    out["default_view"] = mm._DEFAULT_VIEW
    return out


def carry_and_renamed():
    out = {"carry": [], "renamed_cards": []}
    cases = [
        ({"a": "z"}, "a=300x200,b=1x1", "a+b|c+d"),
        ({"a": "z"}, "a=300x200,z=100x100", "a+b"),
        ({"a": "z", "c": "y"}, "", "|a+b|"),
        ({"a": "z"}, "b=5x5", "b+c"),
        ({}, "a=1x2", "a+b"),
        ({"a": "z"}, "z=9x9,a=1x2", "x"),
    ]
    for renamed, sizes_raw, stacks_raw in cases:
        world = World({"card-sizes": sizes_raw, "card-stacks": stacks_raw})
        writes = []
        orig = mm._write_status
        mm._write_status = lambda name, value, w=writes: (
            w.append([name, value]),
            world.cfg.set("", "", name, value),
        )
        mm._carry_renamed_layout(renamed)
        mm._write_status = orig
        out["carry"].append(
            {
                "renamed": [[k, v] for k, v in renamed.items()],
                "sizes": sizes_raw,
                "stacks": stacks_raw,
                "writes": writes,
            }
        )

    # _renamed_cards: guid -> saved name (None: no folder, "!": read raised)
    store_info = {
        "g1": "Old Stick",
        "g2": "Gone",
        "g3": None,
        "g4": "!",
        "g5": "  ",
        "g6": "Showing",
        "g7": "Hid",
        "g8": "Old Stick",
    }
    mm.store = types.SimpleNamespace(
        dir_of_id=lambda guid: None if store_info.get(guid) is None else Path(guid),
        module_file_in=lambda found: found,
        card_key=lambda name: name.strip().lower().replace(" ", "-"),
    )

    def fake_read_doc(path):
        name = store_info[str(path)]
        if name == "!":
            raise OSError("boom")
        return {"boundName": name}

    mm.read_doc = fake_read_doc
    scenarios = [
        {
            "order": ["old-stick", "showing", "hid", "gone"],
            "hidden": ["hid"],
            "rows": [
                ["n1", "source", "physical", "g1"],
                ["n2", "source", "physical", "g2"],
                ["n3", "source", "physical", "g3"],
                ["n4", "source", "physical", "g4"],
                ["n5", "source", "physical", "g5"],
                ["showing", "source", "physical", "g6"],
                ["n7", "source", "physical", "g7"],
                ["n8", "source", "physical", "g8"],
                ["n9", "dest", "physical", "g1"],
                ["n10", "source", "keyboard", "g1"],
                ["n11", "source", "physical", ""],
                ["old-stick", "source", "physical", "g1"],
            ],
        },
        {
            "order": ["old-stick", "gone"],
            "hidden": [],
            "rows": [
                ["n1", "source", "physical", "g1"],
                ["n8", "source", "physical", "g8"],
                ["n2", "source", "physical", "g2"],
            ],
        },
    ]
    for scn in scenarios:
        rows = []
        for slug, direction, tab, guid in scn["rows"]:
            r = mm.ModuleRow()
            r.slug, r.direction, r.tab, r.guid = slug, direction, tab, guid
            rows.append(r)
        got = mm._renamed_cards(scn["order"], rows, set(scn["hidden"]))
        # What the closure answers per guid: the old key, or None where Python skipped it.
        olds = {}
        for guid, name in store_info.items():
            if name is None or name == "!":
                olds[guid] = None
            else:
                olds[guid] = mm.store.card_key(name) if name.strip() else ""
        out["renamed_cards"].append(
            {**scn, "old_keys": olds, "result": [[k, v] for k, v in got.items()]}
        )
    return out


# ---- Configure Module's input list (DriverInputModel) -----------------------------------------

import tempfile  # noqa: E402

from gremlin.types import InputType  # noqa: E402

KB = "6F1D2B61-D5A0-11CF-BFC7-444553540000"
OSC = "A7C3E91B-4D2F-4E18-9B06-2F8C1D5A6E70"
XBOX = "C8E4B6A1-3D92-4F17-9A50-7B2C4E8F1D60"
STICK = "{AAAAAAAA-0000-0000-0000-000000000001}"


class In:
    """A stand-in for DriverInputModel: the real methods, recorded effects."""


for _name, _obj in vars(mm.DriverInputModel).items():
    if _name.startswith("__"):
        continue
    if hasattr(_obj, "fget") and _obj.fget is not None:
        setattr(In, _name, property(_obj.fget))
    elif callable(_obj) or isinstance(_obj, staticmethod):
        setattr(In, _name, _obj)
In.UNDO_STEPS = mm.DriverInputModel.UNDO_STEPS


class FakeKey:
    def __init__(self, name, scan, ext=False):
        self.name, self.scan_code, self.is_extended = name, scan, ext


KEYS = [
    FakeKey("a", 30),
    FakeKey("b", 48),
    FakeKey("enter", 28),
    FakeKey("kp_enter", 28, True),
    FakeKey("noname", 1),
    FakeKey("zoom", 2),
    FakeKey("dup_a", 30),
]
BY_CODE = {
    (k.scan_code, k.is_extended): k
    for k in KEYS
    if k.name not in ("noname", "zoom", "dup_a")
}
BY_CHAR = {"a": KEYS[0], "b": KEYS[1], "1": FakeKey("1", 2), "-": FakeKey("minus", 12)}


def key_from_name(ch):
    if ch in BY_CHAR:
        return BY_CHAR[ch]
    raise KeyError(ch)


def key_from_code(scan, ext):
    if (scan, ext) in BY_CODE:
        return BY_CODE[(scan, ext)]
    if scan == 99:
        return FakeKey("ninety-nine", 99, ext)
    raise KeyError(scan)


def make_in(rec, doc, info, connected, osc_items=None):
    m = In()
    m._undo, m._redo = [], []
    m._guid = ""
    m._not_connected = ""
    m._device_name = ""
    m._rows = []
    m._names_loaded = {}
    m._read_from_device = False
    m._lit_index = -1
    m._last_saved_path = ""
    signal = lambda name: types.SimpleNamespace(
        emit=lambda *a: rec.append([name, *[jsonable(x) for x in a]])
    )  # noqa: E731
    m.changed = signal("Changed")
    m.rowActivated = signal("RowActivated")
    m.userEdited = signal("UserEdited")
    m.undoChanged = signal("UndoChanged")
    m.dataChanged = types.SimpleNamespace(
        emit=lambda a, b, roles: rec.append(
            ["DataChanged", a, b, [int(r) for r in roles]]
        )
    )
    m.index = lambda row, col=0: row
    m.beginResetModel = lambda: rec.append(["BeginReset"])
    m.endResetModel = lambda: rec.append(["EndReset"])
    m.beginInsertRows = lambda parent, a, b: rec.append(["BeginInsert", a])
    m.endInsertRows = lambda: rec.append(["EndInsert"])
    m._same_device = lambda event: True
    mm._load_module_doc = lambda name, guid="": doc
    mm._plog = lambda *a, **k: None
    mm.trace = lambda *a, **k: None
    if info is None:

        def device_info(guid):
            raise OSError("not plugged in")
    else:

        def device_info(guid):
            return types.SimpleNamespace(
                axis_count=len(info["axes"]),
                axis_map=[types.SimpleNamespace(axis_index=a) for a in info["axes"]],
                button_count=info["buttons"],
                hat_count=info["hats"],
            )

    mm.hardware = types.SimpleNamespace(device_info=device_info)
    mm._device_connected = lambda guid, name="": connected
    mm.gremlin_keyboard = types.SimpleNamespace(
        g_name_to_key={k.name: k for k in KEYS},
        key_from_name=key_from_name,
        key_from_code=key_from_code,
    )
    import gremlin.osc as osc_module

    class OscDevice:
        class rows:
            @staticmethod
            def rows():
                return [
                    types.SimpleNamespace(
                        input_type=InputType.JoystickAxis
                        if it["axis"]
                        else InputType.JoystickButton,
                        input_id=it["id"],
                        uid=it["uid"],
                        label=it["label"],
                    )
                    for it in (osc_items or [])
                ]

    osc_module.OscDevice = OscDevice
    return m


def shown_friendly(value):
    """A friendly name as the list shows it: None as "", anything else as str()."""
    if value is None:
        return ""
    return value if isinstance(value, str) else str(value)


def jstate(m):
    return {
        "rows": jsonable(
            [{**r, "friendly": shown_friendly(r.get("friendly"))} for r in m._rows]
        ),
        "undo": len(m._undo),
        "redo": len(m._redo),
        "canUndo": m.canUndo,
        "canRedo": m.canRedo,
        "guid": m._guid,
        "name": m._device_name,
        "notConnected": m._not_connected,
        "readFromDevice": m._read_from_device,
        "namesLoaded": m._names_loaded,
        "litIndex": m._lit_index,
        "blocked": m.saveBlockedReason(),
        "isOsc": m.isOsc,
    }


def event_of(spec, guid):
    types_ = {
        "axis": InputType.JoystickAxis,
        "hat": InputType.JoystickHat,
        "button": InputType.JoystickButton,
        "other": InputType.Keyboard,
    }
    value = spec.get("value")
    if isinstance(value, list):
        value = tuple(value)
    ev = types.SimpleNamespace(
        event_type=types_[spec.get("type", "button")],
        value=value,
        is_pressed=spec.get("is_pressed"),
        identifier=spec.get("identifier"),
        synthetic=spec.get("synthetic", False),
        device_guid=guid,
    )
    return ev


def run_input(scn):
    rec = []
    m = make_in(
        rec, scn["doc"], scn.get("info"), scn.get("connected", True), scn.get("osc")
    )
    out_steps = []
    mm.signal = types.SimpleNamespace(
        configChanged=types.SimpleNamespace(emit=lambda: rec.append(["ConfigChanged"]))
    )
    for op in [["loadDevice", scn["guid"], scn["name"]]] + scn["ops"]:
        rec.clear()
        name, args = op[0], op[1:]
        result = None
        if name == "_on_joy":
            m._on_joy(event_of(args[0], m._guid))
        elif name == "_on_key":
            spec = args[0]
            mm._typing_in_a_text_box = lambda typing=spec.get("typing", False): typing
            ident = spec.get("identifier")
            m._on_key(
                types.SimpleNamespace(
                    synthetic=spec.get("synthetic", False),
                    is_pressed=spec.get("is_pressed"),
                    identifier=tuple(ident) if isinstance(ident, list) else ident,
                )
            )
        elif name == "_device_list_changed":
            mm._device_connected = lambda guid, name="", c=args[0]: c
            m._device_list_changed()
        elif name == "set_connected":
            mm._device_connected = lambda guid, name="", c=args[0]: c
        else:
            result = getattr(m, name)(*args)
        out_steps.append(
            {"op": op, "effects": list(rec), "state": jstate(m), "result": result}
        )
    saves = []
    for save in scn.get("saves", []):
        tmp = Path(tempfile.mkdtemp())
        path = tmp / "module.json"
        before = save["doc"]
        path.write_text(json.dumps(before), encoding="utf-8")
        corrupt = save.get("corrupt", False)
        removed = []

        def update_path(p, change, label, corrupt=corrupt):
            doc = json.loads(p.read_text(encoding="utf-8"))
            change(doc)
            if corrupt:
                doc["claim"]["buttons"] = doc["claim"]["buttons"][:-1]
            p.write_text(json.dumps(doc), encoding="utf-8")
            return True

        mm.store = types.SimpleNamespace(
            module_file_in=lambda d: d / "module.json",
            ensure_device_dir=lambda name, guid, tmp=tmp: tmp,
            edit_temp_dir=lambda name, guid, edit, tmp=tmp: tmp / "edit",
            STATE_FILE="state.json",
            update_path=update_path,
            set_device_photo=lambda doc, photo, parent: doc.__setitem__(
                "_photo", photo
            ),
            normal_ref=lambda r: "n:" + r,
            DEVICE_IMAGE_KEY="deviceImage",
            remove_unused_pictures=lambda n, g: removed.append([n, g]),
        )
        mm._device_connected = lambda guid, name="", c=save.get("connected", True): c
        rec.clear()
        ok = m.saveClaim(*save["args"])
        written = json.loads(path.read_text(encoding="utf-8"))
        saves.append(
            {
                **save,
                "ok": ok,
                "file": written,
                "removed": removed,
                "effects": list(rec),
            }
        )
    # What `for hid in saved` walks: the set, in CPython's own order.
    set_order = list({int(k) for k in (mm.read_claim(scn["doc"]).get("keys") or [])})
    return {**scn, "steps": out_steps, "saves": saves, "set_order": set_order}


def key_table_for_golden():
    skip = {"noname", "eraseeof", "zoom"}
    seen = set()
    listed = []

    def add(k):
        hid = (k.scan_code & 0xFFFF) | (int(k.is_extended) << 16)
        if hid in seen:
            return
        seen.add(hid)
        listed.append([k.scan_code, k.is_extended, k.name])

    for name, key in {k.name: k for k in KEYS}.items():
        if name in skip:
            continue
        add(key)
    for ch in list("abcdefghijklmnopqrstuvwxyz0123456789`-=[]\\;'\",./"):
        try:
            add(key_from_name(ch))
        except Exception:
            pass
    return listed


def input_cases():
    listed = key_table_for_golden()
    full_doc = {
        "claim": {
            "buttons": [1, 3, 5],
            "axes": [2],
            "hats": [1],
            "friendly": {
                "button:3": "Fire",
                "axis:2": "Throttle",
                "hat:1": "",
                "key:30": "A key",
            },
        }
    }
    info = {"axes": [1, 2, 4], "buttons": 6, "hats": 2}
    ops = (
        [
            ["setClaimed", 0, True],
            ["setClaimed", 0, True],
            ["setClaimed", 99, True],
            ["setClaimed", -1, True],
            ["setFriendly", 1, "Rudder"],
            ["setFriendly", 1, "Rudder"],
            ["setFriendly", 3, ""],
            ["markPressed", "button", 2],
            ["markPressed", "button", 2],
            ["markPressed", "axis", 4],
            ["markPressed", "hat", 9],
            ["undo"],
            ["undo"],
            ["redo"],
            ["undo"],
            ["undo"],
            ["undo"],
            ["undo"],
            ["undo"],
            ["redo"],
            ["redo"],
            ["_on_joy", {"type": "axis", "value": 0.2, "identifier": 1}],
            ["_on_joy", {"type": "axis", "value": -0.9, "identifier": 1}],
            ["_on_joy", {"type": "axis", "value": "0.8", "identifier": 2}],
            ["_on_joy", {"type": "axis", "value": None, "identifier": 2}],
            ["_on_joy", {"type": "hat", "value": [0, 0], "identifier": 1}],
            ["_on_joy", {"type": "hat", "value": "center", "identifier": 1}],
            ["_on_joy", {"type": "hat", "value": 0, "identifier": 1}],
            ["_on_joy", {"type": "hat", "value": [1, 0], "identifier": 1}],
            ["_on_joy", {"type": "button", "is_pressed": False, "identifier": 5}],
            ["_on_joy", {"type": "button", "is_pressed": True, "identifier": 5}],
            ["_on_joy", {"type": "button", "is_pressed": None, "identifier": 6}],
            ["_on_joy", {"type": "button", "identifier": "x"}],
            ["_on_joy", {"type": "other", "identifier": 3}],
            ["_on_joy", {"type": "button", "synthetic": True, "identifier": 1}],
            ["_device_list_changed", True],
            ["_device_list_changed", False],
            ["_device_list_changed", False],
            ["_device_list_changed", True],
        ]
        + [["setFriendly", 0, f"n{i}"] for i in range(105)]
        + [["undo"]] * 3
    )
    saves_stick = [
        {"doc": {}, "args": ["Stick", "source"], "connected": True},
        {
            "doc": {
                "direction": "dest",
                "claim": {
                    "friendly": {"button:9": "kept", "button:3": "old", "x": 5, "y": 0}
                },
                "space": "pixel",
                "nodes": [1],
            },
            "args": ["Stick", "dest", "pic.png", False],
            "connected": False,
        },
        {
            "doc": {"direction": "dest", "deviceImage": "old"},
            "args": ["Stick", "dest", "", True],
            "connected": False,
        },
        {
            "doc": {"direction": "weird"},
            "args": ["Stick", "", "", False],
            "connected": False,
        },
        {
            "doc": {},
            "args": ["vJoy Device 1", "source", "p.png", False],
            "connected": True,
        },
        {"doc": {}, "args": ["", "source"], "connected": True},
        {"doc": {}, "args": ["Stick", "source"], "connected": True, "corrupt": True},
    ]
    scenarios = [
        {
            "name": "stick",
            "guid": STICK,
            "dev": "Stick",
            "doc": full_doc,
            "info": info,
            "ops": ops,
            "saves": saves_stick,
        },
        {
            "name": "stick unplugged",
            "guid": STICK,
            "dev": "Stick",
            "doc": full_doc,
            "info": None,
            "connected": False,
            "ops": [
                ["setClaimed", 0, True],
                ["_device_list_changed", False],
                ["_device_list_changed", True],
                ["saveBlockedReason"],
            ],
            "saves": [{"doc": {}, "args": ["Stick", "source"], "connected": False}],
        },
        {
            "name": "stick no id",
            "guid": "",
            "dev": "Named",
            "doc": {},
            "info": None,
            "connected": False,
            "ops": [["_device_list_changed", True]],
            "saves": [
                {
                    "doc": {"claim": {"friendly": {"a": "b"}}},
                    "args": ["Named", "dest"],
                    "connected": False,
                }
            ],
        },
        {
            "name": "xbox",
            "guid": XBOX,
            "dev": "Xbox 360 Controller",
            "doc": {},
            "info": None,
            "connected": True,
            "ops": [["_device_list_changed", False]],
            "saves": [
                {"doc": {}, "args": ["Xbox 360 Controller", "dest"], "connected": True}
            ],
        },
        {
            "name": "osc",
            "guid": OSC,
            "dev": "OSC",
            "doc": {
                "claim": {
                    "buttons": [2],
                    "friendly": {"osc:u2": "Two", "button:2": "ignored"},
                }
            },
            "info": None,
            "osc": [
                {"axis": False, "id": 1, "uid": "u1", "label": "/one"},
                {"axis": False, "id": 2, "uid": "u2", "label": "/two"},
                {"axis": True, "id": 1, "uid": "u3", "label": "/three"},
            ],
            "ops": [
                ["setClaimed", 0, True],
                ["setFriendly", 2, "Third"],
                ["markPressed", "axis", 1],
            ],
            "saves": [{"doc": {}, "args": ["OSC", "source"], "connected": True}],
        },
        {
            "name": "osc nothing claimed",
            "guid": OSC,
            "dev": "OSC",
            "doc": {},
            "info": None,
            "osc": [
                {"axis": False, "id": 1, "uid": "u1", "label": "/one"},
                {"axis": True, "id": 1, "uid": "u3", "label": "/three"},
            ],
            "ops": [["setClaimed", 1, False]],
            "saves": [],
        },
        {
            "name": "keyboard saved",
            "guid": KB,
            "dev": "Keyboard",
            "doc": {
                "claim": {"keys": [30, 28, 65564, 99, 7], "friendly": {"key:30": "Eh"}}
            },
            "info": None,
            "ops": [
                ["markPressed", "key", 30],
                ["_on_key", {"identifier": [30, False]}],
                ["_on_key", {"identifier": [99, True]}],
                ["_on_key", {"identifier": [55, False]}],
                ["_on_key", {"identifier": [30, False], "synthetic": True}],
                ["_on_key", {"identifier": [30, False], "is_pressed": False}],
                ["_on_key", {"identifier": [30, False], "typing": True}],
                ["_on_key", {"identifier": None}],
                ["undo"],
                ["undo"],
                ["redo"],
            ],
            "saves": [{"doc": {}, "args": ["Keyboard", "source"], "connected": True}],
        },
        {
            "name": "friendly not text",
            "guid": STICK,
            "dev": "Stick",
            "doc": {
                "claim": {
                    "buttons": [1, 2],
                    "friendly": {
                        "button:1": 5,
                        "button:2": True,
                        "axis:1": None,
                        "hat:1": 1.5,
                        "button:3": [1, "a"],
                    },
                }
            },
            "info": {"axes": [1], "buttons": 3, "hats": 1},
            "ops": [["setClaimed", 2, True], ["undo"]],
            "saves": [],
        },
        {
            "name": "osc friendly not text",
            "guid": OSC,
            "dev": "OSC",
            "doc": {"claim": {"buttons": [1], "friendly": {"osc:u1": 7, "osc:u2": 0}}},
            "info": None,
            "osc": [
                {"axis": False, "id": 1, "uid": "u1", "label": "/one"},
                {"axis": False, "id": 2, "uid": "u2", "label": "/two"},
            ],
            "ops": [],
            "saves": [],
        },
        {
            "name": "keyboard none chosen",
            "guid": KB,
            "dev": "Keyboard",
            "doc": {"claim": {"keysChosen": True}},
            "info": None,
            "ops": [["setClaimed", 0, True], ["setClaimed", 0, False]],
            "saves": [{"doc": {}, "args": ["Keyboard", "source"], "connected": True}],
        },
        {
            "name": "keyboard never saved",
            "guid": KB,
            "dev": "Keyboard",
            "doc": {},
            "info": None,
            "ops": [],
            "saves": [],
        },
    ]
    out = []
    for scn in scenarios:
        scn = {**scn, "name_": scn["name"], "name": scn["dev"]}
        out.append(run_input(scn))
    return {
        "listed": listed,
        "by_code": [[s, e, k.name] for (s, e), k in BY_CODE.items()]
        + [[99, False, "ninety-nine"], [99, True, "ninety-nine"]],
        "scenarios": out,
    }


# ---- The card list itself (ModuleListModel._reload and the refreshes) ----------------------------


def _key(name, guid):
    return f"{name}|{guid}"


def card_scenarios():
    stick = lambda n, g, v, p, b, a, h: {
        "name": n,
        "guid": g,
        "vendor_id": v,
        "product_id": p,
        "button_count": b,
        "axis_count": a,
        "hat_count": h,
    }  # noqa: E731
    base = {
        "physical": [
            stick(
                "Alpha Stick",
                "{AAAAAAAA-0000-0000-0000-00000000000A}",
                0x044F,
                0xB10A,
                32,
                6,
                1,
            ),
            stick(
                "Beta Pedals",
                "{BBBBBBBB-0000-0000-0000-00000000000B}",
                0x03EB,
                0x2,
                0,
                3,
                0,
            ),
            stick(
                "Gamma Throttle",
                "{CCCCCCCC-0000-0000-0000-00000000000C}",
                0x1,
                0x2,
                12,
                4,
                2,
            ),
            stick(
                "Renamed New",
                "{DDDDDDDD-0000-0000-0000-00000000000D}",
                0x10,
                0x20,
                8,
                2,
                0,
            ),
        ],
        "vjoy": [
            {
                "vjoy_id": 1,
                "guid": "{11111111-0000-0000-0000-000000000001}",
                "button_count": 128,
                "axis_count": 8,
                "hat_count": 4,
            },
            {
                "vjoy_id": 2,
                "guid": "{22222222-0000-0000-0000-000000000002}",
                "button_count": 64,
                "axis_count": 6,
                "hat_count": 0,
            },
        ],
        "saved": [
            _key("Alpha Stick", "{AAAAAAAA-0000-0000-0000-00000000000A}"),
            _key("Gamma Throttle", "{CCCCCCCC-0000-0000-0000-00000000000C}"),
            _key("Keyboard", KB),
            _key("vJoy 1", "{11111111-0000-0000-0000-000000000001}"),
            _key("Renamed New", "{DDDDDDDD-0000-0000-0000-00000000000D}"),
        ],
        "damaged": {
            _key(
                "Gamma Throttle", "{CCCCCCCC-0000-0000-0000-00000000000C}"
            ): "bad json",
            _key("vJoy 1", "{11111111-0000-0000-0000-000000000001}"): "never shown",
        },
        "counts": {
            _key("Alpha Stick", "{AAAAAAAA-0000-0000-0000-00000000000A}"): [5, 2, 1],
            _key("Gamma Throttle", "{CCCCCCCC-0000-0000-0000-00000000000C}"): [0, 0, 0],
            _key("Keyboard", KB): [3, 0, 0],
            _key("vJoy 1", "{11111111-0000-0000-0000-000000000001}"): [10, 4, 2],
            _key("Renamed New", "{DDDDDDDD-0000-0000-0000-00000000000D}"): [1, 1, 1],
        },
        "photos": {
            _key(
                "Alpha Stick", "{AAAAAAAA-0000-0000-0000-00000000000A}"
            ): "file:///alpha.png",
            _key("vJoy", ""): "file:///vjoy.png",
            _key("Keyboard", KB): "file:///kb.png",
        },
        "images": [
            _key("Alpha Stick", "{AAAAAAAA-0000-0000-0000-00000000000A}"),
            _key("vJoy 1", "{11111111-0000-0000-0000-000000000001}"),
            _key("Logical Device", "F0AF472F-8E17-493B-A1EB-7333EE8543F2"),
        ],
        "shown": {
            "{BBBBBBBB-0000-0000-0000-00000000000B}|Beta Pedals": "My Pedals",
            "osc|OSC": "Open Sound",
        },
        "busy": [2],
        "store_info": {"{DDDDDDDD-0000-0000-0000-00000000000D}": "Old Name"},
        "wires": [
            ["aaaaaaaa00000000000000000000000a", "vjoy", 1],
            ["aaaaaaaa00000000000000000000000a", "xbox", 1],
            ["cccccccc00000000000000000000000c", "vjoy", 2],
        ],
        "bindings": [
            {
                "device_guid": "{AAAAAAAA-0000-0000-0000-00000000000A}",
                "input_label": "Button 3",
                "mode": "Default",
                "text": "vJoy 9 missing",
            }
        ],
        "claims": {"alpha-stick": {"friendly": {"button:3": "Fire", "axis:1": "Roll"}}},
        "osc": {"button:7": "/fire"},
    }
    ops_a = [
        ["reload"],
        ["setFocus", "beta-pedals"],
        ["setFocus", "beta-pedals"],
        ["_follow_names"],
        [
            "tables",
            {
                "shown": {
                    "{BBBBBBBB-0000-0000-0000-00000000000B}|Beta Pedals": "Pedals Two",
                    "{AAAAAAAA-0000-0000-0000-00000000000A}|Alpha Stick": "Joe's Stick",
                }
            },
        ],
        ["_follow_names"],
        [
            "tables",
            {
                "wires": [
                    ["bbbbbbbb00000000000000000000000b", "vjoy", 1],
                    ["aaaaaaaa00000000000000000000000a", "xbox", 3],
                ]
            },
        ],
        ["_refresh_targets"],
        ["boundLine", "vJoy 1"],
        ["boundLine", "Alpha Stick"],
        ["boundLine", "zzz"],
        ["tables", {"bindings": []}],
        ["_refresh_cant_send"],
        [
            "tables",
            {
                "saved": [
                    _key("Gamma Throttle", "{CCCCCCCC-0000-0000-0000-00000000000C}")
                ],
                "damaged": {},
                "photos": {},
                "busy": [1],
            },
        ],
        ["_refresh_inplace"],
        [
            "_apply_joy",
            {
                "guid": "{aaaaaaaa-0000-0000-0000-00000000000a}",
                "type": "button",
                "identifier": 3,
            },
        ],
        [
            "_apply_joy",
            {
                "guid": "{aaaaaaaa-0000-0000-0000-00000000000a}",
                "type": "button",
                "identifier": 3,
            },
        ],
        [
            "_apply_joy",
            {
                "guid": "{aaaaaaaa-0000-0000-0000-00000000000a}",
                "type": "axis",
                "identifier": 1,
            },
        ],
        [
            "_apply_joy",
            {
                "guid": "{aaaaaaaa-0000-0000-0000-00000000000a}",
                "type": "hat",
                "identifier": 1,
            },
        ],
        [
            "_apply_joy",
            {
                "guid": "{aaaaaaaa-0000-0000-0000-00000000000a}",
                "type": "other",
                "identifier": None,
            },
        ],
        [
            "_apply_joy",
            {
                "guid": "{aaaaaaaa-0000-0000-0000-00000000000a}",
                "type": "button",
                "identifier": "x",
            },
        ],
        [
            "_apply_joy",
            {
                "guid": "{11111111-0000-0000-0000-000000000001}",
                "type": "button",
                "identifier": 2,
            },
        ],
        ["_apply_joy", {"guid": KB, "type": "button", "identifier": 7}],
        ["_apply_joy", {"guid": OSC, "type": "button", "identifier": 7}],
        [
            "_apply_joy",
            {
                "guid": "{ffffffff-0000-0000-0000-00000000000f}",
                "type": "button",
                "identifier": 2,
            },
        ],
        ["cardMap", "alpha-stick"],
        ["cardMap", "nobody"],
        ["firstCardMap", "source"],
        ["firstCardMap", "dest"],
        ["firstCardMap", "nothing"],
        ["focusedCardMap"],
        ["shownName", "{BBBBBBBB-0000-0000-0000-00000000000B}", "Beta Pedals"],
        ["shownName", "", "Beta Pedals"],
        ["shownName", "{x}", "zz"],
        ["otherDestViews", "vJoy 1"],
        ["otherDestViews", ""],
    ]
    return [
        {
            "name": "full reload and refreshes",
            "tables": base,
            "config": {
                "card-order": "gamma-throttle,old-name,alpha-stick",
                "card-sizes": "old-name=300x200,alpha-stick=250x150",
                "card-stacks": "old-name+alpha-stick",
                "hidden-slugs": "nope",
            },
            "ops": ops_a,
        },
        {
            "name": "hidden and kept cards",
            "tables": base,
            "config": {
                "hidden-slugs": "beta-pedals,keyboard,vjoy-2",
                "show-stubs": False,
                "kept-stubs": "beta-pedals,alpha-stick,renamed-new,gone",
                "card-order": "x,alpha-stick,y",
            },
            "ops": [
                ["reload"],
                ["hiddenCards"],
                ["setFocus", "alpha-stick"],
                ["reload"],
                ["firstCardMap", "source"],
            ],
        },
        {
            "name": "empty then inplace",
            "tables": {**base, "physical": [], "vjoy": []},
            "config": {},
            "ops": [
                ["_refresh_inplace"],
                ["focusedCardMap"],
                ["firstCardMap", "dest"],
                ["reload"],
                ["otherDestViews", "x"],
            ],
        },
        {
            "name": "no source saved",
            "tables": {**base, "saved": [], "counts": {}},
            "config": {"card-order": "logical,xbox"},
            "ops": [
                ["reload"],
                ["_refresh_inplace"],
                ["setFocus", ""],
                ["setFocus", "xbox"],
            ],
        },
    ]


def run_card_scenario(scn):
    tables = json.loads(json.dumps(scn["tables"]))
    world = World(scn["config"])
    rec = world.effects
    rows_ref = []
    model = make_model(world, rows_ref, {})
    model._last = {}
    model._reload = types.MethodType(mm.ModuleListModel._reload, model)
    # signals the card list emits
    sig = lambda name: types.SimpleNamespace(emit=lambda: rec.append(name))  # noqa: E731
    model.focusChanged = sig("FocusChanged")
    model.targetsChanged = sig("TargetsChanged")
    model.namesChanged = sig("NamesChanged")
    model.cantSendChanged = sig("CantSendChanged")
    model.claimsChanged = sig("ClaimsChanged")
    model.lastChanged = sig("LastChanged")
    model.dataChanged = types.SimpleNamespace(
        emit=lambda a, b, roles: rec.append(
            ["DataChanged", a, b, [int(r) for r in roles]]
        )
    )
    model.index = lambda row, col=0: row
    model.beginResetModel = lambda: rec.append("BeginReset")
    model.endResetModel = lambda: rec.append("EndReset")

    class Caches:
        pass

    # `_dest_targets` is assigned {} at the start of a reload and an in-place refresh.
    Fake._dest_targets = property(
        lambda self: {}, lambda self, v: rec.append("ClearClaimCaches")
    )
    model._source_claims = {}
    model._joy_pending = {}

    def install():
        mm.device_initialization = types.SimpleNamespace(
            physical_devices=lambda: [
                types.SimpleNamespace(
                    name=d["name"],
                    device_guid=d["guid"],
                    vendor_id=d["vendor_id"],
                    product_id=d["product_id"],
                    button_count=d["button_count"],
                    axis_count=d["axis_count"],
                    hat_count=d["hat_count"],
                )
                for d in tables["physical"]
            ],
            vjoy_devices=lambda: [
                types.SimpleNamespace(
                    vjoy_id=d["vjoy_id"],
                    device_guid=d["guid"],
                    button_count=d["button_count"],
                    axis_count=d["axis_count"],
                    hat_count=d["hat_count"],
                )
                for d in tables["vjoy"]
            ],
        )
        info = tables["store_info"]
        slug = lambda n: n.strip().lower().replace(" ", "-")  # noqa: E731
        mm.store = types.SimpleNamespace(
            card_key=slug,
            dir_of_id=lambda guid: None if info.get(guid) is None else Path(guid),
            module_file_in=lambda found: found,
        )
        mm.read_doc = lambda path: {"boundName": info[str(path)]}
        mm.module_exists = lambda name, guid="": _key(name, guid) in tables["saved"]
        mm._shown = lambda key, raw: (
            tables["shown"].get(f"{key}|{raw}", raw) if key else raw
        )
        mm._module_damage = lambda name, guid="": tables["damaged"].get(
            _key(name, guid), ""
        )

        def load_doc(name, guid=""):
            c = tables["counts"].get(_key(name, guid))
            if c is None:
                return {}
            return {
                "claim": {
                    "buttons": list(range(1, c[0] + 1)),
                    "axes": list(range(1, c[1] + 1)),
                    "hats": list(range(1, c[2] + 1)),
                }
            }

        mm._load_module_doc = load_doc
        Fake._photo = lambda self, name, guid: tables["photos"].get(
            _key(name, guid), ""
        )
        Fake._has_image = staticmethod(
            lambda row: (
                mm._takes_image(row)
                and _key(row.raw_name or row.name, row.guid) in tables["images"]
            )
        )
        Fake._source_claim = lambda self, row: tables["claims"].get(row.slug, {})
        mm._osc_address = lambda guid, kind, hid: (
            tables["osc"].get(f"{kind}:{hid}", "")
            if mm.guid_key(guid) == mm.guid_key(OSC)
            else ""
        )
        import gremlin.modules.output as output

        output.vjoy_in_use_elsewhere = lambda n: n in tables["busy"]
        output.cant_send_bindings = lambda: tables["bindings"]
        mm._profile_wire_maps = lambda: [tuple(w) for w in tables["wires"]]

    install()
    steps = []
    slots = [n for n in mm.ModuleRow.__slots__]
    for op in scn["ops"]:
        rec.clear()
        name, args = op[0], op[1:]
        ret = None
        if name == "tables":
            tables.update(args[0])
            install()
        elif name == "reload":
            model._reload()
        elif name == "_follow_names":
            model._follow_names()
        elif name == "_refresh_targets":
            model._refresh_targets()
        elif name == "_refresh_cant_send":
            model._refresh_cant_send()
        elif name == "_refresh_inplace":
            model._refresh_inplace()
        elif name == "_apply_joy":
            spec = args[0]
            ty = {
                "button": InputType.JoystickButton,
                "axis": InputType.JoystickAxis,
                "hat": InputType.JoystickHat,
                "other": InputType.Keyboard,
            }[spec["type"]]
            model._apply_joy(
                types.SimpleNamespace(
                    device_guid=spec["guid"],
                    event_type=ty,
                    identifier=spec["identifier"],
                )
            )
        else:
            ret = getattr(model, name)(*args)
        steps.append(
            {
                "op": op,
                "effects": jsonable(list(rec)),
                "ret": jsonable(ret),
                "rows": [{s: getattr(r, s) for s in slots} for r in model._rows],
                "config": jsonable(world.cfg.values),
                "focus": model._focus,
                "hidden_names": model._hidden_names,
                "last": {k: list(v) for k, v in model._last.items()},
            }
        )
    return {**scn, "steps": steps}


def view_cases():
    out = []
    docs = [
        None,
        {},
        {"view": {"layout": "x", "extra": 1, "meters": [1]}},
        {"view": "bad"},
        {"kind": "k", "device": "d"},
    ]
    incomings = ['{"layout":"grid","newKey":5}', "", "[1]", "not json", "{}"]
    mm.trace = lambda *a, **k: None
    mm._plog = lambda *a, **k: None
    mm.read_doc = REAL_READ_DOC
    for doc in docs:
        for inc in incomings:
            tmp = Path(tempfile.mkdtemp())
            path = tmp / "module.json"
            if doc is not None:
                path.write_text(json.dumps(doc), encoding="utf-8")

            def update_path(p, change, label, tmp=tmp):
                d = json.loads(p.read_text(encoding="utf-8")) if p.is_file() else {}
                change(d)
                p.write_text(json.dumps(d), encoding="utf-8")
                return True

            mm.store = types.SimpleNamespace(
                module_file=lambda n, g, path=path: path,
                module_file_in=lambda d: d / "module.json",
                ensure_device_dir=lambda n, g, tmp=tmp: tmp,
                update_path=update_path,
            )
            m = Fake()
            m._last_saved_path = ""
            m.viewChanged = types.SimpleNamespace(emit=lambda: None)
            shown = m.viewConfigJson("Dev", "g")
            ok = m.saveViewConfig("Dev", "g", inc)
            case = {
                "doc": doc,
                "incoming": inc,
                "name": "Dev",
                "json": shown,
                "accepted": ok,
            }
            if ok:
                case["written"] = json.loads(path.read_text(encoding="utf-8"))
            out.append(case)
    return out


def main():
    golden = {"pure": pure_cases()}
    golden.update(carry_and_renamed())
    golden["input"] = input_cases()
    golden["views"] = view_cases()
    golden["cards"] = [run_card_scenario(s) for s in card_scenarios()]
    rng = random.Random(22)
    scenarios = HAND + [random_scenario(rng, n) for n in range(60)]
    golden["home"] = [run_scenario(s) for s in scenarios]
    OUT.write_text(
        json.dumps(golden, separators=(",", ":"), ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", OUT, len(golden["home"]), "scenarios")


main()
