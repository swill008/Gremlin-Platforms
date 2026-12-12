"""Writes golden.json: what the real gremlin/ui/module_model.py answers, for the Rust rules.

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

from gremlin.ui import module_model as mm  # noqa: E402
from gremlin.ui import window_placement  # noqa: E402

OUT = Path(__file__).with_name("golden.json")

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
            configChanged=types.SimpleNamespace(emit=lambda: self.effects.append("ConfigChanged"))
        )
        window_placement.split_ratio = lambda name, old: self.divider.get(name, old)
        window_placement.save_split = lambda name, value: self.divider.__setitem__(name, value)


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
        results.append({"op": op, "effects": list(world.effects), **snapshot(world, model)})
    return {**scn, "results": results}


HAND = [
    {
        "name": "stack and unstack",
        "rows": [["a", "source"], ["b", "source"], ["c", "source"], ["d", "dest"], ["e", "dest"]],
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
        "config": {"card-stacks": "a+b|c+gone", "card-sizes": " a = 300X200 ,b=1x1,bad,c=0x5,d=1_0x20,e=+7x8"},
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
    rows = [[s, rng.choice(["source", "source", "dest"])] for s in rng.sample(pool, rng.randint(3, 8))]
    cfg = {}
    if rng.random() < 0.6:
        cfg["card-stacks"] = "|".join("+".join(rng.sample(pool, rng.randint(2, 4))) for _ in range(rng.randint(1, 2)))
    if rng.random() < 0.6:
        cfg["card-sizes"] = ",".join(f"{s}={rng.randint(200, 900)}x{rng.randint(150, 700)}" for s in rng.sample(pool, 3))
    if rng.random() < 0.6:
        cfg["card-order"] = ",".join(rng.sample(pool + ["x", "y"], rng.randint(2, 8)))
    if rng.random() < 0.4:
        cfg["hidden-slugs"] = ",".join(rng.sample(pool, 2))
    names = {s: rng.choice(["Alpha", "beta", "GAMMA", "Straße", "delta"]) + s for s in pool}  # unique: a tie sorts by set order in Python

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
        lambda: ["setSplitMode", rng.choice(["none", "vertical", "horizontal", "Vertical", "x"])],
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
    out["unplugged_reason"] = [[n, mm._unplugged_reason(n)] for n in ["", "Stick", "A  B"]]
    out["clamp"] = [[w, h, list(mm._clamp_size(w, h))] for w in (-5, 0, 219, 220, 500, 1080, 1081, 9999) for h in (0, 139, 140, 700, 780, 781)]
    out["cant_send_line"] = [[n, mm.cant_send_line(n)] for n in (-1, 0, 1, 2, 30)]
    items = [
        {"input_label": f"Button {i}", "mode": "Default" if i % 2 else "Alt", "text": f"vJoy {i}"}
        for i in range(14)
    ]
    out["cant_send_tip"] = [[items[:n], mm.cant_send_tip(items[:n])] for n in (0, 1, 3, 10, 11, 14)]
    out["cant_send_tip"].append([[{"x": 1}], mm.cant_send_tip([{"x": 1}])])

    ints = ["12", " 12 ", "+5", "-5", "1_0", "1__0", "_1", "1_", "", "x", "٣٤", "1.5", "0x10", " 7 ", "99999999999999999999"]
    out["py_int"] = []
    for text in ints:
        try:
            value = int(text)
            value = value if abs(value) < 2**63 else None
        except ValueError:
            value = None
        out["py_int"].append([text, value])

    out["sizes"] = []
    for raw in ["", "a=1x2", " a = 3X4 , b=5x6", "a=0x5,b=5x0", "a=1x2,a=3x4,b=5x6", "bad,=1x2,c=x", "d=1_0x2_0", "e=-1x5", "f=1x2x3", "a=Ax2"]:
        world = World({"card-sizes": raw})
        parsed = mm._sizes()
        out["sizes"].append([raw, [[k, list(v)] for k, v in parsed.items()]])
    out["packed"] = [[[["a", [1, 2]], ["b", [3, 4]]], "a=1x2,b=3x4"]]

    out["merged_order"] = []
    cases = [
        ([], []), (["a", "b"], []), ([], ["a", "b"]), (["a", "b", "c"], ["c", "a"]),
        (["a", "x", "b"], ["b", "a", "n"]), (["a", "a", "b"], ["b", "a"]), (["x", "y"], ["a"]),
        (["a", "b", "c", "d"], ["d", "c", "b", "a"]),
    ]
    for saved, showing in cases:
        out["merged_order"].append([saved, showing, mm._merged_order(saved, showing)])
    out["renamed_into_order"] = [
        [["a", "b", "c"], [["a", "z"], ["c", "y"]], mm._renamed_into_order(["a", "b", "c"], {"a": "z", "c": "y"})]
    ]

    out["show_unconfigured"] = []
    for slug in ["a", "b"]:
        for saved in (True, False):
            for stubs in (True, False):
                for kept in ([], ["a"]):
                    released = set()
                    shown = mm._show_unconfigured(slug, saved, stubs, set(kept), released)
                    out["show_unconfigured"].append([slug, saved, stubs, kept, shown, sorted(released)])

    out["collect_bound"] = []
    bound_cases = [
        ({"g1": "Stick", "g2": "Pedals"}, {1: "vJoy One", 2: "Two"}, "Pad", [["g1", "vjoy", 1], ["g1", "vjoy", 1], ["g2", "vjoy", 3], ["g1", "xbox", 1], ["g2", "xbox", 2], ["zz", "vjoy", 2], ["", "vjoy", 1]]),
        ({"g1": ""}, {}, "", [["g1", "xbox", 1], ["g1", "vjoy", 7]]),
        ({}, {}, "", []),
    ]
    for src, dst, xbox, maps in bound_cases:
        s, d = mm.collect_bound_names(src, {int(k): v for k, v in dst.items()}, xbox, [tuple(m) for m in maps])
        out["collect_bound"].append([src, {str(k): v for k, v in dst.items()}, xbox, maps, s, d])

    out["bound_targets"] = []
    row_sets = [
        [
            {"direction": "source", "guid": "{AAAA-1}", "name": "Stick  One ", "raw_name": "Stick One"},
            {"direction": "source", "guid": "bbbb2", "name": "Pedals"},
            {"direction": "dest", "name": "vJoy Device 1", "raw_name": "vJoy Device 1", "tab": "vjoy"},
            {"direction": "dest", "name": "My Pad", "raw_name": "Xbox 360 Controller", "tab": "xbox"},
            {"direction": "dest", "name": "Whatever", "raw_name": "Something", "tab": "other"},
            {"direction": "dest", "name": "vJoy 2", "raw_name": "", "tab": "vjoy"},
        ],
    ]
    wires = [
        ["aaaa1", "vjoy", 1], ["aaaa1", "xbox", 1], ["bbbb2", "vjoy", 2], ["bbbb2", "vjoy", 9],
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
        {"device_guid": "{AAAA-1}", "input_label": "B1", "mode": "Default", "text": "no 1"},
        {"device_guid": "aaaa1", "input_label": "B2", "mode": "Default", "text": "no 2"},
        {"device_guid": "bbbb2", "input_label": "A1", "mode": "M", "text": "no 3"},
    ] + [{"device_guid": "cccc3", "input_label": f"X{i}", "mode": "D", "text": f"t{i}"} for i in range(12)]
    import gremlin.modules.output as output

    output.cant_send_bindings = lambda: bindings
    rows = []
    for guid, direction, count, tip in [("aaaa1", "source", 0, ""), ("bbbb2", "source", 1, "stale"), ("cccc3", "source", 0, ""), ("dddd4", "source", 0, ""), ("aaaa1", "dest", 2, "x"), ("dddd4", "source", 3, "t")]:
        r = mm.ModuleRow()
        r.guid, r.direction, r.cant_send_count, r.cant_send_tip = guid, direction, count, tip
        rows.append(r)
    before = [[r.guid, r.direction, r.cant_send_count, r.cant_send_tip] for r in rows]
    changed = mm.apply_cant_send(rows)
    out["cant_send"].append(
        {"rows": before, "bindings": bindings, "changed": changed, "after": [[r.cant_send_count, r.cant_send_tip] for r in rows]}
    )

    out["card_status"] = []
    for damaged in ("", "bad"):
        for direction in ("source", "dest"):
            for vjoy_id in (0, 1, 2):
                for is_module in (False, True):
                    for busy in (False, True):
                        r = mm.ModuleRow()
                        r.damaged, r.direction, r.vjoy_id, r.is_module = damaged, direction, vjoy_id, is_module
                        import gremlin.modules.output as o2

                        o2.vjoy_in_use_elsewhere = lambda n, busy=busy: busy and n == 1
                        out["card_status"].append([damaged, direction, vjoy_id, is_module, busy, mm._card_status(r)])

    out["map_parts"] = []
    docs = [None, {}, {"nodes": []}, {"nodes": [{"b": 1, "a": [1, 2.5, "é"]}], "other": 1}, {"other": 1}, {"nodes": None}]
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
        mm._write_status = lambda name, value, w=writes: (w.append([name, value]), world.cfg.set("", "", name, value))
        mm._carry_renamed_layout(renamed)
        mm._write_status = orig
        out["carry"].append({"renamed": [[k, v] for k, v in renamed.items()], "sizes": sizes_raw, "stacks": stacks_raw, "writes": writes})

    # _renamed_cards: guid -> saved name (None: no folder, "!": read raised)
    store_info = {"g1": "Old Stick", "g2": "Gone", "g3": None, "g4": "!", "g5": "  ", "g6": "Showing", "g7": "Hid", "g8": "Old Stick"}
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
                ["n1", "source", "physical", "g1"], ["n2", "source", "physical", "g2"], ["n3", "source", "physical", "g3"],
                ["n4", "source", "physical", "g4"], ["n5", "source", "physical", "g5"], ["showing", "source", "physical", "g6"],
                ["n7", "source", "physical", "g7"], ["n8", "source", "physical", "g8"], ["n9", "dest", "physical", "g1"],
                ["n10", "source", "keyboard", "g1"], ["n11", "source", "physical", ""], ["old-stick", "source", "physical", "g1"],
            ],
        },
        {
            "order": ["old-stick", "gone"],
            "hidden": [],
            "rows": [["n1", "source", "physical", "g1"], ["n8", "source", "physical", "g8"], ["n2", "source", "physical", "g2"]],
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
        out["renamed_cards"].append({**scn, "old_keys": olds, "result": [[k, v] for k, v in got.items()]})
    return out


def main():
    golden = {"pure": pure_cases()}
    golden.update(carry_and_renamed())
    rng = random.Random(22)
    scenarios = HAND + [random_scenario(rng, n) for n in range(60)]
    golden["home"] = [run_scenario(s) for s in scenarios]
    OUT.write_text(json.dumps(golden, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print("wrote", OUT, len(golden["home"]), "scenarios")


main()
